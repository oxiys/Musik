package com.musik.app.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import androidx.core.content.FileProvider
import com.musik.app.R
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.FileOutputStream
import java.net.URI
import java.security.MessageDigest

@Serializable
data class GitHubAssetDto(
    val name: String = "",
    val size: Long = 0L,
    @SerialName("browser_download_url") val downloadUrl: String = "",
    val digest: String? = null,
)

@Serializable
data class GitHubReleaseDto(
    @SerialName("tag_name") val tagName: String = "",
    val name: String = "",
    val body: String = "",
    val draft: Boolean = false,
    val prerelease: Boolean = false,
    @SerialName("html_url") val htmlUrl: String = "",
    val assets: List<GitHubAssetDto> = emptyList(),
)

data class AppUpdateInfo(
    val version: String,
    val tagName: String,
    val title: String,
    val changelog: String,
    val apkUrl: String,
    val apkName: String,
    val apkSizeBytes: Long,
    val releasePageUrl: String,
    val sha256: String? = null,
    val checksumsUrl: String? = null,
)

sealed class UpdateInstallState {
    data object Idle : UpdateInstallState()
    data class Downloading(val downloadedBytes: Long, val totalBytes: Long) : UpdateInstallState()
    data class NeedsInstallPermission(val apkPath: String) : UpdateInstallState()
    data class ReadyToInstall(val apkPath: String) : UpdateInstallState()
    data class Error(val message: String) : UpdateInstallState()
}

data class UpdateUiState(
    val checking: Boolean = false,
    val available: AppUpdateInfo? = null,
    val dialogOpen: Boolean = false,
    val installState: UpdateInstallState = UpdateInstallState.Idle,
)

/**
 * Pure SemVer comparator (ignores leading `v` and any `-prerelease` suffix).
 * Example: `isNewerVersion("v0.1.10", "0.1.9") == true`.
 */
fun isNewerVersion(remote: String, current: String): Boolean {
    val r = parseSemVer(remote)
    val c = parseSemVer(current)
    val len = maxOf(r.size, c.size)
    for (i in 0 until len) {
        val rv = r.getOrElse(i) { 0 }
        val cv = c.getOrElse(i) { 0 }
        if (rv != cv) return rv > cv
    }
    return false
}

private fun parseSemVer(raw: String): List<Int> =
    raw.trim()
        .removePrefix("v")
        .removePrefix("V")
        .substringBefore('-')
        .substringBefore('+')
        .split('.')
        .map { it.filter(Char::isDigit).toIntOrNull() ?: 0 }

fun isValidSha256Hex(raw: String): Boolean =
    raw.length == 64 && raw.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }

fun parseGitHubSha256Digest(digest: String?): String? {
    val hex = digest?.trim()?.removePrefix("sha256:")?.trim() ?: return null
    return hex.takeIf(::isValidSha256Hex)?.lowercase()
}

fun parseSha256Sums(body: String, assetName: String): String? {
    val target = assetName.trim().lowercase()
    for (line in body.lineSequence()) {
        val trimmed = line.trim()
        if (trimmed.isEmpty() || trimmed.startsWith('#')) continue
        val sep = trimmed.indexOfFirst(Char::isWhitespace)
        if (sep <= 0) continue
        val hash = trimmed.substring(0, sep).trim()
        if (!isValidSha256Hex(hash)) continue
        val rawName = trimmed.substring(sep).trim().removePrefix("*")
        val fileName = rawName.substringAfterLast('/').substringAfterLast('\\').lowercase()
        if (fileName == target) {
            return hash.lowercase()
        }
    }
    return null
}

fun isTrustedGitHubHttpsUrl(raw: String): Boolean {
    val uri = runCatching { URI(raw) }.getOrNull() ?: return false
    if (!uri.scheme.equals("https", ignoreCase = true)) return false
    val host = uri.host?.lowercase() ?: return false
    return host == "github.com" || host.endsWith(".githubusercontent.com")
}

fun computeSha256Hex(file: File): String {
    val digest = MessageDigest.getInstance("SHA-256")
    file.inputStream().use { input ->
        val buf = ByteArray(16 * 1024)
        while (true) {
            val n = input.read(buf)
            if (n < 0) break
            digest.update(buf, 0, n)
        }
    }
    return digest.digest().joinToString("") { "%02x".format(it) }
}

