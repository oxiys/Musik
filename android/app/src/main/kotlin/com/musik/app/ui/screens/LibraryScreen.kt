package com.musik.app.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.musik.app.R
import com.musik.app.data.DownloadedTrack
import com.musik.app.data.Track
import com.musik.app.ui.DetailDestination
import com.musik.app.ui.MusikUiState
import com.musik.app.ui.TrackMenuContext
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.PlaylistCoverArtwork
import com.musik.app.ui.components.SectionHeader
import com.musik.app.ui.components.SwipeToDeleteTrackRow
import com.musik.app.ui.components.TrackRowItem
import com.musik.app.ui.components.pressScale
import com.musik.app.ui.theme.MusikColors
import com.musik.app.ui.theme.MusikRadii
import com.musik.app.ui.theme.TABULAR_NUMS

@Composable
fun LibraryScreen(
    ui: MusikUiState,
    currentTrackId: String?,
    downloads: Map<String, DownloadedTrack> = emptyMap(),
    downloadedIds: Set<String> = emptySet(),
    downloadingIds: Set<String> = emptySet(),
    onPlayTracks: (List<Track>, Int, Boolean) -> Unit,
    onToggleLike: (Track) -> Unit,
    onToggleDownload: (Track) -> Unit = {},
    onCreatePlaylist: (String) -> Unit,
    onDeletePlaylist: (Long) -> Unit,
    onRemoveRecent: (Track) -> Unit,
    onOpenDetail: (DetailDestination) -> Unit,
    onTrackMore: (Track, TrackMenuContext) -> Unit = { _, _ -> },
    bottomPadding: Dp,
) {
    val accent = MaterialTheme.colorScheme.primary
    // 0 = Pure Bento hub, 1 = Favorites, 2 = Most Played, 3 = Recent, 4 = Downloaded
    var subTab by remember { mutableIntStateOf(0) }
    var createDialogOpen by remember { mutableStateOf(false) }
    var newPlaylistName by remember { mutableStateOf("") }
    val downloadedTracks = remember(downloads) {
        downloads.values
            .sortedByDescending { it.downloadedAtMs }
            .map { it.track }
    }

    BackHandler(enabled = subTab != 0) {
        subTab = 0
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding(),
    ) {
        if (subTab == 0) {
            Text(
                text = stringResource(R.string.library_title),
                style = MaterialTheme.typography.headlineLarge,
                color = MusikColors.Text1,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
            )
        } else {
            val subTitle = when (subTab) {
                1 -> stringResource(R.string.favorites_title)
                2 -> stringResource(R.string.most_played_title)
                3 -> stringResource(R.string.recent_title)
                else -> stringResource(R.string.downloaded)
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = { subTab = 0 }) {
                    Icon(
                        imageVector = MusikIcons.Back,
                        contentDescription = stringResource(R.string.back),
                        tint = MusikColors.Text1,
                    )
                }
                Spacer(Modifier.width(4.dp))
                Text(
                    text = subTitle,
                    style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.ExtraBold),
                    color = MusikColors.Text1,
                )
            }
        }

        when (subTab) {
            0 -> {
                val favoriteCovers = remember(ui.likedTracks) {
                    ui.likedTracks.take(3).map { it.sizedThumb(140) }.filter { it.isNotBlank() }
                }
                val mostPlayedCovers = remember(ui.mostPlayedTracks) {
                    ui.mostPlayedTracks.take(3).map { it.sizedThumb(112) }.filter { it.isNotBlank() }
                }
                val recentCovers = remember(ui.recentTracks) {
                    ui.recentTracks.take(3).map { it.sizedThumb(112) }.filter { it.isNotBlank() }
                }
                val downloadedCovers = remember(downloadedTracks) {
                    downloadedTracks.take(3).map { it.sizedThumb(112) }.filter { it.isNotBlank() }
                }

                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(top = 2.dp, bottom = bottomPadding + 16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    // Featured Hero Card: Preferiti with subtle analytical accent glow (zero blur framebuffer)
                    item {
                        val heroInteraction = remember { MutableInteractionSource() }
                        val heroShape = RoundedCornerShape(20.dp)
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp)
                                .height(116.dp)
                                .pressScale(heroInteraction, 0.98f)
                                .clip(heroShape)
                                .background(MusikColors.SurfacePanel)
                                .drawWithCache {
                                    val glow = Brush.radialGradient(
                                        colors = listOf(
                                            accent.copy(alpha = 0.24f),
                                            accent.copy(alpha = 0.06f),
                                            Color.Transparent,
                                        ),
                                        center = Offset(size.width * 0.88f, size.height * 0.50f),
                                        radius = size.width * 0.72f,
                                    )
                                    onDrawBehind { drawRect(glow) }
                                }
                                .border(0.5.dp, MusikColors.AccentBorder, heroShape)
                                .clickable(
                                    interactionSource = heroInteraction,
                                    indication = null,
                                    onClick = { subTab = 1 },
                                )
                                .padding(horizontal = 20.dp, vertical = 16.dp),
                        ) {
                            Column(modifier = Modifier.align(Alignment.CenterStart)) {
                                Text(
                                    text = stringResource(R.string.favorites_title),
                                    style = MaterialTheme.typography.headlineSmall,
                                    color = MusikColors.Text1,
                                )
                                Spacer(Modifier.height(6.dp))
                                Box(
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(accent.copy(alpha = 0.16f))
                                        .padding(horizontal = 10.dp, vertical = 3.dp),
                                ) {
                                    Text(
                                        text = stringResource(R.string.songs_count, ui.likedTracks.size),
                                        style = MaterialTheme.typography.labelSmall.copy(
                                            fontWeight = FontWeight.Bold,
                                            fontFeatureSettings = TABULAR_NUMS,
                                        ),
                                        color = accent,
                                    )
                                }
                            }
                            FannedArtworkStack(
                                urls = favoriteCovers,
                                coverSize = 64.dp,
                                emptyIcon = MusikIcons.HeartFilled,
                                modifier = Modifier.align(Alignment.CenterEnd),
                            )
                        }
                    }

                    // 2x2 Bento Grid
                    item {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            LibraryBentoTile(
                                title = stringResource(R.string.most_played_title),
                                subtitle = stringResource(R.string.songs_count, ui.mostPlayedTracks.size),
                                coverUrls = mostPlayedCovers,
                                emptyIcon = MusikIcons.Library,
                                onClick = { subTab = 2 },
                                modifier = Modifier.weight(1f),
                            )
                            LibraryBentoTile(
                                title = stringResource(R.string.recent_title),
                                subtitle = stringResource(R.string.songs_count, ui.recentTracks.size),
                                coverUrls = recentCovers,
                                emptyIcon = MusikIcons.Radio,
                                onClick = { subTab = 3 },
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }

                    item {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            LibraryBentoTile(
                                title = stringResource(R.string.new_playlist_tile),
                                subtitle = stringResource(R.string.playlists_count, ui.localPlaylists.size),
                                coverUrls = emptyList(),
                                emptyIcon = MusikIcons.Add,
                                accentEmptyIcon = true,
                                onClick = { createDialogOpen = true },
                                modifier = Modifier.weight(1f),
                            )
                            LibraryBentoTile(
                                title = stringResource(R.string.downloaded),
                                subtitle = stringResource(R.string.songs_count, downloadedTracks.size),
                                coverUrls = downloadedCovers,
                                emptyIcon = MusikIcons.Download,
                                onClick = { subTab = 4 },
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }

                    // Local playlists list underneath Bento grid (clean borderless rows)
                    item {
                        SectionHeader(
                            title = stringResource(R.string.your_playlists_title),
                            modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 2.dp),
                        )
                    }

                    if (ui.localPlaylists.isEmpty()) {
                        item {
                            Text(
                                text = stringResource(R.string.empty_playlists_hint),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MusikColors.Text3,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                            )
                        }
                    } else {
                        items(ui.localPlaylists, key = { it.id }) { pl ->
                            val covers = ui.localPlaylistCovers[pl.id].orEmpty()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 8.dp)
                                    .clip(RoundedCornerShape(MusikRadii.md))
                                    .clickable { onOpenDetail(DetailDestination.LocalPlaylistDest(pl.id)) }
                                    .padding(start = 8.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                PlaylistCoverArtwork(
                                    coverUrls = covers,
                                    contentDescription = pl.name,
                                    size = 54.dp,
                                    cornerRadius = MusikRadii.sm,
                                )
                                Spacer(Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = pl.name,
                                        style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                                        color = MusikColors.Text1,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Spacer(Modifier.height(2.dp))
                                    Text(
                                        text = stringResource(R.string.songs_count, pl.trackCount),
                                        style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = TABULAR_NUMS),
                                        color = MusikColors.Text2,
                                    )
                                }
                                IconButton(onClick = { onDeletePlaylist(pl.id) }) {
                                    Icon(
                                        imageVector = MusikIcons.Trash,
                                        contentDescription = stringResource(R.string.delete),
                                        tint = MusikColors.Text3,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }

            1 -> {
                if (ui.likedTracks.isEmpty()) {
                    CenterMessage(stringResource(R.string.empty_favorites))
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(bottom = bottomPadding + 16.dp),
                    ) {
                        item {
                            PlayShuffleRow(
                                onPlay = { onPlayTracks(ui.likedTracks, 0, false) },
                                onShuffle = { onPlayTracks(ui.likedTracks, 0, true) },
                            )
                        }
                        itemsIndexed(ui.likedTracks, key = { _, t -> t.id }) { idx, tr ->
                            TrackRowItem(
                                track = tr,
                                isPlaying = tr.id == currentTrackId,
                                isLiked = true,
                                onPlay = { onPlayTracks(ui.likedTracks, idx, false) },
                                onToggleLike = { onToggleLike(tr) },
                                isDownloaded = tr.id in downloadedIds,
                                isDownloading = tr.id in downloadingIds,
                                onToggleDownload = { onToggleDownload(tr) },
                                onMore = { onTrackMore(tr, TrackMenuContext.GENERAL) },
                                modifier = Modifier.padding(horizontal = 8.dp),
                            )
                        }
                    }
                }
            }

            2 -> {
                if (ui.mostPlayedTracks.isEmpty()) {
                    CenterMessage(stringResource(R.string.empty_most_played))
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(bottom = bottomPadding + 16.dp),
                    ) {
                        item {
                            PlayShuffleRow(
                                onPlay = { onPlayTracks(ui.mostPlayedTracks, 0, false) },
                                onShuffle = { onPlayTracks(ui.mostPlayedTracks, 0, true) },
                            )
                        }
                        itemsIndexed(ui.mostPlayedTracks, key = { _, t -> "most-${t.id}" }) { idx, tr ->
                            TrackRowItem(
                                track = tr,
                                isPlaying = tr.id == currentTrackId,
                                isLiked = tr.id in ui.likedIds,
                                onPlay = { onPlayTracks(ui.mostPlayedTracks, idx, false) },
                                onToggleLike = { onToggleLike(tr) },
                                isDownloaded = tr.id in downloadedIds,
                                isDownloading = tr.id in downloadingIds,
                                onToggleDownload = { onToggleDownload(tr) },
                                onMore = { onTrackMore(tr, TrackMenuContext.GENERAL) },
                                modifier = Modifier.padding(horizontal = 8.dp),
                            )
                        }
                    }
                }
            }

            3 -> {
                if (ui.recentTracks.isEmpty()) {
                    CenterMessage(stringResource(R.string.empty_recent))
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(bottom = bottomPadding + 16.dp),
                    ) {
                        itemsIndexed(ui.recentTracks, key = { _, t -> "lib-recent-${t.id}" }) { idx, tr ->
                            SwipeToDeleteTrackRow(
                                track = tr,
                                isPlaying = tr.id == currentTrackId,
                                isLiked = tr.id in ui.likedIds,
                                onPlay = { onPlayTracks(ui.recentTracks, idx, false) },
                                onToggleLike = { onToggleLike(tr) },
                                onRemove = { onRemoveRecent(tr) },
                                isDownloaded = tr.id in downloadedIds,
                                isDownloading = tr.id in downloadingIds,
                                onToggleDownload = { onToggleDownload(tr) },
                                onMore = { onTrackMore(tr, TrackMenuContext.RECENT) },
                                modifier = Modifier
                                    .animateItem()
                                    .padding(horizontal = 8.dp),
                            )
                        }
                    }
                }
            }

            else -> {
                if (downloadedTracks.isEmpty()) {
                    CenterMessage(stringResource(R.string.empty_downloaded))
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(bottom = bottomPadding + 16.dp),
                    ) {
                        item {
                            PlayShuffleRow(
                                onPlay = { onPlayTracks(downloadedTracks, 0, false) },
                                onShuffle = { onPlayTracks(downloadedTracks, 0, true) },
                            )
                        }
                        itemsIndexed(downloadedTracks, key = { _, t -> "dl-${t.id}" }) { idx, tr ->
                            TrackRowItem(
                                track = tr,
                                isPlaying = tr.id == currentTrackId,
                                isLiked = tr.id in ui.likedIds,
                                onPlay = { onPlayTracks(downloadedTracks, idx, false) },
                                onToggleLike = { onToggleLike(tr) },
                                isDownloaded = true,
                                isDownloading = tr.id in downloadingIds,
                                onToggleDownload = { onToggleDownload(tr) },
                                onMore = { onTrackMore(tr, TrackMenuContext.GENERAL) },
                                modifier = Modifier.padding(horizontal = 8.dp),
                            )
                        }
                    }
                }
            }
        }
    }

    if (createDialogOpen) {
        AlertDialog(
            onDismissRequest = { createDialogOpen = false },
            containerColor = MusikColors.SurfaceRaised,
            title = { Text(stringResource(R.string.new_playlist_dialog_title), color = MusikColors.Text1, fontWeight = FontWeight.Bold) },
            text = {
                OutlinedTextField(
                    value = newPlaylistName,
                    onValueChange = { newPlaylistName = it },
                    placeholder = { Text(stringResource(R.string.new_playlist_hint), color = MusikColors.Text3) },
                    singleLine = true,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        if (newPlaylistName.isNotBlank()) {
                            onCreatePlaylist(newPlaylistName.trim())
                            newPlaylistName = ""
                            createDialogOpen = false
                        }
                    },
                ) {
                    Text(stringResource(R.string.create), color = accent, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { createDialogOpen = false }) {
                    Text(stringResource(R.string.cancel), color = MusikColors.Text2)
                }
            },
        )
    }
}

