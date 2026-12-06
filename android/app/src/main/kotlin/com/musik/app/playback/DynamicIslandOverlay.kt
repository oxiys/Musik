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
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.sin

/**
 * System-wide Dynamic Island toast displayed ONLY on track swap when Musik is in the background
 * (and overlay permission is granted). Uses a proper Android 12–16 visual `WindowContext`
 * (`createDisplayContext` + `createWindowContext(TYPE_APPLICATION_OVERLAY)`), replicates the
 * Windows `mini-player.slint` Stage 1 spring animation (460ms overshoot), and calls
 * `removeViewImmediate(...)` as soon as it collapses (~2.8s) so it uses 0 RAM & 0 battery at rest.
 */
class DynamicIslandOverlay(private val serviceContext: Context) {

    private val appContext: Context = serviceContext.applicationContext
    private val mainHandler = Handler(Looper.getMainLooper())
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private var windowContext: Context? = null
    private var wm: WindowManager? = null
    private var rootContainer: FrameLayout? = null
    private var pillView: IslandGlassPill? = null
    private var contentRow: LinearLayout? = null
    private var coverView: ImageView? = null
    private var titleView: TextView? = null
    private var artistView: TextView? = null
    private var eqView: OverlayEqView? = null

    private var morphAnim: ValueAnimator? = null
    private var fadeAnim: ValueAnimator? = null
    private var artJob: Job? = null
    private var hideRunnable: Runnable? = null

    private val widthSpring = PathInterpolator(0.34f, 1.18f, 0.4f, 1f)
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

    private fun statusBarTopPx(ctx: Context): Int {
        val id = ctx.resources.getIdentifier("status_bar_height", "dimen", "android")
        val sb = if (id > 0) ctx.resources.getDimensionPixelSize(id) else dp(ctx, 32f)
        return sb + dp(ctx, 6f)
    }

    private fun showOnMain(title: String, artist: String, artworkUrl: String?, isPlaying: Boolean) {
        val (ctx, manager) = ensureVisualWindowContext() ?: return
        hideRunnable?.let { mainHandler.removeCallbacks(it) }
        morphAnim?.cancel()
        fadeAnim?.cancel()
        artJob?.cancel()

        val targetW = minOf(dp(ctx, 344f), ctx.resources.displayMetrics.widthPixels - dp(ctx, 24f))
        val targetH = dp(ctx, 68f)
        val collapsedW = dp(ctx, 38f)
        val collapsedH = dp(ctx, 30f)

        val alreadyAttached = rootContainer != null
        if (!alreadyAttached) {
            if (!createAndAttachViews(ctx, manager, targetW, targetH, collapsedW, collapsedH)) {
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

        val pill = pillView ?: return
        val content = contentRow ?: return

        if (alreadyAttached) {
            pill.animate().scaleX(1.03f).scaleY(1.03f).setDuration(110L).withEndAction {
                pill.animate().scaleX(1f).scaleY(1f).setDuration(180L).start()
            }.start()
            content.alpha = 1f
        } else {
            content.alpha = 0f
            pill.alpha = 0f
            val anim = ValueAnimator.ofFloat(0f, 1f).apply {
                duration = 460L
                interpolator = widthSpring
                addUpdateListener { va ->
                    val raw = va.animatedValue as Float
                    val clamped = raw.coerceIn(0f, 1.06f)
                    val w = (collapsedW + (targetW - collapsedW) * clamped).toInt().coerceAtLeast(collapsedW)
                    val h = (collapsedH + (targetH - collapsedH) * clamped.coerceAtMost(1.04f)).toInt().coerceAtLeast(collapsedH)
                    val lp = pill.layoutParams as FrameLayout.LayoutParams
                    lp.width = w
                    lp.height = h
                    pill.layoutParams = lp
                    pill.alpha = (va.animatedFraction * 3.5f).coerceIn(0f, 1f)
                    pill.invalidate()
                }
            }
            morphAnim = anim
            anim.start()

            fadeAnim = ValueAnimator.ofFloat(0f, 1f).apply {
                startDelay = 190L
                duration = 180L
                addUpdateListener { content.alpha = it.animatedValue as Float }
                start()
            }
        }

        val hide = Runnable { collapseAndRemove(collapsedW, collapsedH) }
        hideRunnable = hide
        mainHandler.postDelayed(hide, 2800L)
    }

    private fun createAndAttachViews(
        ctx: Context,
        manager: WindowManager,
        targetW: Int,
        targetH: Int,
        collapsedW: Int,
        collapsedH: Int,
    ): Boolean {
        val root = FrameLayout(ctx).apply {
            clipChildren = false
            clipToPadding = false
        }

        val pill = IslandGlassPill(ctx).apply {
            layoutParams = FrameLayout.LayoutParams(collapsedW, collapsedH, Gravity.TOP or Gravity.CENTER_HORIZONTAL)
            setOnClickListener {
                collapseAndRemove(collapsedW, collapsedH)
                val intent = Intent(appContext, MainActivity::class.java).apply {
                    flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                }
                runCatching { appContext.startActivity(intent) }
            }
        }

        val row = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(ctx, 11f), 0, dp(ctx, 16f), 0)
            layoutParams = FrameLayout.LayoutParams(targetW, targetH, Gravity.CENTER)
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
                marginEnd = dp(ctx, 12f)
            }
        }