/**
 * Picks the newest non-draft, non-prerelease GitHub release that ships an Android `.apk`
 * asset (preferring `Musik-arm64.apk`) and is strictly newer than `currentVersion`.
 */
fun pickAndroidRelease(
    releases: List<GitHubReleaseDto>,
    currentVersion: String,
): AppUpdateInfo? {
    for (rel in releases) {
        if (rel.draft || rel.prerelease) continue
        val apk = rel.assets.firstOrNull {
            it.name.equals("Musik-arm64.apk", ignoreCase = true) && isTrustedGitHubHttpsUrl(it.downloadUrl)
        } ?: rel.assets.firstOrNull {
            it.name.endsWith(".apk", ignoreCase = true) && isTrustedGitHubHttpsUrl(it.downloadUrl)
        } ?: continue

        val cleanVersion = rel.tagName.trim().removePrefix("v").removePrefix("V")
        if (cleanVersion.isBlank()) continue
        if (!isNewerVersion(cleanVersion, currentVersion)) {
            return null
        }

        val checksumsUrl = rel.assets.firstOrNull {
            it.name.equals("SHA256SUMS.txt", ignoreCase = true) && isTrustedGitHubHttpsUrl(it.downloadUrl)
        }?.downloadUrl

        return AppUpdateInfo(
            version = cleanVersion,
            tagName = rel.tagName.trim(),
            title = rel.name.trim().ifBlank { "Musik v$cleanVersion" },
            changelog = formatReleaseChangelog(rel.body),
            apkUrl = apk.downloadUrl,
            apkName = apk.name,
            apkSizeBytes = apk.size,
            releasePageUrl = rel.htmlUrl,
            sha256 = parseGitHubSha256Digest(apk.digest),
            checksumsUrl = checksumsUrl,
        )
    }
    return null
}

/**
 * Turns GitHub Release Markdown into crisp, readable plain text for the in-app update sheet:
 * removes the Download table/blockquote footer, converts bullets & headings cleanly, and strips
 * raw markdown punctuation.
 */
fun formatReleaseChangelog(raw: String): String {
    if (raw.isBlank()) return ""
    val linkRegex = Regex("\\[([^\\]]+)]\\([^)]+\\)")
    val out = mutableListOf<String>()
    for (rawLine in raw.replace("\r\n", "\n").lines()) {
        val trimmed = rawLine.trim()
        // Stop at the Download table section (already covered by the in-app download button)
        if (trimmed.startsWith("### Download", ignoreCase = true) ||
            trimmed.startsWith("## Download", ignoreCase = true)
        ) {
            break
        }
        // Skip top duplicate release banner ("## Novità in Musik v...")
        if (trimmed.startsWith("## ") && trimmed.contains("Musik", ignoreCase = true)) {
            continue
        }
        if (trimmed.startsWith("|") || trimmed.startsWith("> ")) continue
        if (trimmed.isEmpty()) {
            if (out.isNotEmpty() && out.last().isNotEmpty()) out.add("")
            continue
        }
        val cleaned = trimmed
            .replace(linkRegex, "$1")
            .replace("**", "")
            .replace("__", "")
            .replace("`", "")
        when {
            cleaned.startsWith("### ") -> {
                if (out.isNotEmpty() && out.last().isNotEmpty()) out.add("")
                out.add(cleaned.removePrefix("### ").trim())
            }
            cleaned.startsWith("## ") -> {
                if (out.isNotEmpty() && out.last().isNotEmpty()) out.add("")
                out.add(cleaned.removePrefix("## ").trim())
            }
            cleaned.startsWith("- ") || cleaned.startsWith("* ") -> {
                out.add("• " + cleaned.drop(2).trim())
            }
            else -> out.add(cleaned)
        }
    }
    while (out.isNotEmpty() && out.last().isEmpty()) {
        out.removeAt(out.lastIndex)
    }
    return out.joinToString("\n")
}

/**
 * Zero-background-drain GitHub Releases auto-updater:
 * - Never schedules background jobs, alarms, or services (0% background battery!).
 * - Lazily checks GitHub Releases once every 30 days on app launch (plus manual check in Settings).
 * - Downloads the verified APK into `cacheDir/updates/`, triggers Android's native installer via
 *   `FileProvider`, and cleans up cached APKs automatically on the next app launch.
 */
