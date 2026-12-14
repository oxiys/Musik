package com.musik.app.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.R
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.ShelfUi
import com.musik.app.data.Track
import com.musik.app.ui.HomeArtistPill
import com.musik.app.ui.MusikUiState
import com.musik.app.ui.components.MediaCard
import com.musik.app.ui.components.MusikArtwork
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.artistLabel
import com.musik.app.ui.theme.MusikColors

@Composable
fun HomeScreen(
    ui: MusikUiState,
    currentTrackId: String?,
    pcConnected: Boolean,
    onSetFeedMode: (Int) -> Unit,
    onRefresh: () -> Unit,
    onOpenItem: (ShelfItemUi) -> Unit,
    onPlayTrack: (Track) -> Unit,
    onTrackMore: (Track) -> Unit = {},
    onOpenArtist: (Track) -> Unit,
    onOpenConnect: () -> Unit,
    bottomPadding: androidx.compose.ui.unit.Dp,
) {
    val accent = MaterialTheme.colorScheme.primary
    val isExplore = ui.feedMode == 1
    val loading = if (isExplore) ui.exploreLoading else ui.homeLoading
    val error = if (isExplore) ui.exploreError else ui.homeError
    val shelves: List<ShelfUi> = if (isExplore) ui.exploreShelves else ui.homeShelves
    val hasPersonalContent = !isExplore && (
        ui.homeQuickPicks.isNotEmpty() ||
            ui.homeTopArtists.isNotEmpty() ||
            ui.homeForYouTracks.isNotEmpty() ||
            ui.homeHeavyRotation.isNotEmpty()
        )

    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding(),
    ) {
        // Top Brand Bar with crisp Musik mark
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Image(
                painter = painterResource(R.drawable.musik_mark),
                contentDescription = "Musik",
                modifier = Modifier.size(34.dp),
            )
            Spacer(Modifier.width(10.dp))
            Text(
                text = "Musik",
                style = MaterialTheme.typography.headlineMedium.copy(
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 23.sp,
                ),
                color = MusikColors.Text1,
                modifier = Modifier.weight(1f),
            )

            Box {
                IconButton(onClick = onOpenConnect, modifier = Modifier.size(36.dp)) {
                    Icon(
                        imageVector = MusikIcons.Connect,
                        contentDescription = stringResource(R.string.connect_title),
                        tint = if (pcConnected) accent else MusikColors.Text1,
                        modifier = Modifier.size(21.dp),
                    )
                }
                if (pcConnected) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .padding(top = 6.dp, end = 6.dp)
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(MusikColors.Green),
                    )
                }
            }

            Spacer(Modifier.width(2.dp))
            IconButton(onClick = onRefresh, modifier = Modifier.size(34.dp)) {
                Icon(
                    imageVector = MusikIcons.Refresh,
                    contentDescription = stringResource(R.string.refresh),
                    tint = MusikColors.Text2,
                    modifier = Modifier.size(18.dp),
                )
            }
        }

        // Home / Esplora pill switcher
        Row(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            FeedChip(stringResource(R.string.feed_home), selected = ui.feedMode == 0, accent = accent) { onSetFeedMode(0) }
            FeedChip(stringResource(R.string.feed_explore), selected = ui.feedMode == 1, accent = accent) { onSetFeedMode(1) }
        }

        Spacer(Modifier.height(6.dp))

        when {
            ui.engineError != null -> {
                CenterMessage(
                    text = ui.engineError,
                    buttonLabel = stringResource(R.string.retry),
                    onAction = onRefresh,
                )
            }
            loading && shelves.isEmpty() && !hasPersonalContent -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = accent, strokeWidth = 2.5.dp)
                }
            }
            error != null && shelves.isEmpty() && !hasPersonalContent -> {
                CenterMessage(
                    text = stringResource(R.string.home_feed_error, error),
                    buttonLabel = stringResource(R.string.retry),
                    onAction = onRefresh,
                )
            }
            else -> {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(top = 6.dp, bottom = bottomPadding + 16.dp),
                    verticalArrangement = Arrangement.spacedBy(20.dp),
                ) {
                    // 1. Personalized Quick Picks 2x3 compact grid (instant from local SQLite, 0 network)
                    if (!isExplore && ui.homeQuickPicks.isNotEmpty()) {
                        item(key = "personal_quick_picks") {
                            Column(modifier = Modifier.padding(horizontal = 16.dp)) {
                                Text(
                                    text = stringResource(R.string.home_quick_picks),
                                    style = MaterialTheme.typography.titleMedium.copy(
                                        fontWeight = FontWeight.ExtraBold,
                                        fontSize = 18.sp,
                                    ),
                                    color = MusikColors.Text1,
                                    modifier = Modifier.padding(bottom = 10.dp),
                                )
                                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    ui.homeQuickPicks.chunked(2).forEach { pair ->
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        ) {
                                            pair.forEach { track ->
                                                QuickPickTile(
                                                    track = track,
                                                    isPlaying = track.id == currentTrackId,
                                                    accent = accent,
                                                    onClick = { onPlayTrack(track) },
                                                    onLongClick = { onTrackMore(track) },
                                                    modifier = Modifier.weight(1f),
                                                )
                                            }
                                            if (pair.size == 1) {
                                                Spacer(Modifier.weight(1f))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // 2. Personalized "Picked for you" discovery shelf (1 cached radio seed RPC)
                    if (!isExplore && ui.homeForYouTracks.isNotEmpty()) {
                        item(key = "personal_for_you") {
                            Column {
                                Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) {
                                    Text(
                                        text = stringResource(R.string.home_for_you),
                                        style = MaterialTheme.typography.titleMedium.copy(
                                            fontWeight = FontWeight.ExtraBold,
                                            fontSize = 18.sp,
                                        ),
                                        color = MusikColors.Text1,
                                    )
                                    if (ui.homeForYouSeedLabel.isNotBlank()) {
                                        Text(
                                            text = stringResource(R.string.home_based_on, ui.homeForYouSeedLabel),
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MusikColors.Text2,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                                LazyRow(
                                    contentPadding = PaddingValues(horizontal = 12.dp),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    items(ui.homeForYouTracks, key = { "fy-${it.id}" }) { tr ->
                                        MediaCard(
                                            item = ShelfItemUi.TrackItem(tr),
                                            onClick = { onPlayTrack(tr) },
                                            onLongClick = { onTrackMore(tr) },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // 3. Personalized "Your top artists" circular strip (0 network, from local profile)
                    if (!isExplore && ui.homeTopArtists.isNotEmpty()) {
                        item(key = "personal_top_artists") {
                            Column {
                                Text(
                                    text = stringResource(R.string.home_your_artists),
                                    style = MaterialTheme.typography.titleMedium.copy(
                                        fontWeight = FontWeight.ExtraBold,
                                        fontSize = 18.sp,
                                    ),
                                    color = MusikColors.Text1,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                                )
                                LazyRow(
                                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 4.dp),
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    items(ui.homeTopArtists, key = { "ta-${it.name.lowercase()}" }) { pill ->
                                        TopArtistChip(
                                            pill = pill,
                                            onClick = { onOpenArtist(pill.seedTrack) },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // 4. Personalized "Heavy rotation" shelf (pure SQLite, 0 network)
                    if (!isExplore && ui.homeHeavyRotation.size >= 3) {
                        item(key = "personal_heavy_rotation") {
                            Column {
                                Text(
                                    text = stringResource(R.string.home_heavy_rotation),
                                    style = MaterialTheme.typography.titleMedium.copy(
                                        fontWeight = FontWeight.ExtraBold,
                                        fontSize = 18.sp,
                                    ),
                                    color = MusikColors.Text1,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                                )
                                LazyRow(
                                    contentPadding = PaddingValues(horizontal = 12.dp),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    items(ui.homeHeavyRotation, key = { "hr-${it.id}" }) { tr ->
                                        MediaCard(
                                            item = ShelfItemUi.TrackItem(tr),
                                            onClick = { onPlayTrack(tr) },
                                            onLongClick = { onTrackMore(tr) },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // 5. YouTube Music discovery & charts shelves
                    items(shelves, key = { it.title }) { shelf ->
                        Column {
                            Text(
                                text = shelf.title,
                                style = MaterialTheme.typography.titleMedium.copy(
                                    fontWeight = FontWeight.ExtraBold,
                                    fontSize = 18.sp,
                                ),
                                color = MusikColors.Text1,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                            )
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 12.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                items(shelf.items, key = { "${it.id}-${it.title}" }) { item ->
                                    MediaCard(
                                        item = item,
                                        onClick = { onOpenItem(item) },
                                        onLongClick = if (item is ShelfItemUi.TrackItem) {
                                            { onTrackMore(item.track) }
                                        } else {
                                            null
                                        },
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

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun QuickPickTile(
    track: Track,
    isPlaying: Boolean,
    accent: Color,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(12.dp)
    val haptic = LocalHapticFeedback.current
    Row(
        modifier = modifier
            .height(54.dp)
            .clip(shape)
            .background(if (isPlaying) accent.copy(alpha = 0.16f) else MusikColors.Surface1)
            .border(1.dp, if (isPlaying) accent.copy(alpha = 0.45f) else MusikColors.Stroke, shape)
            .combinedClickable(
                onClick = onClick,
                onLongClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    onLongClick()
                },
            )
            .padding(end = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        MusikArtwork(
            url = track.sizedThumb(112),
            contentDescription = track.title,
            decodePx = 112,
            shape = RoundedCornerShape(topStart = 12.dp, bottomStart = 12.dp),
            modifier = Modifier.size(54.dp),
        )
        Spacer(Modifier.width(9.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = track.title,
                style = MaterialTheme.typography.labelLarge.copy(
                    fontWeight = FontWeight.Bold,
                    fontSize = 12.5.sp,
                ),
                color = if (isPlaying) accent else MusikColors.Text1,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = artistLabel(track),
                style = MaterialTheme.typography.labelSmall.copy(fontSize = 11.sp),
                color = MusikColors.Text2,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun TopArtistChip(
    pill: HomeArtistPill,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .width(88.dp)
            .clip(RoundedCornerShape(14.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        MusikArtwork(
            url = pill.thumbUrl,
            contentDescription = pill.name,
            decodePx = 180,
            shape = CircleShape,
            modifier = Modifier
                .size(78.dp)
                .border(1.dp, MusikColors.StrokeStrong, CircleShape),
        )
        Spacer(Modifier.height(6.dp))
        Text(
            text = pill.name,
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = FontWeight.SemiBold,
                fontSize = 12.sp,
            ),
            color = MusikColors.Text1,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun FeedChip(label: String, selected: Boolean, accent: Color, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .background(if (selected) accent else MusikColors.Surface1)
            .border(1.dp, if (selected) accent else MusikColors.Stroke, RoundedCornerShape(999.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 7.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            ),
            color = if (selected) Color.White else MusikColors.Text2,
        )
    }
}

@Composable
fun CenterMessage(text: String, buttonLabel: String? = null, onAction: (() -> Unit)? = null) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.bodyMedium,
            color = MusikColors.Text2,
        )
        if (buttonLabel != null && onAction != null) {
            Spacer(Modifier.height(14.dp))
            Button(
                onClick = onAction,
                colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary),
                shape = RoundedCornerShape(999.dp),
            ) {
                Text(buttonLabel, fontWeight = FontWeight.Bold, color = Color.White)
            }
        }
    }
}