@Composable
private fun LibraryBentoTile(
    title: String,
    subtitle: String,
    coverUrls: List<String>,
    emptyIcon: ImageVector,
    dashedPlaceholder: Boolean = false,
    accentEmptyIcon: Boolean = false,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val interaction = remember { MutableInteractionSource() }
    val shape = RoundedCornerShape(18.dp)
    Box(
        modifier = modifier
            .height(118.dp)
            .pressScale(interaction, 0.965f)
            .clip(shape)
            .background(MusikColors.SurfacePanel)
            .border(0.5.dp, MusikColors.Stroke, shape)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .padding(14.dp),
    ) {
        FannedArtworkStack(
            urls = coverUrls,
            coverSize = 38.dp,
            emptyIcon = emptyIcon,
            dashedPlaceholder = dashedPlaceholder,
            accentEmptyIcon = accentEmptyIcon,
            modifier = Modifier.align(Alignment.TopEnd),
        )
        Column(modifier = Modifier.align(Alignment.BottomStart)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                color = MusikColors.Text1,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(1.dp))
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = TABULAR_NUMS),
                color = MusikColors.Text2,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun FannedArtworkStack(
    urls: List<String>,
    coverSize: Dp,
    emptyIcon: ImageVector,
    dashedPlaceholder: Boolean = false,
    accentEmptyIcon: Boolean = false,
    modifier: Modifier = Modifier,
) {
    if (urls.isEmpty()) {
        if (dashedPlaceholder) {
            Canvas(modifier = modifier.size(width = coverSize * 1.45f, height = coverSize)) {
                val r = size.height / 2f
                val stroke = Stroke(
                    width = 1.5.dp.toPx(),
                    pathEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 6f), 0f),
                )
                drawCircle(
                    color = Color.White.copy(alpha = 0.28f),
                    radius = r - 2f,
                    center = Offset(r, r),
                    style = stroke,
                )
                drawCircle(
                    color = Color.White.copy(alpha = 0.28f),
                    radius = r - 2f,
                    center = Offset(size.width - r, r),
                    style = stroke,
                )
            }
        } else {
            val accent = MaterialTheme.colorScheme.primary
            Box(
                modifier = modifier
                    .size(coverSize)
                    .clip(if (accentEmptyIcon) CircleShape else RoundedCornerShape(MusikRadii.sm))
                    .background(if (accentEmptyIcon) MusikColors.AccentSoft else MusikColors.Surface1),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = emptyIcon,
                    contentDescription = null,
                    tint = if (accentEmptyIcon) accent else MusikColors.Text3,
                    modifier = Modifier.size(coverSize * 0.48f),
                )
            }
        }
        return
    }

    val shown = urls.take(3)
    val count = shown.size
    val totalW = coverSize + coverSize * (0.36f * (count - 1).coerceAtLeast(0))
    Box(
        modifier = modifier.width(totalW).height(coverSize + 6.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        shown.forEachIndexed { idx, url ->
            val rotationDeg = when (count) {
                1 -> 0f
                2 -> if (idx == 0) -6f else 5f
                else -> (idx - 1) * 7f
            }
            val xOff = coverSize * (0.34f * idx)
            MusikArtwork(
                url = url,
                contentDescription = null,
                decodePx = 140,
                shape = RoundedCornerShape(MusikRadii.xs),
                modifier = Modifier
                    .zIndex((idx + 1).toFloat())
                    .offset(x = xOff)
                    .size(coverSize)
                    .graphicsLayer(rotationZ = rotationDeg)
                    .border(1.dp, MusikColors.BgBase.copy(alpha = 0.85f), RoundedCornerShape(MusikRadii.xs)),
            )
        }
    }
}

