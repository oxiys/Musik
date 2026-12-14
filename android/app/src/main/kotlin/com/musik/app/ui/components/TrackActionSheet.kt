package com.musik.app.ui.components

import android.content.Intent
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.R
import com.musik.app.data.LocalPlaylist
import com.musik.app.data.Track
import com.musik.app.data.formatDurationSec
import com.musik.app.ui.TrackMenuContext
import com.musik.app.ui.TrackMenuState
import com.musik.app.ui.theme.MusikColors

/**
 * Floating dark bottom sheet for track context actions and multi-select playlist management.
 * Zero GPU blur, zero idle allocations (composed strictly while `menu.track != null`).
 */
@Composable
fun TrackActionSheet(
    menu: TrackMenuState,
    playlists: List<LocalPlaylist>,
    playlistCovers: Map<Long, List<String>> = emptyMap(),
    isLiked: Boolean,
    isDownloaded: Boolean,
    isDownloading: Boolean,
    pcConnected: Boolean,
    pcDeviceName: String,
    onDismiss: () -> Unit,
    onOpenPlaylistPicker: () -> Unit,
    onExitPlaylistPicker: () -> Unit,
    onTogglePlaylist: (Long) -> Unit,
    onCreatePlaylist: (String) -> Unit,
    onSavePlaylists: () -> Unit,
    onToggleLike: (Track) -> Unit,
    onToggleDownload: (Track) -> Unit,
    onPlayNext: (Track) -> Unit,
    onAddToQueue: (Track) -> Unit,
    onStartRadio: (Track) -> Unit,
    onOpenArtist: (Track) -> Unit,
    onOpenAlbum: (Track) -> Unit,
    onSendToPc: (Track) -> Unit,
    onRemoveContextual: () -> Unit,
) {
    val track = menu.track ?: return
    val accent = MaterialTheme.colorScheme.primary
    val haptic = LocalHapticFeedback.current
    val context = LocalContext.current

    var dragOffsetY by remember(track.id, menu.playlistMode) { mutableFloatStateOf(0f) }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.62f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss,
            ),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .imePadding()
                .padding(horizontal = 10.dp)
                .navigationBarsPadding()
                .padding(bottom = 10.dp)
                .graphicsLayer { translationY = dragOffsetY.coerceAtLeast(0f) }
                .clip(RoundedCornerShape(24.dp))
                .background(Color(0xFF121218))
                .border(1.dp, MusikColors.StrokeStrong, RoundedCornerShape(24.dp))
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                ),
        ) {
            // Swipe-down drag handle
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .pointerInput(track.id) {
                        detectVerticalDragGestures(
                            onVerticalDrag = { _, dragAmount ->
                                dragOffsetY = (dragOffsetY + dragAmount).coerceAtLeast(0f)
                            },
                            onDragEnd = {
                                if (dragOffsetY > 110f) {
                                    onDismiss()
                                } else {
                                    dragOffsetY = 0f
                                }
                            },
                            onDragCancel = { dragOffsetY = 0f },
                        )
                    }
                    .padding(top = 10.dp, bottom = 6.dp),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    modifier = Modifier
                        .width(38.dp)
                        .height(4.dp)
                        .clip(RoundedCornerShape(999.dp))
                        .background(Color.White.copy(alpha = 0.22f)),
                )
            }

            AnimatedContent(
                targetState = menu.playlistMode,
                transitionSpec = {
                    fadeIn(tween(150)) togetherWith fadeOut(tween(110))
                },
                label = "trackSheetMode",
            ) { inPlaylistPicker ->
                if (!inPlaylistPicker) {
                    TrackActionsView(
                        track = track,
                        contextType = menu.context,
                        isLiked = isLiked,
                        isDownloaded = isDownloaded,
                        isDownloading = isDownloading,
                        pcConnected = pcConnected,
                        pcDeviceName = pcDeviceName,
                        accent = accent,
                        onOpenPlaylistPicker = onOpenPlaylistPicker,
                        onToggleLike = {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onToggleLike(track)
                        },
                        onPlayNext = {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onPlayNext(track)
                            onDismiss()
                        },
                        onToggleDownload = {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onToggleDownload(track)
                        },
                        onAddToQueue = {
                            onAddToQueue(track)
                            onDismiss()
                        },
                        onStartRadio = {
                            onStartRadio(track)
                            onDismiss()
                        },
                        onOpenArtist = {
                            onDismiss()
                            onOpenArtist(track)
                        },
                        onOpenAlbum = {
                            onDismiss()
                            onOpenAlbum(track)
                        },
                        onSendToPc = {
                            onSendToPc(track)
                            onDismiss()
                        },
                        onShare = {
                            val shareText = "${track.title} – ${track.artistDisplay}\nhttps://music.youtube.com/watch?v=${track.id}"
                            val sendIntent = Intent(Intent.ACTION_SEND).apply {
                                type = "text/plain"
                                putExtra(Intent.EXTRA_SUBJECT, track.title)
                                putExtra(Intent.EXTRA_TEXT, shareText)
                            }
                            runCatching {
                                context.startActivity(Intent.createChooser(sendIntent, null))
                            }
                            onDismiss()
                        },
                        onRemoveContextual = {
                            onRemoveContextual()
                            onDismiss()
                        },
                    )
                } else {
                    MultiPlaylistPickerView(
                        track = track,
                        menu = menu,
                        playlists = playlists,
                        playlistCovers = playlistCovers,
                        accent = accent,
                        onBack = onExitPlaylistPicker,
                        onTogglePlaylist = { id ->
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onTogglePlaylist(id)
                        },
                        onCreatePlaylist = onCreatePlaylist,
                        onSave = onSavePlaylists,
                    )
                }
            }
        }
    }
}

