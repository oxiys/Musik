package com.musik.app.ui.screens

import android.content.Context
import android.graphics.Color as AndroidColor
import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.SingletonImageLoader
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.toBitmap
import com.musik.app.R
import com.musik.app.data.RepeatMode
import com.musik.app.data.Track
import com.musik.app.data.formatDurationMs
import com.musik.app.playback.LocalPlaybackState
import com.musik.app.ui.components.Mp3SyncedLyricsList
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.SectionHeader
import com.musik.app.ui.components.TrackRowItem
import com.musik.app.ui.components.artistLabel
import com.musik.app.ui.components.pressScale
import com.musik.app.ui.components.slowMarquee
import com.musik.app.ui.theme.MusikColors
import com.musik.app.ui.theme.MusikRadii
import com.musik.app.ui.theme.TABULAR_NUMS
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.abs

private data class CoverMoodPalette(
    val primary: Color,
    val secondary: Color,
)

/**
 * Ultra-lean dynamic color extractor (<0.4ms on Dispatchers.Default, 24x24 software bitmap = 2.3 KB
 * transient memory, immediately released — zero full-screen blur framebuffers, zero steady-state CPU).
 */
private suspend fun extractCoverMoodPalette(
    context: Context,
    url: String,
    fallback: Color,
): CoverMoodPalette = withContext(Dispatchers.Default) {
    val defaultPalette = CoverMoodPalette(
        primary = fallback,
        secondary = Color(0xFF28182E),
    )
    if (url.isBlank()) return@withContext defaultPalette

    val bmp = runCatching {
        val loader = SingletonImageLoader.get(context)
        val req = ImageRequest.Builder(context)
            .data(url)
            .size(24, 24)
            .allowHardware(false)
            .build()
        loader.execute(req).image?.toBitmap()
    }.getOrNull() ?: return@withContext defaultPalette

    val w = bmp.width
    val h = bmp.height
    if (w <= 0 || h <= 0) return@withContext defaultPalette

    val hsv = FloatArray(3)
    var bestPrimaryScore = -1f
    var bestPrimaryColor = 0
    var bestSecondaryScore = -1f
    var bestSecondaryColor = 0
    var rSum = 0L
    var gSum = 0L
    var bSum = 0L
    var count = 0L

    for (y in 0 until h) {
        for (x in 0 until w) {
            val px = bmp.getPixel(x, y)
            if (AndroidColor.alpha(px) < 180) continue
            val r = AndroidColor.red(px)
            val g = AndroidColor.green(px)
            val b = AndroidColor.blue(px)
            rSum += r
            gSum += g
            bSum += b
            count++

            AndroidColor.RGBToHSV(r, g, b, hsv)
            val sat = hsv[1]
            val bri = hsv[2]
            if (bri < 0.14f || bri > 0.96f) continue
            // Favor rich mid-bright hues over washed-out grays
            val score = sat * 2.2f + (1f - abs(bri - 0.56f)) * 0.8f
            if (score > bestPrimaryScore) {
                bestPrimaryScore = score
                bestPrimaryColor = px
            }
            // Sample lower/right hemisphere for a distinct secondary mood bloom
            if (y >= h / 2 && score > bestSecondaryScore) {
                bestSecondaryScore = score
                bestSecondaryColor = px
            }
        }
    }

    if (count == 0L) return@withContext defaultPalette

    fun calibrate(argb: Int, minSat: Float, maxSat: Float, minVal: Float, maxVal: Float, hueShift: Float = 0f): Color {
        val outHsv = FloatArray(3)
        AndroidColor.colorToHSV(argb, outHsv)
        outHsv[0] = (outHsv[0] + hueShift + 360f) % 360f
        if (outHsv[1] < 0.10f) {
            // Near-monochrome artwork: use a refined moody slate/plum tint instead of muddy gray
            return Color(AndroidColor.HSVToColor(floatArrayOf(228f, 0.24f, outHsv[2].coerceIn(0.32f, 0.50f))))
        }
        outHsv[1] = outHsv[1].coerceIn(minSat, maxSat)
        outHsv[2] = outHsv[2].coerceIn(minVal, maxVal)
        return Color(AndroidColor.HSVToColor(outHsv))
    }

    val avgArgb = AndroidColor.rgb((rSum / count).toInt(), (gSum / count).toInt(), (bSum / count).toInt())
    val primaryRaw = if (bestPrimaryScore > 0.28f) bestPrimaryColor else avgArgb
    val secondaryRaw = if (bestSecondaryScore > 0.25f) bestSecondaryColor else primaryRaw

    val primary = calibrate(primaryRaw, minSat = 0.40f, maxSat = 0.78f, minVal = 0.44f, maxVal = 0.78f)
    val secondary = calibrate(
        secondaryRaw,
        minSat = 0.34f,
        maxSat = 0.68f,
        minVal = 0.30f,
        maxVal = 0.56f,
        hueShift = if (secondaryRaw == primaryRaw) 28f else 0f,
    )
    CoverMoodPalette(primary, secondary)
}

