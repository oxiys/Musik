package com.musik.app

import com.musik.app.data.GitHubAssetDto
import com.musik.app.data.GitHubReleaseDto
import com.musik.app.data.formatReleaseChangelog
import com.musik.app.data.isNewerVersion
import com.musik.app.data.isTrustedGitHubHttpsUrl
import com.musik.app.data.parseGitHubSha256Digest
import com.musik.app.data.parseSha256Sums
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
                assets = listOf(
                    GitHubAssetDto(
                        "Musik-arm64.apk",
                        14_000_000L,
                        "https://github.com/oxiys/Musik/releases/download/v0.2.0-beta/Musik-arm64.apk",
                    ),
                ),
            ),
            GitHubReleaseDto(
                tagName = "v0.1.11",
                assets = listOf(
                    GitHubAssetDto(
                        "Musik-Windows-x64.zip",
                        60_000_000L,
                        "https://github.com/oxiys/Musik/releases/download/v0.1.11/Musik-Windows-x64.zip",
                    ),
                ),
            ),
            GitHubReleaseDto(
                tagName = "v0.1.10",
                name = "Musik v0.1.10 (Android)",
                body = "### Novità\n- **Updater** integrato",
                assets = listOf(
                    GitHubAssetDto(
                        "Musik-Windows-x64.zip",
                        60_000_000L,
                        "https://github.com/oxiys/Musik/releases/download/v0.1.10/Musik-Windows-x64.zip",
                    ),
                    GitHubAssetDto(
                        "Musik-arm64.apk",
                        14_300_000L,
                        "https://github.com/oxiys/Musik/releases/download/v0.1.10/Musik-arm64.apk",
                        digest = "sha256:${"a".repeat(64)}",
                    ),
                    GitHubAssetDto(
                        "SHA256SUMS.txt",
                        200L,
                        "https://github.com/oxiys/Musik/releases/download/v0.1.10/SHA256SUMS.txt",
                    ),
                ),
            ),
        )

        val picked = pickAndroidRelease(releases, "0.1.9")
        assertNotNull(picked)
        assertEquals("0.1.10", picked!!.version)
        assertEquals("https://github.com/oxiys/Musik/releases/download/v0.1.10/Musik-arm64.apk", picked.apkUrl)
        assertEquals(14_300_000L, picked.apkSizeBytes)
        assertEquals("a".repeat(64), picked.sha256)
        assertNotNull(picked.checksumsUrl)

        assertNull(pickAndroidRelease(releases, "0.1.10"))
        assertNull(pickAndroidRelease(releases, "0.1.11"))
    }

    @Test
    fun parsesSha256SumsAndValidatesTrustedUrls() {
        val apkHash = "0123456789abcdef".repeat(4)
        val sums = "# header\n${apkHash.uppercase()} *release-assets/Musik-arm64.apk\n"
        assertEquals(apkHash, parseSha256Sums(sums, "Musik-arm64.apk"))
        assertNull(parseSha256Sums(sums, "other.apk"))
        assertEquals(apkHash, parseGitHubSha256Digest("sha256:$apkHash"))
        assertNull(parseGitHubSha256Digest("sha256:short"))

        assertTrue(isTrustedGitHubHttpsUrl("https://github.com/oxiys/Musik/releases/download/v0.1.12/Musik-arm64.apk"))
        assertTrue(isTrustedGitHubHttpsUrl("https://objects.githubusercontent.com/file"))
        assertFalse(isTrustedGitHubHttpsUrl("http://github.com/oxiys/Musik/releases/download/v0.1.12/Musik-arm64.apk"))
        assertFalse(isTrustedGitHubHttpsUrl("https://evil.example/Musik-arm64.apk"))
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