@Composable
private fun TrackActionsView(
    track: Track,
    contextType: TrackMenuContext,
    isLiked: Boolean,
    isDownloaded: Boolean,
    isDownloading: Boolean,
    pcConnected: Boolean,
    pcDeviceName: String,
    accent: Color,
    onOpenPlaylistPicker: () -> Unit,
    onToggleLike: () -> Unit,
    onPlayNext: () -> Unit,
    onToggleDownload: () -> Unit,
    onAddToQueue: () -> Unit,
    onStartRadio: () -> Unit,
    onOpenArtist: () -> Unit,
    onOpenAlbum: () -> Unit,
    onSendToPc: () -> Unit,
    onShare: () -> Unit,
    onRemoveContextual: () -> Unit,
) {
    val canOpenArtist = !track.primaryArtistId.isNullOrBlank() || track.hasValidArtist()
    val canOpenAlbum = !track.albumId.isNullOrBlank()

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(bottom = 10.dp),
    ) {
        // Track Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            MusikArtwork(
                url = track.sizedThumb(140),
                contentDescription = track.title,
                decodePx = 140,
                shape = RoundedCornerShape(11.dp),
                modifier = Modifier.size(54.dp),
            )
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.titleMedium.copy(
                        fontWeight = FontWeight.Bold,
                        fontSize = 15.5.sp,
                    ),
                    color = MusikColors.Text1,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(3.dp))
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
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (isDownloaded) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(999.dp))
                                .background(MusikColors.Green.copy(alpha = 0.16f))
                                .padding(horizontal = 6.dp, vertical = 1.5.dp),
                        ) {
                            Text(
                                text = stringResource(R.string.offline_badge),
                                fontSize = 10.sp,
                                fontWeight = FontWeight.Bold,
                                color = MusikColors.Green,
                            )
                        }
                    }
                    Text(
                        text = sub,
                        style = MaterialTheme.typography.bodySmall,
                        color = MusikColors.Text2,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }

        Spacer(Modifier.height(6.dp))

        // 4 Quick Action Pills
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            QuickActionTile(
                icon = MusikIcons.PlaylistAdd,
                label = stringResource(R.string.action_add_to_playlist),
                tint = accent,
                containerColor = accent.copy(alpha = 0.14f),
                borderColor = accent.copy(alpha = 0.36f),
                onClick = onOpenPlaylistPicker,
                modifier = Modifier.weight(1f),
            )
            QuickActionTile(
                icon = if (isLiked) MusikIcons.HeartFilled else MusikIcons.HeartOutline,
                label = stringResource(if (isLiked) R.string.action_liked else R.string.action_like),
                tint = if (isLiked) accent else MusikColors.Text1,
                containerColor = if (isLiked) accent.copy(alpha = 0.12f) else MusikColors.Surface1,
                borderColor = if (isLiked) accent.copy(alpha = 0.30f) else MusikColors.Stroke,
                onClick = onToggleLike,
                modifier = Modifier.weight(1f),
            )
            QuickActionTile(
                icon = MusikIcons.PlayNext,
                label = stringResource(R.string.action_play_next),
                tint = MusikColors.Text1,
                containerColor = MusikColors.Surface1,
                borderColor = MusikColors.Stroke,
                onClick = onPlayNext,
                modifier = Modifier.weight(1f),
            )
            QuickActionTile(
                icon = if (isDownloaded) MusikIcons.Check else MusikIcons.Download,
                label = stringResource(
                    when {
                        isDownloading -> R.string.action_downloading
                        isDownloaded -> R.string.downloaded
                        else -> R.string.action_offline
                    },
                ),
                tint = if (isDownloaded) MusikColors.Green else MusikColors.Text1,
                containerColor = if (isDownloaded) MusikColors.Green.copy(alpha = 0.12f) else MusikColors.Surface1,
                borderColor = if (isDownloaded) MusikColors.Green.copy(alpha = 0.32f) else MusikColors.Stroke,
                loading = isDownloading,
                onClick = onToggleDownload,
                modifier = Modifier.weight(1f),
            )
        }

        Spacer(Modifier.height(12.dp))
        HorizontalDivider(color = MusikColors.Stroke, modifier = Modifier.padding(horizontal = 16.dp))
        Spacer(Modifier.height(4.dp))

        // Secondary action list
        ActionListItem(
            icon = MusikIcons.QueueAdd,
            label = stringResource(R.string.action_add_to_queue),
            onClick = onAddToQueue,
        )
        ActionListItem(
            icon = MusikIcons.Radio,
            label = stringResource(R.string.action_start_radio),
            onClick = onStartRadio,
        )
        if (canOpenArtist) {
            ActionListItem(
                icon = MusikIcons.Artist,
                label = stringResource(R.string.action_go_to_artist),
                onClick = onOpenArtist,
            )
        }
        if (canOpenAlbum) {
            ActionListItem(
                icon = MusikIcons.Album,
                label = stringResource(R.string.action_go_to_album),
                onClick = onOpenAlbum,
            )
        }
        if (pcConnected) {
            ActionListItem(
                icon = MusikIcons.Connect,
                label = stringResource(R.string.action_send_to_pc, pcDeviceName.ifBlank { "PC" }),
                iconTint = MusikColors.Green,
                labelColor = MusikColors.Green,
                onClick = onSendToPc,
            )
        }
        ActionListItem(
            icon = MusikIcons.Share,
            label = stringResource(R.string.action_share),
            onClick = onShare,
        )

        if (contextType != TrackMenuContext.GENERAL) {
            Spacer(Modifier.height(2.dp))
            HorizontalDivider(color = MusikColors.Stroke, modifier = Modifier.padding(horizontal = 16.dp))
            Spacer(Modifier.height(2.dp))
            ActionListItem(
                icon = MusikIcons.Trash,
                label = stringResource(
                    if (contextType == TrackMenuContext.LOCAL_PLAYLIST) {
                        R.string.action_remove_from_playlist
                    } else {
                        R.string.action_remove_from_recent
                    },
                ),
                iconTint = MusikColors.Danger,
                labelColor = MusikColors.Danger,
                onClick = onRemoveContextual,
            )
        }
    }
}