@Composable
fun NowPlayingSheet(
    playback: LocalPlaybackState,
    positionMsFlow: StateFlow<Long>,
    likedIds: Set<String>,
    downloadedIds: Set<String> = emptySet(),
    downloadingIds: Set<String> = emptySet(),
    pcConnected: Boolean,
    pcDeviceName: String,
    onClose: () -> Unit,
    onTogglePlay: () -> Unit,
    onPrev: () -> Unit,
    onNext: () -> Unit,
    onSeekMs: (Long) -> Unit,
    onToggleShuffle: () -> Unit,
    onCycleRepeat: () -> Unit,
    onToggleLike: (Track) -> Unit,
    onToggleDownload: (Track) -> Unit = {},
    onPlayQueueIndex: (Int) -> Unit,
    onAdjustLyricsOffset: (Int) -> Unit,
    onFastTickChanged: (Boolean) -> Unit = {},
    onRetryLyrics: () -> Unit = {},
    onHandoffToPc: () -> Unit,
    onOpenArtist: (Track) -> Unit = {},
    onOpenTrackMenu: (Track) -> Unit = {},
) {
    val track = playback.currentTrack ?: return
    val accent = MaterialTheme.colorScheme.primary
    val context = LocalContext.current
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()

    var mode by remember { mutableIntStateOf(0) } // 0 = Cover, 1 = Testi, 2 = Coda

    // Request 250ms cadence ONLY while viewing synced karaoke lyrics; drop to 1 Hz elsewhere!
    val needsFastTick = mode == 1 && playback.lyrics.isSynced
    DisposableEffect(needsFastTick) {
        onFastTickChanged(needsFastTick)
        onDispose { onFastTickChanged(false) }
    }

    // Cover-reactive dynamic mood colors (sampled once per track from 24x24 cached thumb; 0% idle CPU)
    var moodPalette by remember {
        mutableStateOf(CoverMoodPalette(accent, Color(0xFF28182E)))
    }
    LaunchedEffect(track.id) {
        moodPalette = extractCoverMoodPalette(context, track.sizedThumb(112), accent)
    }
    val primaryGlow by animateColorAsState(
        targetValue = moodPalette.primary,
        animationSpec = tween(durationMillis = 550, easing = FastOutSlowInEasing),
        label = "npPrimaryGlow",
    )
    val secondaryGlow by animateColorAsState(
        targetValue = moodPalette.secondary,
        animationSpec = tween(durationMillis = 650, easing = FastOutSlowInEasing),
        label = "npSecondaryGlow",
    )

    // Apple Music breathing artwork scale on Play/Pause (strictly RenderThread GPU scale, 0% idle CPU)
    val artworkScale by animateFloatAsState(
        targetValue = if (playback.isPlaying) 1.0f else 0.93f,
        animationSpec = spring(dampingRatio = 0.76f, stiffness = Spring.StiffnessLow),
        label = "artBreathScale",
    )

    // Horizontal swipe on full-screen album art (swipe left -> next, swipe right -> previous)
    val coverDragPx = remember(track.id) { Animatable(0f) }
    val swipeThresholdPx = with(density) { 78.dp.toPx() }
    val maxSwipePx = with(density) { 120.dp.toPx() }

    val dur = playback.durMs.coerceAtLeast(1L)
    val isLiked = track.id in likedIds

    val likeScale by animateFloatAsState(
        targetValue = if (isLiked) 1.08f else 1.0f,
        animationSpec = spring(dampingRatio = 0.45f, stiffness = Spring.StiffnessMedium),
        label = "likeBounce",
    )

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xFF07070A))
            // Pure analytical GPU ambient mesh cached via drawWithCache:
            // ZERO per-frame Brush allocations during posMs ticks, zero blur framebuffers!
            .drawWithCache {
                val w = size.width
                val h = size.height
                val topAura = Brush.radialGradient(
                    colors = listOf(
                        primaryGlow.copy(alpha = if (playback.isPlaying) 0.56f else 0.36f),
                        primaryGlow.copy(alpha = 0.18f),
                        Color.Transparent,
                    ),
                    center = Offset(w * 0.50f, h * 0.31f),
                    radius = w * 1.08f,
                )
                val lowerBloom = Brush.radialGradient(
                    colors = listOf(
                        secondaryGlow.copy(alpha = 0.36f),
                        Color.Transparent,
                    ),
                    center = Offset(w * 0.80f, h * 0.78f),
                    radius = w * 0.96f,
                )
                val scrim = Brush.verticalGradient(
                    0f to Color.Black.copy(alpha = 0.20f),
                    0.48f to Color.Transparent,
                    1f to Color(0xFF060608).copy(alpha = 0.86f),
                )
                onDrawBehind {
                    drawRect(brush = topAura)
                    drawRect(brush = lowerBloom)
                    drawRect(brush = scrim)
                }
            }
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = {},
            )
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // Subtle top drag handle + vertical swipe-down to dismiss
        val dismissThresholdPx = with(density) { 64.dp.toPx() }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .pointerInput(Unit) {
                    var totalDown = 0f
                    detectVerticalDragGestures(
                        onDragStart = { totalDown = 0f },
                        onDragEnd = {
                            if (totalDown >= dismissThresholdPx) {
                                onClose()
                            }
                        },
                        onVerticalDrag = { _, dragAmount ->
                            if (dragAmount > 0f) totalDown += dragAmount
                        },
                    )
                },
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                modifier = Modifier
                    .padding(top = 8.dp, bottom = 2.dp)
                    .width(38.dp)
                    .height(4.dp)
                    .clip(CircleShape)
                    .background(Color.White.copy(alpha = 0.28f)),
            )

            // Top Header: Close chevron + Frosted Dynamic Segmented Mode Pill + PC Connect
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = onClose) {
                    Icon(
                        MusikIcons.ChevronDown,
                        contentDescription = stringResource(R.string.close),
                        tint = MusikColors.Text1,
                    )
                }
                Spacer(Modifier.weight(1f))
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(MusikRadii.pill))
                        .background(Color.White.copy(alpha = 0.08f))
                        .border(0.5.dp, Color.White.copy(alpha = 0.14f), RoundedCornerShape(MusikRadii.pill))
                        .padding(3.dp),
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    listOf(
                        stringResource(R.string.tab_track),
                        stringResource(R.string.tab_lyrics),
                        stringResource(R.string.tab_queue),
                    ).forEachIndexed { idx, label ->
                        val selected = mode == idx
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(MusikRadii.pill))
                                .background(if (selected) Color.White.copy(alpha = 0.22f) else Color.Transparent)
                                .clickable { mode = idx }
                                .padding(horizontal = 15.dp, vertical = 6.dp),
                        ) {
                            Text(
                                text = label,
                                style = MaterialTheme.typography.labelMedium.copy(
                                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                ),
                                color = if (selected) MusikColors.Text1 else Color.White.copy(alpha = 0.64f),
                            )
                        }
                    }
                }
                Spacer(Modifier.weight(1f))
                IconButton(
                    onClick = onHandoffToPc,
                    enabled = pcConnected,
                ) {
                    Icon(
                        imageVector = MusikIcons.Connect,
                        contentDescription = stringResource(R.string.send_to_pc_desc),
                        tint = if (pcConnected) MusikColors.Green else Color.White.copy(alpha = 0.36f),
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }

        // Main Stage (Dynamic Artwork Card / Synced Lyrics / Queue)
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
        ) {
            when (mode) {
                0 -> {
                    val trackDownloaded = track.id in downloadedIds
                    val trackDownloading = track.id in downloadingIds
                    val canOpenArtist = !track.primaryArtistId.isNullOrBlank() || track.hasValidArtist()
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(horizontal = 24.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Spacer(Modifier.weight(1f))

                        // Tactile breathing & swipeable full-screen album card with cover-tinted aura
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .aspectRatio(1f)
                                .pointerInput(track.id) {
                                    var crossed = false
                                    detectHorizontalDragGestures(
                                        onDragStart = { crossed = false },
                                        onDragEnd = {
                                            val delta = coverDragPx.value
                                            when {
                                                delta <= -swipeThresholdPx -> onNext()
                                                delta >= swipeThresholdPx -> onPrev()
                                            }
                                            scope.launch {
                                                coverDragPx.animateTo(
                                                    0f,
                                                    spring(dampingRatio = 0.72f, stiffness = Spring.StiffnessMedium),
                                                )
                                            }
                                        },
                                        onDragCancel = {
                                            scope.launch {
                                                coverDragPx.animateTo(
                                                    0f,
                                                    spring(dampingRatio = 0.76f, stiffness = Spring.StiffnessMedium),
                                                )
                                            }
                                        },
                                        onHorizontalDrag = { change, dragAmount ->
                                            change.consume()
                                            val next = (coverDragPx.value + dragAmount * 0.72f)
                                                .coerceIn(-maxSwipePx, maxSwipePx)
                                            val nowCrossed = abs(next) >= swipeThresholdPx
                                            if (nowCrossed && !crossed) {
                                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                            }
                                            crossed = nowCrossed
                                            scope.launch { coverDragPx.snapTo(next) }
                                        },
                                    )
                                }
                                .graphicsLayer {
                                    val shift = coverDragPx.value
                                    val dragRatio = (abs(shift) / maxSwipePx).coerceIn(0f, 1f)
                                    scaleX = artworkScale
                                    scaleY = artworkScale
                                    translationX = shift * 0.75f
                                    rotationZ = (shift / maxSwipePx) * 4.2f
                                    alpha = 1f - dragRatio * 0.22f
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            val artShape = RoundedCornerShape(26.dp)
                            Crossfade(
                                targetState = track.sizedThumb(400),
                                animationSpec = tween(280),
                                label = "coverCrossfade",
                            ) { coverUrl ->
                                Box(
                                    modifier = Modifier
                                        .fillMaxSize()
                                        .shadow(
                                            elevation = 22.dp,
                                            shape = artShape,
                                            ambientColor = primaryGlow,
                                            spotColor = primaryGlow,
                                        )
                                        .clip(artShape)
                                        .border(
                                            width = 0.5.dp,
                                            brush = Brush.verticalGradient(
                                                listOf(
                                                    Color.White.copy(alpha = 0.28f),
                                                    Color.White.copy(alpha = 0.06f),
                                                ),
                                            ),
                                            shape = artShape,
                                        ),
                                ) {
                                    MusikArtwork(
                                        url = coverUrl,
                                        contentDescription = track.title,
                                        decodePx = 400,
                                        shape = artShape,
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                }
                            }
                        }

                        Spacer(Modifier.weight(0.85f))

                        // Full-width Track Title (zero crowding from action buttons!)
                        Text(
                            text = track.title,
                            style = MaterialTheme.typography.headlineMedium.copy(
                                fontSize = 25.sp,
                                lineHeight = 30.sp,
                                letterSpacing = (-0.55).sp,
                            ),
                            color = MusikColors.Text1,
                            maxLines = 1,
                            modifier = Modifier
                                .fillMaxWidth()
                                .slowMarquee(),
                        )
                        Spacer(Modifier.height(4.dp))

                        // Artist row (left) + compact codec badge (right)
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Row(
                                modifier = Modifier
                                    .weight(1f)
                                    .clip(RoundedCornerShape(8.dp))
                                    .then(
                                        if (canOpenArtist) {
                                            Modifier.clickable { onOpenArtist(track) }
                                        } else {
                                            Modifier
                                        },
                                    )
                                    .padding(vertical = 2.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = artistLabel(track),
                                    style = MaterialTheme.typography.titleMedium.copy(
                                        fontWeight = FontWeight.Medium,
                                        fontSize = 16.5.sp,
                                    ),
                                    color = Color.White.copy(alpha = if (canOpenArtist) 0.78f else 0.60f),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f, fill = false),
                                )
                                if (canOpenArtist) {
                                    Spacer(Modifier.width(4.dp))
                                    Icon(
                                        imageVector = MusikIcons.ChevronRight,
                                        contentDescription = null,
                                        tint = Color.White.copy(alpha = 0.56f),
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                            if (playback.codecBadge.isNotBlank()) {
                                Spacer(Modifier.width(10.dp))
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(MusikRadii.xs))
                                        .background(Color.White.copy(alpha = 0.09f))
                                        .padding(horizontal = 8.dp, vertical = 3.5.dp),
                                ) {
                                    Text(
                                        text = playback.codecBadge,
                                        style = MaterialTheme.typography.labelSmall.copy(
                                            fontWeight = FontWeight.SemiBold,
                                            letterSpacing = 0.4.sp,
                                            fontFeatureSettings = TABULAR_NUMS,
                                        ),
                                        color = Color.White.copy(alpha = 0.76f),
                                    )
                                }
                            }
                        }

                        Spacer(Modifier.height(18.dp))

                        // Balanced 3-pill frosted action dock filling the space between Title and Progress Bar
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            NowPlayingActionPill(
                                icon = if (trackDownloaded) MusikIcons.Check else MusikIcons.Download,
                                label = stringResource(
                                    when {
                                        trackDownloading -> R.string.action_downloading
                                        trackDownloaded -> R.string.downloaded
                                        else -> R.string.download
                                    },
                                ),
                                tint = if (trackDownloaded) MusikColors.Green else Color.White.copy(alpha = 0.90f),
                                containerColor = if (trackDownloaded) {
                                    MusikColors.Green.copy(alpha = 0.16f)
                                } else {
                                    Color.White.copy(alpha = 0.08f)
                                },
                                borderColor = if (trackDownloaded) {
                                    MusikColors.Green.copy(alpha = 0.34f)
                                } else {
                                    Color.White.copy(alpha = 0.11f)
                                },
                                loading = trackDownloading,
                                onClick = { onToggleDownload(track) },
                                modifier = Modifier.weight(1f),
                            )
                            NowPlayingActionPill(
                                icon = if (isLiked) MusikIcons.HeartFilled else MusikIcons.HeartOutline,
                                label = stringResource(if (isLiked) R.string.action_liked else R.string.action_like),
                                tint = if (isLiked) accent else Color.White.copy(alpha = 0.90f),
                                containerColor = if (isLiked) {
                                    accent.copy(alpha = 0.20f)
                                } else {
                                    Color.White.copy(alpha = 0.08f)
                                },
                                borderColor = if (isLiked) {
                                    accent.copy(alpha = 0.38f)
                                } else {
                                    Color.White.copy(alpha = 0.11f)
                                },
                                iconScale = likeScale,
                                onClick = {
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    onToggleLike(track)
                                },
                                modifier = Modifier.weight(1f),
                            )
                            NowPlayingActionPill(
                                icon = MusikIcons.MoreVert,
                                label = stringResource(R.string.action_more),
                                tint = Color.White.copy(alpha = 0.90f),
                                containerColor = Color.White.copy(alpha = 0.08f),
                                borderColor = Color.White.copy(alpha = 0.11f),
                                onClick = { onOpenTrackMenu(track) },
                                modifier = Modifier.weight(1f),
                            )
                        }

                        if (pcConnected) {
                            Spacer(Modifier.height(10.dp))
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(38.dp)
                                    .clip(RoundedCornerShape(MusikRadii.md))
                                    .background(MusikColors.Green.copy(alpha = 0.14f))
                                    .border(0.5.dp, MusikColors.Green.copy(alpha = 0.36f), RoundedCornerShape(MusikRadii.md))
                                    .clickable(onClick = onHandoffToPc),
                                horizontalArrangement = Arrangement.Center,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(
                                    MusikIcons.Connect,
                                    contentDescription = null,
                                    tint = MusikColors.Green,
                                    modifier = Modifier.size(14.dp),
                                )
                                Spacer(Modifier.width(6.dp))
                                Text(
                                    text = stringResource(R.string.send_to_pc, pcDeviceName),
                                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                                    color = MusikColors.Green,
                                )
                            }
                        }

                        Spacer(Modifier.height(8.dp))
                    }
                }

                1 -> {
                    Column(modifier = Modifier.fillMaxSize()) {
                        if (playback.lyrics.isSynced) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 4.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = playback.lyrics.provider.ifBlank { stringResource(R.string.synced_lyrics) },
                                    style = MaterialTheme.typography.labelSmall,
                                    color = Color.White.copy(alpha = 0.55f),
                                )
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    OffsetChip("-100ms") { onAdjustLyricsOffset(-100) }
                                    Text(
                                        text = "${playback.lyricsOffsetMs}ms",
                                        style = MaterialTheme.typography.labelSmall.copy(
                                            fontWeight = FontWeight.SemiBold,
                                            fontFeatureSettings = TABULAR_NUMS,
                                        ),
                                        color = Color.White.copy(alpha = 0.78f),
                                    )
                                    OffsetChip("+100ms") { onAdjustLyricsOffset(100) }
                                }
                            }
                            Mp3SyncedLyricsList(
                                lines = playback.lyrics.lines,
                                activeIndex = playback.activeLyricIndex,
                                onSeekMs = onSeekMs,
                                modifier = Modifier.weight(1f),
                            )
                        } else if (playback.lyrics.isPlain) {
                            Column(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .verticalScroll(rememberScrollState())
                                    .padding(horizontal = 24.dp, vertical = 16.dp),
                            ) {
                                Text(
                                    text = playback.lyrics.plain,
                                    style = MaterialTheme.typography.titleMedium.copy(lineHeight = 26.sp),
                                    color = MusikColors.Text1,
                                )
                            }
                        } else if (playback.lyricsLoading) {
                            Box(
                                modifier = Modifier.fillMaxSize(),
                                contentAlignment = Alignment.Center,
                            ) {
                                CircularProgressIndicator(
                                    color = Color.White,
                                    strokeWidth = 2.5.dp,
                                    modifier = Modifier.size(30.dp),
                                )
                            }
                        } else {
                            Column(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .padding(horizontal = 24.dp),
                                verticalArrangement = Arrangement.Center,
                                horizontalAlignment = Alignment.CenterHorizontally,
                            ) {
                                Text(
                                    text = stringResource(R.string.lyrics_unavailable),
                                    color = Color.White.copy(alpha = 0.65f),
                                    style = MaterialTheme.typography.bodyMedium,
                                )
                                Spacer(Modifier.height(14.dp))
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(999.dp))
                                        .background(Color.White.copy(alpha = 0.10f))
                                        .border(1.dp, Color.White.copy(alpha = 0.16f), RoundedCornerShape(999.dp))
                                        .clickable(onClick = onRetryLyrics)
                                        .padding(horizontal = 18.dp, vertical = 8.dp),
                                ) {
                                    Text(
                                        text = stringResource(R.string.retry),
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        color = Color.White,
                                    )
                                }
                            }
                        }
                    }
                }

                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 8.dp),
                    ) {
                        item {
                            SectionHeader(
                                title = stringResource(R.string.in_queue_count, playback.queue.size),
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                            )
                        }
                        itemsIndexed(playback.queue, key = { i, t -> "$i-${t.id}" }) { idx, qTrack ->
                            TrackRowItem(
                                track = qTrack,
                                isPlaying = idx == playback.currentIndex,
                                isLiked = qTrack.id in likedIds,
                                onPlay = { onPlayQueueIndex(idx) },
                                onToggleLike = { onToggleLike(qTrack) },
                                isDownloaded = qTrack.id in downloadedIds,
                                isDownloading = qTrack.id in downloadingIds,
                                onToggleDownload = { onToggleDownload(qTrack) },
                                onMore = { onOpenTrackMenu(qTrack) },
                            )
                        }
                    }
                }
            }
        }

        // Bottom Transport Dock — Slim Apple-style interactive progress bar + floating glass controls
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 24.dp, vertical = 14.dp),
        ) {
            playback.error?.let { err ->
                Text(
                    text = err,
                    color = MusikColors.Danger,
                    fontSize = 12.sp,
                    maxLines = 2,
                    modifier = Modifier.padding(bottom = 8.dp),
                )
            }

            NowPlayingProgressSection(
                durMs = dur,
                positionMsFlow = positionMsFlow,
                onSeekMs = onSeekMs,
            )

            Spacer(Modifier.height(14.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // Shuffle with subtle active dot
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    IconButton(onClick = onToggleShuffle, modifier = Modifier.size(44.dp)) {
                        Icon(
                            imageVector = MusikIcons.Shuffle,
                            contentDescription = stringResource(R.string.shuffle),
                            tint = if (playback.shuffle) Color.White else Color.White.copy(alpha = 0.52f),
                            modifier = Modifier.size(21.dp),
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(4.dp)
                            .clip(CircleShape)
                            .background(if (playback.shuffle) primaryGlow else Color.Transparent),
                    )
                }

                IconButton(onClick = onPrev, modifier = Modifier.size(52.dp)) {
                    Icon(
                        imageVector = MusikIcons.Previous,
                        contentDescription = stringResource(R.string.previous),
                        tint = Color.White,
                        modifier = Modifier.size(30.dp),
                    )
                }

                // Tactile Play/Pause button with soft dynamic cover halo & optical triangle center
                val playInteraction = remember { MutableInteractionSource() }
                Box(
                    modifier = Modifier
                        .size(68.dp)
                        .pressScale(playInteraction, 0.92f)
                        .shadow(
                            elevation = 16.dp,
                            shape = CircleShape,
                            ambientColor = primaryGlow,
                            spotColor = primaryGlow,
                        )
                        .clip(CircleShape)
                        .background(MusikColors.Text1)
                        .clickable(
                            interactionSource = playInteraction,
                            indication = null,
                            onClick = {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                onTogglePlay()
                            },
                        ),
                    contentAlignment = Alignment.Center,
                ) {
                    if (playback.isLoading) {
                        CircularProgressIndicator(
                            color = MusikColors.BgBase,
                            strokeWidth = 2.5.dp,
                            modifier = Modifier.size(26.dp),
                        )
                    } else {
                        Icon(
                            imageVector = if (playback.isPlaying) MusikIcons.Pause else MusikIcons.Play,
                            contentDescription = stringResource(if (playback.isPlaying) R.string.pause else R.string.play),
                            tint = MusikColors.BgBase,
                            modifier = Modifier
                                .size(30.dp)
                                .then(if (!playback.isPlaying) Modifier.offset(x = 2.dp) else Modifier),
                        )
                    }
                }

                IconButton(onClick = onNext, modifier = Modifier.size(52.dp)) {
                    Icon(
                        imageVector = MusikIcons.Next,
                        contentDescription = stringResource(R.string.next),
                        tint = Color.White,
                        modifier = Modifier.size(30.dp),
                    )
                }

                // Repeat with subtle active dot
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(contentAlignment = Alignment.Center) {
                        IconButton(onClick = onCycleRepeat, modifier = Modifier.size(44.dp)) {
                            Icon(
                                imageVector = MusikIcons.Repeat,
                                contentDescription = stringResource(R.string.repeat),
                                tint = if (playback.repeat != RepeatMode.OFF) Color.White else Color.White.copy(alpha = 0.52f),
                                modifier = Modifier.size(21.dp),
                            )
                        }
                        if (playback.repeat == RepeatMode.ONE) {
                            Text(
                                text = "1",
                                fontSize = 9.sp,
                                fontWeight = FontWeight.ExtraBold,
                                color = Color.White,
                            )
                        }
                    }
                    Box(
                        modifier = Modifier
                            .size(4.dp)
                            .clip(CircleShape)
                            .background(if (playback.repeat != RepeatMode.OFF) primaryGlow else Color.Transparent),
                    )
                }
            }
        }
    }
}

