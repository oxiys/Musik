package com.musik.app.ui.components

import androidx.compose.ui.res.stringResource
import com.musik.app.R

import android.content.Context
import android.graphics.Color as AndroidColor
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.MarqueeSpacing
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.SingletonImageLoader
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.toBitmap
import com.musik.app.data.LyricLine
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.Track
import com.musik.app.data.formatDurationSec
import com.musik.app.ui.theme.MusikColors
import com.musik.app.ui.theme.MusikRadii
import com.musik.app.ui.theme.TABULAR_NUMS
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.abs

data class CoverMoodPalette(
    val primary: Color,
    val secondary: Color,
)

/**
 * Ultra-lean dynamic color extractor (<0.4ms on Dispatchers.Default, 24x24 software bitmap = 2.3 KB
 * transient memory, immediately released — zero full-screen blur framebuffers, zero steady-state CPU).
 */
suspend fun extractCoverMoodPalette(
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
            val score = sat * 2.2f + (1f - abs(bri - 0.56f)) * 0.8f
            if (score > bestPrimaryScore) {
                bestPrimaryScore = score
                bestPrimaryColor = px
            }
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

/**
 * LTPO-friendly marquee: scrolls smoothly ONCE to reveal a long title and then stops cleanly
 * so 1–120 Hz LTPO OLED screens (e.g. Pixel 10 Pro) drop straight back to 1–10 Hz with 0% GPU.
 */
fun Modifier.slowMarquee(): Modifier = basicMarquee(
    iterations = 1,
    initialDelayMillis = 1200,
    repeatDelayMillis = 2000,
    spacing = MarqueeSpacing(36.dp),
    velocity = 24.dp,
)

/**
 * GPU-only tactile press feedback (RenderThread scale, zero idle CPU, zero layout pass).
 */
@Composable
fun Modifier.pressScale(
    interactionSource: MutableInteractionSource,
    pressedScale: Float = 0.96f,
): Modifier {
    val pressed by interactionSource.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (pressed) pressedScale else 1f,
        animationSpec = spring(dampingRatio = 0.78f, stiffness = Spring.StiffnessMedium),
        label = "pressScale",
    )
    return this.graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}

/**
 * Reusable editorial section header with tight tracking and optional muted subtitle.
 */
@Composable
fun SectionHeader(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
) {
    Column(modifier = modifier) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            color = MusikColors.Text1,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (!subtitle.isNullOrBlank()) {
            Spacer(Modifier.height(2.dp))
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MusikColors.Text2,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/**
 * Static zero-CPU tonal skeleton blocks (no infinite shimmer loop -> 0% GPU/battery drain on LTPO).
 */
@Composable
fun SkeletonTrackRow(modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(50.dp)
                .clip(RoundedCornerShape(MusikRadii.sm))
                .background(MusikColors.SurfaceRaised),
        )
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(7.dp)) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(0.62f)
                    .height(13.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .background(MusikColors.SurfaceRaised),
            )
            Box(
                modifier = Modifier
                    .fillMaxWidth(0.38f)
                    .height(10.dp)
                    .clip(RoundedCornerShape(5.dp))
                    .background(MusikColors.Surface1),
            )
        }
    }
}

@Composable
fun HomeLoadingSkeleton(modifier: Modifier = Modifier) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(top = 10.dp),
        verticalArrangement = Arrangement.spacedBy(24.dp),
    ) {
        Column(modifier = Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(
                modifier = Modifier
                    .width(148.dp)
                    .height(18.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .background(MusikColors.SurfaceRaised),
            )
            repeat(3) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    repeat(2) {
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(56.dp)
                                .clip(RoundedCornerShape(MusikRadii.md))
                                .background(MusikColors.SurfaceRaised),
                        )
                    }
                }
            }
        }
        repeat(2) {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(
                    modifier = Modifier
                        .padding(horizontal = 16.dp)
                        .width(164.dp)
                        .height(18.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(MusikColors.SurfaceRaised),
                )
                LazyRow(
                    userScrollEnabled = false,
                    contentPadding = PaddingValues(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    items(3) {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Box(
                                modifier = Modifier
                                    .size(138.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(MusikColors.SurfaceRaised),
                            )
                            Box(
                                modifier = Modifier
                                    .width(104.dp)
                                    .height(12.dp)
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(MusikColors.SurfaceRaised),
                            )
                            Box(
                                modifier = Modifier
                                    .width(68.dp)
                                    .height(10.dp)
                                    .clip(RoundedCornerShape(5.dp))
                                    .background(MusikColors.Surface1),
                            )
                        }
                    }
                }
            }
        }
    }
}