@Composable
private fun MultiPlaylistPickerView(
    track: Track,
    menu: TrackMenuState,
    playlists: List<LocalPlaylist>,
    playlistCovers: Map<Long, List<String>>,
    accent: Color,
    onBack: () -> Unit,
    onTogglePlaylist: (Long) -> Unit,
    onCreatePlaylist: (String) -> Unit,
    onSave: () -> Unit,
) {
    var creatingNew by remember { mutableStateOf(false) }
    var newName by remember { mutableStateOf("") }

    val addedCount = (menu.selectedPlaylistIds - menu.initialPlaylistIds).size
    val removedCount = (menu.initialPlaylistIds - menu.selectedPlaylistIds).size
    val changeCount = addedCount + removedCount

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(bottom = 14.dp),
    ) {
        // Picker Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 6.dp, end = 16.dp, top = 2.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack, modifier = Modifier.size(38.dp)) {
                Icon(
                    imageVector = MusikIcons.Back,
                    contentDescription = stringResource(R.string.back),
                    tint = MusikColors.Text1,
                    modifier = Modifier.size(20.dp),
                )
            }
            Spacer(Modifier.width(4.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = stringResource(R.string.playlist_picker_title),
                    style = MaterialTheme.typography.titleMedium.copy(
                        fontWeight = FontWeight.ExtraBold,
                        fontSize = 16.sp,
                    ),
                    color = MusikColors.Text1,
                    maxLines = 1,
                )
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.labelSmall,
                    color = MusikColors.Text2,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        // Inline "+ New playlist" creator
        if (!creatingNew) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .background(accent.copy(alpha = 0.12f))
                    .border(1.dp, accent.copy(alpha = 0.34f), RoundedCornerShape(14.dp))
                    .clickable { creatingNew = true }
                    .padding(horizontal = 14.dp, vertical = 11.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(CircleShape)
                        .background(accent),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = MusikIcons.Add,
                        contentDescription = null,
                        tint = Color.White,
                        modifier = Modifier.size(16.dp),
                    )
                }
                Spacer(Modifier.width(12.dp))
                Text(
                    text = stringResource(R.string.playlist_picker_new),
                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Bold),
                    color = Color.White,
                )
            }
        } else {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = newName,
                    onValueChange = { newName = it },
                    placeholder = {
                        Text(
                            text = stringResource(R.string.new_playlist_hint),
                            color = MusikColors.Text3,
                            fontSize = 13.5.sp,
                        )
                    },
                    singleLine = true,
                    shape = RoundedCornerShape(12.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedBorderColor = accent,
                        unfocusedBorderColor = MusikColors.StrokeStrong,
                        focusedTextColor = MusikColors.Text1,
                        unfocusedTextColor = MusikColors.Text1,
                        cursorColor = accent,
                    ),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(
                        onDone = {
                            if (newName.isNotBlank()) {
                                onCreatePlaylist(newName.trim())
                                newName = ""
                                creatingNew = false
                            }
                        },
                    ),
                    modifier = Modifier.weight(1f),
                )
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(12.dp))
                        .background(if (newName.isNotBlank()) accent else MusikColors.Surface2)
                        .clickable(enabled = newName.isNotBlank()) {
                            onCreatePlaylist(newName.trim())
                            newName = ""
                            creatingNew = false
                        }
                        .padding(horizontal = 14.dp, vertical = 14.dp),
                ) {
                    Text(
                        text = stringResource(R.string.create),
                        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                        color = if (newName.isNotBlank()) Color.White else MusikColors.Text3,
                    )
                }
                IconButton(
                    onClick = {
                        newName = ""
                        creatingNew = false
                    },
                    modifier = Modifier.size(34.dp),
                ) {
                    Icon(
                        imageVector = MusikIcons.Close,
                        contentDescription = stringResource(R.string.cancel),
                        tint = MusikColors.Text2,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }

        Spacer(Modifier.height(6.dp))

        // Playlists checkbox list
        when {
            menu.membershipLoading -> {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(120.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator(color = accent, strokeWidth = 2.2.dp, modifier = Modifier.size(26.dp))
                }
            }
            playlists.isEmpty() -> {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 24.dp, vertical = 28.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = stringResource(R.string.playlist_picker_empty),
                        style = MaterialTheme.typography.bodySmall,
                        color = MusikColors.Text3,
                        textAlign = TextAlign.Center,
                    )
                }
            }
            else -> {
                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 300.dp),
                ) {
                    items(playlists, key = { "pl-pick-${it.id}" }) { pl ->
                        val selected = pl.id in menu.selectedPlaylistIds
                        val covers = playlistCovers[pl.id]
                            ?: menu.playlistThumbs[pl.id]?.takeIf { it.isNotBlank() }?.let(::listOf)
                            ?: emptyList()
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onTogglePlaylist(pl.id) }
                                .padding(horizontal = 16.dp, vertical = 9.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            PlaylistCoverArtwork(
                                coverUrls = covers,
                                contentDescription = pl.name,
                                size = 44.dp,
                                cornerRadius = 9.dp,
                            )
                            Spacer(Modifier.width(12.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = pl.name,
                                    style = MaterialTheme.typography.bodyLarge.copy(
                                        fontWeight = if (selected) FontWeight.Bold else FontWeight.SemiBold,
                                        fontSize = 14.5.sp,
                                    ),
                                    color = if (selected) Color.White else MusikColors.Text1,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = stringResource(R.string.songs_count, pl.trackCount),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MusikColors.Text2,
                                )
                            }
                            Spacer(Modifier.width(10.dp))
                            Box(
                                modifier = Modifier
                                    .size(24.dp)
                                    .clip(RoundedCornerShape(7.dp))
                                    .background(if (selected) accent else Color.Transparent)
                                    .border(
                                        width = 1.6.dp,
                                        color = if (selected) accent else MusikColors.Text3,
                                        shape = RoundedCornerShape(7.dp),
                                    ),
                                contentAlignment = Alignment.Center,
                            ) {
                                if (selected) {
                                    Icon(
                                        imageVector = MusikIcons.Check,
                                        contentDescription = null,
                                        tint = Color.White,
                                        modifier = Modifier.size(15.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        Spacer(Modifier.height(10.dp))

        // Primary Save / Done button
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .height(46.dp)
                .clip(RoundedCornerShape(999.dp))
                .background(if (changeCount > 0) accent else MusikColors.SurfaceRaised)
                .border(
                    1.dp,
                    if (changeCount > 0) accent else MusikColors.StrokeStrong,
                    RoundedCornerShape(999.dp),
                )
                .clickable(enabled = !menu.savingPlaylists, onClick = onSave),
            contentAlignment = Alignment.Center,
        ) {
            if (menu.savingPlaylists) {
                CircularProgressIndicator(color = Color.White, strokeWidth = 2.dp, modifier = Modifier.size(20.dp))
            } else {
                Text(
                    text = if (changeCount > 0) {
                        stringResource(R.string.playlist_picker_save_count, changeCount)
                    } else {
                        stringResource(R.string.playlist_picker_save)
                    },
                    style = MaterialTheme.typography.labelLarge.copy(
                        fontWeight = FontWeight.Bold,
                        fontSize = 14.5.sp,
                    ),
                    color = Color.White,
                )
            }
        }
    }
}

@Composable
private fun QuickActionTile(
    icon: ImageVector,
    label: String,
    tint: Color,
    containerColor: Color,
    borderColor: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    loading: Boolean = false,
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(containerColor)
            .border(1.dp, borderColor, RoundedCornerShape(14.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 4.dp, vertical = 11.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        if (loading) {
            CircularProgressIndicator(color = tint, strokeWidth = 2.dp, modifier = Modifier.size(19.dp))
        } else {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = tint,
                modifier = Modifier.size(20.dp),
            )
        }
        Spacer(Modifier.height(5.dp))
        Text(
            text = label,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
            color = tint,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun ActionListItem(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    iconTint: Color = MusikColors.Text2,
    labelColor: Color = MusikColors.Text1,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 18.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = iconTint,
            modifier = Modifier.size(20.dp),
        )
        Spacer(Modifier.width(14.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge.copy(
                fontWeight = FontWeight.Medium,
                fontSize = 14.5.sp,
            ),
            color = labelColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
    }
}