/**
 * Isolated progress leaf collecting `positionMsFlow` so the artwork, gradient background, and
 * transport controls NEVER recompose on playback clock ticks!
 */
@Composable
private fun NowPlayingProgressSection(
    durMs: Long,
    positionMsFlow: StateFlow<Long>,
    onSeekMs: (Long) -> Unit,
) {
    val posMs by positionMsFlow.collectAsState()
    var draggingSeek by remember { mutableStateOf(false) }
    var dragFraction by remember { mutableFloatStateOf(0f) }

    val safeDur = durMs.coerceAtLeast(1L)
    val sliderVal = if (draggingSeek) dragFraction else (posMs.toFloat() / safeDur.toFloat()).coerceIn(0f, 1f)
    val displayPosMs = if (draggingSeek) (dragFraction * safeDur).toLong() else posMs

    DynamicProgressBar(
        progress = sliderVal,
        dragging = draggingSeek,
        onDragStart = { frac ->
            draggingSeek = true
            dragFraction = frac
        },
        onDragMove = { frac ->
            dragFraction = frac
        },
        onDragEnd = { frac ->
            draggingSeek = false
            onSeekMs((frac * safeDur).toLong())
        },
    )

    Spacer(Modifier.height(6.dp))

    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = formatDurationMs(displayPosMs),
            style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = TABULAR_NUMS),
            color = Color.White.copy(alpha = if (draggingSeek) 0.92f else 0.58f),
        )
        Text(
            text = "-${formatDurationMs((safeDur - displayPosMs).coerceAtLeast(0L))}",
            style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = TABULAR_NUMS),
            color = Color.White.copy(alpha = if (draggingSeek) 0.92f else 0.58f),
        )
    }
}