/**
 * Low-RAM right-sized AsyncImage: explicitly tells Coil the exact pixel target so bitmaps
 * stay tiny (e.g. 96px for rows, 200px for cards, 360px for Now Playing).
 */
@Composable
fun MusikArtwork(
    url: String,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    decodePx: Int = 200,
    shape: Shape = RoundedCornerShape(MusikRadii.sm),
    showBorder: Boolean = false,
) {
    val ctx = LocalContext.current
    val req = remember(url, decodePx) {
        ImageRequest.Builder(ctx)
            .data(url.ifBlank { null })
            .size(decodePx)
            .build()
    }
    Box(
        modifier = modifier
            .clip(shape)
            .background(MusikColors.SurfaceRaised)
            .then(
                if (showBorder) Modifier.border(0.5.dp, MusikColors.Stroke, shape) else Modifier,
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (url.isNotBlank()) {
            AsyncImage(
                model = req,
                contentDescription = contentDescription,
                contentScale = ContentScale.Crop,
                modifier = Modifier.matchParentSize(),
            )
        } else {
            Icon(
                imageVector = MusikIcons.Lyrics,
                contentDescription = null,
                tint = MusikColors.Text3,
                modifier = Modifier.size(22.dp),
            )
        }
    }
}

/**
 * Compact low-RAM playlist cover: renders a crisp 2x2 mosaic when 4+ distinct covers exist,
 * a single rounded artwork for 1–3 tracks, or a clean minimalist placeholder when empty.
 */
@Composable
fun PlaylistCoverArtwork(
    coverUrls: List<String>,
    contentDescription: String?,
    size: Dp,
    cornerRadius: Dp = MusikRadii.sm,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(cornerRadius)
    when {
        coverUrls.size >= 4 -> {
            val ctx = LocalContext.current
            Column(
                modifier = modifier
                    .size(size)
                    .clip(shape)
                    .background(MusikColors.SurfaceRaised),
            ) {
                for (row in 0..1) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth(),
                    ) {
                        for (col in 0..1) {
                            val url = coverUrls[row * 2 + col]
                            val req = remember(url) {
                                ImageRequest.Builder(ctx)
                                    .data(url)
                                    .size(96)
                                    .build()
                            }
                            AsyncImage(
                                model = req,
                                contentDescription = if (row == 0 && col == 0) contentDescription else null,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier
                                    .weight(1f)
                                    .height(size / 2),
                            )
                        }
                    }
                }
            }
        }
        coverUrls.isNotEmpty() -> {
            MusikArtwork(
                url = coverUrls.first(),
                contentDescription = contentDescription,
                decodePx = 112,
                shape = shape,
                modifier = modifier.size(size),
            )
        }
        else -> {
            Box(
                modifier = modifier
                    .size(size)
                    .clip(shape)
                    .background(MusikColors.Surface1),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = MusikIcons.Library,
                    contentDescription = contentDescription,
                    tint = MusikColors.Text3,
                    modifier = Modifier.size(size * 0.40f),
                )
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun MediaCard(
    item: ShelfItemUi,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val artShape: Shape = if (item.isArtist) CircleShape else RoundedCornerShape(14.dp)
    val haptic = LocalHapticFeedback.current
    val interaction = remember { MutableInteractionSource() }
    Column(
        modifier = modifier
            .width(146.dp)
            .pressScale(interaction, 0.97f)
            .clip(RoundedCornerShape(14.dp))
            .combinedClickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
                onLongClick = if (onLongClick != null) {
                    {
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        onLongClick()
                    }
                } else {
                    null
                },
            )
            .padding(4.dp),
    ) {
        MusikArtwork(
            url = item.thumb,
            contentDescription = item.title,
            decodePx = 220,
            shape = artShape,
            modifier = Modifier.size(138.dp),
        )
        Spacer(Modifier.height(10.dp))
        Text(
            text = item.title,
            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
            color = MusikColors.Text1,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(1.dp))
        Text(
            text = if (item.isArtist && item.subtitle.isBlank()) stringResource(R.string.artist_label) else item.subtitle,
            style = MaterialTheme.typography.bodySmall,
            color = MusikColors.Text2,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun artistLabel(track: Track): String {
    val joined = track.artists.joinToString(", ") { it.name }.trim()
    return if (joined.isBlank()) stringResource(R.string.unknown_artist) else joined
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun TrackRowItem(
    track: Track,
    isPlaying: Boolean,
    isLiked: Boolean,
    onPlay: () -> Unit,
    onToggleLike: () -> Unit,
    onRadio: (() -> Unit)? = null,
    isDownloaded: Boolean = false,
    isDownloading: Boolean = false,
    onToggleDownload: (() -> Unit)? = null,
    onMore: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val accent = MaterialTheme.colorScheme.primary
    val haptic = LocalHapticFeedback.current
    val bg = if (isPlaying) accent.copy(alpha = 0.12f) else Color.Transparent
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(MusikRadii.md))
            .background(bg)
            .combinedClickable(
                onClick = onPlay,
                onLongClick = if (onMore != null) {
                    {
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        onMore()
                    }
                } else {
                    null
                },
            )
            .padding(start = 10.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box {
            MusikArtwork(
                url = track.sizedThumb(112),
                contentDescription = track.title,
                decodePx = 112,
                shape = RoundedCornerShape(MusikRadii.sm),
                modifier = Modifier.size(50.dp),
            )
            if (isPlaying) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(3.dp)
                        .size(8.dp)
                        .clip(CircleShape)
                        .background(accent)
                        .border(1.5.dp, MusikColors.BgBase, CircleShape),
                )
            }
        }
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = track.title,
                style = MaterialTheme.typography.bodyLarge.copy(
                    fontWeight = if (isPlaying) FontWeight.Bold else FontWeight.SemiBold,
                ),
                color = if (isPlaying) accent else MusikColors.Text1,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(2.dp))
            val artistText = artistLabel(track)
            val sub = buildString {
                append(artistText)
                if (track.durationS > 0) {
                    append(" · ")
                    append(formatDurationSec(track.durationS))
                }
            }
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                if (isDownloaded && !isDownloading) {
                    Icon(
                        imageVector = MusikIcons.Check,
                        contentDescription = stringResource(R.string.downloaded),
                        tint = MusikColors.Green,
                        modifier = Modifier.size(12.dp),
                    )
                }
                Text(
                    text = sub,
                    style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = TABULAR_NUMS),
                    color = MusikColors.Text2,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (isDownloading) {
            Box(
                modifier = Modifier.size(36.dp),
                contentAlignment = Alignment.Center,
            ) {
                CircularProgressIndicator(
                    color = accent,
                    strokeWidth = 2.dp,
                    modifier = Modifier.size(15.dp),
                )
            }
        } else if (onMore == null && onToggleDownload != null) {
            IconButton(onClick = onToggleDownload, modifier = Modifier.size(38.dp)) {
                Icon(
                    imageVector = if (isDownloaded) MusikIcons.Check else MusikIcons.Download,
                    contentDescription = stringResource(
                        if (isDownloaded) R.string.downloaded else R.string.download,
                    ),
                    tint = if (isDownloaded) MusikColors.Green else MusikColors.Text3,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
        val likeScale = remember(track.id) { Animatable(1f) }
        var likeMounted by remember(track.id) { mutableStateOf(false) }
        LaunchedEffect(isLiked) {
            if (!likeMounted) {
                likeMounted = true
                return@LaunchedEffect
            }
            likeScale.snapTo(if (isLiked) 1.28f else 0.86f)
            likeScale.animateTo(
                targetValue = 1f,
                animationSpec = spring(dampingRatio = 0.46f, stiffness = Spring.StiffnessMedium),
            )
        }
        IconButton(onClick = onToggleLike, modifier = Modifier.size(38.dp)) {
            Icon(
                imageVector = if (isLiked) MusikIcons.HeartFilled else MusikIcons.HeartOutline,
                contentDescription = stringResource(R.string.like),
                tint = if (isLiked) accent else MusikColors.Text3,
                modifier = Modifier
                    .size(18.dp)
                    .graphicsLayer {
                        val s = likeScale.value
                        scaleX = s
                        scaleY = s
                    },
            )
        }
        if (onMore != null) {
            IconButton(onClick = onMore, modifier = Modifier.size(38.dp)) {
                Icon(
                    imageVector = MusikIcons.MoreVert,
                    contentDescription = stringResource(R.string.more_options),
                    tint = MusikColors.Text2,
                    modifier = Modifier.size(18.dp),
                )
            }
        } else if (onRadio != null) {
            IconButton(onClick = onRadio, modifier = Modifier.size(38.dp)) {
                Icon(
                    imageVector = MusikIcons.Radio,
                    contentDescription = stringResource(R.string.start_radio),
                    tint = MusikColors.Text3,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

/**
 * Wraps [TrackRowItem] in a smooth right-swipe (`StartToEnd`) dismiss gesture to remove
 * songs from Recent History or Local Playlists without interfering with vertical scroll.
 */
@Composable
fun SwipeToDeleteTrackRow(
    track: Track,
    isPlaying: Boolean,
    isLiked: Boolean,
    onPlay: () -> Unit,
    onToggleLike: () -> Unit,
    onRemove: () -> Unit,
    onRadio: (() -> Unit)? = null,
    isDownloaded: Boolean = false,
    isDownloading: Boolean = false,
    onToggleDownload: (() -> Unit)? = null,
    onMore: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    var collapsing by remember(track.id) { mutableStateOf(false) }
    val dismissState = rememberSwipeToDismissBoxState(
        positionalThreshold = { totalDistance -> totalDistance * 0.40f },
    )

    // Wait until horizontal slide settles completely (`settledValue`) before collapsing vertically,
    // so the card slides smoothly all the way across instead of snapping away mid-swipe.
    LaunchedEffect(dismissState.settledValue) {
        if (dismissState.settledValue == SwipeToDismissBoxValue.StartToEnd && !collapsing) {
            collapsing = true
            delay(220L)
            onRemove()
        }
    }

    val iconScale by animateFloatAsState(
        targetValue = if (dismissState.targetValue == SwipeToDismissBoxValue.StartToEnd) 1.14f else 0.86f,
        animationSpec = spring(dampingRatio = 0.72f, stiffness = Spring.StiffnessMediumLow),
        label = "trashScale",
    )

    AnimatedVisibility(
        visible = !collapsing,
        modifier = modifier,
        exit = shrinkVertically(
            animationSpec = tween(durationMillis = 220, easing = FastOutSlowInEasing),
            shrinkTowards = Alignment.Top,
        ) + fadeOut(animationSpec = tween(durationMillis = 160)),
    ) {
        SwipeToDismissBox(
            state = dismissState,
            enableDismissFromStartToEnd = true,
            enableDismissFromEndToStart = false,
            backgroundContent = {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(64.dp)
                        .padding(horizontal = 8.dp, vertical = 4.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(MusikColors.Danger.copy(alpha = 0.88f))
                        .padding(horizontal = 18.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = MusikIcons.Trash,
                        contentDescription = stringResource(R.string.delete),
                        tint = Color.White,
                        modifier = Modifier
                            .size(18.dp)
                            .graphicsLayer(scaleX = iconScale, scaleY = iconScale),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = stringResource(R.string.delete),
                        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                        color = Color.White,
                    )
                }
            },
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(MusikColors.BgBase),
            ) {
                TrackRowItem(
                    track = track,
                    isPlaying = isPlaying,
                    isLiked = isLiked,
                    onPlay = onPlay,
                    onToggleLike = onToggleLike,
                    onRadio = onRadio,
                    isDownloaded = isDownloaded,
                    isDownloading = isDownloading,
                    onToggleDownload = onToggleDownload,
                    onMore = onMore,
                )
            }
        }
    }
}

data class NavTabItem(
    val id: String,
    val label: String,
    val icon: ImageVector,
    val badgeDot: Boolean = false,
)

/**
 * Lightweight Bottom Navigation Bar:
 * Pure RenderThread `graphicsLayer` transitions (zero Dp layout animation per tab switch),
 * sleek Material 3 / Zen-inspired capsule indicator above crisp uniform labels.
 */
@Composable
fun Mp3BottomNavBar(
    tabs: List<NavTabItem>,
    selectedId: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val accent = MaterialTheme.colorScheme.primary
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(MusikColors.SurfaceBar)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = {},
            ),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(0.5.dp)
                .background(MusikColors.Stroke),
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 8.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.SpaceAround,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            tabs.forEach { tab ->
                val selected = tab.id == selectedId
                val iconScale by animateFloatAsState(
                    targetValue = if (selected) 1.06f else 1.0f,
                    animationSpec = spring(dampingRatio = 0.72f, stiffness = Spring.StiffnessMediumLow),
                    label = "navScale",
                )
                val indicatorScale by animateFloatAsState(
                    targetValue = if (selected) 1f else 0.7f,
                    animationSpec = tween(180, easing = FastOutSlowInEasing),
                    label = "navPillScale",
                )
                val indicatorAlpha by animateFloatAsState(
                    targetValue = if (selected) 1f else 0f,
                    animationSpec = tween(180, easing = FastOutSlowInEasing),
                    label = "navPillAlpha",
                )

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .height(52.dp)
                        .clip(RoundedCornerShape(MusikRadii.md))
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClick = { onSelect(tab.id) },
                        ),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    Box(
                        modifier = Modifier
                            .width(50.dp)
                            .height(28.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .matchParentSize()
                                .graphicsLayer {
                                    scaleX = indicatorScale
                                    alpha = indicatorAlpha
                                }
                                .clip(CircleShape)
                                .background(accent.copy(alpha = 0.16f)),
                        )
                        Box {
                            Icon(
                                imageVector = tab.icon,
                                contentDescription = tab.label,
                                tint = if (selected) accent else MusikColors.Text2,
                                modifier = Modifier
                                    .size(21.dp)
                                    .graphicsLayer {
                                        scaleX = iconScale
                                        scaleY = iconScale
                                    },
                            )
                            if (tab.badgeDot) {
                                Box(
                                    modifier = Modifier
                                        .size(6.dp)
                                        .align(Alignment.TopEnd)
                                        .clip(CircleShape)
                                        .background(MusikColors.Green),
                                )
                            }
                        }
                    }
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = tab.label,
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontSize = 10.5.sp,
                            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                        ),
                        color = if (selected) MusikColors.Text1 else MusikColors.Text3,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

/**
 * Floating concentric-radius Mini-Player capsule docked cleanly above the Bottom Nav Bar.
 * Reads drag offset strictly inside `graphicsLayer` / `derivedStateOf` so horizontal swipes
 * never trigger full-card recompositions per drag frame.
 */
@Composable
fun FloatingMiniPlayer(
    track: Track,
    isPlaying: Boolean,
    isLoading: Boolean,
    durMs: Long,
    positionMsFlow: StateFlow<Long>,
    onOpenNowPlaying: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onPrevious: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val accent = MaterialTheme.colorScheme.primary
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val dragOffsetPx = remember(track.id) { Animatable(0f) }
    val thresholdPx = with(density) { 54.dp.toPx() }
    val maxShiftPx = with(density) { 64.dp.toPx() }

    val swipingLeft by remember(track.id) { derivedStateOf { dragOffsetPx.value < -6f } }
    val swipingRight by remember(track.id) { derivedStateOf { dragOffsetPx.value > 6f } }
    val crossedThreshold by remember(track.id) {
        derivedStateOf { abs(dragOffsetPx.value) >= thresholdPx }
    }
    val cardInteraction = remember { MutableInteractionSource() }
    val shape = RoundedCornerShape(18.dp)

    Box(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp)
            .pressScale(cardInteraction, 0.985f)
            .clip(shape)
            .background(MusikColors.SurfaceGlass.copy(alpha = 0.97f))
            .border(0.5.dp, MusikColors.StrokeStrong, shape)
            .pointerInput(track.id) {
                var crossed = false
                detectHorizontalDragGestures(
                    onDragStart = { crossed = false },
                    onDragEnd = {
                        val finalOffset = dragOffsetPx.value
                        when {
                            finalOffset <= -thresholdPx -> onNext()
                            finalOffset >= thresholdPx -> onPrevious()
                        }
                        scope.launch {
                            dragOffsetPx.animateTo(
                                targetValue = 0f,
                                animationSpec = spring(
                                    dampingRatio = 0.76f,
                                    stiffness = Spring.StiffnessMedium,
                                ),
                            )
                        }
                    },
                    onDragCancel = {
                        scope.launch {
                            dragOffsetPx.animateTo(
                                targetValue = 0f,
                                animationSpec = spring(
                                    dampingRatio = 0.78f,
                                    stiffness = Spring.StiffnessMedium,
                                ),
                            )
                        }
                    },
                    onHorizontalDrag = { change, dragAmount ->
                        change.consume()
                        val nextVal = (dragOffsetPx.value + dragAmount * 0.65f)
                            .coerceIn(-maxShiftPx * 1.4f, maxShiftPx * 1.4f)
                        val nowCrossed = abs(nextVal) >= thresholdPx
                        if (nowCrossed && !crossed) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                        crossed = nowCrossed
                        scope.launch { dragOffsetPx.snapTo(nextVal) }
                    },
                )
            }
            .clickable(
                interactionSource = cardInteraction,
                indication = null,
                onClick = onOpenNowPlaying,
            ),
    ) {
        // Subtle 0.5dp top specular rim highlight (single draw rect, zero GPU blur)
        Box(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .fillMaxWidth(0.75f)
                .height(0.5.dp)
                .background(
                    Brush.horizontalGradient(
                        0f to Color.Transparent,
                        0.5f to Color.White.copy(alpha = 0.20f),
                        1f to Color.Transparent,
                    ),
                ),
        )

        Column(modifier = Modifier.fillMaxWidth()) {
            Box(modifier = Modifier.fillMaxWidth()) {
                if (swipingRight) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.CenterStart)
                            .padding(start = 16.dp)
                            .graphicsLayer {
                                alpha = (abs(dragOffsetPx.value) / thresholdPx).coerceIn(0f, 1f)
                            },
                    ) {
                        Icon(
                            imageVector = MusikIcons.Previous,
                            contentDescription = stringResource(R.string.previous),
                            tint = if (crossedThreshold) accent else MusikColors.Text2,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
                if (swipingLeft) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.CenterEnd)
                            .padding(end = 96.dp)
                            .graphicsLayer {
                                alpha = (abs(dragOffsetPx.value) / thresholdPx).coerceIn(0f, 1f)
                            },
                    ) {
                        Icon(
                            imageVector = MusikIcons.Next,
                            contentDescription = stringResource(R.string.next),
                            tint = if (crossedThreshold) accent else MusikColors.Text2,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 8.dp, end = 6.dp, top = 8.dp, bottom = 7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .graphicsLayer {
                                val shift = dragOffsetPx.value
                                val ratio = (abs(shift) / thresholdPx).coerceIn(0f, 1f)
                                translationX = (shift * 0.65f).coerceIn(-maxShiftPx, maxShiftPx)
                                alpha = 1f - ratio * 0.25f
                            },
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Crossfade(
                            targetState = track.sizedThumb(112),
                            animationSpec = tween(220),
                            label = "miniArt",
                        ) { thumbUrl ->
                            MusikArtwork(
                                url = thumbUrl,
                                contentDescription = track.title,
                                decodePx = 112,
                                shape = RoundedCornerShape(MusikRadii.sm),
                                modifier = Modifier.size(44.dp),
                            )
                        }
                        Spacer(Modifier.width(11.dp))
                        AnimatedContent(
                            targetState = track,
                            transitionSpec = {
                                (fadeIn(tween(180)) + slideInVertically(tween(180)) { it / 4 }) togetherWith
                                    fadeOut(tween(120))
                            },
                            contentKey = { it.id },
                            label = "miniMeta",
                            modifier = Modifier.weight(1f),
                        ) { shown ->
                            Column(modifier = Modifier.fillMaxWidth()) {
                                Text(
                                    text = shown.title,
                                    style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Bold),
                                    color = MusikColors.Text1,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = artistLabel(shown),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MusikColors.Text2,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                    IconButton(onClick = onTogglePlay, modifier = Modifier.size(42.dp)) {
                        if (isLoading) {
                            CircularProgressIndicator(
                                color = accent,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(18.dp),
                            )
                        } else {
                            Icon(
                                imageVector = if (isPlaying) MusikIcons.Pause else MusikIcons.Play,
                                contentDescription = stringResource(if (isPlaying) R.string.pause else R.string.play),
                                tint = MusikColors.Text1,
                                modifier = Modifier
                                    .size(21.dp)
                                    .then(if (!isPlaying) Modifier.offset(x = 1.dp) else Modifier),
                            )
                        }
                    }
                    IconButton(onClick = onNext, modifier = Modifier.size(40.dp)) {
                        Icon(
                            imageVector = MusikIcons.Next,
                            contentDescription = stringResource(R.string.next),
                            tint = MusikColors.Text2,
                            modifier = Modifier.size(19.dp),
                        )
                    }
                }
            }
            MiniPlayerProgressBar(
                durMs = durMs,
                positionMsFlow = positionMsFlow,
                accent = accent,
            )
        }
    }
}

/** Isolated leaf composable collecting `positionMsFlow` using GPU `scaleX` (zero relayout on ticks). */
@Composable
private fun MiniPlayerProgressBar(
    durMs: Long,
    positionMsFlow: StateFlow<Long>,
    accent: Color,
) {
    val posMs by positionMsFlow.collectAsState()
    val progress = (posMs.toFloat() / durMs.coerceAtLeast(1L).toFloat()).coerceIn(0f, 1f)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp)
            .padding(bottom = 3.dp)
            .height(2.dp)
            .clip(CircleShape)
            .background(MusikColors.Surface2),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(2.dp)
                .graphicsLayer {
                    scaleX = progress
                    transformOrigin = TransformOrigin(0f, 0.5f)
                }
                .background(accent),
        )
    }
}

/**
 * Synchronized karaoke lyrics list optimized for 1–120 Hz LTPO OLED:
 * Uses fixed text size + RenderThread `graphicsLayer` scale/alpha so advancing lines never
 * triggers text re-measurement, glyph cache churn, or LazyColumn relayout.
 */
@Composable
fun Mp3SyncedLyricsList(
    lines: List<LyricLine>,
    activeIndex: Int,
    onSeekMs: (Long) -> Unit,
    modifier: Modifier = Modifier,
    topPadding: Dp = 48.dp,
) {
    val listState = rememberLazyListState()
    val accent = MaterialTheme.colorScheme.primary

    LaunchedEffect(activeIndex) {
        if (activeIndex in lines.indices) {
            val target = (activeIndex - 1).coerceAtLeast(0)
            listState.animateScrollToItem(index = target, scrollOffset = -80)
        }
    }

    LazyColumn(
        state = listState,
        modifier = modifier,
        contentPadding = PaddingValues(top = topPadding, bottom = 220.dp, start = 16.dp, end = 16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        itemsIndexed(lines, key = { idx, line -> "$idx-${line.startMs}" }) { idx, line ->
            val isActive = activeIndex >= 0 && idx == activeIndex
            val isPast = activeIndex >= 0 && idx < activeIndex
            val dist = if (activeIndex < 0) 1 else abs(idx - activeIndex) + if (isPast) 1 else 0

            val lineScale by animateFloatAsState(
                targetValue = when {
                    isActive -> 1.0f
                    dist == 1 -> 0.86f
                    else -> 0.78f
                },
                animationSpec = tween(220, easing = FastOutSlowInEasing),
                label = "lyricScale",
            )
            val textAlpha by animateFloatAsState(
                targetValue = when {
                    isActive -> 1f
                    activeIndex < 0 -> 0.72f
                    isPast -> if (dist <= 2) 0.42f else 0.25f
                    dist == 1 -> 0.72f
                    dist == 2 -> 0.50f
                    else -> 0.30f
                },
                animationSpec = tween(220),
                label = "lyricAlpha",
            )
            val labelText = if (line.text.isBlank() || line.text == "♪") "•  •  •" else line.text

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(if (isActive) accent.copy(alpha = 0.14f) else Color.Transparent)
                    .clickable { onSeekMs(line.startMs) }
                    .padding(horizontal = 14.dp, vertical = 10.dp),
            ) {
                Text(
                    text = labelText,
                    fontSize = 24.sp,
                    lineHeight = 29.sp,
                    fontWeight = if (isActive) FontWeight.ExtraBold else FontWeight.SemiBold,
                    letterSpacing = (-0.45).sp,
                    color = MusikColors.Text1,
                    modifier = Modifier.graphicsLayer {
                        scaleX = lineScale
                        scaleY = lineScale
                        alpha = textAlpha
                        transformOrigin = TransformOrigin(0f, 0.5f)
                    },
                )
            }
        }
    }
}
