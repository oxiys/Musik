package com.musik.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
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
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.R
import com.musik.app.data.RepeatMode
import com.musik.app.data.Track
import com.musik.app.data.formatDurationMs
import com.musik.app.playback.LocalPlaybackState
import com.musik.app.ui.components.Mp3SyncedLyricsList
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.TrackRowItem
import com.musik.app.ui.components.artistLabel
import com.musik.app.ui.components.slowMarquee
import com.musik.app.ui.theme.MusikColors

@Composable
fun NowPlayingSheet(
    playback: LocalPlaybackState,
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
    onRetryLyrics: () -> Unit = {},
    onHandoffToPc: () -> Unit,
) {
    val track = playback.currentTrack ?: return
    val accent = MaterialTheme.colorScheme.primary
    var mode by remember { mutableIntStateOf(0) } // 0 = Cover, 1 = Testi, 2 = Coda
    var dragging by remember { mutableStateOf(false) }
    var dragFraction by remember { mutableFloatStateOf(0f) }

    val dur = playback.durMs.coerceAtLeast(1L)
    val sliderVal = if (dragging) dragFraction else (playback.posMs.toFloat() / dur.toFloat()).coerceIn(0f, 1f)
    val displayPosMs = if (dragging) (dragFraction * dur).toLong() else playback.posMs
    val isLiked = track.id in likedIds

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MusikColors.BgBase)
            .background(
                Brush.verticalGradient(
                    listOf(
                        accent.copy(alpha = 0.24f),
                        MusikColors.BgBase,
                        MusikColors.BgBase,
                    ),
                ),
            )
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = {},
            )
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // Top Header: Close chevron + Segmented mode pills (Brano / Testi / Coda)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onClose) {
                Icon(MusikIcons.ChevronDown, contentDescription = stringResource(R.string.close), tint = MusikColors.Text1)
            }
            Spacer(Modifier.weight(1f))
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(999.dp))
                    .background(MusikColors.Surface1)
                    .border(1.dp, MusikColors.Stroke, RoundedCornerShape(999.dp))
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
                            .clip(RoundedCornerShape(999.dp))
                            .background(if (selected) accent else Color.Transparent)
                            .clickable { mode = idx }
                            .padding(horizontal = 14.dp, vertical = 6.dp),
                    ) {
                        Text(
                            text = label,
                            fontSize = 12.sp,
                            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                            color = if (selected) Color.White else MusikColors.Text2,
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
                    tint = if (pcConnected) MusikColors.Green else MusikColors.Text3,
                    modifier = Modifier.size(20.dp),
                )
            }
        }

        // Main Stage (Cover / Synced Lyrics / Queue)
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
        ) {
            when (mode) {
                0 -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(horizontal = 28.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        MusikArtwork(
                            url = track.sizedThumb(400),
                            contentDescription = track.title,
                            decodePx = 400,
                            shape = RoundedCornerShape(22.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .aspectRatio(1f),
                        )
                        Spacer(Modifier.height(22.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = track.title,
                                    style = MaterialTheme.typography.headlineMedium.copy(
                                        fontWeight = FontWeight.ExtraBold,
                                    ),
                                    color = MusikColors.Text1,
                                    maxLines = 1,
                                    modifier = Modifier.slowMarquee(),
                                )
                                Spacer(Modifier.height(2.dp))
                                Text(
                                    text = artistLabel(track),
                                    style = MaterialTheme.typography.titleMedium,
                                    color = MusikColors.Text2,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            val trackDownloaded = track.id in downloadedIds
                            val trackDownloading = track.id in downloadingIds
                            IconButton(onClick = { onToggleDownload(track) }) {
                                if (trackDownloading) {
                                    CircularProgressIndicator(
                                        color = accent,
                                        strokeWidth = 2.dp,
                                        modifier = Modifier.size(20.dp),
                                    )
                                } else {
                                    Icon(
                                        imageVector = if (trackDownloaded) MusikIcons.Check else MusikIcons.Download,
                                        contentDescription = stringResource(
                                            if (trackDownloaded) R.string.downloaded else R.string.download,
                                        ),
                                        tint = if (trackDownloaded) MusikColors.Green else MusikColors.Text2,
                                        modifier = Modifier.size(22.dp),
                                    )
                                }
                            }
                            IconButton(onClick = { onToggleLike(track) }) {
                                Icon(
                                    imageVector = if (isLiked) MusikIcons.HeartFilled else MusikIcons.HeartOutline,
                                    contentDescription = stringResource(R.string.like),
                                    tint = if (isLiked) accent else MusikColors.Text2,
                                    modifier = Modifier.size(24.dp),
                                )
                            }
                        }

                        if (playback.codecBadge.isNotBlank() || pcConnected) {
                            Spacer(Modifier.height(10.dp))
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                if (playback.codecBadge.isNotBlank()) {
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(MusikColors.Surface1)
                                            .padding(horizontal = 8.dp, vertical = 4.dp),
                                    ) {
                                        Text(
                                            text = playback.codecBadge,
                                            fontSize = 11.sp,
                                            fontWeight = FontWeight.Bold,
                                            color = MusikColors.Text2,
                                        )
                                    }
                                }
                                if (pcConnected) {
                                    Row(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(999.dp))
                                            .background(MusikColors.Green.copy(alpha = 0.16f))
                                            .border(1.dp, MusikColors.Green.copy(alpha = 0.4f), RoundedCornerShape(999.dp))
                                            .clickable(onClick = onHandoffToPc)
                                            .padding(horizontal = 10.dp, vertical = 4.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Icon(
                                            MusikIcons.Connect,
                                            contentDescription = null,
                                            tint = MusikColors.Green,
                                            modifier = Modifier.size(13.dp),
                                        )
                                        Spacer(Modifier.width(5.dp))
                                        Text(
                                            text = stringResource(R.string.send_to_pc, pcDeviceName),
                                            fontSize = 11.sp,
                                            fontWeight = FontWeight.Bold,
                                            color = MusikColors.Green,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
                1 -> {
                    Column(modifier = Modifier.fillMaxSize()) {
                        // Sync offset calibration bar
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
                                    color = MusikColors.Text3,
                                )
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    OffsetChip("-100ms") { onAdjustLyricsOffset(-100) }
                                    Text(
                                        text = "${playback.lyricsOffsetMs}ms",
                                        fontSize = 11.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        color = MusikColors.Text2,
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
                                    color = accent,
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
                                    color = MusikColors.Text2,
                                    style = MaterialTheme.typography.bodyMedium,
                                )
                                Spacer(Modifier.height(14.dp))
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(999.dp))
                                        .background(MusikColors.Surface1)
                                        .border(1.dp, MusikColors.Stroke, RoundedCornerShape(999.dp))
                                        .clickable(onClick = onRetryLyrics)
                                        .padding(horizontal = 18.dp, vertical = 8.dp),
                                ) {
                                    Text(
                                        text = stringResource(R.string.retry),
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        color = MusikColors.Text1,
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
                            Text(
                                text = stringResource(R.string.in_queue_count, playback.queue.size),
                                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                                color = MusikColors.Text1,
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
                            )
                        }
                    }
                }
            }
        }

        // Bottom Transport Dock (always visible across Cover, Lyrics, and Queue)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 24.dp, vertical = 12.dp),
        ) {
            playback.error?.let { err ->
                Text(
                    text = err,
                    color = MusikColors.Danger,
                    fontSize = 12.sp,
                    maxLines = 2,
                    modifier = Modifier.padding(bottom = 6.dp),
                )
            }

            Slider(
                value = sliderVal,
                onValueChange = {
                    dragging = true
                    dragFraction = it
                },
                onValueChangeFinished = {
                    dragging = false
                    onSeekMs((dragFraction * dur).toLong())
                },
                colors = SliderDefaults.colors(
                    thumbColor = Color.White,
                    activeTrackColor = Color.White,
                    inactiveTrackColor = MusikColors.Surface2,
                ),
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(formatDurationMs(displayPosMs), fontSize = 11.5.sp, color = MusikColors.Text3)
                Text("-${formatDurationMs((dur - displayPosMs).coerceAtLeast(0L))}", fontSize = 11.5.sp, color = MusikColors.Text3)
            }

            Spacer(Modifier.height(10.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = onToggleShuffle) {
                    Icon(
                        imageVector = MusikIcons.Shuffle,
                        contentDescription = stringResource(R.string.shuffle),
                        tint = if (playback.shuffle) accent else MusikColors.Text2,
                        modifier = Modifier.size(22.dp),
                    )
                }
                IconButton(onClick = onPrev, modifier = Modifier.size(52.dp)) {
                    Icon(
                        imageVector = MusikIcons.Previous,
                        contentDescription = stringResource(R.string.previous),
                        tint = MusikColors.Text1,
                        modifier = Modifier.size(30.dp),
                    )
                }
                Box(
                    modifier = Modifier
                        .size(66.dp)
                        .clip(CircleShape)
                        .background(Color.White)
                        .clickable(onClick = onTogglePlay),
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
                            modifier = Modifier.size(30.dp),
                        )
                    }
                }
                IconButton(onClick = onNext, modifier = Modifier.size(52.dp)) {
                    Icon(
                        imageVector = MusikIcons.Next,
                        contentDescription = stringResource(R.string.next),
                        tint = MusikColors.Text1,
                        modifier = Modifier.size(30.dp),
                    )
                }
                Box(contentAlignment = Alignment.Center) {
                    IconButton(onClick = onCycleRepeat) {
                        Icon(
                            imageVector = MusikIcons.Repeat,
                            contentDescription = stringResource(R.string.repeat),
                            tint = if (playback.repeat != RepeatMode.OFF) accent else MusikColors.Text2,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                    if (playback.repeat == RepeatMode.ONE) {
                        Text(
                            text = "1",
                            fontSize = 9.sp,
                            fontWeight = FontWeight.ExtraBold,
                            color = accent,
                            modifier = Modifier.align(Alignment.TopEnd).padding(top = 6.dp, end = 6.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun OffsetChip(label: String, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .background(MusikColors.Surface1)
            .border(1.dp, MusikColors.Stroke, RoundedCornerShape(999.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 4.dp),
    ) {
        Text(label, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = MusikColors.Text2)
    }
}