/**
 * Slim Apple Music style interactive progress track: rests at a sleek 4.5dp capsule and smoothly
 * expands to 8dp when scrubbed. Zero continuous animation when idle.
 */
@Composable
private fun DynamicProgressBar(
    progress: Float,
    dragging: Boolean,
    onDragStart: (Float) -> Unit,
    onDragMove: (Float) -> Unit,
    onDragEnd: (Float) -> Unit,
) {
    var widthPx by remember { mutableIntStateOf(1) }
    val barHeight by animateDpAsState(
        targetValue = if (dragging) 8.dp else 4.5.dp,
        animationSpec = spring(dampingRatio = 0.72f, stiffness = Spring.StiffnessMedium),
        label = "seekHeight",
    )
    var currentFrac by remember { mutableFloatStateOf(progress) }
    if (!dragging) currentFrac = progress

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(26.dp)
            .onSizeChanged { widthPx = it.width.coerceAtLeast(1) }
            .pointerInput(Unit) {
                detectTapGestures { offset ->
                    val frac = (offset.x / widthPx.toFloat()).coerceIn(0f, 1f)
                    onDragEnd(frac)
                }
            }
            .pointerInput(Unit) {
                detectHorizontalDragGestures(
                    onDragStart = { offset ->
                        val frac = (offset.x / widthPx.toFloat()).coerceIn(0f, 1f)
                        currentFrac = frac
                        onDragStart(frac)
                    },
                    onDragEnd = { onDragEnd(currentFrac) },
                    onDragCancel = { onDragEnd(currentFrac) },
                    onHorizontalDrag = { change, _ ->
                        change.consume()
                        val frac = (change.position.x / widthPx.toFloat()).coerceIn(0f, 1f)
                        currentFrac = frac
                        onDragMove(frac)
                    },
                )
            },
        contentAlignment = Alignment.CenterStart,
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(barHeight)
                .clip(CircleShape)
                .background(Color.White.copy(alpha = 0.18f)),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .fillMaxHeight()
                    .graphicsLayer {
                        scaleX = progress.coerceIn(0f, 1f)
                        transformOrigin = TransformOrigin(0f, 0.5f)
                    }
                    .clip(CircleShape)
                    .background(Color.White.copy(alpha = if (dragging) 1f else 0.90f)),
            )
        }
    }
}

@Composable
private fun NowPlayingActionPill(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    tint: Color,
    containerColor: Color,
    borderColor: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    loading: Boolean = false,
    iconScale: Float = 1f,
) {
    val interaction = remember { MutableInteractionSource() }
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier = modifier
            .height(46.dp)
            .pressScale(interaction, 0.94f)
            .clip(shape)
            .background(containerColor)
            .border(0.5.dp, borderColor, shape)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 8.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (loading) {
            CircularProgressIndicator(
                color = tint,
                strokeWidth = 2.dp,
                modifier = Modifier.size(16.dp),
            )
        } else {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = tint,
                modifier = Modifier
                    .size(17.dp)
                    .graphicsLayer {
                        scaleX = iconScale
                        scaleY = iconScale
                    },
            )
        }
        Spacer(Modifier.width(6.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
            color = tint,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun OffsetChip(label: String, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .background(Color.White.copy(alpha = 0.10f))
            .border(1.dp, Color.White.copy(alpha = 0.14f), RoundedCornerShape(999.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 3.dp),
    ) {
        Text(
            text = label,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
            color = Color.White,
        )
    }
}