@Composable
fun PlayShuffleRow(onPlay: () -> Unit, onShuffle: () -> Unit) {
    val accent = MaterialTheme.colorScheme.primary
    val playInteraction = remember { MutableInteractionSource() }
    val shuffleInteraction = remember { MutableInteractionSource() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .height(48.dp)
                .pressScale(playInteraction, 0.96f)
                .clip(RoundedCornerShape(14.dp))
                .background(accent)
                .clickable(
                    interactionSource = playInteraction,
                    indication = null,
                    onClick = onPlay,
                ),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                MusikIcons.Play,
                contentDescription = null,
                tint = Color.White,
                modifier = Modifier
                    .size(18.dp)
                    .offset(x = 1.dp),
            )
            Spacer(Modifier.width(7.dp))
            Text(
                stringResource(R.string.play),
                style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                color = Color.White,
            )
        }
        Row(
            modifier = Modifier
                .weight(1f)
                .height(48.dp)
                .pressScale(shuffleInteraction, 0.96f)
                .clip(RoundedCornerShape(14.dp))
                .background(MusikColors.SurfaceRaised)
                .clickable(
                    interactionSource = shuffleInteraction,
                    indication = null,
                    onClick = onShuffle,
                ),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(MusikIcons.Shuffle, contentDescription = null, tint = MusikColors.Text1, modifier = Modifier.size(17.dp))
            Spacer(Modifier.width(7.dp))
            Text(
                stringResource(R.string.shuffle),
                style = MaterialTheme.typography.labelLarge,
                color = MusikColors.Text1,
            )
        }
    }
}
