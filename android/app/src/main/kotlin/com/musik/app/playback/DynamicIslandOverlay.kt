package com.musik.app.playback

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.animation.ValueAnimator
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Outline
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.hardware.display.DisplayManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.text.TextUtils
import android.util.Log
import android.util.TypedValue
import android.view.Display
import android.view.Gravity
import android.view.View
import android.view.ViewOutlineProvider
import android.view.WindowInsets
import android.view.WindowManager
import android.view.animation.PathInterpolator
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import coil3.SingletonImageLoader
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.toBitmap
import com.musik.app.MainActivity
import com.musik.app.MusikApplication
import com.musik.app.R
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.sin

/**
 * Universal native Android Dynamic Island overlay ("Liquid Drop" silhouette) displayed ONLY on
 * track swap when Musik is in the background (and overlay permission is granted).
 *
 * Works natively across ALL Android devices (Pixel, Samsung, Xiaomi, OnePlus, Nothing, Motorola,
 * center/corner punch-hole, waterdrop notch, or bezel screens) without ever overlapping status bar
 * clock, notification icons, signal bars, Wi-Fi, or battery:
 * - In the status bar band, the pure OLED `#000000` cap stays narrowly wrapped ONLY around the
 *   physical front-camera cutout (`DisplayCutout.cutoutPath` on API 31+, `boundingRectTop` fallback),
 *   leaving the entire left (clock/notifications) and right (signal/Wi-Fi/battery) zones untouched.
 * - Concave cubic-Bézier liquid fillets connect the camera cap seamlessly downward into the full
 *   track card positioned cleanly below `WindowInsets.Type.statusBars()`, where circular album art,
 *   title, artist, and animated EQ / Stop badge are 100% unobstructed.
 * - Emerges directly out of the camera hole and retracts smoothly back inside before calling
 *   `removeViewImmediate(...)` (~2.8s), using 0 RAM & 0 CPU at rest.
 */
class DynamicIslandOverlay(private val serviceContext: Context) {

    private data class CutoutMetrics(
        val windowTopY: Int,
        val screenWidthPx: Int,
        val cameraCenterX: Float,
        val capW: Int,
        val capH: Int,
        val bodyTopLocalY: Int,
        val hasTopCutout: Boolean,
    )

    private val appContext: Context = serviceContext.applicationContext
    private val mainHandler = Handler(Looper.getMainLooper())
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private var windowContext: Context? = null
    private var wm: WindowManager? = null
    private var rootContainer: FrameLayout? = null
    private var dropView: LiquidDropView? = null
    private var trackRow: LinearLayout? = null
    private var coverView: ImageView? = null
    private var titleView: TextView? = null
    private var artistView: TextView? = null
    private var eqView: OverlayEqView? = null

    private var morphAnim: ValueAnimator? = null
    private var fadeAnim: ValueAnimator? = null
    private var artJob: Job? = null
    private var hideRunnable: Runnable? = null

    private val expandSpring = PathInterpolator(0.32f, 1.16f, 0.38f, 1f)
    private val collapseEase = PathInterpolator(0.4f, 0f, 0.2f, 1f)

    fun showTrackSwap(title: String, artist: String, artworkUrl: String?, isPlaying: Boolean = true) {
        val enabled = (appContext as? MusikApplication)?.settingsStore?.state?.value?.dynamicIslandEnabled ?: true
        if (!enabled) return
        if (!Settings.canDrawOverlays(appContext)) {
            Log.d(TAG, "Skipping background Dynamic Island: SYSTEM_ALERT_WINDOW not granted")
            return
        }
        mainHandler.post { showOnMain(title, artist, artworkUrl, isPlaying) }
    }