        val titleTv = TextView(ctx).apply {
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13.5f)
            typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }

        val artistTv = TextView(ctx).apply {
            setTextColor(Color.parseColor("#99FFFFFF"))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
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
        pill.addView(row)
        root.addView(pill)

        val params = WindowManager.LayoutParams(
            targetW + dp(ctx, 24f),
            targetH + dp(ctx, 16f),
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
            y = statusBarTopPx(ctx)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }

        return runCatching {
            manager.addView(root, params)
            rootContainer = root
            pillView = pill
            contentRow = row
            coverView = cover
            titleView = titleTv
            artistView = artistTv
            eqView = eq
            Log.i(TAG, "Attached background Dynamic Island overlay")
            true
        }.onFailure { err ->
            Log.e(TAG, "WindowManager.addView failed for Dynamic Island overlay", err)
        }.getOrDefault(false)
    }

    private fun collapseAndRemove(collapsedW: Int, collapsedH: Int) {
        val pill = pillView ?: return
        val content = contentRow ?: return
        morphAnim?.cancel()
        fadeAnim?.cancel()

        fadeAnim = ValueAnimator.ofFloat(content.alpha, 0f).apply {
            duration = 70L
            addUpdateListener { content.alpha = it.animatedValue as Float }
            start()
        }

        val startW = pill.width.coerceAtLeast(collapsedW)
        val startH = pill.height.coerceAtLeast(collapsedH)
        morphAnim = ValueAnimator.ofFloat(0f, 1f).apply {
            duration = 320L
            interpolator = collapseEase
            addUpdateListener { va ->
                val t = va.animatedValue as Float
                val w = (startW + (collapsedW - startW) * t).toInt().coerceAtLeast(collapsedW)
                val h = (startH + (collapsedH - startH) * t).toInt().coerceAtLeast(collapsedH)
                val lp = pill.layoutParams as FrameLayout.LayoutParams
                lp.width = w
                lp.height = h
                pill.layoutParams = lp
                pill.alpha = if (t > 0.65f) ((1f - t) / 0.35f).coerceIn(0f, 1f) else 1f
                pill.invalidate()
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
        pillView = null
        contentRow = null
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

    private class IslandGlassPill(context: Context) : FrameLayout(context) {
        private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG)
        private val glowPaint = Paint(Paint.ANTI_ALIAS_FLAG)
        private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            color = Color.parseColor("#28FFFFFF")
            strokeWidth = context.resources.displayMetrics.density * 1f
        }
        private val highlightPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = context.resources.displayMetrics.density * 1f
        }
        private val rect = RectF()

        init {
            setWillNotDraw(false)
            clipChildren = true
            clipToOutline = true
            outlineProvider = object : ViewOutlineProvider() {
                override fun getOutline(view: View, outline: Outline) {
                    val r = view.height / 2f
                    outline.setRoundRect(0, 0, view.width, view.height, r)
                }
            }
        }

        override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
            super.onSizeChanged(w, h, oldw, oldh)
            if (w <= 0 || h <= 0) return
            bgPaint.shader = LinearGradient(
                0f, 0f, 0f, h.toFloat(),
                intArrayOf(
                    Color.parseColor("#16161C"),
                    Color.parseColor("#050507"),
                    Color.BLACK,
                ),
                floatArrayOf(0f, 0.55f, 1f),
                Shader.TileMode.CLAMP,
            )
            glowPaint.shader = LinearGradient(
                0f, 0f, w * 0.7f, h.toFloat(),
                Color.parseColor("#3CFA2D48"),
                Color.TRANSPARENT,
                Shader.TileMode.CLAMP,
            )
            highlightPaint.shader = LinearGradient(
                w * 0.15f, 0f, w * 0.85f, 0f,
                intArrayOf(Color.TRANSPARENT, Color.parseColor("#44FFFFFF"), Color.TRANSPARENT),
                floatArrayOf(0f, 0.5f, 1f),
                Shader.TileMode.CLAMP,
            )
        }

        override fun onDraw(canvas: Canvas) {
            val r = height / 2f
            rect.set(0f, 0f, width.toFloat(), height.toFloat())
            canvas.drawRoundRect(rect, r, r, bgPaint)
            canvas.drawRoundRect(rect, r, r, glowPaint)
            val inset = borderPaint.strokeWidth / 2f
            rect.set(inset, inset, width - inset, height - inset)
            canvas.drawRoundRect(rect, r, r, borderPaint)
            canvas.drawLine(r * 0.8f, inset * 2f, (width - r * 0.8f).coerceAtLeast(r), inset * 2f, highlightPaint)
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
                // Music is paused / stopped: show a clean circular Stop badge (zero waveform bars)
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
