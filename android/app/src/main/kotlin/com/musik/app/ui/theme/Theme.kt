package com.musik.app.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

object MusikRadii {
    val xs = 8.dp
    val sm = 10.dp
    val md = 12.dp
    val lg = 16.dp
    val xl = 22.dp
    val sheet = 26.dp
    val pill = 999.dp
}

val MusikShapes = Shapes(
    extraSmall = RoundedCornerShape(MusikRadii.xs),
    small = RoundedCornerShape(MusikRadii.sm),
    medium = RoundedCornerShape(MusikRadii.md),
    large = RoundedCornerShape(MusikRadii.lg),
    extraLarge = RoundedCornerShape(MusikRadii.xl),
)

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
        outlineVariant = MusikColors.StrokeStrong,
        error = MusikColors.Danger,
    )
    MaterialTheme(
        colorScheme = scheme,
        typography = MusikTypography,
        shapes = MusikShapes,
        content = content,
    )
}
