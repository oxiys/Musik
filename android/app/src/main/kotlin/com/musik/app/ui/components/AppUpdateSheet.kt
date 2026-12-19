package com.musik.app.ui.components

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.musik.app.R
import com.musik.app.data.UpdateInstallState
import com.musik.app.data.UpdateUiState
import com.musik.app.ui.theme.MusikColors
import com.musik.app.ui.theme.MusikRadii
import com.musik.app.ui.theme.TABULAR_NUMS
import java.util.Locale

private fun formatBytesMb(bytes: Long): String {
    if (bytes <= 0L) return ""
    val mb = bytes / (1024.0 * 1024.0)
    return String.format(Locale.US, "%.1f MB", mb)
}

/**
 * Floating dark bottom sheet presenting a new GitHub Release changelog, live APK download progress,
 * and native Android installer launch. Zero GPU blur and zero allocations when closed.
 */
@Composable
fun AppUpdateSheet(
    state: UpdateUiState,
    onDismiss: () -> Unit,
    onSkipVersion: () -> Unit,
    onDownloadAndInstall: () -> Unit,
    onCancelDownload: () -> Unit,
    onGrantInstallPermission: () -> Unit,
    onLaunchPendingInstall: () -> Unit,
) {
    val info = state.available ?: return
    val accent = MaterialTheme.colorScheme.primary
    val sizeLabel = remember(info.apkSizeBytes) { formatBytesMb(info.apkSizeBytes) }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MusikColors.Scrim)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = {
                    if (state.installState !is UpdateInstallState.Downloading) {
                        onDismiss()
                    }
                },
            ),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 10.dp)
                .navigationBarsPadding()
                .padding(bottom = 10.dp)
                .clip(RoundedCornerShape(MusikRadii.sheet))
                .background(MusikColors.SurfaceSheet)
                .border(0.5.dp, MusikColors.StrokeStrong, RoundedCornerShape(MusikRadii.sheet))
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                )
                .padding(horizontal = 18.dp, vertical = 14.dp),
        ) {
            // Top handle
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 12.dp),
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

            // Header with Musik mark + version badge
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(46.dp)
                        .clip(RoundedCornerShape(13.dp))
                        .background(Color.Black)
                        .border(1.dp, MusikColors.StrokeStrong, RoundedCornerShape(13.dp)),
                    contentAlignment = Alignment.Center,
                ) {
                    Image(
                        painter = painterResource(id = R.drawable.musik_mark),
                        contentDescription = null,
                        modifier = Modifier.size(30.dp),
                    )
                }
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = stringResource(R.string.update_sheet_title),
                        style = MaterialTheme.typography.titleMedium.copy(
                            fontWeight = FontWeight.ExtraBold,
                            fontSize = 16.5.sp,
                        ),
                        color = MusikColors.Text1,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.height(3.dp))
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(999.dp))
                                .background(accent.copy(alpha = 0.18f))
                                .border(1.dp, accent.copy(alpha = 0.45f), RoundedCornerShape(999.dp))
                                .padding(horizontal = 8.dp, vertical = 2.dp),
                        ) {
                            Text(
                                text = "v${info.version}",
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.Bold,
                                color = accent,
                            )
                        }
                        if (sizeLabel.isNotBlank()) {
                            Text(
                                text = sizeLabel,
                                style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = TABULAR_NUMS),
                                color = MusikColors.Text2,
                            )
                        }
                    }
                }
            }

            // Scrollable Changelog box
            if (info.changelog.isNotBlank()) {
                Spacer(Modifier.height(14.dp))
                Text(
                    text = stringResource(R.string.update_whats_new),
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontWeight = FontWeight.Bold,
                        letterSpacing = 0.6.sp,
                    ),
                    color = MusikColors.Text3,
                    modifier = Modifier.padding(bottom = 6.dp),
                )
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 240.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(MusikColors.Surface1)
                        .border(1.dp, MusikColors.Stroke, RoundedCornerShape(14.dp))
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    val lines = remember(info.changelog) { info.changelog.lines() }
                    lines.forEach { line ->
                        when {
                            line.isBlank() -> Spacer(Modifier.height(3.dp))
                            line.startsWith("• ") -> {
                                Text(
                                    text = line,
                                    style = MaterialTheme.typography.bodySmall.copy(
                                        fontSize = 12.8.sp,
                                        lineHeight = 18.sp,
                                    ),
                                    color = MusikColors.Text2,
                                )
                            }
                            else -> {
                                Text(
                                    text = line,
                                    style = MaterialTheme.typography.labelMedium.copy(
                                        fontWeight = FontWeight.Bold,
                                        fontSize = 13.sp,
                                    ),
                                    color = MusikColors.Text1,
                                )
                            }
                        }
                    }
                }
            }

            Spacer(Modifier.height(16.dp))

            // Dynamic footer by install state
            when (val st = state.installState) {
                is UpdateInstallState.Idle -> {
                    PrimaryActionPill(
                        label = if (sizeLabel.isNotBlank()) {
                            stringResource(R.string.update_download_btn, sizeLabel)
                        } else {
                            stringResource(R.string.update_download_btn_plain)
                        },
                        icon = MusikIcons.Download,
                        accent = accent,
                        onClick = onDownloadAndInstall,
                    )
                    Spacer(Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        SecondaryActionPill(
                            label = stringResource(R.string.update_later),
                            onClick = onDismiss,
                            modifier = Modifier.weight(1f),
                        )
                        SecondaryActionPill(
                            label = stringResource(R.string.update_skip, info.version),
                            onClick = onSkipVersion,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }

                is UpdateInstallState.Downloading -> {
                    val hasTotal = st.totalBytes > 0L
                    val progress = if (hasTotal) {
                        (st.downloadedBytes.toFloat() / st.totalBytes.toFloat()).coerceIn(0f, 1f)
                    } else {
                        0f
                    }
                    val pct = (progress * 100f).toInt()
                    Text(
                        text = if (hasTotal) {
                            stringResource(
                                R.string.update_downloading,
                                formatBytesMb(st.downloadedBytes).ifBlank { "0.0 MB" },
                                formatBytesMb(st.totalBytes),
                                pct,
                            )
                        } else {
                            stringResource(
                                R.string.update_downloading_indeterminate,
                                formatBytesMb(st.downloadedBytes).ifBlank { "0.0 MB" },
                            )
                        },
                        style = MaterialTheme.typography.labelMedium.copy(
                            fontWeight = FontWeight.SemiBold,
                            fontFeatureSettings = TABULAR_NUMS,
                        ),
                        color = MusikColors.Text1,
                    )
                    Spacer(Modifier.height(8.dp))
                    if (hasTotal) {
                        LinearProgressIndicator(
                            progress = { progress },
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(6.dp)
                                .clip(RoundedCornerShape(999.dp)),
                            color = accent,
                            trackColor = MusikColors.Surface2,
                        )
                    } else {
                        LinearProgressIndicator(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(6.dp)
                                .clip(RoundedCornerShape(999.dp)),
                            color = accent,
                            trackColor = MusikColors.Surface2,
                        )
                    }
                    Spacer(Modifier.height(12.dp))
                    SecondaryActionPill(
                        label = stringResource(R.string.cancel),
                        onClick = onCancelDownload,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                is UpdateInstallState.NeedsInstallPermission -> {
                    Text(
                        text = stringResource(R.string.update_permission_hint),
                        style = MaterialTheme.typography.bodySmall,
                        color = MusikColors.Text2,
                        textAlign = TextAlign.Center,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(bottom = 10.dp),
                    )
                    PrimaryActionPill(
                        label = stringResource(R.string.update_permission_btn),
                        icon = MusikIcons.Settings,
                        accent = accent,
                        onClick = onGrantInstallPermission,
                    )
                    Spacer(Modifier.height(8.dp))
                    SecondaryActionPill(
                        label = stringResource(R.string.cancel),
                        onClick = onDismiss,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                is UpdateInstallState.ReadyToInstall -> {
                    PrimaryActionPill(
                        label = stringResource(R.string.update_install_now),
                        icon = MusikIcons.Check,
                        accent = MusikColors.Green,
                        onClick = onLaunchPendingInstall,
                    )
                    Spacer(Modifier.height(8.dp))
                    SecondaryActionPill(
                        label = stringResource(R.string.update_later),
                        onClick = onDismiss,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                is UpdateInstallState.Error -> {
                    Text(
                        text = st.message,
                        style = MaterialTheme.typography.bodySmall,
                        color = MusikColors.Danger,
                        textAlign = TextAlign.Center,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(bottom = 10.dp),
                    )
                    PrimaryActionPill(
                        label = stringResource(R.string.retry),
                        icon = MusikIcons.Refresh,
                        accent = accent,
                        onClick = onDownloadAndInstall,
                    )
                    Spacer(Modifier.height(8.dp))
                    SecondaryActionPill(
                        label = stringResource(R.string.cancel),
                        onClick = onDismiss,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }
    }
}

@Composable
private fun PrimaryActionPill(
    label: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    accent: Color,
    onClick: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp)
            .pressScale(interaction, 0.97f)
            .clip(RoundedCornerShape(MusikRadii.pill))
            .background(accent)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = Color.White,
            modifier = Modifier.size(18.dp),
        )
        Spacer(Modifier.width(8.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge.copy(
                fontWeight = FontWeight.Bold,
                fontSize = 14.5.sp,
            ),
            color = Color.White,
        )
    }
}

@Composable
private fun SecondaryActionPill(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .height(42.dp)
            .clip(RoundedCornerShape(MusikRadii.pill))
            .background(MusikColors.Surface1)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
            color = MusikColors.Text2,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
