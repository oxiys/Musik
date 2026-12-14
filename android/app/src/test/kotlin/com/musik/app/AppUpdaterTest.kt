package com.musik.app

import com.musik.app.data.GitHubAssetDto
import com.musik.app.data.GitHubReleaseDto
import com.musik.app.data.formatReleaseChangelog
import com.musik.app.data.isNewerVersion
import com.musik.app.data.pickAndroidRelease
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppUpdaterTest {

    @Test
    fun semVerComparisonHandlesMultiDigitAndPrefix() {
        assertTrue(isNewerVersion("v0.1.10", "0.1.9"))
        assertTrue(isNewerVersion("0.2.0", "0.1.9"))
        assertTrue(isNewerVersion("1.0.0", "0.9.99"))
        assertFalse(isNewerVersion("v0.1.9", "0.1.9"))
        assertFalse(isNewerVersion("0.1.8", "0.1.9"))
        assertFalse(isNewerVersion("0.1.9-rc1", "0.1.9"))
    }

    @Test
    fun pickAndroidReleaseSkipsDesktopOnlyDraftAndPrerelease() {
        val releases = listOf(
            GitHubReleaseDto(
                tagName = "v0.2.0-beta",
                prerelease = true,
                assets = listOf(GitHubAssetDto("Musik-arm64.apk", 14_000_000L, "https://example/beta.apk")),
            ),
            GitHubReleaseDto(
                tagName = "v0.1.11",
                assets = listOf(GitHubAssetDto("Musik-Windows-x64.zip", 60_000_000L, "https://example/win.zip")),
            ),
            GitHubReleaseDto(
                tagName = "v0.1.10",
                name = "Musik v0.1.10 (Android)",
                body = "### Novità\n- **Updater** integrato",
                assets = listOf(
                    GitHubAssetDto("Musik-Windows-x64.zip", 60_000_000L, "https://example/win.zip"),
                    GitHubAssetDto("Musik-arm64.apk", 14_300_000L, "https://example/musik.apk"),
                ),
            ),
        )

        val picked = pickAndroidRelease(releases, "0.1.9")
        assertNotNull(picked)
        assertEquals("0.1.10", picked!!.version)
        assertEquals("https://example/musik.apk", picked.apkUrl)
        assertEquals(14_300_000L, picked.apkSizeBytes)

        assertNull(pickAndroidRelease(releases, "0.1.10"))
        assertNull(pickAndroidRelease(releases, "0.1.11"))
    }

    @Test
    fun formatReleaseChangelogStripsDownloadTableAndMarkdownNoise() {
        val raw = """
            ## Novità in Musik v0.1.9 (Android)

            ### Menu Azioni Brano
            - **Long-press** su qualsiasi brano (`TrackRowItem`)
            - Link [v0.1.7](https://github.com/oxiys/Musik/releases/tag/v0.1.7)

            ### Download
            | Piattaforma | File |
            | :--- | :--- |
            | Android | Musik-arm64.apk |
        """.trimIndent()

        val formatted = formatReleaseChangelog(raw)
        assertTrue(formatted.contains("Menu Azioni Brano"))
        assertTrue(formatted.contains("• Long-press su qualsiasi brano (TrackRowItem)"))
        assertTrue(formatted.contains("• Link v0.1.7"))
        assertFalse(formatted.contains("Download"))
        assertFalse(formatted.contains("|"))
        assertFalse(formatted.contains("**"))
        assertFalse(formatted.contains("`"))
    }
}
