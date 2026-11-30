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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.musik.app.data.Track
import com.musik.app.data.resizeGoogleThumb
import com.musik.app.ui.DetailDestination
import com.musik.app.ui.MusikUiState
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.TrackRowItem
import com.musik.app.ui.theme.MusikColors

@Composable
fun LibraryScreen(
    ui: MusikUiState,
    currentTrackId: String?,
    onPlayTracks: (List<Track>, Int, Boolean) -> Unit,
    onToggleLike: (Track) -> Unit,
    onCreatePlaylist: (String) -> Unit,
    onDeletePlaylist: (Long) -> Unit,
    onOpenDetail: (DetailDestination) -> Unit,
    bottomPadding: Dp,
) {
    val accent = MaterialTheme.colorScheme.primary
    var subTab by remember { mutableIntStateOf(0) } // 0 = Mi piace, 1 = Recenti, 2 = Playlist, 3 = Salvati
    var createDialogOpen by remember { mutableStateOf(false) }
    var newPlaylistName by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Libreria",
                style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.ExtraBold),
                color = MusikColors.Text1,
            )
            IconButton(
                onClick = { createDialogOpen = true },
                modifier = Modifier
                    .size(36.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(MusikColors.Surface1),
            ) {
                Icon(
                    imageVector = MusikIcons.Add,
                    contentDescription = "Nuova playlist",
                    tint = MusikColors.Text1,
                    modifier = Modifier.size(18.dp),
                )
            }
        }

        val tabs = listOf(
            "Mi piace (${ui.likedTracks.size})",
            "Recenti",
            "Playlist",
            "Salvati",
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            tabs.forEachIndexed { idx, label ->
                val selected = subTab == idx
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .background(if (selected) accent else MusikColors.Surface1)
                        .border(1.dp, if (selected) accent else MusikColors.Stroke, RoundedCornerShape(999.dp))
                        .clickable { subTab = idx }
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                ) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                        ),
                        color = if (selected) Color.White else MusikColors.Text2,
                    )
                }
            }
        }

        Spacer(Modifier.height(6.dp))

        when (subTab) {
            0 -> {
                if (ui.likedTracks.isEmpty()) {
                    CenterMessage("Nessun brano nei Mi piace.\nTocca il cuore su qualsiasi brano per salvarlo qui.")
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
                                modifier = Modifier.padding(horizontal = 8.dp),
                            )
                        }
                    }
                }
            }
            1 -> {
                if (ui.recentTracks.isEmpty()) {
                    CenterMessage("Nessun ascolto recente sul telefono.")
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(bottom = bottomPadding + 16.dp),
                    ) {
                        itemsIndexed(ui.recentTracks, key = { i, t -> "$i-${t.id}" }) { idx, tr ->
                            TrackRowItem(
                                track = tr,
                                isPlaying = tr.id == currentTrackId,
                                isLiked = tr.id in ui.likedIds,
                                onPlay = { onPlayTracks(ui.recentTracks, idx, false) },
                                onToggleLike = { onToggleLike(tr) },
                                modifier = Modifier.padding(horizontal = 8.dp),
                            )
                        }
                    }
                }
            }
            2 -> {
                if (ui.localPlaylists.isEmpty()) {
                    CenterMessage(
                        text = "Nessuna playlist locale creata.",
                        buttonLabel = "Crea playlist",
                        onAction = { createDialogOpen = true },
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = bottomPadding + 16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(ui.localPlaylists, key = { it.id }) { pl ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(MusikColors.SurfaceRaised)
                                    .border(1.dp, MusikColors.Stroke, RoundedCornerShape(14.dp))
                                    .clickable { onOpenDetail(DetailDestination.LocalPlaylistDest(pl.id)) }
                                    .padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = pl.name,
                                        style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                                        color = MusikColors.Text1,
                                    )
                                    Text(
                                        text = "${pl.trackCount} brani",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MusikColors.Text2,
                                    )
                                }
                                IconButton(onClick = { onDeletePlaylist(pl.id) }) {
                                    Icon(
                                        imageVector = MusikIcons.Trash,
                                        contentDescription = "Elimina",
                                        tint = MusikColors.Danger,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }
            else -> {
                if (ui.savedCollections.isEmpty()) {
                    CenterMessage("Nessun album o playlist salvata.")
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = bottomPadding + 16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(ui.savedCollections, key = { it.ytId }) { col ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(MusikColors.SurfaceRaised)
                                    .border(1.dp, MusikColors.Stroke, RoundedCornerShape(14.dp))
                                    .clickable {
                                        val dest = if (col.kind == "album") {
                                            DetailDestination.Album(col.ytId)
                                        } else {
                                            DetailDestination.Playlist(col.ytId)
                                        }
                                        onOpenDetail(dest)
                                    }
                                    .padding(10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                MusikArtwork(
                                    url = resizeGoogleThumb(col.thumb, 128),
                                    contentDescription = col.title,
                                    decodePx = 128,
                                    modifier = Modifier.size(52.dp),
                                )
                                Spacer(Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = col.title,
                                        style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Bold),
                                        color = MusikColors.Text1,
                                    )
                                    Text(
                                        text = col.subtitle,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MusikColors.Text2,
                                    )
                                }
                            }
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
            title = { Text("Nuova playlist", color = MusikColors.Text1, fontWeight = FontWeight.Bold) },
            text = {
                OutlinedTextField(
                    value = newPlaylistName,
                    onValueChange = { newPlaylistName = it },
                    placeholder = { Text("Nome playlist", color = MusikColors.Text3) },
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
                    Text("Crea", color = accent, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { createDialogOpen = false }) {
                    Text("Annulla", color = MusikColors.Text2)
                }
            },
        )
    }
}

@Composable
fun PlayShuffleRow(onPlay: () -> Unit, onShuffle: () -> Unit) {
    val accent = MaterialTheme.colorScheme.primary
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .clip(RoundedCornerShape(12.dp))
                .background(accent)
                .clickable(onClick = onPlay)
                .padding(vertical = 11.dp),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(MusikIcons.Play, contentDescription = null, tint = Color.White, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(6.dp))
            Text("Riproduci", color = Color.White, fontWeight = FontWeight.Bold)
        }
        Row(
            modifier = Modifier
                .weight(1f)
                .clip(RoundedCornerShape(12.dp))
                .background(MusikColors.SurfaceRaised)
                .border(1.dp, MusikColors.StrokeStrong, RoundedCornerShape(12.dp))
                .clickable(onClick = onShuffle)
                .padding(vertical = 11.dp),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(MusikIcons.Shuffle, contentDescription = null, tint = MusikColors.Text1, modifier = Modifier.size(17.dp))
            Spacer(Modifier.width(6.dp))
            Text("Casuale", color = MusikColors.Text1, fontWeight = FontWeight.SemiBold)
        }
    }
}
