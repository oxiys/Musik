package com.musik.app.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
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
import com.musik.app.data.AppSettingsUi
import com.musik.app.data.DownloadedTrack
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.theme.MusikColors
import java.util.Locale

@Composable
fun SettingsScreen(
    settings: AppSettingsUi,
    downloads: Map<String, DownloadedTrack>,
    lyricsOffsetMs: Int,
    pcConnected: Boolean,
    pcDeviceName: String,
    overlayGranted: Boolean,
    onBack: () -> Unit,
    onPickDownloadFolder: () -> Unit,
    onResetDownloadFolder: () -> Unit,
    onClearCaches: () -> Unit,
    onSetDataSaver: (Boolean) -> Unit,
    onSetAudioOnlyRadio: (Boolean) -> Unit,
    onSetSleepTimer: (Int) -> Unit,
    onAdjustLyricsOffset: (Int) -> Unit,
    onRequestOverlay: () -> Unit,
    onOpenConnect: () -> Unit,
    bottomPadding: Dp,
) {
    val accent = MaterialTheme.colorScheme.primary

    BackHandler(onBack = onBack)

    val totalDownloadedMb = remember(downloads) {
        val bytes = downloads.values.sumOf { it.sizeBytes }
        String.format(Locale.US, "%.1f", bytes / (1024.0 * 1024.0))
    }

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
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    imageVector = MusikIcons.Back,
                    contentDescription = stringResource(R.string.back),
                    tint = MusikColors.Text1,
                )
            }
            Spacer(Modifier.width(4.dp))
            Text(
                text = stringResource(R.string.settings_title),
                style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.ExtraBold),
                color = MusikColors.Text1,
            )
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = bottomPadding + 24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            // Downloads & Storage
            item {
                SettingsSectionCard(title = stringResource(R.string.settings_downloads_section)) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Icon(
                                imageVector = MusikIcons.Folder,
                                contentDescription = null,
                                tint = accent,
                                modifier = Modifier.size(18.dp),
                            )
                            Spacer(Modifier.width(8.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = stringResource(R.string.settings_download_folder),
                                    style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                    color = MusikColors.Text1,
                                )
                                Text(
                                    text = settings.downloadFolderLabel.ifBlank {
                                        stringResource(R.string.settings_download_folder_default)
                                    },
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MusikColors.Text2,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            SettingsPillButton(
                                label = stringResource(R.string.settings_choose_folder),
                                selected = true,
                                accent = accent,
                                onClick = onPickDownloadFolder,
                            )
                            if (!settings.downloadTreeUri.isNullOrBlank()) {
                                SettingsPillButton(
                                    label = stringResource(R.string.reset),
                                    selected = false,
                                    accent = accent,
                                    onClick = onResetDownloadFolder,
                                )
                            }
                        }
                    }

                    HorizontalDivider(color = MusikColors.Stroke)

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = stringResource(R.string.settings_downloaded_tracks),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Text(
                                text = stringResource(R.string.settings_downloaded_summary, downloads.size, totalDownloadedMb),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                    }

                    HorizontalDivider(color = MusikColors.Stroke)

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
                            Text(
                                text = stringResource(R.string.settings_clear_cache),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Text(
                                text = stringResource(R.string.settings_clear_cache_desc),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                        SettingsPillButton(
                            label = stringResource(R.string.settings_clear_cache_btn),
                            selected = false,
                            accent = accent,
                            onClick = onClearCaches,
                        )
                    }
                }
            }

            // Playback (mirrors Desktop Settings)
            item {
                SettingsSectionCard(title = stringResource(R.string.settings_playback_section)) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            text = stringResource(R.string.settings_audio_quality),
                            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                            color = MusikColors.Text1,
                        )
                        Text(
                            text = stringResource(R.string.settings_audio_quality_desc),
                            style = MaterialTheme.typography.bodySmall,
                            color = MusikColors.Text2,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            SettingsPillButton(
                                label = stringResource(R.string.settings_quality_high),
                                selected = !settings.dataSaver,
                                accent = accent,
                                onClick = { onSetDataSaver(false) },
                            )
                            SettingsPillButton(
                                label = stringResource(R.string.settings_quality_saver),
                                selected = settings.dataSaver,
                                accent = accent,
                                onClick = { onSetDataSaver(true) },
                            )
                        }
                    }

                    HorizontalDivider(color = MusikColors.Stroke)

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
                            Text(
                                text = stringResource(R.string.settings_audio_only_radio),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Text(
                                text = stringResource(R.string.settings_audio_only_radio_desc),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                        Switch(
                            checked = settings.audioOnlyRadio,
                            onCheckedChange = onSetAudioOnlyRadio,
                            colors = SwitchDefaults.colors(
                                checkedThumbColor = Color.White,
                                checkedTrackColor = accent,
                            ),
                        )
                    }

                    HorizontalDivider(color = MusikColors.Stroke)

                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            text = stringResource(R.string.settings_sleep_timer),
                            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                            color = MusikColors.Text1,
                        )
                        Text(
                            text = stringResource(R.string.settings_sleep_timer_desc),
                            style = MaterialTheme.typography.bodySmall,
                            color = MusikColors.Text2,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            listOf(0, 15, 30, 45, 60).forEach { min ->
                                val label = if (min == 0) stringResource(R.string.settings_sleep_off) else "${min}m"
                                SettingsPillButton(
                                    label = label,
                                    selected = settings.sleepTimerMinutes == min,
                                    accent = accent,
                                    onClick = { onSetSleepTimer(min) },
                                )
                            }
                        }
                    }

                    HorizontalDivider(color = MusikColors.Stroke)

                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            text = stringResource(R.string.settings_lyrics_offset, lyricsOffsetMs),
                            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                            color = MusikColors.Text1,
                        )
                        Text(
                            text = stringResource(R.string.settings_lyrics_offset_desc),
                            style = MaterialTheme.typography.bodySmall,
                            color = MusikColors.Text2,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            SettingsPillButton("-100 ms", false, accent) { onAdjustLyricsOffset(-100) }
                            SettingsPillButton(stringResource(R.string.reset), false, accent) {
                                onAdjustLyricsOffset(-lyricsOffsetMs)
                            }
                            SettingsPillButton("+100 ms", false, accent) { onAdjustLyricsOffset(100) }
                        }
                    }
                }
            }

            // Connect, Dynamic Island, & Language
            item {
                val activeLang = remember {
                    Locale.getDefault().displayLanguage.replaceFirstChar { it.uppercase() }
                }
                SettingsSectionCard(title = stringResource(R.string.settings_connect_overlay_section)) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(onClick = onOpenConnect),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = stringResource(R.string.connect_title),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Text(
                                text = if (pcConnected) {
                                    stringResource(R.string.connected_to, pcDeviceName)
                                } else {
                                    stringResource(R.string.not_connected)
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = if (pcConnected) MusikColors.Green else MusikColors.Text2,
                            )
                        }
                        SettingsPillButton(
                            label = stringResource(R.string.settings_open_connect),
                            selected = pcConnected,
                            accent = if (pcConnected) MusikColors.Green else accent,
                            onClick = onOpenConnect,
                        )
                    }

                    HorizontalDivider(color = MusikColors.Stroke)

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(onClick = onRequestOverlay),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
                            Text(
                                text = stringResource(R.string.settings_island_title),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Text(
                                text = if (overlayGranted) {
                                    stringResource(R.string.settings_island_active)
                                } else {
                                    stringResource(R.string.settings_island_prompt)
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = if (overlayGranted) MusikColors.Green else MusikColors.Text2,
                            )
                        }
                        SettingsPillButton(
                            label = if (overlayGranted) {
                                stringResource(R.string.active_check)
                            } else {
                                stringResource(R.string.enable)
                            },
                            selected = overlayGranted,
                            accent = if (overlayGranted) MusikColors.Green else accent,
                            onClick = onRequestOverlay,
                        )
                    }

                    HorizontalDivider(color = MusikColors.Stroke)

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text(
                                text = stringResource(R.string.settings_language),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Text(
                                text = stringResource(R.string.settings_language_auto, activeLang),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                        Text(
                            text = stringResource(R.string.settings_version, "0.1.3"),
                            style = MaterialTheme.typography.labelSmall,
                            color = MusikColors.Text3,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsSectionCard(
    title: String,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(MusikColors.SurfaceRaised)
            .border(1.dp, MusikColors.Stroke, RoundedCornerShape(18.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.ExtraBold),
            color = MusikColors.Text1,
        )
        content()
    }
}

@Composable
private fun SettingsPillButton(
    label: String,
    selected: Boolean,
    accent: Color,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .background(if (selected) accent else MusikColors.Surface1)
            .border(1.dp, if (selected) accent else MusikColors.Stroke, RoundedCornerShape(999.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 6.dp),
    ) {
        Text(
            text = label,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            color = if (selected) Color.White else MusikColors.Text2,
        )
    }
}