class AppUpdater(
    context: Context,
    private val httpClient: OkHttpClient,
    private val json: Json,
) {
    private val appContext = context.applicationContext
    private val prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
    private val updatesDir = File(appContext.cacheDir, "updates")

    private val _state = MutableStateFlow(UpdateUiState())
    val state: StateFlow<UpdateUiState> = _state.asStateFlow()

    private var checkJob: Job? = null
    private var downloadJob: Job? = null

    fun currentVersionName(): String =
        runCatching {
            appContext.packageManager.getPackageInfo(appContext.packageName, 0).versionName
        }.getOrNull().orEmpty().ifBlank { "0.1.13" }

    /** Removes leftover cached APK files from previous updates to keep storage lean. */
    fun cleanupOldApks(scope: CoroutineScope) {
        scope.launch(Dispatchers.IO) {
            runCatching {
                if (!updatesDir.exists()) return@launch
                val files = updatesDir.listFiles() ?: return@launch
                val now = System.currentTimeMillis()
                for (f in files) {
                    val isTemp = f.name.endsWith(".tmp")
                    val isOld = (now - f.lastModified()) > STALE_APK_AGE_MS
                    if (isTemp || isOld) {
                        f.delete()
                    }
                }
            }
        }
    }

    /** Runs at most once every 30 days after startup settles (0 network if not due). */
    fun checkIfDue(scope: CoroutineScope) {
        val lastCheck = prefs.getLong(KEY_LAST_CHECK_MS, 0L)
        val now = System.currentTimeMillis()
        if (lastCheck > 0L && (now - lastCheck) < CHECK_INTERVAL_MS) {
            return
        }
        checkNow(scope = scope, manual = false, startupDelayMs = 3_500L, onToast = {})
    }

    fun checkNow(
        scope: CoroutineScope,
        manual: Boolean,
        startupDelayMs: Long = 0L,
        onToast: (String) -> Unit = {},
    ) {
        if (checkJob?.isActive == true) return
        checkJob = scope.launch {
            if (startupDelayMs > 0L) delay(startupDelayMs)
            if (manual) {
                _state.update { it.copy(checking = true) }
            }
            val currentVer = currentVersionName()
            val result = withContext(Dispatchers.IO) {
                fetchLatestAndroidRelease(currentVer)
            }
            result.onSuccess { update ->
                prefs.edit().putLong(KEY_LAST_CHECK_MS, System.currentTimeMillis()).apply()
                if (update == null) {
                    _state.update { it.copy(checking = false, available = null) }
                    if (manual) {
                        onToast(appContext.getString(R.string.update_up_to_date, currentVer))
                    }
                } else {
                    val skipped = prefs.getString(KEY_SKIPPED_VERSION, "").orEmpty()
                    val shouldOpen = manual || skipped != update.version
                    _state.update {
                        it.copy(
                            checking = false,
                            available = update,
                            dialogOpen = shouldOpen,
                            installState = UpdateInstallState.Idle,
                        )
                    }
                }
            }.onFailure { err ->
                if (err is CancellationException) throw err
                Log.w(TAG, "Update check failed: ${err.message}")
                _state.update { it.copy(checking = false) }
                if (manual) {
                    onToast(appContext.getString(R.string.update_check_failed))
                }
            }
        }
    }

    fun openDialog() {
        if (_state.value.available != null) {
            _state.update { it.copy(dialogOpen = true) }
        }
    }

    fun dismissDialog() {
        val installing = _state.value.installState is UpdateInstallState.Downloading
        if (installing) {
            cancelDownload()
        }
        _state.update { it.copy(dialogOpen = false) }
    }

    fun skipAvailableVersion() {
        val ver = _state.value.available?.version ?: return
        prefs.edit().putString(KEY_SKIPPED_VERSION, ver).apply()
        cancelDownload()
        _state.update { it.copy(dialogOpen = false) }
    }

    fun startDownloadAndInstall(scope: CoroutineScope) {
        val info = _state.value.available ?: return
        if (downloadJob?.isActive == true) return

        val targetFile = File(updatesDir, "Musik-${info.version}.apk")
        downloadJob = scope.launch {
            _state.update {
                it.copy(installState = UpdateInstallState.Downloading(0L, info.apkSizeBytes))
            }
            val downloadResult = withContext(Dispatchers.IO) {
                runCatching {
                    if (!isTrustedGitHubHttpsUrl(info.apkUrl)) {
                        throw IllegalStateException("Untrusted download URL")
                    }
                    val expectedSha256 = resolveExpectedSha256(info)

                    if (isValidApkFile(targetFile, info.apkSizeBytes, expectedSha256)) {
                        return@runCatching targetFile
                    }
                    if (!updatesDir.exists()) updatesDir.mkdirs()
                    updatesDir.listFiles()?.forEach { old ->
                        if (old.name != targetFile.name) old.delete()
                    }
                    val tmpFile = File(updatesDir, "${targetFile.name}.tmp")
                    if (tmpFile.exists()) tmpFile.delete()

                    val req = Request.Builder()
                        .url(info.apkUrl)
                        .header("User-Agent", "Musik/${currentVersionName()} (Android)")
                        .build()

                    httpClient.newCall(req).execute().use { resp ->
                        if (!resp.isSuccessful) {
                            throw IllegalStateException("HTTP ${resp.code}")
                        }
                        val body = resp.body ?: throw IllegalStateException("Empty APK response")
                        val total = body.contentLength().takeIf { it > 0L } ?: info.apkSizeBytes
                        var downloaded = 0L
                        var lastEmit = 0L
                        val buf = ByteArray(16 * 1024)
                        body.byteStream().use { input ->
                            FileOutputStream(tmpFile).use { output ->
                                while (true) {
                                    ensureActive()
                                    val n = input.read(buf)
                                    if (n < 0) break
                                    output.write(buf, 0, n)
                                    downloaded += n
                                    val now = SystemClock.elapsedRealtime()
                                    if (now - lastEmit >= 120L) {
                                        lastEmit = now
                                        _state.update {
                                            it.copy(
                                                installState = UpdateInstallState.Downloading(downloaded, total),
                                            )
                                        }
                                    }
                                }
                                output.flush()
                            }
                        }
                        if (!isValidApkFile(tmpFile, total, expectedSha256)) {
                            tmpFile.delete()
                            throw IllegalStateException("APK SHA-256 verification failed")
                        }
                        if (targetFile.exists()) targetFile.delete()
                        if (!tmpFile.renameTo(targetFile)) {
                            tmpFile.copyTo(targetFile, overwrite = true)
                            tmpFile.delete()
                        }
                        targetFile
                    }
                }
            }

            downloadResult.onSuccess { apkFile ->
                launchInstallerOrRequestPermission(apkFile)
            }.onFailure { err ->
                if (err is CancellationException) {
                    _state.update { it.copy(installState = UpdateInstallState.Idle) }
                    throw err
                }
                Log.e(TAG, "APK download failed: ${err.message}", err)
                _state.update {
                    it.copy(
                        installState = UpdateInstallState.Error(
                            err.message ?: appContext.getString(R.string.update_download_failed),
                        ),
                    )
                }
            }
        }
    }

    fun cancelDownload() {
        downloadJob?.cancel()
        downloadJob = null
        if (_state.value.installState is UpdateInstallState.Downloading) {
            _state.update { it.copy(installState = UpdateInstallState.Idle) }
        }
    }

    /** Called from `MainActivity.onResume()` after the user grants "Install unknown apps". */
    fun retryInstallIfPermitted() {
        val st = _state.value.installState
        if (st is UpdateInstallState.NeedsInstallPermission && canInstallPackages()) {
            val file = File(st.apkPath)
            if (file.exists()) {
                launchInstallerOrRequestPermission(file)
            } else {
                _state.update { it.copy(installState = UpdateInstallState.Idle) }
            }
        }
    }

    fun openInstallPermissionSettings() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val intent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${appContext.packageName}"),
            ).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            runCatching { appContext.startActivity(intent) }
        }
    }

    fun launchPendingInstall() {
        val path = when (val st = _state.value.installState) {
            is UpdateInstallState.ReadyToInstall -> st.apkPath
            is UpdateInstallState.NeedsInstallPermission -> st.apkPath
            else -> return
        }
        val file = File(path)
        if (file.exists()) {
            launchInstallerOrRequestPermission(file)
        } else {
            _state.update { it.copy(installState = UpdateInstallState.Idle) }
        }
    }

    private fun canInstallPackages(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            appContext.packageManager.canRequestPackageInstalls()
        } else {
            true
        }

    private fun launchInstallerOrRequestPermission(apkFile: File) {
        if (!canInstallPackages()) {
            _state.update {
                it.copy(installState = UpdateInstallState.NeedsInstallPermission(apkFile.absolutePath))
            }
            openInstallPermissionSettings()
            return
        }
        val uri = runCatching {
            FileProvider.getUriForFile(
                appContext,
                "${appContext.packageName}.fileprovider",
                apkFile,
            )
        }.getOrElse { err ->
            Log.e(TAG, "FileProvider URI error: ${err.message}", err)
            _state.update {
                it.copy(installState = UpdateInstallState.Error(appContext.getString(R.string.update_install_failed)))
            }
            return
        }

        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        runCatching {
            appContext.startActivity(intent)
            _state.update { it.copy(installState = UpdateInstallState.ReadyToInstall(apkFile.absolutePath)) }
        }.onFailure { err ->
            Log.e(TAG, "Failed to launch system installer: ${err.message}", err)
            _state.update {
                it.copy(installState = UpdateInstallState.Error(appContext.getString(R.string.update_install_failed)))
            }
        }
    }

    private fun fetchLatestAndroidRelease(currentVersion: String): Result<AppUpdateInfo?> = runCatching {
        val req = Request.Builder()
            .url(GITHUB_RELEASES_API)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "Musik/$currentVersion (Android)")
            .build()
        httpClient.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw IllegalStateException("GitHub HTTP ${resp.code}")
            }
            val body = resp.body?.string().orEmpty()
            val releases = json.decodeFromString<List<GitHubReleaseDto>>(body)
            pickAndroidRelease(releases, currentVersion)
        }
    }

    private fun resolveExpectedSha256(info: AppUpdateInfo): String {
        val checksumsUrl = info.checksumsUrl
        if (!checksumsUrl.isNullOrBlank()) {
            if (!isTrustedGitHubHttpsUrl(checksumsUrl)) {
                throw IllegalStateException("Untrusted checksum URL")
            }
            val req = Request.Builder()
                .url(checksumsUrl)
                .header("User-Agent", "Musik/${currentVersionName()} (Android)")
                .build()
            httpClient.newCall(req).execute().use { resp ->
                if (resp.isSuccessful) {
                    val text = resp.body?.string().orEmpty()
                    parseSha256Sums(text, info.apkName)?.let { return it }
                }
            }
        }
        return info.sha256
            ?: throw IllegalStateException("Missing SHA-256 checksum for this release")
    }

    private fun isValidApkFile(file: File, expectedSize: Long, expectedSha256: String): Boolean {
        if (!file.exists() || file.length() < 64_000L) return false
        if (expectedSize > 0L && file.length() != expectedSize) return false
        val hasZipMagic = runCatching {
            file.inputStream().use { input ->
                val magic = ByteArray(4)
                input.read(magic) == 4 &&
                    magic[0] == 0x50.toByte() &&
                    magic[1] == 0x4B.toByte() &&
                    magic[2] == 0x03.toByte() &&
                    magic[3] == 0x04.toByte()
            }
        }.getOrDefault(false)
        if (!hasZipMagic) return false
        val actualSha256 = runCatching { computeSha256Hex(file) }.getOrNull() ?: return false
        return actualSha256.equals(expectedSha256, ignoreCase = true)
    }

    companion object {
        private const val TAG = "MusikUpdater"
        private const val PREFS_NAME = "musik_updater"
        private const val KEY_LAST_CHECK_MS = "last_check_ms"
        private const val KEY_SKIPPED_VERSION = "skipped_version"
        private const val GITHUB_RELEASES_API = "https://api.github.com/repos/oxiys/Musik/releases?per_page=8"
        private const val CHECK_INTERVAL_MS = 30L * 24L * 60L * 60L * 1000L // 30 days
        private const val STALE_APK_AGE_MS = 10L * 60L * 1000L // 10 minutes
    }
}
