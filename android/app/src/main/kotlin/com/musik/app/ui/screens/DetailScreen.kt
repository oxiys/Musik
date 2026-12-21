package com.musik.app.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import com.musik.app.R
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.Track
import com.musik.app.data.resizeGoogleThumb
import com.musik.app.ui.DetailUiState
import com.musik.app.ui.TrackMenuContext
import com.musik.app.ui.components.CoverMoodPalette
import com.musik.app.ui.components.MediaCard
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.SectionHeader
import com.musik.app.ui.components.SkeletonTrackRow
import com.musik.app.ui.components.SwipeToDeleteTrackRow
import com.musik.app.ui.components.TrackRowItem
import com.musik.app.ui.components.extractCoverMoodPalette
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
    val context = LocalContext.current
    val density = LocalDensity.current

    val heroThumb = remember(detail.artist?.thumb, detail.album?.thumb, detail.playlist?.thumb, detail.localTracks) {
        when {
            detail.artist != null -> resizeGoogleThumb(detail.artist.thumb, 480)
            detail.album != null -> resizeGoogleThumb(detail.album.thumb, 320)
            detail.playlist != null -> resizeGoogleThumb(detail.playlist.thumb, 320)
            detail.localPlaylist != null -> detail.localTracks.firstOrNull()?.sizedThumb(320).orEmpty()
            else -> ""
        }
    }
    var moodPalette by remember(heroThumb) {
        mutableStateOf(CoverMoodPalette(accent, Color(0xFF1F1624)))
    }
    LaunchedEffect(heroThumb) {
        if (heroThumb.isNotBlank()) {
            moodPalette = extractCoverMoodPalette(context, heroThumb, accent)
        }
    }
    val moodTint by animateColorAsState(
        targetValue = moodPalette.primary,
        animationSpec = tween(420),
        label = "detailMood",
    )

    val listState = rememberLazyListState()
    val collapseThresholdPx = with(density) {
        if (detail.artist != null) 295.dp.toPx() else 235.dp.toPx()
    }
    val barCollapsed by remember(detail.artist != null) {
        derivedStateOf {
            listState.firstVisibleItemIndex > 0 ||
                listState.firstVisibleItemScrollOffset > collapseThresholdPx
        }
    }

    val topBarTitle = when {
        detail.artist != null -> detail.artist.name
        detail.album != null -> detail.album.title
        detail.playlist != null -> detail.playlist.title
        detail.localPlaylist != null -> detail.localPlaylist.name
        else -> ""
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MusikColors.BgBase)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = {},
            ),
    ) {
        when {
            detail.loading -> {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .statusBarsPadding()
                        .padding(top = 60.dp),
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
                    listState = listState,
                    title = al.title,
                    subtitle = listOfNotNull(
                        al.artists.joinToString(", ") { it.name }.takeIf { it.isNotBlank() },
                        al.year?.toString(),
                    ).joinToString(" · "),
                    thumb = heroThumb,
                    moodTint = moodTint,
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
                    listState = listState,
                    title = pl.title,
                    subtitle = pl.author ?: stringResource(R.string.ytm_playlist_subtitle),
                    thumb = heroThumb,
                    moodTint = moodTint,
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
                    listState = listState,
                    title = pl.name,
                    subtitle = stringResource(R.string.local_playlist_subtitle, detail.localTracks.size),
                    thumb = heroThumb,
                    moodTint = moodTint,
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
                val heroHeight = 368.dp
                val heroHeightPx = with(density) { heroHeight.toPx() }
                val heroReq = remember(heroThumb) {
                    ImageRequest.Builder(context)
                        .data(heroThumb.ifBlank { null })
                        .size(480)
                        .build()
                }
                LazyColumn(
                    state = listState,
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(bottom = bottomPadding + 20.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    // Full-bleed Parallax "Canvas" Hero (zero video, zero idle CPU, RenderThread-only)
                    item(key = "artist_hero") {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(heroHeight)
                                .clipToBounds(),
                        ) {
                            Box(
                                modifier = Modifier
                                    .matchParentSize()
                                    .graphicsLayer {
                                        val scrollPx = if (listState.firstVisibleItemIndex == 0) {
                                            listState.firstVisibleItemScrollOffset.toFloat()
                                        } else {
                                            heroHeightPx
                                        }
                                        val ratio = (scrollPx / heroHeightPx).coerceIn(0f, 1f)
                                        translationY = scrollPx * 0.42f
                                        val scale = 1f + ratio * 0.06f
                                        scaleX = scale
                                        scaleY = scale
                                        alpha = 1f - ratio * 0.55f
                                    },
                            ) {
                                if (heroThumb.isNotBlank()) {
                                    AsyncImage(
                                        model = heroReq,
                                        contentDescription = ar.name,
                                        contentScale = ContentScale.Crop,
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                } else {
                                    Box(
                                        modifier = Modifier
                                            .fillMaxSize()
                                            .background(MusikColors.SurfaceRaised),
                                    )
                                }
                            }

                            // Mood tint + vertical scrim into pure obsidian BgBase
                            Box(
                                modifier = Modifier
                                    .matchParentSize()
                                    .drawWithCache {
                                        val moodWash = Brush.radialGradient(
                                            colors = listOf(
                                                moodTint.copy(alpha = 0.28f),
                                                Color.Transparent,
                                            ),
                                            center = Offset(size.width * 0.5f, size.height * 0.85f),
                                            radius = size.width * 0.95f,
                                        )
                                        val scrim = Brush.verticalGradient(
                                            0f to Color.Black.copy(alpha = 0.34f),
                                            0.35f to Color.Transparent,
                                            0.72f to MusikColors.BgBase.copy(alpha = 0.62f),
                                            1f to MusikColors.BgBase,
                                        )
                                        onDrawBehind {
                                            drawRect(moodWash)
                                            drawRect(scrim)
                                        }
                                    },
                            )

                            Text(
                                text = ar.name,
                                style = MaterialTheme.typography.headlineLarge.copy(
                                    fontSize = 33.sp,
                                    lineHeight = 36.sp,
                                    letterSpacing = (-0.9).sp,
                                ),
                                color = MusikColors.Text1,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier
                                    .align(Alignment.BottomStart)
                                    .graphicsLayer {
                                        val scrollPx = if (listState.firstVisibleItemIndex == 0) {
                                            listState.firstVisibleItemScrollOffset.toFloat()
                                        } else {
                                            heroHeightPx
                                        }
                                        val ratio = (scrollPx / (heroHeightPx * 0.72f)).coerceIn(0f, 1f)
                                        alpha = 1f - ratio
                                    }
                                    .padding(horizontal = 20.dp, vertical = 10.dp),
                            )
                        }
                    }

                    if (ar.topTracks.isNotEmpty()) {
                        item(key = "artist_play_row") {
                            PlayShuffleRow(
                                onPlay = { onPlayTracks(ar.topTracks, 0, false) },
                                onShuffle = { onPlayTracks(ar.topTracks, 0, true) },
                            )
                        }
                        item(key = "artist_top_header") {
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
                        item(key = "artist_albums") {
                            ArtistShelf(stringResource(R.string.albums_section), ar.albums.map { ShelfItemUi.AlbumItem(it) }, onOpenItem)
                        }
                    }
                    if (ar.singles.isNotEmpty()) {
                        item(key = "artist_singles") {
                            ArtistShelf(stringResource(R.string.singles_and_ep), ar.singles.map { ShelfItemUi.AlbumItem(it) }, onOpenItem)
                        }
                    }
                    if (ar.similarArtists.isNotEmpty()) {
                        item(key = "artist_similar") {
                            ArtistShelf(stringResource(R.string.similar_artists), ar.similarArtists.map { ShelfItemUi.ArtistItem(it) }, onOpenItem)
                        }
                    }
                }
            }
        }

        // Sticky collapsing top bar floating cleanly above the hero canvas
        val barBg by animateColorAsState(
            targetValue = if (barCollapsed) MusikColors.SurfaceBar else Color.Transparent,
            animationSpec = tween(150),
            label = "detailTopBarBg",
        )
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .align(Alignment.TopCenter)
                .background(barBg)
                .statusBarsPadding(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(CircleShape)
                        .background(
                            if (barCollapsed) Color.Transparent else Color.Black.copy(alpha = 0.44f),
                        )
                        .clickable(onClick = onBack),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        MusikIcons.Back,
                        contentDescription = stringResource(R.string.back),
                        tint = MusikColors.Text1,
                        modifier = Modifier.size(21.dp),
                    )
                }

                Spacer(Modifier.width(8.dp))

                AnimatedVisibility(
                    visible = barCollapsed && topBarTitle.isNotBlank(),
                    enter = fadeIn(tween(180)),
                    exit = fadeOut(tween(120)),
                    modifier = Modifier.weight(1f),
                ) {
                    Text(
                        text = topBarTitle,
                        style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                        color = MusikColors.Text1,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (!(barCollapsed && topBarTitle.isNotBlank())) {
                    Spacer(Modifier.weight(1f))
                }

                if (detail.album != null || detail.playlist != null) {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(MusikRadii.pill))
                            .background(
                                if (detail.saved) MusikColors.AccentSoft else Color.Black.copy(alpha = 0.44f),
                            )
                            .clickable(onClick = onToggleSave)
                            .padding(horizontal = 15.dp, vertical = 7.dp),
                    ) {
                        Text(
                            text = stringResource(if (detail.saved) R.string.saved else R.string.save),
                            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                            color = if (detail.saved) accent else MusikColors.Text1,
                        )
                    }
                }
            }
            if (barCollapsed) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(0.5.dp)
                        .background(MusikColors.Stroke),
                )
            }
        }
    }
}

