package com.musik.app.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

@Composable
fun MusikTheme(
    accent: Color = MusikColors.Accent,
    content: @Composable () -> Unit,
) {
    val scheme = darkColorScheme(
        primary = accent,
        onPrimary = Color.White,
        secondary = accent,
        background = MusikColors.BgBase,
        onBackground = MusikColors.Text1,
        surface = MusikColors.SurfacePanel,
        onSurface = MusikColors.Text1,
        surfaceVariant = MusikColors.SurfaceRaised,
        onSurfaceVariant = MusikColors.Text2,
        outline = MusikColors.Stroke,
        error = MusikColors.Danger,
    )
    MaterialTheme(
        colorScheme = scheme,
        typography = MusikTypography,
        content = content,
    )
}
