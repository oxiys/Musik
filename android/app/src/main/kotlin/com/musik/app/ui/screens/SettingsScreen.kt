package com.musik.app.ui.screens

import androidx.compose.foundation.background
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.R
import com.musik.app.data.AppSettingsUi
import com.musik.app.data.DownloadedTrack
import com.musik.app.data.ImportProgressUi
import com.musik.app.data.UpdateUiState
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.pressScale
import com.musik.app.ui.theme.MusikColors
import com.musik.app.ui.theme.MusikRadii
import com.musik.app.ui.theme.TABULAR_NUMS
import java.util.Locale

@Composable
fun SettingsScreen(
    settings: AppSettingsUi,
    downloads: Map<String, DownloadedTrack>,
    importProgress: ImportProgressUi,
    updateState: UpdateUiState = UpdateUiState(),
    lyricsOffsetMs: Int,
    pcConnected: Boolean,
    pcDeviceName: String,
    overlayGranted: Boolean,
    onPickDownloadFolder: () -> Unit,
    onResetDownloadFolder: () -> Unit,
    onClearCaches: () -> Unit,
    onImportFile: (Boolean) -> Unit,
    onImportUrl: (String, Boolean) -> Unit,
    onExportLibrary: () -> Unit,
    onSetDataSaver: (Boolean) -> Unit,
    onSetAudioOnlyRadio: (Boolean) -> Unit,
    onSetSleepTimer: (Int) -> Unit,
    onAdjustLyricsOffset: (Int) -> Unit,
    onSetDynamicIslandEnabled: (Boolean) -> Unit,
    onSetLanguage: (String) -> Unit = {},
    onRequestOverlay: () -> Unit,
    onOpenConnect: () -> Unit,
    onCheckUpdates: () -> Unit = {},
    onOpenUpdateSheet: () -> Unit = {},
    bottomPadding: Dp,
) {
    val accent = MaterialTheme.colorScheme.primary
    val context = LocalContext.current
    var importIntoFavorites by remember { mutableStateOf(false) }
    var linkDialogOpen by remember { mutableStateOf(false) }
    var linkInput by remember { mutableStateOf("") }
    val appVersion = remember(context) {
        runCatching {
            context.packageManager.getPackageInfo(context.packageName, 0).versionName
        }.getOrNull().orEmpty().ifBlank { "0.1.13" }
    }

    val totalDownloadedMb = remember(downloads) {
        val bytes = downloads.values.sumOf { it.sizeBytes }
        String.format(Locale.US, "%.1f", bytes / (1024.0 * 1024.0))
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding(),
    ) {
        Text(
            text = stringResource(R.string.settings_title),
            style = MaterialTheme.typography.headlineLarge,
            color = MusikColors.Text1,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = bottomPadding + 28.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            // 1. Playback
            item {
                SettingsSectionGroup(title = stringResource(R.string.settings_playback_section)) {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        SettingsRowHeader(
                            icon = MusikIcons.Radio,
                            iconTint = accent,
                            iconBg = MusikColors.AccentSoft,
                            title = stringResource(R.string.settings_audio_quality),
                            subtitle = stringResource(R.string.settings_audio_quality_desc),
                        )
                        SettingsSegmentedControl(
                            options = listOf(
                                stringResource(R.string.settings_quality_high),
                                stringResource(R.string.settings_quality_saver),
                            ),
                            selectedIndex = if (settings.dataSaver) 1 else 0,
                            onSelect = { idx -> onSetDataSaver(idx == 1) },
                        )
                    }

                    SettingsDivider()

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
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = stringResource(R.string.settings_audio_only_radio_desc),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                        MusikSwitch(
                            checked = settings.audioOnlyRadio,
                            onCheckedChange = onSetAudioOnlyRadio,
                            accent = accent,
                        )
                    }

                    SettingsDivider()

                    val sleepOptions = remember { listOf(0, 15, 30, 45, 60) }
                    val offLabel = stringResource(R.string.settings_sleep_off)
                    val sleepLabels = remember(offLabel) {
                        sleepOptions.map { min -> if (min == 0) offLabel else "${min}m" }
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Column {
                            Text(
                                text = stringResource(R.string.settings_sleep_timer),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = stringResource(R.string.settings_sleep_timer_desc),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                        SettingsSegmentedControl(
                            options = sleepLabels,
                            selectedIndex = sleepOptions.indexOf(settings.sleepTimerMinutes).coerceAtLeast(0),
                            onSelect = { idx -> onSetSleepTimer(sleepOptions[idx]) },
                        )
                    }

                    SettingsDivider()

                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Column {
                            Text(
                                text = stringResource(R.string.settings_lyrics_offset, lyricsOffsetMs),
                                style = MaterialTheme.typography.bodyLarge.copy(
                                    fontWeight = FontWeight.SemiBold,
                                    fontFeatureSettings = TABULAR_NUMS,
                                ),
                                color = MusikColors.Text1,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = stringResource(R.string.settings_lyrics_offset_desc),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(MusikRadii.md))
                                .background(MusikColors.SurfaceRaised)
                                .padding(4.dp),
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            SettingsSegmentButton(
                                label = "−100 ms",
                                selected = false,
                                onClick = { onAdjustLyricsOffset(-100) },
                                modifier = Modifier.weight(1f),
                            )
                            SettingsSegmentButton(
                                label = if (lyricsOffsetMs == 0) "0 ms" else "${if (lyricsOffsetMs > 0) "+" else ""}$lyricsOffsetMs ms",
                                selected = lyricsOffsetMs != 0,
                                accent = accent,
                                onClick = { onAdjustLyricsOffset(-lyricsOffsetMs) },
                                modifier = Modifier.weight(1f),
                            )
                            SettingsSegmentButton(
                                label = "+100 ms",
                                selected = false,
                                onClick = { onAdjustLyricsOffset(100) },
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }

            // 2. Downloads & Storage
            item {
                SettingsSectionGroup(title = stringResource(R.string.settings_downloads_section)) {
                    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        SettingsRowHeader(
                            icon = MusikIcons.Folder,
                            iconTint = MusikColors.Text1,
                            iconBg = MusikColors.SurfaceRaised,
                            title = stringResource(R.string.settings_download_folder),
                            subtitle = settings.downloadFolderLabel.ifBlank {
                                stringResource(R.string.settings_download_folder_default)
                            },
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            SettingsActionButton(
                                label = stringResource(R.string.settings_choose_folder),
                                primary = true,
                                accent = MusikColors.Text1,
                                contentColor = MusikColors.BgBase,
                                onClick = onPickDownloadFolder,
                                modifier = Modifier.weight(1f),
                            )
                            if (!settings.downloadTreeUri.isNullOrBlank()) {
                                SettingsActionButton(
                                    label = stringResource(R.string.reset),
                                    primary = false,
                                    onClick = onResetDownloadFolder,
                                    modifier = Modifier.weight(0.65f),
                                )
                            }
                        }
                    }

                    SettingsDivider()

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        SettingsRowHeader(
                            icon = MusikIcons.Download,
                            iconTint = MusikColors.Green,
                            iconBg = MusikColors.GreenSoft,
                            title = stringResource(R.string.settings_downloaded_tracks),
                            subtitle = stringResource(R.string.settings_downloaded_summary, downloads.size, totalDownloadedMb),
                            modifier = Modifier.weight(1f),
                            tabularSubtitle = true,
                        )
                    }

                    SettingsDivider()

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
                            Text(
                                text = stringResource(R.string.settings_clear_cache),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = stringResource(R.string.settings_clear_cache_desc),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                        SettingsCompactButton(
                            label = stringResource(R.string.settings_clear_cache_btn),
                            onClick = onClearCaches,
                        )
                    }
                }
            }

            // 3. Import & Backup
            item {
                SettingsSectionGroup(title = stringResource(R.string.settings_import_section)) {
                    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        SettingsRowHeader(
                            icon = MusikIcons.Library,
                            iconTint = MusikColors.Text1,
                            iconBg = MusikColors.SurfaceRaised,
                            title = stringResource(R.string.settings_import_file_title),
                            subtitle = stringResource(R.string.settings_import_file_desc),
                            subtitleMaxLines = 6,
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            SettingsActionButton(
                                label = stringResource(R.string.settings_import_file_btn),
                                primary = true,
                                accent = accent,
                                onClick = { if (!importProgress.active) onImportFile(importIntoFavorites) },
                                modifier = Modifier.weight(1f),
                            )
                            SettingsActionButton(
                                label = stringResource(R.string.settings_export_btn),
                                primary = false,
                                onClick = onExportLibrary,
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }

                    SettingsDivider()

                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Column {
                            Text(
                                text = stringResource(R.string.settings_import_link_title),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = stringResource(R.string.settings_import_link_desc),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                        SettingsSegmentedControl(
                            options = listOf(
                                stringResource(R.string.settings_import_dest_playlist),
                                stringResource(R.string.settings_import_dest_favorites),
                            ),
                            selectedIndex = if (importIntoFavorites) 1 else 0,
                            onSelect = { idx -> importIntoFavorites = idx == 1 },
                        )
                        SettingsActionButton(
                            label = stringResource(R.string.settings_import_link_btn),
                            primary = false,
                            onClick = { if (!importProgress.active) linkDialogOpen = true },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }

                    if (importProgress.active) {
                        SettingsDivider()
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                text = importProgress.label.ifBlank { stringResource(R.string.settings_importing) },
                                style = MaterialTheme.typography.labelMedium,
                                color = accent,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            if (importProgress.total > 0) {
                                LinearProgressIndicator(
                                    progress = {
                                        (importProgress.done.toFloat() / importProgress.total.toFloat())
                                            .coerceIn(0f, 1f)
                                    },
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(5.dp)
                                        .clip(CircleShape),
                                    color = accent,
                                    trackColor = MusikColors.SurfaceRaised,
                                )
                            } else {
                                LinearProgressIndicator(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(5.dp)
                                        .clip(CircleShape),
                                    color = accent,
                                    trackColor = MusikColors.SurfaceRaised,
                                )
                            }
                        }
                    }
                }
            }

            // 4. Connect & System
            item {
                val activeLang = remember {
                    Locale.getDefault().displayLanguage.replaceFirstChar { it.uppercase() }
                }
                SettingsSectionGroup(title = stringResource(R.string.settings_connect_overlay_section)) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(onClick = onOpenConnect),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        SettingsRowHeader(
                            icon = MusikIcons.Connect,
                            iconTint = if (pcConnected) MusikColors.Green else MusikColors.Text1,
                            iconBg = if (pcConnected) MusikColors.GreenSoft else MusikColors.SurfaceRaised,
                            title = stringResource(R.string.connect_title),
                            subtitle = if (pcConnected) {
                                stringResource(R.string.connected_to, pcDeviceName)
                            } else {
                                stringResource(R.string.not_connected)
                            },
                            subtitleColor = if (pcConnected) MusikColors.Green else MusikColors.Text2,
                            modifier = Modifier.weight(1f).padding(end = 10.dp),
                        )
                        Icon(
                            imageVector = MusikIcons.ChevronRight,
                            contentDescription = null,
                            tint = MusikColors.Text3,
                            modifier = Modifier.size(18.dp),
                        )
                    }

                    SettingsDivider()

                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
                                Text(
                                    text = stringResource(R.string.settings_island_title),
                                    style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                    color = MusikColors.Text1,
                                )
                                Spacer(Modifier.height(2.dp))
                                Text(
                                    text = when {
                                        !settings.dynamicIslandEnabled -> stringResource(R.string.settings_island_disabled)
                                        overlayGranted -> stringResource(R.string.settings_island_active)
                                        else -> stringResource(R.string.settings_island_prompt)
                                    },
                                    style = MaterialTheme.typography.bodySmall,
                                    color = if (settings.dynamicIslandEnabled && overlayGranted) {
                                        MusikColors.Green
                                    } else {
                                        MusikColors.Text2
                                    },
                                )
                            }
                            MusikSwitch(
                                checked = settings.dynamicIslandEnabled,
                                onCheckedChange = { enabled ->
                                    onSetDynamicIslandEnabled(enabled)
                                    if (enabled && !overlayGranted) {
                                        onRequestOverlay()
                                    }
                                },
                                accent = accent,
                            )
                        }
                        if (settings.dynamicIslandEnabled && !overlayGranted) {
                            SettingsActionButton(
                                label = stringResource(R.string.settings_island_grant_btn),
                                primary = true,
                                accent = accent,
                                onClick = onRequestOverlay,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }

                    SettingsDivider()

                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Column {
                            Text(
                                text = stringResource(R.string.settings_language),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = stringResource(R.string.settings_language_auto, activeLang),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text2,
                            )
                        }
                        SettingsSegmentedControl(
                            options = listOf(
                                stringResource(R.string.settings_language_system),
                                "English",
                                "Italiano",
                            ),
                            selectedIndex = when (settings.language) {
                                "en" -> 1
                                "it" -> 2
                                else -> 0
                            },
                            onSelect = { idx ->
                                val code = when (idx) {
                                    1 -> "en"
                                    2 -> "it"
                                    else -> "system"
                                }
                                onSetLanguage(code)
                            },
                        )
                    }

                    SettingsDivider()

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(enabled = !updateState.checking) {
                                if (updateState.available != null) onOpenUpdateSheet() else onCheckUpdates()
                            },
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
                            Text(
                                text = stringResource(R.string.settings_updates_title),
                                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                color = MusikColors.Text1,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = updateState.available?.let { upd ->
                                    stringResource(R.string.settings_updates_available, upd.version)
                                } ?: stringResource(R.string.settings_updates_desc, appVersion),
                                style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = TABULAR_NUMS),
                                color = if (updateState.available != null) accent else MusikColors.Text2,
                            )
                        }
                        if (updateState.checking) {
                            CircularProgressIndicator(
                                color = accent,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(20.dp),
                            )
                        } else {
                            SettingsCompactButton(
                                label = stringResource(
                                    if (updateState.available != null) {
                                        R.string.settings_updates_open
                                    } else {
                                        R.string.settings_updates_check
                                    },
                                ),
                                highlighted = updateState.available != null,
                                accent = accent,
                                onClick = {
                                    if (updateState.available != null) onOpenUpdateSheet() else onCheckUpdates()
                                },
                            )
                        }
                    }
                }
            }

            // Quiet centered version footer
            item {
                Text(
                    text = "Musik · ${stringResource(R.string.settings_version, appVersion)}",
                    style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = TABULAR_NUMS),
                    color = MusikColors.Text3,
                    textAlign = TextAlign.Center,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 4.dp),
                )
            }
        }
    }

    if (linkDialogOpen) {
        AlertDialog(
            onDismissRequest = { linkDialogOpen = false },
            containerColor = MusikColors.SurfaceSheet,
            shape = RoundedCornerShape(MusikRadii.xl),
            title = {
                Text(
                    text = stringResource(R.string.settings_import_link_title),
                    style = MaterialTheme.typography.headlineSmall,
                    color = MusikColors.Text1,
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(
                        text = stringResource(R.string.settings_import_link_desc),
                        style = MaterialTheme.typography.bodySmall,
                        color = MusikColors.Text2,
                    )
                    OutlinedTextField(
                        value = linkInput,
                        onValueChange = { linkInput = it },
                        placeholder = {
                            Text(
                                text = stringResource(R.string.settings_import_link_placeholder),
                                style = MaterialTheme.typography.bodySmall,
                                color = MusikColors.Text3,
                            )
                        },
                        singleLine = true,
                        shape = RoundedCornerShape(MusikRadii.md),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedBorderColor = accent,
                            unfocusedBorderColor = MusikColors.StrokeStrong,
                            focusedTextColor = MusikColors.Text1,
                            unfocusedTextColor = MusikColors.Text1,
                            cursorColor = accent,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    SettingsSegmentedControl(
                        options = listOf(
                            stringResource(R.string.settings_import_dest_playlist),
                            stringResource(R.string.settings_import_dest_favorites),
                        ),
                        selectedIndex = if (importIntoFavorites) 1 else 0,
                        onSelect = { idx -> importIntoFavorites = idx == 1 },
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val cleaned = linkInput.trim()
                        if (cleaned.isNotEmpty()) {
                            linkDialogOpen = false
                            linkInput = ""
                            onImportUrl(cleaned, importIntoFavorites)
                        }
                    },
                ) {
                    Text(
                        text = stringResource(R.string.settings_import_action),
                        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                        color = accent,
                    )
                }
            },
            dismissButton = {
                TextButton(onClick = { linkDialogOpen = false }) {
                    Text(
                        text = stringResource(R.string.cancel),
                        style = MaterialTheme.typography.labelLarge,
                        color = MusikColors.Text2,
                    )
                }
            },
        )
    }
}