@Composable
private fun CollectionTracksBody(
    listState: androidx.compose.foundation.lazy.LazyListState,
    title: String,
    subtitle: String,
    thumb: String,
    moodTint: Color,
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
    val density = LocalDensity.current
    val artParallaxPx = with(density) { 260.dp.toPx() }

    LazyColumn(
        state = listState,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomPadding + 20.dp),
    ) {
        item(key = "collection_hero") {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clipToBounds()
                    .drawWithCache {
                        val aura = Brush.radialGradient(
                            colors = listOf(
                                moodTint.copy(alpha = 0.34f),
                                moodTint.copy(alpha = 0.10f),
                                Color.Transparent,
                            ),
                            center = Offset(size.width * 0.5f, size.height * 0.36f),
                            radius = size.width * 0.85f,
                        )
                        onDrawBehind { drawRect(aura) }
                    }
                    .statusBarsPadding()
                    .padding(top = 56.dp, bottom = 10.dp, start = 24.dp, end = 24.dp),
            ) {
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    MusikArtwork(
                        url = thumb,
                        contentDescription = title,
                        decodePx = 320,
                        shape = RoundedCornerShape(20.dp),
                        modifier = Modifier
                            .size(212.dp)
                            .graphicsLayer {
                                val scrollPx = if (listState.firstVisibleItemIndex == 0) {
                                    listState.firstVisibleItemScrollOffset.toFloat()
                                } else {
                                    artParallaxPx
                                }
                                val ratio = (scrollPx / artParallaxPx).coerceIn(0f, 1f)
                                translationY = scrollPx * 0.24f
                                val scale = 1f - ratio * 0.08f
                                scaleX = scale
                                scaleY = scale
                                alpha = 1f - ratio * 0.45f
                            },
                    )
                    Spacer(Modifier.height(18.dp))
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
        }
        if (tracks.isNotEmpty()) {
            item(key = "collection_play_row") {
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
