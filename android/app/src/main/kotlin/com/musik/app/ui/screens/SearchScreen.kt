package com.musik.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.Track
import com.musik.app.ui.MusikUiState
import com.musik.app.ui.components.MediaCard
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.TrackRowItem
import com.musik.app.ui.theme.MusikColors

private val SEARCH_FILTERS = listOf(
    "all" to "Tutti",
    "songs" to "Brani",
    "albums" to "Album",
    "artists" to "Artisti",
    "playlists" to "Playlist",
)

@Composable
fun SearchScreen(
    ui: MusikUiState,
    currentTrackId: String?,
    onQueryChange: (String) -> Unit,
    onFilterChange: (String) -> Unit,
    onSubmit: () -> Unit,
    onClearHistory: () -> Unit,
    onOpenItem: (ShelfItemUi) -> Unit,
    onPlayTrack: (Track) -> Unit,
    onToggleLike: (Track) -> Unit,
    bottomPadding: Dp,
) {
    val accent = MaterialTheme.colorScheme.primary
    val keyboard = LocalSoftwareKeyboardController.current

    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding(),
    ) {
        Text(
            text = "Cerca",
            style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.ExtraBold),
            color = MusikColors.Text1,
            modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 10.dp),
        )

        // Apple frosted pill search bar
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
                if (ui.searchQuery.isEmpty()) {
                    Text(
                        text = "Brani, artisti, album, playlist…",
                        style = MaterialTheme.typography.bodyLarge,
                        color = MusikColors.Text3,
                    )
                }
                BasicTextField(
                    value = ui.searchQuery,
                    onValueChange = onQueryChange,
                    singleLine = true,
                    textStyle = MaterialTheme.typography.bodyLarge.copy(color = MusikColors.Text1),
                    cursorBrush = SolidColor(accent),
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
            if (ui.searchQuery.isNotEmpty()) {
                IconButton(
                    onClick = { onQueryChange("") },
                    modifier = Modifier.size(30.dp),
                ) {
                    Icon(
                        imageVector = MusikIcons.Close,
                        contentDescription = "Pulisci",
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
            items(SEARCH_FILTERS) { (key, label) ->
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
                        text = label,
                        style = MaterialTheme.typography.labelMedium,
                        color = if (selected) Color.White else MusikColors.Text2,
                    )
                }
            }
        }

        when {
            ui.searchLoading -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = accent, strokeWidth = 2.5.dp)
                }
            }
            ui.searchError != null -> {
                CenterMessage(text = "Errore ricerca: ${ui.searchError}", buttonLabel = "Riprova", onAction = onSubmit)
            }
            ui.searchResults == null -> {
                // Recent search history
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
                ) {
                    if (ui.searchHistory.isNotEmpty()) {
                        item {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "RICERCHE RECENTI",
                                    style = MaterialTheme.typography.labelSmall.copy(
                                        fontWeight = FontWeight.Bold,
                                        letterSpacing = 0.8.sp,
                                    ),
                                    color = MusikColors.Text3,
                                )
                                TextButton(onClick = onClearHistory) {
                                    Text("Cancella", color = accent, fontSize = 12.sp)
                                }
                            }
                        }
                        items(ui.searchHistory) { q ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .clickable {
                                        onQueryChange(q)
                                        onSubmit()
                                    }
                                    .padding(horizontal = 8.dp, vertical = 11.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(
                                    imageVector = MusikIcons.Search,
                                    contentDescription = null,
                                    tint = MusikColors.Text3,
                                    modifier = Modifier.size(16.dp),
                                )
                                Spacer(Modifier.width(12.dp))
                                Text(text = q, style = MaterialTheme.typography.bodyLarge, color = MusikColors.Text1)
                            }
                        }
                    } else {
                        item {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = 64.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = "Cerca qualsiasi brano o artista su YouTube Music",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MusikColors.Text3,
                                )
                            }
                        }
                    }
                }
            }
            else -> {
                val sr = ui.searchResults
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(top = 4.dp, bottom = bottomPadding + 16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    sr.topResult?.let { top ->
                        item {
                            Column(modifier = Modifier.padding(horizontal = 16.dp)) {
                                Text(
                                    text = "Risultato migliore",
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
                                        .clickable { onOpenItem(top) }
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
                                            text = top.subtitle,
                                            style = MaterialTheme.typography.bodyMedium,
                                            color = MusikColors.Text2,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                        }
                    }

                    if (sr.tracks.isNotEmpty()) {
                        item {
                            Text(
                                text = "Brani",
                                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.ExtraBold),
                                color = MusikColors.Text1,
                                modifier = Modifier.padding(horizontal = 16.dp),
                            )
                        }
                        items(sr.tracks, key = { it.id }) { track ->
                            TrackRowItem(
                                track = track,
                                isPlaying = track.id == currentTrackId,
                                isLiked = track.id in ui.likedIds,
                                onPlay = { onPlayTrack(track) },
                                onToggleLike = { onToggleLike(track) },
                                modifier = Modifier.padding(horizontal = 8.dp),
                            )
                        }
                    }

                    if (sr.albums.isNotEmpty()) {
                        item {
                            CardCarousel(
                                title = "Album",
                                items = sr.albums.map { ShelfItemUi.AlbumItem(it) },
                                onOpenItem = onOpenItem,
                            )
                        }
                    }
                    if (sr.artists.isNotEmpty()) {
                        item {
                            CardCarousel(
                                title = "Artisti",
                                items = sr.artists.map { ShelfItemUi.ArtistItem(it) },
                                onOpenItem = onOpenItem,
                            )
                        }
                    }
                    if (sr.playlists.isNotEmpty()) {
                        item {
                            CardCarousel(
                                title = "Playlist",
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
