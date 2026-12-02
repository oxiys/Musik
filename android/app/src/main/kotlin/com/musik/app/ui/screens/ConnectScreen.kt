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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.R
import com.musik.app.connect.ConnectStatus
import com.musik.app.connect.ConnectUiState
import com.musik.app.connect.MusikConnectClient
import com.musik.app.data.formatDurationMs
import com.musik.app.ui.components.Mp3SyncedLyricsList
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.theme.MusikColors

@Composable
fun ConnectScreen(
    connectState: ConnectUiState,
    connect: MusikConnectClient,
    hasPhoneTrack: Boolean,
    overlayGranted: Boolean,
    onRequestOverlay: () -> Unit,
    onScanQr: () -> Unit,
    onHandoffPcToPhone: () -> Unit,
    onHandoffPhoneToPc: () -> Unit,
    bottomPadding: Dp,
) {
    val accent = MaterialTheme.colorScheme.primary
    var manualUrl by remember { mutableStateOf("") }
    var subTab by remember { mutableIntStateOf(0) } // 0 = Telecomando, 1 = Testi PC, 2 = Coda PC

    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding(),
    ) {
        // Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = stringResource(R.string.connect_title),
                    style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.ExtraBold),
                    color = MusikColors.Text1,
                )
                Text(
                    text = when (connectState.status) {
                        ConnectStatus.CONNECTED -> stringResource(R.string.connected_to, connectState.remote.deviceName)
                        ConnectStatus.CONNECTING -> stringResource(R.string.connecting_to, connectState.host)
                        ConnectStatus.AUTH_REVOKED -> stringResource(R.string.token_expired)
                        ConnectStatus.ERROR -> stringResource(R.string.not_connected)
                        ConnectStatus.DISCONNECTED -> stringResource(R.string.connect_subtitle)
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = if (connectState.isConnected) MusikColors.Green else MusikColors.Text2,
                )
            }
            if (connectState.isConnected) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .background(MusikColors.Danger.copy(alpha = 0.16f))
                        .border(1.dp, MusikColors.Danger.copy(alpha = 0.4f), RoundedCornerShape(999.dp))
                        .clickable { connect.disconnect(keepSaved = true) }
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                ) {
                    Text(stringResource(R.string.disconnect), fontSize = 12.sp, fontWeight = FontWeight.Bold, color = MusikColors.Danger)
                }
            }
        }

        if (!connectState.isConnected) {
            // Pairing card: Zero idle Wi-Fi battery drain until user taps Connetti / Scansiona QR
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = bottomPadding + 20.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                item {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(18.dp))
                            .background(MusikColors.SurfaceRaised)
                            .border(1.dp, MusikColors.StrokeStrong, RoundedCornerShape(18.dp))
                            .padding(18.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(62.dp)
                                .clip(CircleShape)
                                .background(accent.copy(alpha = 0.16f)),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(MusikIcons.QrCode, contentDescription = null, tint = accent, modifier = Modifier.size(30.dp))
                        }
                        Spacer(Modifier.height(12.dp))
                        Text(
                            text = stringResource(R.string.pair_qr_title),
                            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.ExtraBold),
                            color = MusikColors.Text1,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = stringResource(R.string.pair_qr_desc),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MusikColors.Text2,
                        )
                        Spacer(Modifier.height(16.dp))
                        Button(
                            onClick = onScanQr,
                            modifier = Modifier.fillMaxWidth().height(48.dp),
                            shape = RoundedCornerShape(14.dp),
                            colors = ButtonDefaults.buttonColors(containerColor = accent),
                        ) {
                            Icon(MusikIcons.QrCode, contentDescription = null, tint = Color.White, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(8.dp))
                            Text(stringResource(R.string.scan_qr_button), color = Color.White, fontWeight = FontWeight.Bold)
                        }

                        if (connectState.hasSavedPeer) {
                            Spacer(Modifier.height(10.dp))
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(MusikColors.Surface1)
                                    .border(1.dp, MusikColors.StrokeStrong, RoundedCornerShape(14.dp))
                                    .clickable { connect.reconnectSaved() }
                                    .padding(vertical = 12.dp),
                                horizontalArrangement = Arrangement.Center,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                if (connectState.status == ConnectStatus.CONNECTING) {
                                    CircularProgressIndicator(color = accent, strokeWidth = 2.dp, modifier = Modifier.size(16.dp))
                                    Spacer(Modifier.width(8.dp))
                                }
                                Text(
                                    text = stringResource(R.string.reconnect_to, connectState.host, connectState.port),
                                    color = MusikColors.Text1,
                                    fontWeight = FontWeight.SemiBold,
                                    fontSize = 13.5.sp,
                                )
                            }
                        }

                        connectState.errorMessage?.let { err ->
                            Spacer(Modifier.height(10.dp))
                            Text(text = err, color = MusikColors.Danger, fontSize = 12.5.sp)
                        }
                    }
                }

                item {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(18.dp))
                            .background(MusikColors.SurfacePanel)
                            .border(1.dp, MusikColors.Stroke, RoundedCornerShape(18.dp))
                            .padding(16.dp),
                    ) {
                        Text(
                            text = stringResource(R.string.paste_link_hint),
                            style = MaterialTheme.typography.labelMedium,
                            color = MusikColors.Text2,
                        )
                        Spacer(Modifier.height(8.dp))
                        OutlinedTextField(
                            value = manualUrl,
                            onValueChange = { manualUrl = it },
                            placeholder = { Text("http://192.168.1.x:47123/?token=...", color = MusikColors.Text3, fontSize = 13.sp) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(Modifier.height(10.dp))
                        Button(
                            onClick = {
                                if (manualUrl.isNotBlank()) connect.connectFromPairUrl(manualUrl)
                            },
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp),
                            colors = ButtonDefaults.buttonColors(containerColor = MusikColors.SurfaceRaised),
                        ) {
                            Text(stringResource(R.string.connect_manually), color = MusikColors.Text1, fontWeight = FontWeight.SemiBold)
                        }
                    }
                }

                item {
                    DynamicIslandOverlayCard(
                        overlayGranted = overlayGranted,
                        accent = accent,
                        onRequestOverlay = onRequestOverlay,
                    )
                }
            }
        } else {
            // Connected: Live PC Remote Controller + 2-Way Handoff + Synced PC Lyrics
            val remote = connectState.remote
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(
                    stringResource(R.string.remote_tab),
                    stringResource(R.string.pc_lyrics_tab),
                    stringResource(R.string.pc_queue_tab, remote.queue.size),
                ).forEachIndexed { idx, label ->
                    val selected = subTab == idx
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(999.dp))
                            .background(if (selected) accent else MusikColors.Surface1)
                            .clickable { subTab = idx }
                            .padding(horizontal = 14.dp, vertical = 6.dp),
                    ) {
                        Text(label, fontSize = 12.sp, fontWeight = FontWeight.Bold, color = if (selected) Color.White else MusikColors.Text2)
                    }
                }
            }

            Spacer(Modifier.height(6.dp))

            when (subTab) {
                0 -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = bottomPadding + 20.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        // PC Now Playing Card
                        item {
                            val np = remote.nowPlaying
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(20.dp))
                                    .background(MusikColors.SurfaceRaised)
                                    .border(1.dp, MusikColors.StrokeStrong, RoundedCornerShape(20.dp))
                                    .padding(16.dp),
                            ) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    MusikArtwork(
                                        url = np?.coverUrl?.ifBlank { np.thumbUrl }.orEmpty(),
                                        contentDescription = np?.title,
                                        decodePx = 220,
                                        shape = RoundedCornerShape(14.dp),
                                        modifier = Modifier.size(72.dp),
                                    )
                                    Spacer(Modifier.width(14.dp))
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = np?.title ?: stringResource(R.string.no_pc_track),
                                            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.ExtraBold),
                                            color = MusikColors.Text1,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            text = np?.artist ?: stringResource(R.string.select_or_handoff),
                                            style = MaterialTheme.typography.bodyMedium,
                                            color = MusikColors.Text2,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        if (remote.codecBadge.isNotBlank()) {
                                            Spacer(Modifier.height(4.dp))
                                            Text(remote.codecBadge, fontSize = 11.sp, fontWeight = FontWeight.Bold, color = accent)
                                        }
                                    }
                                    IconButton(onClick = { connect.toggleLikeCurrent() }) {
                                        Icon(
                                            imageVector = if (remote.liked) MusikIcons.HeartFilled else MusikIcons.HeartOutline,
                                            contentDescription = stringResource(R.string.like),
                                            tint = if (remote.liked) accent else MusikColors.Text2,
                                            modifier = Modifier.size(22.dp),
                                        )
                                    }
                                }

                                Spacer(Modifier.height(12.dp))
                                val dur = remote.durMs.coerceAtLeast(1L)
                                Slider(
                                    value = (remote.posMs.toFloat() / dur.toFloat()).coerceIn(0f, 1f),
                                    onValueChange = { frac -> connect.seekMs((frac * dur).toLong()) },
                                    colors = SliderDefaults.colors(
                                        thumbColor = Color.White,
                                        activeTrackColor = accent,
                                        inactiveTrackColor = MusikColors.Surface2,
                                    ),
                                )
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(formatDurationMs(remote.posMs), fontSize = 11.sp, color = MusikColors.Text3)
                                    Text(formatDurationMs(remote.durMs), fontSize = 11.sp, color = MusikColors.Text3)
                                }

                                Spacer(Modifier.height(8.dp))
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    IconButton(onClick = { connect.toggleShuffle() }) {
                                        Icon(MusikIcons.Shuffle, contentDescription = stringResource(R.string.shuffle), tint = if (remote.shuffle) accent else MusikColors.Text2, modifier = Modifier.size(20.dp))
                                    }
                                    IconButton(onClick = { connect.previous() }) {
                                        Icon(MusikIcons.Previous, contentDescription = stringResource(R.string.previous), tint = MusikColors.Text1, modifier = Modifier.size(26.dp))
                                    }
                                    Box(
                                        modifier = Modifier
                                            .size(58.dp)
                                            .clip(CircleShape)
                                            .background(Color.White)
                                            .clickable { connect.playPause() },
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            imageVector = if (remote.isPlaying) MusikIcons.Pause else MusikIcons.Play,
                                            contentDescription = stringResource(if (remote.isPlaying) R.string.pause else R.string.play),
                                            tint = MusikColors.BgBase,
                                            modifier = Modifier.size(26.dp),
                                        )
                                    }
                                    IconButton(onClick = { connect.next() }) {
                                        Icon(MusikIcons.Next, contentDescription = stringResource(R.string.next), tint = MusikColors.Text1, modifier = Modifier.size(26.dp))
                                    }
                                    IconButton(onClick = { connect.cycleRepeat() }) {
                                        Icon(MusikIcons.Repeat, contentDescription = stringResource(R.string.repeat), tint = if (remote.repeat != "off") accent else MusikColors.Text2, modifier = Modifier.size(20.dp))
                                    }
                                }

                                Spacer(Modifier.height(10.dp))
                                // PC Volume Row
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    IconButton(onClick = { connect.toggleMute() }, modifier = Modifier.size(34.dp)) {
                                        Icon(
                                            imageVector = if (remote.muted || remote.volume <= 0.01f) MusikIcons.VolumeMute else MusikIcons.Volume,
                                            contentDescription = "Volume PC",
                                            tint = MusikColors.Text2,
                                            modifier = Modifier.size(19.dp),
                                        )
                                    }
                                    Slider(
                                        value = if (remote.muted) 0f else remote.volume.coerceIn(0f, 1f),
                                        onValueChange = { connect.setVolume(it) },
                                        modifier = Modifier.weight(1f),
                                        colors = SliderDefaults.colors(
                                            thumbColor = Color.White,
                                            activeTrackColor = Color.White,
                                            inactiveTrackColor = MusikColors.Surface2,
                                        ),
                                    )
                                    Text(
                                        text = "${(remote.volume * 100).toInt()}%",
                                        fontSize = 11.5.sp,
                                        color = MusikColors.Text3,
                                        modifier = Modifier.width(36.dp),
                                    )
                                }
                            }
                        }

                        // 2-Way Handoff Card (PC <-> Smartphone)
                        item {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(18.dp))
                                    .background(MusikColors.SurfacePanel)
                                    .border(1.dp, MusikColors.Stroke, RoundedCornerShape(18.dp))
                                    .padding(14.dp),
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Text(
                                    text = stringResource(R.string.handoff_title),
                                    style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                                    color = MusikColors.Text1,
                                )
                                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                    Button(
                                        onClick = onHandoffPcToPhone,
                                        enabled = remote.nowPlaying != null,
                                        modifier = Modifier.weight(1f),
                                        shape = RoundedCornerShape(12.dp),
                                        colors = ButtonDefaults.buttonColors(containerColor = accent),
                                    ) {
                                        Text(stringResource(R.string.listen_here), color = Color.White, fontWeight = FontWeight.Bold, fontSize = 13.sp)
                                    }
                                    Button(
                                        onClick = onHandoffPhoneToPc,
                                        enabled = hasPhoneTrack,
                                        modifier = Modifier.weight(1f),
                                        shape = RoundedCornerShape(12.dp),
                                        colors = ButtonDefaults.buttonColors(containerColor = MusikColors.SurfaceRaised),
                                    ) {
                                        Text(stringResource(R.string.send_to_pc_btn), color = MusikColors.Text1, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                                    }
                                }
                            }
                        }

                        item {
                            DynamicIslandOverlayCard(
                                overlayGranted = overlayGranted,
                                accent = accent,
                                onRequestOverlay = onRequestOverlay,
                            )
                        }
                    }
                }
                1 -> {
                    if (remote.lyricsLines.isNotEmpty()) {
                        Mp3SyncedLyricsList(
                            lines = remote.lyricsLines,
                            activeIndex = remote.lyricsActiveIndex,
                            onSeekMs = { connect.seekMs(it) },
                            modifier = Modifier.fillMaxSize().padding(bottom = bottomPadding),
                            topPadding = 24.dp,
                        )
                    } else {
                        CenterMessage(stringResource(R.string.no_pc_synced_lyrics))
                    }
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 6.dp, bottom = bottomPadding + 16.dp),
                    ) {
                        itemsIndexed(remote.queue, key = { i, t -> "$i-${t.id}" }) { idx, tr ->
                            val isCur = idx == remote.queueIndex
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(if (isCur) accent.copy(alpha = 0.16f) else Color.Transparent)
                                    .clickable { connect.playQueueIndex(idx) }
                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                MusikArtwork(
                                    url = tr.thumbUrl,
                                    contentDescription = tr.title,
                                    decodePx = 96,
                                    modifier = Modifier.size(44.dp),
                                )
                                Spacer(Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = tr.title,
                                        color = if (isCur) accent else MusikColors.Text1,
                                        fontWeight = if (isCur) FontWeight.Bold else FontWeight.Medium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = tr.artist,
                                        color = MusikColors.Text2,
                                        fontSize = 12.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DynamicIslandOverlayCard(
    overlayGranted: Boolean,
    accent: Color,
    onRequestOverlay: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(MusikColors.SurfacePanel)
            .border(1.dp, MusikColors.Stroke, RoundedCornerShape(18.dp))
            .clickable(onClick = onRequestOverlay)
            .padding(16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = stringResource(R.string.settings_island_title),
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                color = MusikColors.Text1,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = if (overlayGranted) {
                    stringResource(R.string.settings_island_active)
                } else {
                    stringResource(R.string.settings_island_prompt)
                },
                style = MaterialTheme.typography.labelSmall,
                color = if (overlayGranted) MusikColors.Green else MusikColors.Text2,
            )
        }
        Spacer(Modifier.width(10.dp))
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(999.dp))
                .background(if (overlayGranted) MusikColors.Green.copy(alpha = 0.16f) else accent.copy(alpha = 0.18f))
                .border(
                    1.dp,
                    if (overlayGranted) MusikColors.Green.copy(alpha = 0.45f) else accent.copy(alpha = 0.5f),
                    RoundedCornerShape(999.dp),
                )
                .padding(horizontal = 12.dp, vertical = 6.dp),
        ) {
            Text(
                text = stringResource(if (overlayGranted) R.string.active_check else R.string.enable),
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                color = if (overlayGranted) MusikColors.Green else accent,
            )
        }
    }
}
