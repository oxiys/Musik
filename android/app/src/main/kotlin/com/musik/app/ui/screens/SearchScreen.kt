package com.musik.app.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.R
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.Track
import com.musik.app.ui.MusikUiState
import com.musik.app.ui.TrackMenuContext
import com.musik.app.ui.components.MediaCard
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.SwipeToDeleteTrackRow
import com.musik.app.ui.components.TrackRowItem
import com.musik.app.ui.theme.MusikColors

private val SEARCH_FILTERS = listOf(
    "all" to R.string.filter_all,
    "songs" to R.string.filter_songs,
    "albums" to R.string.filter_albums,
    "artists" to R.string.filter_artists,
    "playlists" to R.string.filter_playlists,
)

private fun ghostCompletionTransformation(
    suffix: String,
    ghostColor: Color,
): VisualTransformation {
    if (suffix.isEmpty()) return VisualTransformation.None
    return VisualTransformation { text ->
        val transformed = buildAnnotatedString {
            append(text)
            withStyle(SpanStyle(color = ghostColor)) {
                append(suffix)
            }
        }
        val offsetMapping = object : OffsetMapping {
            override fun originalToTransformed(offset: Int): Int =
                offset.coerceIn(0, text.length)

            override fun transformedToOriginal(offset: Int): Int =
                offset.coerceIn(0, text.length)
        }
        TransformedText(transformed, offsetMapping)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun SearchScreen(
    ui: MusikUiState,
    currentTrackId: String?,
    downloadedIds: Set<String> = emptySet(),
    downloadingIds: Set<String> = emptySet(),
    onQueryChange: (String) -> Unit,
    onFilterChange: (String) -> Unit,
    onSubmit: () -> Unit,
    onAcceptSuggestion: (String) -> Unit,
    onAcceptInline: () -> Unit,
    onClearHistory: () -> Unit,
    onOpenItem: (ShelfItemUi) -> Unit,
    onPlayTrack: (Track) -> Unit,
    onToggleLike: (Track) -> Unit,
    onToggleDownload: (Track) -> Unit = {},
    onRemoveRecent: (Track) -> Unit,
    onTrackMore: (Track, TrackMenuContext) -> Unit = { _, _ -> },
    bottomPadding: Dp,
) {
    val accent = MaterialTheme.colorScheme.primary
    val keyboard = LocalSoftwareKeyboardController.current
    val haptic = LocalHapticFeedback.current
    var textFieldValue by remember { mutableStateOf(TextFieldValue(ui.searchQuery)) }

    LaunchedEffect(ui.searchQuery) {
        if (ui.searchQuery != textFieldValue.text) {
            textFieldValue = TextFieldValue(
                text = ui.searchQuery,
                selection = TextRange(ui.searchQuery.length),
            )
        }
    }

    val activeGhostSuffix = if (textFieldValue.text.isNotEmpty()) ui.searchInlineSuffix else ""

    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding(),
    ) {
        Text(
            text = stringResource(R.string.search_title),
            style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.ExtraBold),
            color = MusikColors.Text1,
            modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 10.dp),
        )

        // Apple frosted pill search bar with inline ghost completion
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .height(46.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(MusikColors.SurfaceRaised)
                .border(1.dp, MusikColors.StrokeStrong, RoundedCornerShape(14.dp))
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = MusikIcons.Search,
                contentDescription = null,
                tint = MusikColors.Text3,
                modifier = Modifier.size(19.dp),
            )
            Spacer(Modifier.width(10.dp))
            Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                if (textFieldValue.text.isEmpty()) {
                    Text(
                        text = stringResource(R.string.search_placeholder),
                        style = MaterialTheme.typography.bodyLarge,
                        color = MusikColors.Text3,
                    )
                }
                BasicTextField(
                    value = textFieldValue,
                    onValueChange = { next ->
                        val textChanged = next.text != textFieldValue.text
                        textFieldValue = next
                        if (textChanged) onQueryChange(next.text)
                    },
                    singleLine = true,
                    textStyle = MaterialTheme.typography.bodyLarge.copy(color = MusikColors.Text1),
                    cursorBrush = SolidColor(accent),
                    visualTransformation = remember(activeGhostSuffix) {
                        ghostCompletionTransformation(activeGhostSuffix, MusikColors.Text3)
                    },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(
                        onSearch = {
                            keyboard?.hide()
                            onSubmit()
                        },
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            if (activeGhostSuffix.isNotEmpty()) {
                Box(
                    modifier = Modifier
                        .padding(end = 4.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(MusikColors.Surface1)
                        .border(1.dp, MusikColors.Stroke, RoundedCornerShape(8.dp))
                        .clickable {
                            keyboard?.hide()
                            onAcceptInline()
                        }
                        .padding(horizontal = 8.dp, vertical = 4.dp),
                ) {
                    Text(
                        text = "→",
                        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                        color = MusikColors.Text2,
                    )
                }
            }
            if (ui.searchQuery.isNotEmpty()) {
                IconButton(
                    onClick = { onQueryChange("") },
                    modifier = Modifier.size(30.dp),
                ) {
                    Icon(
                        imageVector = MusikIcons.Close,
                        contentDescription = stringResource(R.string.clear),
                        tint = MusikColors.Text3,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
        }

        // Filter pills
        LazyRow(
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            items(SEARCH_FILTERS) { (key, labelRes) ->
                val selected = ui.searchFilter == key
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .background(if (selected) accent else MusikColors.Surface1)
                        .border(1.dp, if (selected) accent else MusikColors.Stroke, RoundedCornerShape(999.dp))
                        .clickable { onFilterChange(key) }
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                ) {
                    Text(
                        text = stringResource(labelRes),
                        style = MaterialTheme.typography.labelMedium,
                        color = if (selected) Color.White else MusikColors.Text2,
                    )
                }
            }
        }

        val displaySuggestions = remember(ui.searchSuggestions, ui.searchQuery) {
            val trimmed = ui.searchQuery.trim()
            ui.searchSuggestions
                .filter { it.isNotBlank() && !it.equals(trimmed, ignoreCase = true) }
                .take(8)
        }
        val isIdle = ui.searchQuery.isBlank() && ui.searchResults == null
        val hasLivePreview = ui.searchResults != null ||
            ui.searchSuggestionItems.isNotEmpty() ||
            displaySuggestions.isNotEmpty()

        when {
            isIdle -> {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(top = 6.dp, bottom = bottomPadding + 16.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (ui.searchHistory.isNotEmpty()) {
                        item {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = stringResource(R.string.recent_searches),
                                    style = MaterialTheme.typography.labelSmall.copy(
                                        fontWeight = FontWeight.Bold,
                                        letterSpacing = 0.8.sp,
                                    ),
                                    color = MusikColors.Text3,
                                )
                                TextButton(onClick = onClearHistory) {
                                    Text(stringResource(R.string.clear), color = accent, fontSize = 12.sp)
                                }
                            }
                        }
                        item {
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                items(ui.searchHistory, key = { "hist-$it" }) { q ->
                                    Row(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(999.dp))
                                            .background(MusikColors.Surface1)
                                            .border(1.dp, MusikColors.Stroke, RoundedCornerShape(999.dp))
                                            .clickable {
                                                keyboard?.hide()
                                                onAcceptSuggestion(q)
                                            }
                                            .padding(horizontal = 12.dp, vertical = 7.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Icon(
                                            imageVector = MusikIcons.Search,
                                            contentDescription = null,
                                            tint = MusikColors.Text3,
                                            modifier = Modifier.size(14.dp),
                                        )
                                        Spacer(Modifier.width(6.dp))
                                        Text(
                                            text = q,
                                            style = MaterialTheme.typography.labelMedium,
                                            color = MusikColors.Text1,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                        }
                        item { Spacer(Modifier.height(8.dp)) }
                    }

                    if (ui.recentTracks.isNotEmpty()) {
                        item {
                            Text(
                                text = stringResource(R.string.recently_played_caps),
                                style = MaterialTheme.typography.labelSmall.copy(
                                    fontWeight = FontWeight.Bold,
                                    letterSpacing = 0.8.sp,
                                ),
                                color = MusikColors.Text3,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                            )
                        }
                        items(
                            items = ui.recentTracks.take(15),
                            key = { track -> "recent-${track.id}" },
                        ) { track ->
                            SwipeToDeleteTrackRow(
                                track = track,
                                isPlaying = track.id == currentTrackId,
                                isLiked = track.id in ui.likedIds,
                                onPlay = {
                                    keyboard?.hide()
                                    onPlayTrack(track)
                                },
                                onToggleLike = { onToggleLike(track) },
                                onRemove = { onRemoveRecent(track) },
                                isDownloaded = track.id in downloadedIds,
                                isDownloading = track.id in downloadingIds,
                                onToggleDownload = { onToggleDownload(track) },
                                onMore = {
                                    keyboard?.hide()
                                    onTrackMore(track, TrackMenuContext.RECENT)
                                },
                                modifier = Modifier
                                    .animateItem()
                                    .padding(horizontal = 8.dp),
                            )
                        }
                    } else if (ui.searchHistory.isEmpty()) {
                        item {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = 64.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = stringResource(R.string.search_empty_hint),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MusikColors.Text3,
                                )
                            }
                        }
                    }
                }
            }

            ui.searchLoading && !hasLivePreview -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = accent, strokeWidth = 2.5.dp)
                }
            }

            ui.searchError != null && !hasLivePreview -> {
                CenterMessage(text = stringResource(R.string.search_error, ui.searchError.orEmpty()), buttonLabel = stringResource(R.string.retry), onAction = onSubmit)
            }

            else -> {
                val sr = ui.searchResults
                val instantTop = sr?.topResult ?: ui.searchSuggestionItems.firstOrNull()
                val instantTracks = sr?.tracks ?: ui.searchSuggestionItems
                    .filterIsInstance<ShelfItemUi.TrackItem>()
                    .map { it.track }

                Column(modifier = Modifier.fillMaxSize()) {
                    if (ui.searchLoading) {
                        LinearProgressIndicator(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(2.dp),
                            color = accent,
                            trackColor = Color.Transparent,
                        )
                    }

                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(top = 4.dp, bottom = bottomPadding + 16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        if (displaySuggestions.isNotEmpty()) {
                            if (instantTop == null && instantTracks.isEmpty()) {
                                items(displaySuggestions, key = { "sug-row-$it" }) { term ->
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clickable {
                                                keyboard?.hide()
                                                onAcceptSuggestion(term)
                                            }
                                            .padding(horizontal = 16.dp, vertical = 10.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Icon(
                                            imageVector = MusikIcons.Search,
                                            contentDescription = null,
                                            tint = MusikColors.Text3,
                                            modifier = Modifier.size(16.dp),
                                        )
                                        Spacer(Modifier.width(12.dp))
                                        Text(
                                            text = term,
                                            style = MaterialTheme.typography.bodyLarge,
                                            color = MusikColors.Text1,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f),
                                        )
                                    }
                                }
                            } else {
                                item {
                                    LazyRow(
                                        contentPadding = PaddingValues(horizontal = 16.dp),
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        items(displaySuggestions, key = { "sug-chip-$it" }) { term ->
                                            Row(
                                                modifier = Modifier
                                                    .clip(RoundedCornerShape(999.dp))
                                                    .background(MusikColors.Surface1)
                                                    .border(1.dp, MusikColors.Stroke, RoundedCornerShape(999.dp))
                                                    .clickable {
                                                        keyboard?.hide()
                                                        onAcceptSuggestion(term)
                                                    }
                                                    .padding(horizontal = 12.dp, vertical = 6.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                            ) {
                                                Icon(
                                                    imageVector = MusikIcons.Search,
                                                    contentDescription = null,
                                                    tint = MusikColors.Text3,
                                                    modifier = Modifier.size(13.dp),
                                                )
                                                Spacer(Modifier.width(6.dp))
                                                Text(
                                                    text = term,
                                                    style = MaterialTheme.typography.labelMedium,
                                                    color = MusikColors.Text2,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        instantTop?.let { top ->
                            item {
                                Column(modifier = Modifier.padding(horizontal = 16.dp)) {
                                    Text(
                                        text = stringResource(R.string.best_result),
                                        style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.ExtraBold),
                                        color = MusikColors.Text1,
                                    )
                                    Spacer(Modifier.height(8.dp))
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(16.dp))
                                            .background(MusikColors.SurfaceRaised)
                                            .border(1.dp, MusikColors.Stroke, RoundedCornerShape(16.dp))
                                            .combinedClickable(
                                                onClick = {
                                                    keyboard?.hide()
                                                    onOpenItem(top)
                                                },
                                                onLongClick = if (top is ShelfItemUi.TrackItem) {
                                                    {
                                                        keyboard?.hide()
                                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                        onTrackMore(top.track, TrackMenuContext.GENERAL)
                                                    }
                                                } else {
                                                    null
                                                },
                                            )
                                            .padding(12.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        MusikArtwork(
                                            url = top.thumb,
                                            contentDescription = top.title,
                                            decodePx = 180,
                                            shape = if (top.isArtist) RoundedCornerShape(36.dp) else RoundedCornerShape(12.dp),
                                            modifier = Modifier.size(68.dp),
                                        )
                                        Spacer(Modifier.width(14.dp))
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = top.title,
                                                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.ExtraBold),
                                                color = MusikColors.Text1,
                                                maxLines = 2,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Spacer(Modifier.height(2.dp))
                                            Text(
                                                text = if (top.isArtist && top.subtitle.isBlank()) stringResource(R.string.artist_label) else top.subtitle,
                                                style = MaterialTheme.typography.bodyMedium,
                                                color = MusikColors.Text2,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        if (top is ShelfItemUi.TrackItem) {
                                            IconButton(
                                                onClick = {
                                                    keyboard?.hide()
                                                    onTrackMore(top.track, TrackMenuContext.GENERAL)
                                                },
                                                modifier = Modifier.size(36.dp),
                                            ) {
                                                Icon(
                                                    imageVector = MusikIcons.MoreVert,
                                                    contentDescription = stringResource(R.string.more_options),
                                                    tint = MusikColors.Text2,
                                                    modifier = Modifier.size(19.dp),
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if (instantTracks.isNotEmpty()) {
                            item {
                                Text(
                                    text = stringResource(R.string.tracks_section),
                                    style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.ExtraBold),
                                    color = MusikColors.Text1,
                                    modifier = Modifier.padding(horizontal = 16.dp),
                                )
                            }
                            itemsIndexed(
                                items = instantTracks,
                                key = { idx, track -> "sr-${track.id}-$idx" },
                            ) { _, track ->
                                TrackRowItem(
                                    track = track,
                                    isPlaying = track.id == currentTrackId,
                                    isLiked = track.id in ui.likedIds,
                                    onPlay = {
                                        keyboard?.hide()
                                        onPlayTrack(track)
                                    },
                                    onToggleLike = { onToggleLike(track) },
                                    isDownloaded = track.id in downloadedIds,
                                    isDownloading = track.id in downloadingIds,
                                    onToggleDownload = { onToggleDownload(track) },
                                    onMore = {
                                        keyboard?.hide()
                                        onTrackMore(track, TrackMenuContext.GENERAL)
                                    },
                                    modifier = Modifier.padding(horizontal = 8.dp),
                                )
                            }
                        }

                        if (sr != null && sr.albums.isNotEmpty()) {
                            item {
                                CardCarousel(
                                    title = stringResource(R.string.albums_section),
                                    items = sr.albums.map { ShelfItemUi.AlbumItem(it) },
                                    onOpenItem = onOpenItem,
                                )
                            }
                        }
                        if (sr != null && sr.artists.isNotEmpty()) {
                            item {
                                CardCarousel(
                                    title = stringResource(R.string.artists_section),
                                    items = sr.artists.map { ShelfItemUi.ArtistItem(it) },
                                    onOpenItem = onOpenItem,
                                )
                            }
                        }
                        if (sr != null && sr.playlists.isNotEmpty()) {
                            item {
                                CardCarousel(
                                    title = stringResource(R.string.playlists_section),
                                    items = sr.playlists.map { ShelfItemUi.PlaylistItem(it) },
                                    onOpenItem = onOpenItem,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CardCarousel(
    title: String,
    items: List<ShelfItemUi>,
    onOpenItem: (ShelfItemUi) -> Unit,
) {
    Column {
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.ExtraBold),
            color = MusikColors.Text1,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
        )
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
