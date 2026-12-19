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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.musik.app.R
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.Track
import com.musik.app.data.resizeGoogleThumb
import com.musik.app.ui.DetailUiState
import com.musik.app.ui.TrackMenuContext
import com.musik.app.ui.components.MediaCard
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.SectionHeader
import com.musik.app.ui.components.SkeletonTrackRow
import com.musik.app.ui.components.SwipeToDeleteTrackRow
import com.musik.app.ui.components.TrackRowItem
import com.musik.app.ui.theme.MusikColors
import com.musik.app.ui.theme.MusikRadii

@Composable
fun DetailScreen(
    detail: DetailUiState,
    likedIds: Set<String>,
    currentTrackId: String?,
    downloadedIds: Set<String> = emptySet(),
    downloadingIds: Set<String> = emptySet(),
    onBack: () -> Unit,
    onPlayTracks: (List<Track>, Int, Boolean) -> Unit,
    onToggleLike: (Track) -> Unit,
    onToggleDownload: (Track) -> Unit = {},
    onToggleSave: () -> Unit,
    onOpenItem: (ShelfItemUi) -> Unit,
    onRemoveLocalTrack: (Int) -> Unit,
    onTrackMore: (Track, TrackMenuContext, Int?) -> Unit = { _, _, _ -> },
    bottomPadding: Dp,
) {
    val accent = MaterialTheme.colorScheme.primary

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MusikColors.BgBase)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = {},
            )
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(MusikIcons.Back, contentDescription = stringResource(R.string.back), tint = MusikColors.Text1)
            }
            Spacer(Modifier.weight(1f))
            if (detail.album != null || detail.playlist != null) {
                Box(
                    modifier = Modifier
                        .padding(end = 8.dp)
                        .clip(RoundedCornerShape(MusikRadii.pill))
                        .background(if (detail.saved) MusikColors.AccentSoft else MusikColors.SurfaceRaised)
                        .clickable(onClick = onToggleSave)
                        .padding(horizontal = 15.dp, vertical = 7.dp),
                ) {
                    Text(
                        text = stringResource(if (detail.saved) R.string.saved else R.string.save),
                        style = MaterialTheme.typography.labelMedium.copy(
                            fontWeight = FontWeight.Bold,
                        ),
                        color = if (detail.saved) accent else MusikColors.Text1,
                    )
                }
            }
        }

        when {
            detail.loading -> {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(top = 12.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Box(
                        modifier = Modifier
                            .size(204.dp)
                            .clip(RoundedCornerShape(20.dp))
                            .background(MusikColors.SurfaceRaised),
                    )
                    Spacer(Modifier.height(16.dp))
                    Box(
                        modifier = Modifier
                            .width(196.dp)
                            .height(22.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(MusikColors.SurfaceRaised),
                    )
                    Spacer(Modifier.height(8.dp))
                    Box(
                        modifier = Modifier
                            .width(116.dp)
                            .height(14.dp)
                            .clip(RoundedCornerShape(6.dp))
                            .background(MusikColors.Surface1),
                    )
                    Spacer(Modifier.height(24.dp))
                    repeat(5) {
                        SkeletonTrackRow()
                    }
                }
            }
            detail.error != null -> {
                CenterMessage(stringResource(R.string.detail_load_error, detail.error))
            }
            detail.album != null -> {
                val al = detail.album
                CollectionTracksBody(
                    title = al.title,
                    subtitle = listOfNotNull(
                        al.artists.joinToString(", ") { it.name }.takeIf { it.isNotBlank() },
                        al.year?.toString(),
                    ).joinToString(" · "),
                    thumb = resizeGoogleThumb(al.thumb, 320),
                    tracks = al.tracks,
                    likedIds = likedIds,
                    currentTrackId = currentTrackId,
                    downloadedIds = downloadedIds,
                    downloadingIds = downloadingIds,
                    onPlayTracks = onPlayTracks,
                    onToggleLike = onToggleLike,
                    onToggleDownload = onToggleDownload,
                    onRemoveTrack = null,
                    onTrackMore = { tr, _ -> onTrackMore(tr, TrackMenuContext.GENERAL, null) },
                    bottomPadding = bottomPadding,
                )
            }
            detail.playlist != null -> {
                val pl = detail.playlist
                CollectionTracksBody(
                    title = pl.title,
                    subtitle = pl.author ?: stringResource(R.string.ytm_playlist_subtitle),
                    thumb = resizeGoogleThumb(pl.thumb, 320),
                    tracks = pl.tracks,
                    likedIds = likedIds,
                    currentTrackId = currentTrackId,
                    downloadedIds = downloadedIds,
                    downloadingIds = downloadingIds,
                    onPlayTracks = onPlayTracks,
                    onToggleLike = onToggleLike,
                    onToggleDownload = onToggleDownload,
                    onRemoveTrack = null,
                    onTrackMore = { tr, _ -> onTrackMore(tr, TrackMenuContext.GENERAL, null) },
                    bottomPadding = bottomPadding,
                )
            }
            detail.localPlaylist != null -> {
                val pl = detail.localPlaylist
                CollectionTracksBody(
                    title = pl.name,
                    subtitle = stringResource(R.string.local_playlist_subtitle, detail.localTracks.size),
                    thumb = detail.localTracks.firstOrNull()?.sizedThumb(320).orEmpty(),
                    tracks = detail.localTracks,
                    likedIds = likedIds,
                    currentTrackId = currentTrackId,
                    downloadedIds = downloadedIds,
                    downloadingIds = downloadingIds,
                    onPlayTracks = onPlayTracks,
                    onToggleLike = onToggleLike,
                    onToggleDownload = onToggleDownload,
                    onRemoveTrack = onRemoveLocalTrack,
                    onTrackMore = { tr, idx -> onTrackMore(tr, TrackMenuContext.LOCAL_PLAYLIST, idx) },
                    bottomPadding = bottomPadding,
                )
            }
            detail.artist != null -> {
                val ar = detail.artist
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(bottom = bottomPadding + 16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    item {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 20.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            MusikArtwork(
                                url = resizeGoogleThumb(ar.thumb, 320),
                                contentDescription = ar.name,
                                decodePx = 320,
                                shape = CircleShape,
                                modifier = Modifier.size(168.dp),
                            )
                            Spacer(Modifier.height(14.dp))
                            Text(
                                text = ar.name,
                                style = MaterialTheme.typography.headlineLarge,
                                color = MusikColors.Text1,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                    if (ar.topTracks.isNotEmpty()) {
                        item {
                            PlayShuffleRow(
                                onPlay = { onPlayTracks(ar.topTracks, 0, false) },
                                onShuffle = { onPlayTracks(ar.topTracks, 0, true) },
                            )
                        }
                        item {
                            SectionHeader(
                                title = stringResource(R.string.popular_tracks),
                                modifier = Modifier.padding(horizontal = 16.dp),
                            )
                        }
                        itemsIndexed(ar.topTracks, key = { _, t -> t.id }) { idx, tr ->
                            TrackRowItem(
                                track = tr,
                                isPlaying = tr.id == currentTrackId,
                                isLiked = tr.id in likedIds,
                                onPlay = { onPlayTracks(ar.topTracks, idx, false) },
                                onToggleLike = { onToggleLike(tr) },
                                isDownloaded = tr.id in downloadedIds,
                                isDownloading = tr.id in downloadingIds,
                                onToggleDownload = { onToggleDownload(tr) },
                                onMore = { onTrackMore(tr, TrackMenuContext.GENERAL, null) },
                                modifier = Modifier.padding(horizontal = 8.dp),
                            )
                        }
                    }
                    if (ar.albums.isNotEmpty()) {
                        item {
                            ArtistShelf(stringResource(R.string.albums_section), ar.albums.map { ShelfItemUi.AlbumItem(it) }, onOpenItem)
                        }
                    }
                    if (ar.singles.isNotEmpty()) {
                        item {
                            ArtistShelf(stringResource(R.string.singles_and_ep), ar.singles.map { ShelfItemUi.AlbumItem(it) }, onOpenItem)
                        }
                    }
                    if (ar.similarArtists.isNotEmpty()) {
                        item {
                            ArtistShelf(stringResource(R.string.similar_artists), ar.similarArtists.map { ShelfItemUi.ArtistItem(it) }, onOpenItem)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CollectionTracksBody(
    title: String,
    subtitle: String,
    thumb: String,
    tracks: List<Track>,
    likedIds: Set<String>,
    currentTrackId: String?,
    downloadedIds: Set<String> = emptySet(),
    downloadingIds: Set<String> = emptySet(),
    onPlayTracks: (List<Track>, Int, Boolean) -> Unit,
    onToggleLike: (Track) -> Unit,
    onToggleDownload: (Track) -> Unit = {},
    onRemoveTrack: ((Int) -> Unit)? = null,
    onTrackMore: (Track, Int) -> Unit = { _, _ -> },
    bottomPadding: Dp,
) {
    val occurrenceKeys = remember(tracks) {
        val seen = mutableMapOf<String, Int>()
        tracks.map { tr ->
            val n = seen.getOrDefault(tr.id, 0)
            seen[tr.id] = n + 1
            "${tr.id}#$n"
        }
    }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomPadding + 16.dp),
    ) {
        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 24.dp, vertical = 8.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                MusikArtwork(
                    url = thumb,
                    contentDescription = title,
                    decodePx = 320,
                    shape = RoundedCornerShape(20.dp),
                    modifier = Modifier.size(208.dp),
                )
                Spacer(Modifier.height(16.dp))
                Text(
                    text = title,
                    style = MaterialTheme.typography.headlineMedium,
                    color = MusikColors.Text1,
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MusikColors.Text2,
                    textAlign = TextAlign.Center,
                )
            }
        }
        if (tracks.isNotEmpty()) {
            item {
                PlayShuffleRow(
                    onPlay = { onPlayTracks(tracks, 0, false) },
                    onShuffle = { onPlayTracks(tracks, 0, true) },
                )
            }
            itemsIndexed(tracks, key = { i, _ -> occurrenceKeys[i] }) { idx, tr ->
                if (onRemoveTrack != null) {
                    SwipeToDeleteTrackRow(
                        track = tr,
                        isPlaying = tr.id == currentTrackId,
                        isLiked = tr.id in likedIds,
                        onPlay = { onPlayTracks(tracks, idx, false) },
                        onToggleLike = { onToggleLike(tr) },
                        onRemove = { onRemoveTrack(idx) },
                        isDownloaded = tr.id in downloadedIds,
                        isDownloading = tr.id in downloadingIds,
                        onToggleDownload = { onToggleDownload(tr) },
                        onMore = { onTrackMore(tr, idx) },
                        modifier = Modifier
                            .animateItem()
                            .padding(horizontal = 8.dp),
                    )
                } else {
                    TrackRowItem(
                        track = tr,
                        isPlaying = tr.id == currentTrackId,
                        isLiked = tr.id in likedIds,
                        onPlay = { onPlayTracks(tracks, idx, false) },
                        onToggleLike = { onToggleLike(tr) },
                        isDownloaded = tr.id in downloadedIds,
                        isDownloading = tr.id in downloadingIds,
                        onToggleDownload = { onToggleDownload(tr) },
                        onMore = { onTrackMore(tr, idx) },
                        modifier = Modifier.padding(horizontal = 8.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun ArtistShelf(
    title: String,
    items: List<ShelfItemUi>,
    onOpenItem: (ShelfItemUi) -> Unit,
) {
    Column {
        SectionHeader(
            title = title,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
        )
        Spacer(Modifier.height(6.dp))
        LazyRow(
            contentPadding = PaddingValues(horizontal = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            items(items, key = { "${it.id}-${it.title}" }) { item ->
                MediaCard(item = item, onClick = { onOpenItem(item) })
            }
        }
    }
}