@Composable
private fun SettingsSectionGroup(
    title: String,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            text = title,
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.5.sp,
            ),
            color = MusikColors.Text3,
            modifier = Modifier.padding(horizontal = 4.dp),
        )
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(20.dp))
                .background(MusikColors.SurfacePanel)
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
            content = content,
        )
    }
}

@Composable
private fun SettingsDivider() {
    HorizontalDivider(thickness = 0.5.dp, color = MusikColors.Stroke)
}

@Composable
private fun SettingsRowHeader(
    icon: ImageVector,
    iconTint: Color,
    iconBg: Color,
    title: String,
    subtitle: String,
    modifier: Modifier = Modifier,
    subtitleColor: Color = MusikColors.Text2,
    tabularSubtitle: Boolean = false,
    subtitleMaxLines: Int = 2,
) {
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(34.dp)
                .clip(RoundedCornerShape(MusikRadii.sm))
                .background(iconBg),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = iconTint,
                modifier = Modifier.size(17.dp),
            )
        }
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                color = MusikColors.Text1,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(1.dp))
            Text(
                text = subtitle,
                style = if (tabularSubtitle) {
                    MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = TABULAR_NUMS)
                } else {
                    MaterialTheme.typography.bodySmall
                },
                color = subtitleColor,
                maxLines = subtitleMaxLines,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun SettingsSegmentedControl(
    options: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(MusikRadii.md))
            .background(MusikColors.SurfaceRaised)
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        options.forEachIndexed { idx, label ->
            SettingsSegmentButton(
                label = label,
                selected = idx == selectedIndex,
                onClick = { onSelect(idx) },
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
private fun SettingsSegmentButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    accent: Color = MusikColors.Text1,
) {
    val bgColor = if (selected) accent else Color.Transparent
    val fgColor = if (selected) {
        if (accent == MusikColors.Text1) MusikColors.BgBase else Color.White
    } else {
        MusikColors.Text2
    }
    Box(
        modifier = modifier
            .height(34.dp)
            .clip(RoundedCornerShape(MusikRadii.xs))
            .background(bgColor)
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                fontFeatureSettings = TABULAR_NUMS,
            ),
            color = fgColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun SettingsActionButton(
    label: String,
    primary: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    accent: Color = MaterialTheme.colorScheme.primary,
    contentColor: Color = Color.White,
) {
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = modifier
            .height(40.dp)
            .pressScale(interaction, 0.96f)
            .clip(RoundedCornerShape(MusikRadii.md))
            .background(if (primary) accent else MusikColors.SurfaceRaised)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = if (primary) FontWeight.Bold else FontWeight.SemiBold,
            ),
            color = if (primary) contentColor else MusikColors.Text1,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun SettingsCompactButton(
    label: String,
    onClick: () -> Unit,
    highlighted: Boolean = false,
    accent: Color = MaterialTheme.colorScheme.primary,
) {
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = Modifier
            .height(34.dp)
            .pressScale(interaction, 0.95f)
            .clip(RoundedCornerShape(MusikRadii.pill))
            .background(if (highlighted) accent else MusikColors.SurfaceRaised)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 14.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
            color = if (highlighted) Color.White else MusikColors.Text1,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun MusikSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    accent: Color,
) {
    Switch(
        checked = checked,
        onCheckedChange = onCheckedChange,
        colors = SwitchDefaults.colors(
            checkedThumbColor = Color.White,
            checkedTrackColor = accent,
            uncheckedThumbColor = MusikColors.Text2,
            uncheckedTrackColor = MusikColors.SurfaceRaised,
            uncheckedBorderColor = Color.Transparent,
        ),
    )
}
