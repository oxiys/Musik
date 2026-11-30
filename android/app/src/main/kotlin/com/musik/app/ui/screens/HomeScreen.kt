package com.musik.app.ui.screens

import androidx.compose.foundation.Image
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
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.R
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.ShelfUi
import com.musik.app.ui.MusikUiState
import com.musik.app.ui.components.MediaCard
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.theme.MusikColors

@Composable
fun HomeScreen(
    ui: MusikUiState,
    pcConnected: Boolean,
    pcName: String,
    onSetFeedMode: (Int) -> Unit,
    onRefresh: () -> Unit,
    onOpenItem: (ShelfItemUi) -> Unit,
    onOpenConnect: () -> Unit,
    bottomPadding: androidx.compose.ui.unit.Dp,
) {
    val accent = MaterialTheme.colorScheme.primary
    val isExplore = ui.feedMode == 1
    val loading = if (isExplore) ui.exploreLoading else ui.homeLoading
    val error = if (isExplore) ui.exploreError else ui.homeError
    val shelves: List<ShelfUi> = if (isExplore) ui.exploreShelves else ui.homeShelves

    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding(),
    ) {
        // Top Brand Bar with transparent Musik icon mark (no text below)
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

            // Quick Connect status pill
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(999.dp))
                    .background(if (pcConnected) MusikColors.Green.copy(alpha = 0.16f) else MusikColors.Surface1)
                    .border(
                        1.dp,
                        if (pcConnected) MusikColors.Green.copy(alpha = 0.45f) else MusikColors.Stroke,
                        RoundedCornerShape(999.dp),
                    )
                    .clickable(onClick = onOpenConnect)
                    .padding(horizontal = 11.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(7.dp)
                        .clip(CircleShape)
                        .background(if (pcConnected) MusikColors.Green else MusikColors.Text3),
                )
                Spacer(Modifier.width(6.dp))
                Text(
                    text = if (pcConnected) pcName else "Connetti PC",
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = if (pcConnected) MusikColors.Green else MusikColors.Text2,
                )
            }

            Spacer(Modifier.width(4.dp))
            IconButton(onClick = onRefresh, modifier = Modifier.size(34.dp)) {
                Icon(
                    imageVector = MusikIcons.Refresh,
                    contentDescription = "Aggiorna",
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
            FeedChip("Home", selected = ui.feedMode == 0, accent = accent) { onSetFeedMode(0) }
            FeedChip("Esplora", selected = ui.feedMode == 1, accent = accent) { onSetFeedMode(1) }
        }

        Spacer(Modifier.height(6.dp))

        when {
            ui.engineError != null -> {
                CenterMessage(
                    text = ui.engineError,
                    buttonLabel = "Riprova",
                    onAction = onRefresh,
                )
            }
            loading && shelves.isEmpty() -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = accent, strokeWidth = 2.5.dp)
                }
            }
            error != null && shelves.isEmpty() -> {
                CenterMessage(
                    text = "Impossibile caricare il feed:\n$error",
                    buttonLabel = "Riprova",
                    onAction = onRefresh,
                )
            }
            else -> {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(top = 6.dp, bottom = bottomPadding + 16.dp),
                    verticalArrangement = Arrangement.spacedBy(20.dp),
                ) {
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
                                    MediaCard(item = item, onClick = { onOpenItem(item) })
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