    fun setPlaying(playing: Boolean) {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            eqView?.setPlaying(playing)
        } else {
            mainHandler.post { eqView?.setPlaying(playing) }
        }
    }

    fun dismissImmediate() {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            teardownImmediate()
        } else {
            mainHandler.post { teardownImmediate() }
        }
    }

    private fun ensureVisualWindowContext(): Pair<Context, WindowManager>? {
        val existingCtx = windowContext
        val existingWm = wm
        if (existingCtx != null && existingWm != null) {
            return existingCtx to existingWm
        }
        return runCatching {
            val visualCtx = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val dm = appContext.getSystemService(Context.DISPLAY_SERVICE) as DisplayManager
                val display = dm.getDisplay(Display.DEFAULT_DISPLAY)
                    ?: throw IllegalStateException("Default display unavailable")
                val displayCtx = appContext.createDisplayContext(display)
                displayCtx.createWindowContext(
                    WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
                    null,
                )
            } else {
                serviceContext
            }
            val manager = visualCtx.getSystemService(Context.WINDOW_SERVICE) as WindowManager
            windowContext = visualCtx
            wm = manager
            visualCtx to manager
        }.onFailure { err ->
            Log.e(TAG, "Failed to create WindowContext for Dynamic Island overlay", err)
        }.getOrNull()
    }

    private fun dp(ctx: Context, value: Float): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value, ctx.resources.displayMetrics).toInt()

    private fun statusBarHeightPx(ctx: Context, manager: WindowManager): Int {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val insetTop = manager.currentWindowMetrics.windowInsets
                .getInsetsIgnoringVisibility(WindowInsets.Type.statusBars()).top
            if (insetTop > 0) return insetTop
        }
        val id = ctx.resources.getIdentifier("status_bar_height", "dimen", "android")
        return if (id > 0) ctx.resources.getDimensionPixelSize(id) else dp(ctx, 32f)
    }

    /**
     * Resolves the exact front-camera cutout & status bar bounds across all Android devices:
     * - Top narrow black cap stays strictly around the camera lens (`lensW + 6dp`), never touching
     *   left clock/notification icons or right signal/Wi-Fi/battery icons.
     * - Expanded card body starts cleanly below the status bar icons.
     */
    private fun resolveCutoutMetrics(ctx: Context, manager: WindowManager): CutoutMetrics {
        val screenW = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            manager.currentWindowMetrics.bounds.width()
        } else {
            ctx.resources.displayMetrics.widthPixels
        }
        val statusBarH = statusBarHeightPx(ctx, manager)
        val pad = dp(ctx, 3.5f)
        val minY = dp(ctx, 3f)

        val cutout = when {
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.R ->
                manager.currentWindowMetrics.windowInsets.displayCutout ?: ctx.display.cutout
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q -> {
                @Suppress("DEPRECATION")
                manager.defaultDisplay?.cutout
            }
            else -> null
        }

        if (cutout != null) {
            // API 31+: exact geometric punch-hole lens bounds via cutoutPath
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                val path = cutout.cutoutPath
                if (path != null) {
                    val b = RectF()
                    path.computeBounds(b, true)
                    if (b.width() > dp(ctx, 8f) && b.height() > dp(ctx, 8f) && b.bottom < dp(ctx, 110f)) {
                        val topY = (b.top - pad).toInt().coerceAtLeast(minY)
                        val capW = (b.width() + pad * 2f).toInt().coerceIn(dp(ctx, 34f), dp(ctx, 64f))
                        val capH = (b.height() + pad * 2f).toInt().coerceIn(dp(ctx, 30f), dp(ctx, 64f))
                        // Place card body cleanly below BOTH the camera lens and status-bar icons
                        val bodyScreenTop = maxOf(
                            b.bottom.toInt() + dp(ctx, 5f),
                            statusBarH - dp(ctx, 10f),
                        )
                        val bodyTopLocalY = (bodyScreenTop - topY).coerceAtLeast(capH + dp(ctx, 2f))
                        Log.d(
                            TAG,
                            "Cutout path=[${b.left.toInt()},${b.top.toInt()}-${b.right.toInt()},${b.bottom.toInt()}] " +
                                "sbH=$statusBarH -> topY=$topY cap=${capW}x${capH} bodyLocalY=$bodyTopLocalY",
                        )
                        return CutoutMetrics(
                            windowTopY = topY,
                            screenWidthPx = screenW,
                            cameraCenterX = b.centerX(),
                            capW = capW,
                            capH = capH,
                            bodyTopLocalY = bodyTopLocalY,
                            hasTopCutout = true,
                        )
                    }
                }
            }

            // Fallback (API 28–30 or devices without cutoutPath): boundingRectTop
            val topRect = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                cutout.boundingRectTop
            } else {
                @Suppress("DEPRECATION")
                cutout.boundingRects.firstOrNull { it.top == 0 && it.bottom > 0 }
            }
            if (topRect != null && !topRect.isEmpty && topRect.bottom > dp(ctx, 12f)) {
                val estLensH = minOf(topRect.width(), topRect.height()).coerceIn(dp(ctx, 24f), dp(ctx, 40f))
                val estLensBottom = (topRect.bottom - dp(ctx, 10f)).coerceAtLeast(estLensH + dp(ctx, 6f))
                val topY = (estLensBottom - estLensH - pad).coerceAtLeast(minY)
                val capW = (topRect.width() + pad * 2).coerceIn(dp(ctx, 34f), dp(ctx, 64f))
                val capH = (estLensH + pad * 2).coerceAtLeast(dp(ctx, 30f))
                val bodyScreenTop = maxOf(estLensBottom + dp(ctx, 5f), statusBarH - dp(ctx, 8f))
                val bodyTopLocalY = (bodyScreenTop - topY).coerceAtLeast(capH + dp(ctx, 2f))
                return CutoutMetrics(
                    windowTopY = topY,
                    screenWidthPx = screenW,
                    cameraCenterX = topRect.exactCenterX(),
                    capW = capW,
                    capH = capH,
                    bodyTopLocalY = bodyTopLocalY,
                    hasTopCutout = true,
                )
            }
        }

        // Non-cutout / bezel devices: clean rounded pill directly below the status bar
        return CutoutMetrics(
            windowTopY = statusBarH + dp(ctx, 4f),
            screenWidthPx = screenW,
            cameraCenterX = screenW / 2f,
            capW = dp(ctx, 40f),
            capH = dp(ctx, 30f),
            bodyTopLocalY = 0,
            hasTopCutout = false,
        )
    }

    private fun showOnMain(title: String, artist: String, artworkUrl: String?, isPlaying: Boolean) {
        val (ctx, manager) = ensureVisualWindowContext() ?: return
        hideRunnable?.let { mainHandler.removeCallbacks(it) }
        morphAnim?.cancel()
        fadeAnim?.cancel()
        artJob?.cancel()

        val metrics = resolveCutoutMetrics(ctx, manager)
        val bodyW = minOf(dp(ctx, 336f), metrics.screenWidthPx - dp(ctx, 24f))
        val bodyH = dp(ctx, 68f)
        val totalH = metrics.bodyTopLocalY + bodyH

        val alreadyAttached = rootContainer != null
        if (!alreadyAttached) {
            if (!createAndAttachViews(ctx, manager, metrics, bodyW, bodyH, totalH)) {
                return
            }
        }

        titleView?.text = title.ifBlank { "Musik" }
        artistView?.text = artist
        coverView?.setImageDrawable(null)
        coverView?.setBackgroundColor(Color.parseColor("#24FFFFFF"))
        eqView?.setPlaying(isPlaying)

        if (!artworkUrl.isNullOrBlank()) {
            artJob = scope.launch {
                val bmp = loadArtworkBitmap(artworkUrl)
                if (bmp != null) {
                    withContext(Dispatchers.Main) {
                        coverView?.setImageBitmap(bmp)
                    }
                }
            }
        }

        val drop = dropView ?: return
        val content = trackRow ?: return

        if (alreadyAttached) {
            drop.animate().scaleX(1.02f).scaleY(1.02f).setDuration(110L).withEndAction {
                drop.animate().scaleX(1f).scaleY(1f).setDuration(180L).start()
            }.start()
            content.alpha = 1f
        } else {
            content.alpha = 0f
            drop.alpha = 0f
            drop.setProgress(0f)

            val anim = ValueAnimator.ofFloat(0f, 1f).apply {
                duration = 480L
                interpolator = expandSpring
                addUpdateListener { va ->
                    val raw = va.animatedValue as Float
                    drop.setProgress(raw.coerceIn(0f, 1.04f))
                    drop.alpha = (va.animatedFraction * 4.2f).coerceIn(0f, 1f)
                }
            }
            morphAnim = anim
            anim.start()

            fadeAnim = ValueAnimator.ofFloat(0f, 1f).apply {
                startDelay = 190L
                duration = 175L
                addUpdateListener { content.alpha = it.animatedValue as Float }
                start()
            }
        }

        val hide = Runnable { collapseAndRemove() }
        hideRunnable = hide
        mainHandler.postDelayed(hide, 2800L)
    }

    private fun createAndAttachViews(
        ctx: Context,
        manager: WindowManager,
        metrics: CutoutMetrics,
        bodyW: Int,
        bodyH: Int,
        totalH: Int,
    ): Boolean {
        val sideMargin = dp(ctx, 10f)
        val winW = bodyW + sideMargin * 2
        val winH = totalH + dp(ctx, 12f)
        val pillScreenLeft = (metrics.screenWidthPx - bodyW) / 2f
        val localCapCx = (metrics.cameraCenterX - pillScreenLeft)
            .coerceIn(dp(ctx, 34f) + metrics.capW / 2f, bodyW - dp(ctx, 34f) - metrics.capW / 2f)

        val root = FrameLayout(ctx).apply {
            clipChildren = false
            clipToPadding = false
        }

        val drop = LiquidDropView(
            context = ctx,
            capCx = localCapCx,
            capW = metrics.capW.toFloat(),
            capH = metrics.capH.toFloat(),
            bodyW = bodyW.toFloat(),
            bodyTopY = metrics.bodyTopLocalY.toFloat(),
            bodyH = bodyH.toFloat(),
            hasTopCutout = metrics.hasTopCutout,
        ).apply {
            layoutParams = FrameLayout.LayoutParams(bodyW, totalH, Gravity.TOP or Gravity.CENTER_HORIZONTAL)
            setOnClickListener {
                collapseAndRemove()
                val intent = Intent(appContext, MainActivity::class.java).apply {
                    flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                }
                runCatching { appContext.startActivity(intent) }
            }
        }

        val row = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            // Mathematically concentric: 11dp margin + 23dp cover radius = 34dp pill radius
            setPadding(dp(ctx, 11f), 0, dp(ctx, 18f), 0)
            layoutParams = FrameLayout.LayoutParams(bodyW, bodyH, Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply {
                topMargin = metrics.bodyTopLocalY
            }
        }

        val coverSize = dp(ctx, 46f)
        val cover = ImageView(ctx).apply {
            layoutParams = LinearLayout.LayoutParams(coverSize, coverSize).apply {
                marginEnd = dp(ctx, 12f)
            }
            scaleType = ImageView.ScaleType.CENTER_CROP
            clipToOutline = true
            outlineProvider = object : ViewOutlineProvider() {
                override fun getOutline(view: View, outline: Outline) {
                    outline.setOval(0, 0, view.width, view.height)
                }
            }
        }

        val textCol = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginEnd = dp(ctx, 14f)
            }
        }

        val boldFace = runCatching { ctx.resources.getFont(R.font.inter_bold) }.getOrNull()
        val medFace = runCatching { ctx.resources.getFont(R.font.inter_medium) }.getOrNull()

        val titleTv = TextView(ctx).apply {
            setTextColor(Color.parseColor("#F5F5F7"))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            letterSpacing = -0.02f
            typeface = boldFace ?: Typeface.create("sans-serif-medium", Typeface.BOLD)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }

        val artistTv = TextView(ctx).apply {
            setTextColor(Color.parseColor("#A6A6B2"))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            typeface = medFace ?: Typeface.SANS_SERIF
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }

        textCol.addView(titleTv)
        textCol.addView(artistTv)

        val eq = OverlayEqView(ctx).apply {
            layoutParams = LinearLayout.LayoutParams(dp(ctx, 22f), dp(ctx, 22f))
        }

        row.addView(cover)
        row.addView(textCol)
        row.addView(eq)
        drop.addView(row)
        root.addView(drop)

        val params = WindowManager.LayoutParams(
            winW,
            winH,
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
            } else {
                @Suppress("DEPRECATION")
                WindowManager.LayoutParams.TYPE_PHONE
            },
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL
            y = metrics.windowTopY
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                fitInsetsTypes = 0
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }

        return runCatching {
            manager.addView(root, params)
            rootContainer = root
            dropView = drop
            trackRow = row
            coverView = cover
            titleView = titleTv
            artistView = artistTv
            eqView = eq
            Log.i(TAG, "Attached Liquid Drop Dynamic Island (topY=${metrics.windowTopY}, total=${bodyW}x${totalH})")
            true
        }.onFailure { err ->
            Log.e(TAG, "WindowManager.addView failed for Dynamic Island overlay", err)
        }.getOrDefault(false)
    }

    private fun collapseAndRemove() {
        val drop = dropView ?: return
        val content = trackRow ?: return
        morphAnim?.cancel()
        fadeAnim?.cancel()

        fadeAnim = ValueAnimator.ofFloat(content.alpha, 0f).apply {
            duration = 65L
            addUpdateListener { content.alpha = it.animatedValue as Float }
            start()
        }

        val startP = drop.currentProgress()
        morphAnim = ValueAnimator.ofFloat(startP, 0f).apply {
            duration = 320L
            interpolator = collapseEase
            addUpdateListener { va ->
                val p = (va.animatedValue as Float).coerceIn(0f, 1.04f)
                drop.setProgress(p)
                drop.alpha = if (p < 0.28f) (p / 0.28f).coerceIn(0f, 1f) else 1f
            }
            addListener(object : AnimatorListenerAdapter() {
                override fun onAnimationEnd(animation: Animator) {
                    teardownImmediate()
                }
            })
            start()
        }
    }

    private fun teardownImmediate() {
        hideRunnable?.let { mainHandler.removeCallbacks(it) }
        hideRunnable = null
        morphAnim?.cancel()
        fadeAnim?.cancel()
        artJob?.cancel()
        eqView?.setPlaying(false)
        val manager = wm
        rootContainer?.let { view ->
            runCatching { manager?.removeViewImmediate(view) }
        }
        rootContainer = null
        dropView = null
        trackRow = null
        coverView = null
        titleView = null
        artistView = null
        eqView = null
    }

    private suspend fun loadArtworkBitmap(url: String): Bitmap? = runCatching {
        val loader = SingletonImageLoader.get(appContext)
        val req = ImageRequest.Builder(appContext)
            .data(url)
            .size(128, 128)
            .allowHardware(false)
            .build()
        loader.execute(req).image?.toBitmap()
    }.getOrNull()

    /**
     * Single continuous liquid-metaball `Path` connecting a narrow `#000000` camera cap
     * directly into the rounded track card below the status bar with C¹-continuous concave
     * cubic-Bézier fillets. Morphs smoothly from the camera dot (`progress = 0`) to the full
     * liquid drop (`progress = 1`) and back.
     */
    private class LiquidDropView(
        context: Context,
        private val capCx: Float,
        private val capW: Float,
        private val capH: Float,
        private val bodyW: Float,
        private val bodyTopY: Float,
        private val bodyH: Float,
        private val hasTopCutout: Boolean,
    ) : FrameLayout(context) {

        private val density = context.resources.displayMetrics.density
        private val maxBodyRadius = density * 34f
        private val maxFilletW = density * 34f

        private val dropPath = Path()
        private val arcRect = RectF()
        private var progress: Float = 0f

        private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.BLACK
            style = Paint.Style.FILL
        }
        private val glowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.FILL
        }
        private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = density * 0.75f
        }

        init {
            setWillNotDraw(false)
            clipChildren = true
            clipToPadding = false
        }

        fun currentProgress(): Float = progress

        fun setProgress(p: Float) {
            progress = p
            rebuildPath()
            invalidate()
        }

        override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
            super.onSizeChanged(w, h, oldw, oldh)
            if (w <= 0 || h <= 0) return
            val glowStartY = if (hasTopCutout) bodyTopY else 0f
            // Strictly horizontal/bottom-clipped crimson sheen so the top camera cap stays pure #000000 OLED
            glowPaint.shader = LinearGradient(
                0f, glowStartY, 0f, h.toFloat(),
                intArrayOf(
                    Color.TRANSPARENT,
                    Color.parseColor("#1CFA2D48"),
                    Color.parseColor("#0DFA2D48"),
                ),
                floatArrayOf(0f, 0.55f, 1f),
                Shader.TileMode.CLAMP,
            )
            // Keep top camera cap pure invisible #000000 while giving the lower card a crisp glass rim
            borderPaint.shader = if (hasTopCutout) {
                LinearGradient(
                    0f, 0f, 0f, h.toFloat(),
                    intArrayOf(
                        Color.TRANSPARENT,
                        Color.TRANSPARENT,
                        Color.parseColor("#28FFFFFF"),
                        Color.parseColor("#1CFFFFFF"),
                    ),
                    floatArrayOf(
                        0f,
                        (bodyTopY * 0.85f / h.toFloat()).coerceIn(0.05f, 0.55f),
                        (bodyTopY / h.toFloat()).coerceIn(0.15f, 0.65f),
                        1f,
                    ),
                    Shader.TileMode.CLAMP,
                )
            } else {
                LinearGradient(
                    0f, 0f, 0f, h.toFloat(),
                    Color.parseColor("#2AFFFFFF"),
                    Color.parseColor("#16FFFFFF"),
                    Shader.TileMode.CLAMP,
                )
            }
            rebuildPath()
        }

        private fun rebuildPath() {
            dropPath.reset()
            val p = progress.coerceIn(0f, 1.04f)
            val widthP = p.coerceIn(0f, 1.04f)
            val dropP = (p * 1.15f).coerceIn(0f, 1.02f)

            if (!hasTopCutout) {
                val curW = (capW + (bodyW - capW) * widthP).coerceAtLeast(capW)
                val curH = (capH + (bodyH - capH) * dropP).coerceAtLeast(capH)
                val cx = width / 2f
                val l = cx - curW / 2f
                val r = cx + curW / 2f
                val rad = minOf(curW / 2f, curH / 2f, maxBodyRadius)
                arcRect.set(l, 0f, r, curH)
                dropPath.addRoundRect(arcRect, rad, rad, Path.Direction.CW)
                return
            }

            // Stage A: camera cap stays pinned on the physical punch-hole while the liquid droplet
            // stretches downward and blooms horizontally into the card right below the status bar.
            val curBodyW = (capW + (bodyW - capW) * ((widthP - 0.08f) / 0.92f).coerceIn(0f, 1.04f))
                .coerceAtLeast(capW)
            val curBodyTop = (bodyTopY * dropP).coerceAtLeast(0f)
            val curBodyBottom = (capH + (bodyTopY + bodyH - capH) * dropP).coerceAtLeast(capH)
            val curBodyH = (curBodyBottom - curBodyTop).coerceAtLeast(capH * 0.5f)
            val curBodyR = minOf(curBodyW / 2f, curBodyH / 2f, maxBodyRadius)

            val strokeInset = borderPaint.strokeWidth / 2f
            // Smoothly shift body center from camera center (capCx) to window center (width/2)
            val bodyCx = capCx + (width / 2f - capCx) * widthP.coerceIn(0f, 1f)
            val maxW = width.toFloat().coerceAtLeast(bodyW)
            val bodyLeft = (bodyCx - curBodyW / 2f).coerceAtLeast(strokeInset)
            val bodyRight = (bodyCx + curBodyW / 2f).coerceAtMost(maxW - strokeInset)
            val clampedBottom = curBodyBottom.coerceAtMost(height.toFloat().coerceAtLeast(bodyTopY + bodyH) - strokeInset)

            val capR = capW / 2f
            val capLeft = (capCx - capR).coerceAtLeast(bodyLeft)
            val capRight = (capCx + capR).coerceAtMost(bodyRight)

            val leftShoulder = (capLeft - (bodyLeft + curBodyR))
            val rightShoulder = ((bodyRight - curBodyR) - capRight)
            val neckDrop = curBodyTop - capR

            // Early morph before the body widens past the camera cap -> clean vertical capsule
            if (leftShoulder < density * 3f || rightShoulder < density * 3f || neckDrop < density * 2f) {
                val l = minOf(capLeft, bodyLeft)
                val r = maxOf(capRight, bodyRight)
                val rad = minOf((r - l) / 2f, clampedBottom / 2f, maxBodyRadius)
                arcRect.set(l, strokeInset, r, clampedBottom)
                dropPath.addRoundRect(arcRect, rad, rad, Path.Direction.CW)
                return
            }

            val filletL = minOf(maxFilletW, leftShoulder * 0.90f)
            val filletR = minOf(maxFilletW, rightShoulder * 0.90f)
            val capMidY = minOf(capR, curBodyTop * 0.48f)
            val ctrlY = capMidY + (curBodyTop - capMidY) * 0.84f

            // 1. Top semicircular camera cap (180° -> 0°, clockwise)
            arcRect.set(capLeft, 0f, capRight, capMidY * 2f)
            dropPath.arcTo(arcRect, 180f, 180f, true)

            // 2. Right concave liquid-metaball fillet (smoother organic teardrop into pill)
            dropPath.cubicTo(
                capRight, ctrlY,
                capRight + filletR * 0.30f, curBodyTop,
                capRight + filletR, curBodyTop,
            )

            // 3. Top-right shoulder + top-right rounded corner of card body
            dropPath.lineTo(bodyRight - curBodyR, curBodyTop)
            arcRect.set(bodyRight - curBodyR * 2f, curBodyTop, bodyRight, curBodyTop + curBodyR * 2f)
            dropPath.arcTo(arcRect, 270f, 90f, false)

            // 4. Right edge + bottom-right corner
            dropPath.lineTo(bodyRight, clampedBottom - curBodyR)
            arcRect.set(bodyRight - curBodyR * 2f, clampedBottom - curBodyR * 2f, bodyRight, clampedBottom)
            dropPath.arcTo(arcRect, 0f, 90f, false)

            // 5. Bottom edge + bottom-left corner
            dropPath.lineTo(bodyLeft + curBodyR, clampedBottom)
            arcRect.set(bodyLeft, clampedBottom - curBodyR * 2f, bodyLeft + curBodyR * 2f, clampedBottom)
            dropPath.arcTo(arcRect, 90f, 90f, false)

            // 6. Left edge + top-left corner
            dropPath.lineTo(bodyLeft, curBodyTop + curBodyR)
            arcRect.set(bodyLeft, curBodyTop, bodyLeft + curBodyR * 2f, curBodyTop + curBodyR * 2f)
            dropPath.arcTo(arcRect, 180f, 90f, false)

            // 7. Top-left shoulder + left concave liquid-metaball fillet back into camera cap
            dropPath.lineTo(capLeft - filletL, curBodyTop)
            dropPath.cubicTo(
                capLeft - filletL * 0.30f, curBodyTop,
                capLeft, ctrlY,
                capLeft, capMidY,
            )
            dropPath.close()
        }

        override fun onDraw(canvas: Canvas) {
            if (dropPath.isEmpty) return
            canvas.drawPath(dropPath, bgPaint)
            if (progress > 0.25f) {
                val save = canvas.save()
                if (hasTopCutout) {
                    canvas.clipRect(0f, bodyTopY, width.toFloat(), height.toFloat())
                }
                canvas.drawPath(dropPath, glowPaint)
                canvas.restoreToCount(save)
            }
            canvas.drawPath(dropPath, borderPaint)
        }

        override fun dispatchDraw(canvas: Canvas) {
            if (dropPath.isEmpty) return
            val save = canvas.save()
            canvas.clipPath(dropPath)
            super.dispatchDraw(canvas)
            canvas.restoreToCount(save)
        }
    }

    private class OverlayEqView(context: Context) : View(context) {
        private val density = context.resources.displayMetrics.density
        private val barPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.parseColor("#FA2D48")
        }
        private val stopBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.parseColor("#24FFFFFF")
        }
        private val stopBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            color = Color.parseColor("#44FFFFFF")
            strokeWidth = density * 1f
        }
        private val stopSquarePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.parseColor("#EBFFFFFF")
        }
        private var phase = 0f
        private var running = false
        private val ticker = object : Runnable {
            override fun run() {
                if (!running) return
                phase += 0.42f
                invalidate()
                postDelayed(this, 60L)
            }
        }

        fun setPlaying(playing: Boolean) {
            if (running == playing) return
            running = playing
            removeCallbacks(ticker)
            if (playing) {
                post(ticker)
            } else {
                invalidate()
            }
        }

        override fun onDetachedFromWindow() {
            running = false
            removeCallbacks(ticker)
            super.onDetachedFromWindow()
        }

        override fun onDraw(canvas: Canvas) {
            if (width <= 0 || height <= 0) return
            if (!running) {
                val cx = width / 2f
                val cy = height / 2f
                val radius = (minOf(width, height) / 2f) - stopBorderPaint.strokeWidth
                canvas.drawCircle(cx, cy, radius, stopBgPaint)
                canvas.drawCircle(cx, cy, radius, stopBorderPaint)
                val sq = radius * 0.78f
                val half = sq / 2f
                val corner = (density * 2.2f).coerceAtMost(half * 0.6f)
                canvas.drawRoundRect(cx - half, cy - half, cx + half, cy + half, corner, corner, stopSquarePaint)
                return
            }

            val bars = 4
            val gap = width * 0.11f
            val barW = (width - gap * (bars - 1)) / bars
            val maxH = height * 0.82f
            val yOffset = (height - maxH) / 2f
            for (i in 0 until bars) {
                val wave = 0.5f + 0.5f * sin((phase * (1.2f + i * 0.35f) + i * 1.4f).toDouble()).toFloat()
                val h = (maxH * (0.24f + 0.76f * wave)).coerceAtLeast(barW)
                val left = i * (barW + gap)
                val top = yOffset + (maxH - h) / 2f
                canvas.drawRoundRect(left, top, left + barW, top + h, barW / 2f, barW / 2f, barPaint)
            }
        }
    }

    companion object {
        private const val TAG = "DynamicIslandOverlay"
    }
}
