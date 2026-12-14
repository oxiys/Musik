package com.musik.app.ui.components

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathBuilder
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

/**
 * Handcrafted zero-bloat Apple-style vector icons (~5 KB instead of 30 MB material-icons-extended).
 */
object MusikIcons {
    private fun strokeIcon(name: String, width: Float = 2f, block: PathBuilder.() -> Unit): ImageVector =
        ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).apply {
            path(
                fill = null,
                stroke = SolidColor(Color.White),
                strokeLineWidth = width,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
                pathBuilder = block,
            )
        }.build()

    private fun fillIcon(name: String, block: PathBuilder.() -> Unit): ImageVector =
        ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).apply {
            path(
                fill = SolidColor(Color.White),
                pathFillType = PathFillType.NonZero,
                pathBuilder = block,
            )
        }.build()

    val Home: ImageVector by lazy {
        strokeIcon("Home") {
            moveTo(3.5f, 10.5f)
            lineTo(12f, 3.5f)
            lineTo(20.5f, 10.5f)
            moveTo(5.5f, 9.5f)
            verticalLineTo(20f)
            horizontalLineTo(18.5f)
            verticalLineTo(9.5f)
        }
    }

    val Search: ImageVector by lazy {
        strokeIcon("Search") {
            moveTo(11f, 4.5f)
            arcTo(6.5f, 6.5f, 0f, true, false, 11f, 17.5f)
            arcTo(6.5f, 6.5f, 0f, true, false, 11f, 4.5f)
            moveTo(16f, 16f)
            lineTo(20.5f, 20.5f)
        }
    }

    val Library: ImageVector by lazy {
        strokeIcon("Library") {
            moveTo(5f, 4.5f); verticalLineTo(19.5f)
            moveTo(10f, 4.5f); verticalLineTo(19.5f)
            moveTo(14.5f, 5.5f); lineTo(19.5f, 19.5f)
        }
    }

    val Connect: ImageVector by lazy {
        strokeIcon("Connect") {
            moveTo(4f, 6f); horizontalLineTo(15f); verticalLineTo(14f); horizontalLineTo(4f); close()
            moveTo(7.5f, 17.5f); horizontalLineTo(12f)
            moveTo(15.5f, 11f); horizontalLineTo(20.5f); verticalLineTo(20f); horizontalLineTo(15.5f); close()
        }
    }

    val Play: ImageVector by lazy {
        fillIcon("Play") {
            moveTo(7.5f, 5.2f)
            lineTo(19.2f, 12f)
            lineTo(7.5f, 18.8f)
            close()
        }
    }

    val Pause: ImageVector by lazy {
        fillIcon("Pause") {
            moveTo(6.5f, 5f); horizontalLineTo(10.5f); verticalLineTo(19f); horizontalLineTo(6.5f); close()
            moveTo(13.5f, 5f); horizontalLineTo(17.5f); verticalLineTo(19f); horizontalLineTo(13.5f); close()
        }
    }

    val Next: ImageVector by lazy {
        fillIcon("Next") {
            moveTo(4.5f, 6f); lineTo(14.5f, 12f); lineTo(4.5f, 18f); close()
            moveTo(16.5f, 6f); horizontalLineTo(19.5f); verticalLineTo(18f); horizontalLineTo(16.5f); close()
        }
    }

    val Previous: ImageVector by lazy {
        fillIcon("Previous") {
            moveTo(19.5f, 6f); lineTo(9.5f, 12f); lineTo(19.5f, 18f); close()
            moveTo(4.5f, 6f); horizontalLineTo(7.5f); verticalLineTo(18f); horizontalLineTo(4.5f); close()
        }
    }

    val HeartOutline: ImageVector by lazy {
        strokeIcon("HeartOutline") {
            moveTo(12f, 20f)
            curveTo(12f, 20f, 4f, 14.8f, 4f, 9.2f)
            curveTo(4f, 6.4f, 6.2f, 4.5f, 8.7f, 4.5f)
            curveTo(10.3f, 4.5f, 11.4f, 5.4f, 12f, 6.4f)
            curveTo(12.6f, 5.4f, 13.7f, 4.5f, 15.3f, 4.5f)
            curveTo(17.8f, 4.5f, 20f, 6.4f, 20f, 9.2f)
            curveTo(20f, 14.8f, 12f, 20f, 12f, 20f)
            close()
        }
    }

    val HeartFilled: ImageVector by lazy {
        fillIcon("HeartFilled") {
            moveTo(12f, 20.5f)
            curveTo(12f, 20.5f, 3.5f, 15f, 3.5f, 9.1f)
            curveTo(3.5f, 6.1f, 5.9f, 4f, 8.6f, 4f)
            curveTo(10.3f, 4f, 11.4f, 4.9f, 12f, 6f)
            curveTo(12.6f, 4.9f, 13.7f, 4f, 15.4f, 4f)
            curveTo(18.1f, 4f, 20.5f, 6.1f, 20.5f, 9.1f)
            curveTo(20.5f, 15f, 12f, 20.5f, 12f, 20.5f)
            close()
        }
    }

    val Shuffle: ImageVector by lazy {
        strokeIcon("Shuffle") {
            moveTo(3f, 7f); horizontalLineTo(7f); lineTo(16f, 17f); horizontalLineTo(21f)
            moveTo(18f, 14f); lineTo(21f, 17f); lineTo(18f, 20f)
            moveTo(3f, 17f); horizontalLineTo(7f); lineTo(16f, 7f); horizontalLineTo(21f)
            moveTo(18f, 4f); lineTo(21f, 7f); lineTo(18f, 10f)
        }
    }

    val Repeat: ImageVector by lazy {
        strokeIcon("Repeat") {
            moveTo(17f, 3f); lineTo(20.5f, 6.5f); lineTo(17f, 10f)
            moveTo(4f, 11f); verticalLineTo(9f); curveTo(4f, 7.3f, 5.3f, 6.5f, 7f, 6.5f); horizontalLineTo(20f)
            moveTo(7f, 21f); lineTo(3.5f, 17.5f); lineTo(7f, 14f)
            moveTo(20f, 13f); verticalLineTo(15f); curveTo(20f, 16.7f, 18.7f, 17.5f, 17f, 17.5f); horizontalLineTo(4f)
        }
    }

    val Lyrics: ImageVector by lazy {
        strokeIcon("Lyrics") {
            moveTo(4f, 6f); horizontalLineTo(18f)
            moveTo(4f, 11f); horizontalLineTo(20f)
            moveTo(4f, 16f); horizontalLineTo(14f)
        }
    }

    val Queue: ImageVector by lazy {
        strokeIcon("Queue") {
            moveTo(4f, 6f); horizontalLineTo(16f)
            moveTo(4f, 11f); horizontalLineTo(16f)
            moveTo(4f, 16f); horizontalLineTo(12f)
            moveTo(16f, 14f); lineTo(21f, 17f); lineTo(16f, 20f); close()
        }
    }

    val Radio: ImageVector by lazy {
        strokeIcon("Radio") {
            moveTo(12f, 12f); arcTo(1.5f, 1.5f, 0f, true, false, 12f, 12.01f)
            moveTo(8.5f, 8.5f); arcTo(5f, 5f, 0f, false, false, 8.5f, 15.5f)
            moveTo(15.5f, 8.5f); arcTo(5f, 5f, 0f, false, true, 15.5f, 15.5f)
            moveTo(5.5f, 5.5f); arcTo(9.2f, 9.2f, 0f, false, false, 5.5f, 18.5f)
            moveTo(18.5f, 5.5f); arcTo(9.2f, 9.2f, 0f, false, true, 18.5f, 18.5f)
        }
    }

    val QrCode: ImageVector by lazy {
        strokeIcon("QrCode") {
            moveTo(4f, 4f); horizontalLineTo(10f); verticalLineTo(10f); horizontalLineTo(4f); close()
            moveTo(14f, 4f); horizontalLineTo(20f); verticalLineTo(10f); horizontalLineTo(14f); close()
            moveTo(4f, 14f); horizontalLineTo(10f); verticalLineTo(20f); horizontalLineTo(4f); close()
            moveTo(14f, 14f); horizontalLineTo(17f); verticalLineTo(17f)
            moveTo(20f, 14f); verticalLineTo(20f); horizontalLineTo(14f)
        }
    }

    val Back: ImageVector by lazy {
        strokeIcon("Back", 2.2f) {
            moveTo(15f, 5f); lineTo(8f, 12f); lineTo(15f, 19f)
        }
    }

    val ChevronDown: ImageVector by lazy {
        strokeIcon("ChevronDown", 2.2f) {
            moveTo(6f, 9f); lineTo(12f, 15f); lineTo(18f, 9f)
        }
    }

    val ChevronRight: ImageVector by lazy {
        strokeIcon("ChevronRight", 2.2f) {
            moveTo(9f, 5f); lineTo(16f, 12f); lineTo(9f, 19f)
        }
    }

    val Close: ImageVector by lazy {
        strokeIcon("Close", 2.2f) {
            moveTo(6f, 6f); lineTo(18f, 18f)
            moveTo(18f, 6f); lineTo(6f, 18f)
        }
    }

    val Add: ImageVector by lazy {
        strokeIcon("Add", 2.2f) {
            moveTo(12f, 5f); verticalLineTo(19f)
            moveTo(5f, 12f); horizontalLineTo(19f)
        }
    }

    val Volume: ImageVector by lazy {
        strokeIcon("Volume") {
            moveTo(4f, 9.5f); horizontalLineTo(8f); lineTo(13f, 5.5f); verticalLineTo(18.5f); lineTo(8f, 14.5f); horizontalLineTo(4f); close()
            moveTo(16.5f, 9f); arcTo(4f, 4f, 0f, false, true, 16.5f, 15f)
            moveTo(19f, 6.5f); arcTo(7.5f, 7.5f, 0f, false, true, 19f, 17.5f)
        }
    }

    val VolumeMute: ImageVector by lazy {
        strokeIcon("VolumeMute") {
            moveTo(4f, 9.5f); horizontalLineTo(8f); lineTo(13f, 5.5f); verticalLineTo(18.5f); lineTo(8f, 14.5f); horizontalLineTo(4f); close()
            moveTo(16.5f, 9.5f); lineTo(21f, 14.5f)
            moveTo(21f, 9.5f); lineTo(16.5f, 14.5f)
        }
    }

    val Trash: ImageVector by lazy {
        strokeIcon("Trash") {
            moveTo(5f, 6.5f); horizontalLineTo(19f)
            moveTo(9f, 6.5f); verticalLineTo(4.5f); horizontalLineTo(15f); verticalLineTo(6.5f)
            moveTo(7f, 6.5f); lineTo(8f, 20f); horizontalLineTo(16f); lineTo(17f, 6.5f)
        }
    }

    val Refresh: ImageVector by lazy {
        strokeIcon("Refresh") {
            moveTo(19.5f, 12f); arcTo(7.5f, 7.5f, 0f, true, true, 17.2f, 6.6f)
            moveTo(19.5f, 4.5f); verticalLineTo(8.5f); horizontalLineTo(15.5f)
        }
    }

    val Settings: ImageVector by lazy {
        strokeIcon("Settings", 1.9f) {
            // Classic continuous 6-tooth outlined cogwheel gear (unmistakable Settings silhouette)
            moveTo(12.22f, 2f)
            horizontalLineToRelative(-0.44f)
            arcToRelative(2f, 2f, 0f, false, false, -2f, 2f)
            verticalLineToRelative(0.18f)
            arcToRelative(2f, 2f, 0f, false, true, -1f, 1.73f)
            lineToRelative(-0.43f, 0.25f)
            arcToRelative(2f, 2f, 0f, false, true, -2f, 0f)
            lineToRelative(-0.15f, -0.08f)
            arcToRelative(2f, 2f, 0f, false, false, -2.73f, 0.73f)
            lineToRelative(-0.22f, 0.38f)
            arcToRelative(2f, 2f, 0f, false, false, 0.73f, 2.73f)
            lineToRelative(0.15f, 0.1f)
            arcToRelative(2f, 2f, 0f, false, true, 1f, 1.72f)
            verticalLineToRelative(0.51f)
            arcToRelative(2f, 2f, 0f, false, true, -1f, 1.74f)
            lineToRelative(-0.15f, 0.09f)
            arcToRelative(2f, 2f, 0f, false, false, -0.73f, 2.73f)
            lineToRelative(0.22f, 0.38f)
            arcToRelative(2f, 2f, 0f, false, false, 2.73f, 0.73f)
            lineToRelative(0.15f, -0.08f)
            arcToRelative(2f, 2f, 0f, false, true, 2f, 0f)
            lineToRelative(0.43f, 0.25f)
            arcToRelative(2f, 2f, 0f, false, true, 1f, 1.73f)
            verticalLineTo(20f)
            arcToRelative(2f, 2f, 0f, false, false, 2f, 2f)
            horizontalLineToRelative(0.44f)
            arcToRelative(2f, 2f, 0f, false, false, 2f, -2f)
            verticalLineToRelative(-0.18f)
            arcToRelative(2f, 2f, 0f, false, true, 1f, -1.73f)
            lineToRelative(0.43f, -0.25f)
            arcToRelative(2f, 2f, 0f, false, true, 2f, 0f)
            lineToRelative(0.15f, 0.08f)
            arcToRelative(2f, 2f, 0f, false, false, 2.73f, -0.73f)
            lineToRelative(0.22f, -0.39f)
            arcToRelative(2f, 2f, 0f, false, false, -0.73f, -2.73f)
            lineToRelative(-0.15f, -0.08f)
            arcToRelative(2f, 2f, 0f, false, true, -1f, -1.74f)
            verticalLineToRelative(-0.5f)
            arcToRelative(2f, 2f, 0f, false, true, 1f, -1.74f)
            lineToRelative(0.15f, -0.09f)
            arcToRelative(2f, 2f, 0f, false, false, 0.73f, -2.73f)
            lineToRelative(-0.22f, -0.38f)
            arcToRelative(2f, 2f, 0f, false, false, -2.73f, -0.73f)
            lineToRelative(-0.15f, 0.08f)
            arcToRelative(2f, 2f, 0f, false, true, -2f, 0f)
            lineToRelative(-0.43f, -0.25f)
            arcToRelative(2f, 2f, 0f, false, true, -1f, -1.73f)
            verticalLineTo(4f)
            arcToRelative(2f, 2f, 0f, false, false, -2f, -2f)
            close()
            // Center hole circle (r = 3)
            moveTo(12f, 9f)
            arcTo(3f, 3f, 0f, true, false, 12f, 15f)
            arcTo(3f, 3f, 0f, true, false, 12f, 9f)
        }
    }

    val Download: ImageVector by lazy {
        strokeIcon("Download") {
            moveTo(12f, 4f); verticalLineTo(15.5f)
            moveTo(7.5f, 11.5f); lineTo(12f, 16f); lineTo(16.5f, 11.5f)
            moveTo(5f, 19.5f); horizontalLineTo(19f)
        }
    }

    val Check: ImageVector by lazy {
        strokeIcon("Check", 2.2f) {
            moveTo(5f, 12.5f); lineTo(10f, 17.5f); lineTo(19.5f, 7.5f)
        }
    }

    val Folder: ImageVector by lazy {
        strokeIcon("Folder") {
            moveTo(3.5f, 6.5f); horizontalLineTo(9.5f); lineTo(11.5f, 8.5f); horizontalLineTo(20.5f)
            verticalLineTo(18.5f); horizontalLineTo(3.5f); close()
        }
    }

    val MoreVert: ImageVector by lazy {
        fillIcon("MoreVert") {
            moveTo(12f, 5.2f); arcTo(1.65f, 1.65f, 0f, true, false, 12f, 8.5f); arcTo(1.65f, 1.65f, 0f, true, false, 12f, 5.2f); close()
            moveTo(12f, 10.35f); arcTo(1.65f, 1.65f, 0f, true, false, 12f, 13.65f); arcTo(1.65f, 1.65f, 0f, true, false, 12f, 10.35f); close()
            moveTo(12f, 15.5f); arcTo(1.65f, 1.65f, 0f, true, false, 12f, 18.8f); arcTo(1.65f, 1.65f, 0f, true, false, 12f, 15.5f); close()
        }
    }

    val PlaylistAdd: ImageVector by lazy {
        strokeIcon("PlaylistAdd") {
            moveTo(4f, 6.5f); horizontalLineTo(15.5f)
            moveTo(4f, 11.5f); horizontalLineTo(15.5f)
            moveTo(4f, 16.5f); horizontalLineTo(11f)
            moveTo(17.5f, 13f); verticalLineTo(20f)
            moveTo(14f, 16.5f); horizontalLineTo(21f)
        }
    }

    val PlayNext: ImageVector by lazy {
        strokeIcon("PlayNext") {
            moveTo(4f, 6f); lineTo(10.5f, 9.5f); lineTo(4f, 13f); close()
            moveTo(14f, 7.5f); horizontalLineTo(20f)
            moveTo(14f, 12f); horizontalLineTo(20f)
            moveTo(4f, 17f); horizontalLineTo(20f)
        }
    }

    val QueueAdd: ImageVector by lazy {
        strokeIcon("QueueAdd") {
            moveTo(4f, 6.5f); horizontalLineTo(19f)
            moveTo(4f, 11.5f); horizontalLineTo(15f)
            moveTo(4f, 16.5f); horizontalLineTo(11.5f)
            moveTo(17.5f, 13.5f); verticalLineTo(19.5f)
            moveTo(14.5f, 16.5f); horizontalLineTo(20.5f)
        }
    }

    val Artist: ImageVector by lazy {
        strokeIcon("Artist") {
            moveTo(12f, 5f)
            arcTo(3.5f, 3.5f, 0f, true, false, 12f, 12f)
            arcTo(3.5f, 3.5f, 0f, true, false, 12f, 5f)
            moveTo(5.5f, 19.5f)
            curveTo(5.5f, 16.2f, 8.4f, 14.5f, 12f, 14.5f)
            curveTo(15.6f, 14.5f, 18.5f, 16.2f, 18.5f, 19.5f)
        }
    }

    val Album: ImageVector by lazy {
        strokeIcon("Album") {
            moveTo(12f, 3.5f)
            arcTo(8.5f, 8.5f, 0f, true, false, 12f, 20.5f)
            arcTo(8.5f, 8.5f, 0f, true, false, 12f, 3.5f)
            moveTo(12f, 9.5f)
            arcTo(2.5f, 2.5f, 0f, true, false, 12f, 14.5f)
            arcTo(2.5f, 2.5f, 0f, true, false, 12f, 9.5f)
        }
    }

    val Share: ImageVector by lazy {
        strokeIcon("Share") {
            moveTo(17.5f, 4f); arcTo(2.3f, 2.3f, 0f, true, false, 17.5f, 8.6f); arcTo(2.3f, 2.3f, 0f, true, false, 17.5f, 4f)
            moveTo(6.5f, 9.7f); arcTo(2.3f, 2.3f, 0f, true, false, 6.5f, 14.3f); arcTo(2.3f, 2.3f, 0f, true, false, 6.5f, 9.7f)
            moveTo(17.5f, 15.4f); arcTo(2.3f, 2.3f, 0f, true, false, 17.5f, 20f); arcTo(2.3f, 2.3f, 0f, true, false, 17.5f, 15.4f)
            moveTo(8.6f, 10.9f); lineTo(15.4f, 7.4f)
            moveTo(8.6f, 13.1f); lineTo(15.4f, 16.6f)
        }
    }
}
