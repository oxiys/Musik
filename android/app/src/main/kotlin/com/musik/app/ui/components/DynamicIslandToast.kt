package com.musik.app.ui.components

import androidx.compose.ui.res.stringResource
import com.musik.app.R

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredHeight
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.data.Track
import com.musik.app.ui.theme.MusikColors
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.sin

private val IslandWidthSpring = CubicBezierEasing(0.34f, 1.18f, 0.4f, 1.0f)
private val IslandHeightSpring = CubicBezierEasing(0.34f, 1.14f, 0.4f, 1.0f)
private val IslandRadiusEase = CubicBezierEasing(0.25f, 1.0f, 0.5f, 1.0f)

/**
 * In-app Dynamic Island triggered ONLY on track swap (`swapSeq` increments).
 * Mirrors the Windows `mini-player.slint` Stage 1 peek animation (460ms overshoot spring,
 * pure OLED liquid-glass surface, diagonal accent sheen, fixed-size clipped interior so text
 * never wraps during morph) and then collapses & disappears completely after ~2.8s.
 */
@Composable
fun DynamicIslandToast(
    track: Track?,
    swapSeq: Long,
    isPlaying: Boolean,
    isLoading: Boolean,
    onOpenNowPlaying: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var mounted by remember { mutableStateOf(false) }
    var shownTrack by remember { mutableStateOf<Track?>(null) }

    val widthProgress = remember { Animatable(0f) }
    val heightProgress = remember { Animatable(0f) }
    val radiusProgress = remember { Animatable(0f) }
    val pillAlpha = remember { Animatable(0f) }
    val contentAlpha = remember { Animatable(0f) }

    LaunchedEffect(swapSeq) {
        if (swapSeq <= 0L || track == null) return@LaunchedEffect
        val wasAlreadyOpen = mounted && widthProgress.value > 0.7f
        shownTrack = track
        mounted = true

        if (wasAlreadyOpen) {
            // Smooth bounce on consecutive track skip while island is already open
            contentAlpha.snapTo(0.45f)
            launch { contentAlpha.animateTo(1f, tween(160)) }
            launch {
                widthProgress.animateTo(1.03f, tween(110, easing = FastOutSlowInEasing))
                widthProgress.animateTo(1f, tween(200, easing = IslandRadiusEase))
            }
        } else {
            widthProgress.snapTo(0f)
            heightProgress.snapTo(0f)
            radiusProgress.snapTo(0f)
            pillAlpha.snapTo(0f)
            contentAlpha.snapTo(0f)

            val wJob = launch { widthProgress.animateTo(1f, tween(460, easing = IslandWidthSpring)) }
            val hJob = launch { heightProgress.animateTo(1f, tween(460, easing = IslandHeightSpring)) }
            val rJob = launch { radiusProgress.animateTo(1f, tween(460, easing = IslandRadiusEase)) }
            val aJob = launch { pillAlpha.animateTo(1f, tween(130, easing = LinearEasing)) }
            val cJob = launch {
                delay(185L)
                contentAlpha.animateTo(1f, tween(180, easing = FastOutSlowInEasing))
            }
            wJob.join()
            hJob.join()
            rJob.join()
            aJob.join()
            cJob.join()
        }

        // Hold peek (matches Windows `toast-timer: 2600ms`)
        delay(2750L)

        // Fast content fade-out (matches Windows 60–70ms exit)
        contentAlpha.animateTo(0f, tween(70, easing = LinearEasing))

        // Collapse smoothly and disappear completely (never remains compressed!)
        val cw = launch { widthProgress.animateTo(0f, tween(320, easing = FastOutSlowInEasing)) }
        val ch = launch { heightProgress.animateTo(0f, tween(320, easing = FastOutSlowInEasing)) }
        val cr = launch { radiusProgress.animateTo(0f, tween(320, easing = FastOutSlowInEasing)) }
        val ca = launch {
            delay(170L)
            pillAlpha.animateTo(0f, tween(150, easing = LinearEasing))
        }
        cw.join()
        ch.join()
        cr.join()
        ca.join()
        mounted = false
    }

    val activeTrack = shownTrack
    if (!mounted || activeTrack == null) return

    val accent = MaterialTheme.colorScheme.primary

    BoxWithConstraints(
        modifier = modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .padding(top = 6.dp),
        contentAlignment = Alignment.TopCenter,
    ) {
        val targetW = minOf(348.dp, maxWidth - 20.dp)
        val targetH = 68.dp
        val collapsedW = 38.dp
        val collapsedH = 30.dp

        val wp = widthProgress.value.coerceIn(0f, 1.07f)
        val hp = heightProgress.value.coerceIn(0f, 1.05f)
        val rp = radiusProgress.value.coerceIn(0f, 1f)

        val currentW = (collapsedW + (targetW - collapsedW) * wp).coerceAtLeast(collapsedW)
        val currentH = (collapsedH + (targetH - collapsedH) * hp).coerceAtLeast(collapsedH)
        val currentR = 15.dp + (34.dp - 15.dp) * rp
        val shape = RoundedCornerShape(currentR)

        Box(
            modifier = Modifier
                .alpha(pillAlpha.value.coerceIn(0f, 1f))
                .shadow(elevation = 16.dp, shape = shape, ambientColor = Color.Black, spotColor = Color.Black)
                .width(currentW)
                .height(currentH)
                .clip(shape)
                .background(
                    Brush.verticalGradient(
                        0f to Color(0xFF16161C),
                        0.55f to Color(0xFF050507),
                        1f to Color.Black,
                    ),
                )
                .background(
                    Brush.linearGradient(
                        0f to accent.copy(alpha = 0.24f * rp),
                        0.72f to Color.Transparent,
                    ),
                )
                .border(1.dp, Color.White.copy(alpha = 0.14f), shape)
                .clickable(onClick = onOpenNowPlaying),
            contentAlignment = Alignment.Center,
        ) {
            // Top glass specular rim highlight (exact Windows `mini-player.slint` line 676)
            Box(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .fillMaxWidth(0.72f)
                    .padding(top = 1.dp)
                    .height(1.dp)
                    .background(
                        Brush.horizontalGradient(
                            0f to Color.Transparent,
                            0.5f to Color.White.copy(alpha = 0.28f),
                            1f to Color.Transparent,
                        ),
                    ),
            )

            // Fixed-size interior clipped by morphing pill (no per-frame relayout / text jump)
            Row(
                modifier = Modifier
                    .requiredWidth(targetW)
                    .requiredHeight(targetH)
                    .alpha(contentAlpha.value.coerceIn(0f, 1f))
                    .padding(start = 11.dp, end = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(46.dp)
                        .clip(CircleShape)
                        .border(1.dp, Color.White.copy(alpha = 0.12f), CircleShape),
                ) {
                    MusikArtwork(
                        url = activeTrack.sizedThumb(140),
                        contentDescription = activeTrack.title,
                        decodePx = 140,
                        shape = CircleShape,
                        modifier = Modifier.size(46.dp),
                    )
                }

                Spacer(Modifier.width(11.dp))

                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.Center,
                ) {
                    Text(
                        text = activeTrack.title,
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = if (isLoading) stringResource(R.string.loading_ellipsis) else artistLabel(activeTrack),
                        fontSize = 11.5.sp,
                        color = Color.White.copy(alpha = 0.62f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                Spacer(Modifier.width(8.dp))

                IslandEqualizerBars(
                    playing = isPlaying,
                    accent = accent,
                    modifier = Modifier.padding(end = 8.dp),
                )

                // White circular Play/Pause pill (matches Windows Stage 1 IslandButton primary)
                Box(
                    modifier = Modifier
                        .size(34.dp)
                        .clip(CircleShape)
                        .background(Color.White)
                        .clickable(onClick = onTogglePlay),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = if (isPlaying) MusikIcons.Pause else MusikIcons.Play,
                        contentDescription = stringResource(if (isPlaying) R.string.pause else R.string.play),
                        tint = MusikColors.BgBase,
                        modifier = Modifier
                            .size(16.dp)
                            .then(if (!isPlaying) Modifier.offset(x = 1.dp) else Modifier),
                    )
                }

                Spacer(Modifier.width(4.dp))

                Box(
                    modifier = Modifier
                        .size(32.dp)
                        .clip(CircleShape)
                        .clickable(onClick = onNext),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = MusikIcons.Next,
                        contentDescription = stringResource(R.string.next),
                        tint = Color.White,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun IslandEqualizerBars(
    playing: Boolean,
    accent: Color,
    modifier: Modifier = Modifier,
) {
    if (!playing) {
        // Music paused / stopped: show a crisp circular Stop badge with zero waveform animation
        Box(
            modifier = modifier
                .size(22.dp)
                .clip(CircleShape)
                .background(Color.White.copy(alpha = 0.14f))
                .border(1.dp, Color.White.copy(alpha = 0.26f), CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(RoundedCornerShape(2.dp))
                    .background(Color.White.copy(alpha = 0.92f)),
            )
        }
        return
    }

    val infinite = rememberInfiniteTransition(label = "islandEq")
    val phase by infinite.animateFloat(
        initialValue = 0f,
        targetValue = (2.0 * Math.PI).toFloat(),
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 1200, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "eqPhase",
    )

    Row(
        modifier = modifier.height(16.dp),
        horizontalArrangement = Arrangement.spacedBy(2.5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for (i in 0 until 4) {
            val wave = 0.5f + 0.5f * sin((phase * (1.0 + i * 0.25) + i * 1.35)).toFloat()
            val barH = (16f * (0.24f + 0.76f * wave)).dp.coerceAtLeast(3.dp)
            Box(
                modifier = Modifier
                    .width(3.dp)
                    .height(barH)
                    .clip(RoundedCornerShape(2.dp))
                    .background(accent),
            )
        }
    }
}
