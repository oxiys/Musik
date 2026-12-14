package com.musik.app.ui.components

import androidx.compose.ui.res.stringResource
import com.musik.app.R

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.MarqueeSpacing
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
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
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import com.musik.app.data.LyricLine
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.Track
import com.musik.app.data.formatDurationSec
import com.musik.app.ui.theme.MusikColors
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlin.math.abs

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
 * Low-RAM right-sized AsyncImage: explicitly tells Coil the exact pixel target so bitmaps
 * stay tiny (e.g. 96px for rows, 200px for cards, 360px for Now Playing).
 */
@Composable
fun MusikArtwork(
    url: String,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    decodePx: Int = 200,
    shape: RoundedCornerShape = RoundedCornerShape(10.dp),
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
            .border(1.dp, MusikColors.Stroke, shape),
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
    cornerRadius: Dp = 10.dp,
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
                    .background(MusikColors.SurfaceRaised)
                    .border(1.dp, MusikColors.Stroke, shape),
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
                    .background(MusikColors.Surface1)
                    .border(1.dp, MusikColors.Stroke, shape),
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
    val shape = if (item.isArtist) CircleShape else RoundedCornerShape(14.dp)
    val haptic = LocalHapticFeedback.current
    Column(
        modifier = modifier
            .width(142.dp)
            .clip(RoundedCornerShape(14.dp))
            .combinedClickable(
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
            shape = if (item.isArtist) RoundedCornerShape(71.dp) else RoundedCornerShape(14.dp),
            modifier = Modifier
                .size(134.dp)
                .clip(shape),
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = item.title,
            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
            color = MusikColors.Text1,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = if (item.isArtist && item.subtitle.isBlank()) stringResource(R.string.artist_label) else item.subtitle,
            style = MaterialTheme.typography.labelSmall,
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
    val bg by animateColorAsState(
        targetValue = if (isPlaying) accent.copy(alpha = 0.16f) else Color.Transparent,
        animationSpec = tween(200),
        label = "rowBg",
    )
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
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
        MusikArtwork(
            url = track.sizedThumb(112),
            contentDescription = track.title,
            decodePx = 112,
            shape = RoundedCornerShape(9.dp),
            modifier = Modifier.size(48.dp),
        )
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
                    style = MaterialTheme.typography.labelSmall,
                    color = MusikColors.Text2,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (isDownloading) {
            Box(
                modifier = Modifier.size(32.dp),
                contentAlignment = Alignment.Center,
            ) {
                CircularProgressIndicator(
                    color = accent,
                    strokeWidth = 2.dp,
                    modifier = Modifier.size(15.dp),
                )
            }
        } else if (onMore == null && onToggleDownload != null) {
            IconButton(onClick = onToggleDownload, modifier = Modifier.size(34.dp)) {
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
        IconButton(onClick = onToggleLike, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = if (isLiked) MusikIcons.HeartFilled else MusikIcons.HeartOutline,
                contentDescription = stringResource(R.string.like),
                tint = if (isLiked) accent else MusikColors.Text2,
                modifier = Modifier.size(18.5.dp),
            )
        }
        if (onMore != null) {
            IconButton(onClick = onMore, modifier = Modifier.size(34.dp)) {
                Icon(
                    imageVector = MusikIcons.MoreVert,
                    contentDescription = stringResource(R.string.more_options),
                    tint = MusikColors.Text2,
                    modifier = Modifier.size(18.dp),
                )
            }
        } else if (onRadio != null) {
            IconButton(onClick = onRadio, modifier = Modifier.size(36.dp)) {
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
 * MP3-style magnified Bottom Navigation Bar:
 * Active item smoothly scales up (icon + ExtraBold typography + soft accent pill),
 * inactive items gently recede — clean rounded highlight with NO left vertical bar.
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
            .background(MusikColors.SurfacePanel)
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
                .padding(horizontal = 8.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceAround,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            tabs.forEach { tab ->
            val selected = tab.id == selectedId
            val scale by animateFloatAsState(
                targetValue = if (selected) 1.12f else 0.94f,
                animationSpec = spring(dampingRatio = 0.72f, stiffness = Spring.StiffnessMediumLow),
                label = "navScale",
            )
            val alpha by animateFloatAsState(
                targetValue = if (selected) 1f else 0.60f,
                animationSpec = tween(200),
                label = "navAlpha",
            )
            val iconSize by animateDpAsState(
                targetValue = if (selected) 24.dp else 20.dp,
                animationSpec = tween(220, easing = FastOutSlowInEasing),
                label = "navIconSize",
            )
            val pillBg by animateColorAsState(
                targetValue = if (selected) accent.copy(alpha = 0.18f) else Color.Transparent,
                animationSpec = tween(200),
                label = "navBg",
            )

            Box(
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 3.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .background(pillBg)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        onClick = { onSelect(tab.id) },
                    )
                    .padding(vertical = 7.dp),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    modifier = Modifier
                        .graphicsLayer {
                            scaleX = scale
                            scaleY = scale
                        }
                        .alpha(alpha),
                ) {
                    Box {
                        Icon(
                            imageVector = tab.icon,
                            contentDescription = tab.label,
                            tint = if (selected) accent else MusikColors.Text2,
                            modifier = Modifier.size(iconSize),
                        )
                        if (tab.badgeDot) {
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .align(Alignment.TopEnd)
                                    .clip(CircleShape)
                                    .background(MusikColors.Green),
                            )
                        }
                    }
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = tab.label,
                        fontSize = if (selected) 11.5.sp else 10.5.sp,
                        fontWeight = if (selected) FontWeight.ExtraBold else FontWeight.Medium,
                        color = if (selected) MusikColors.Text1 else MusikColors.Text2,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        }
    }
}

/**
 * Floating Apple-style Mini-Player pill sitting cleanly above the Bottom Nav Bar.
 * Supports smooth horizontal swipe gestures: swipe left -> next track, swipe right -> previous track.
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

    val shiftRatio = (abs(dragOffsetPx.value) / thresholdPx).coerceIn(0f, 1f)
    val swipingLeft = dragOffsetPx.value < -6f
    val swipingRight = dragOffsetPx.value > 6f

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(MusikColors.SurfaceGlass.copy(alpha = 0.96f))
            .border(1.dp, MusikColors.StrokeStrong, RoundedCornerShape(16.dp))
            .pointerInput(track.id) {
                var crossedThreshold = false
                detectHorizontalDragGestures(
                    onDragStart = { crossedThreshold = false },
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
                                    dampingRatio = 0.72f,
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
                                    dampingRatio = 0.76f,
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
                        if (nowCrossed && !crossedThreshold) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                        crossedThreshold = nowCrossed
                        scope.launch { dragOffsetPx.snapTo(nextVal) }
                    },
                )
            }
            .clickable(onClick = onOpenNowPlaying),
    ) {
        Box(modifier = Modifier.fillMaxWidth()) {
            // Subtle directional skip cue peeking behind the sliding track info
            if (swipingRight) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterStart)
                        .padding(start = 16.dp)
                        .alpha(shiftRatio),
                ) {
                    Icon(
                        imageVector = MusikIcons.Previous,
                        contentDescription = stringResource(R.string.previous),
                        tint = if (shiftRatio >= 0.99f) accent else MusikColors.Text2,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
            if (swipingLeft) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterEnd)
                        .padding(end = 94.dp)
                        .alpha(shiftRatio),
                ) {
                    Icon(
                        imageVector = MusikIcons.Next,
                        contentDescription = stringResource(R.string.next),
                        tint = if (shiftRatio >= 0.99f) accent else MusikColors.Text2,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .graphicsLayer {
                            translationX = (dragOffsetPx.value * 0.65f).coerceIn(-maxShiftPx, maxShiftPx)
                            alpha = 1f - shiftRatio * 0.25f
                        },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    MusikArtwork(
                        url = track.sizedThumb(112),
                        contentDescription = track.title,
                        decodePx = 112,
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier.size(44.dp),
                    )
                    Spacer(Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = track.title,
                            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Bold),
                            color = MusikColors.Text1,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = artistLabel(track),
                            style = MaterialTheme.typography.labelSmall,
                            color = MusikColors.Text2,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                IconButton(onClick = onTogglePlay, modifier = Modifier.size(40.dp)) {
                    if (isLoading) {
                        CircularProgressIndicator(
                            color = accent,
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(20.dp),
                        )
                    } else {
                        Icon(
                            imageVector = if (isPlaying) MusikIcons.Pause else MusikIcons.Play,
                            contentDescription = stringResource(if (isPlaying) R.string.pause else R.string.play),
                            tint = MusikColors.Text1,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                }
                IconButton(onClick = onNext, modifier = Modifier.size(38.dp)) {
                    Icon(
                        imageVector = MusikIcons.Next,
                        contentDescription = stringResource(R.string.next),
                        tint = MusikColors.Text2,
                        modifier = Modifier.size(20.dp),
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

/** Isolated leaf composable collecting `positionMsFlow` so the mini-player card never recomposes on ticks. */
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
            .height(2.5.dp)
            .background(MusikColors.Surface2),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth(progress)
                .height(2.5.dp)
                .background(accent),
        )
    }
}

/**
 * MP3 / iPod telescopic synchronized karaoke lyrics list:
 * - Active line smoothly magnifies (28sp ExtraBold) with a soft rounded accent glow (NO left bar)
 * - Adjacent lines bridge the scale (19sp SemiBold)
 * - Distant & already-sung lines recede softly (16sp Medium)
 * - Smooth animated scroll centering on the active line + tap any line to seek.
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
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        itemsIndexed(lines, key = { idx, line -> "$idx-${line.startMs}" }) { idx, line ->
            val isActive = activeIndex >= 0 && idx == activeIndex
            val isPast = activeIndex >= 0 && idx < activeIndex
            val dist = if (activeIndex < 0) 1 else abs(idx - activeIndex) + if (isPast) 1 else 0

            val fontSizeSp by animateFloatAsState(
                targetValue = when {
                    isActive -> 27.5f
                    dist == 1 -> 19.5f
                    else -> 16f
                },
                animationSpec = tween(250, easing = FastOutSlowInEasing),
                label = "lyricSize",
            )
            val textAlpha by animateFloatAsState(
                targetValue = when {
                    isActive -> 1f
                    activeIndex < 0 -> 0.72f
                    isPast -> if (dist <= 2) 0.45f else 0.28f
                    dist == 1 -> 0.78f
                    dist == 2 -> 0.56f
                    else -> 0.36f
                },
                animationSpec = tween(240),
                label = "lyricAlpha",
            )
            val vertPad by animateDpAsState(
                targetValue = if (isActive) 13.dp else 6.dp,
                animationSpec = tween(240, easing = FastOutSlowInEasing),
                label = "lyricPad",
            )
            val labelText = if (line.text.isBlank() || line.text == "♪") "•  •  •" else line.text

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(
                        if (isActive) {
                            Brush.horizontalGradient(
                                listOf(
                                    accent.copy(alpha = 0.22f),
                                    accent.copy(alpha = 0.06f),
                                ),
                            )
                        } else {
                            Brush.horizontalGradient(listOf(Color.Transparent, Color.Transparent))
                        },
                    )
                    .border(
                        width = if (isActive) 1.dp else 0.dp,
                        color = if (isActive) accent.copy(alpha = 0.36f) else Color.Transparent,
                        shape = RoundedCornerShape(14.dp),
                    )
                    .clickable { onSeekMs(line.startMs) }
                    .padding(horizontal = 14.dp, vertical = vertPad),
            ) {
                Text(
                    text = labelText,
                    fontSize = fontSizeSp.sp,
                    lineHeight = (fontSizeSp * 1.24f).sp,
                    fontWeight = when {
                        isActive -> FontWeight.ExtraBold
                        dist == 1 -> FontWeight.SemiBold
                        else -> FontWeight.Medium
                    },
                    letterSpacing = if (isActive) (-0.55).sp else (-0.15).sp,
                    color = MusikColors.Text1.copy(alpha = textAlpha),
                )
            }
        }
    }
}
