package com.musik.app.data

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.util.Log
import com.musik.app.playback.PlaybackManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File

/**
 * Persistent mobile settings store backed by `SharedPreferences` (mirrors Desktop settings).
 */
class SettingsStore(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences("musik_settings", Context.MODE_PRIVATE)
    private val _state = MutableStateFlow(readInitial())
    val state: StateFlow<AppSettingsUi> = _state.asStateFlow()

    private fun readInitial(): AppSettingsUi = AppSettingsUi(
        dataSaver = prefs.getBoolean("data_saver", false),
        audioOnlyRadio = prefs.getBoolean("audio_only_radio", true),
        sleepTimerMinutes = prefs.getInt("sleep_timer_min", 0),
        lyricsOffsetMs = prefs.getInt("lyrics_offset_ms", 0),
        downloadTreeUri = prefs.getString("download_tree_uri", null),
        downloadFolderLabel = prefs.getString("download_folder_label", "").orEmpty(),
    )

    fun setDataSaver(enabled: Boolean) {
        prefs.edit().putBoolean("data_saver", enabled).apply()
        _state.update { it.copy(dataSaver = enabled) }
    }

    fun setAudioOnlyRadio(enabled: Boolean) {
        prefs.edit().putBoolean("audio_only_radio", enabled).apply()
        _state.update { it.copy(audioOnlyRadio = enabled) }
    }

    fun setSleepTimerMinutes(minutes: Int) {
        prefs.edit().putInt("sleep_timer_min", minutes).apply()
        _state.update { it.copy(sleepTimerMinutes = minutes) }
    }

    fun setLyricsOffsetMs(offsetMs: Int) {
        prefs.edit().putInt("lyrics_offset_ms", offsetMs).apply()
        _state.update { it.copy(lyricsOffsetMs = offsetMs) }
    }

    fun setDownloadTreeUri(uri: String?, label: String) {
        prefs.edit()
            .putString("download_tree_uri", uri)
            .putString("download_folder_label", label)
            .apply()
        _state.update { it.copy(downloadTreeUri = uri, downloadFolderLabel = label) }
    }

    companion object {
        fun formatTreeLabel(uri: Uri): String {
            val rawId = runCatching { DocumentsContract.getTreeDocumentId(uri) }.getOrNull().orEmpty()
            val cleaned = rawId.substringAfter(':', rawId).trim('/')
            return cleaned.ifBlank { uri.lastPathSegment ?: uri.toString() }
        }
    }
}

/**
 * Streams tracks through the local `RangeProxy` directly to either the user-chosen SAF directory
 * (`OpenDocumentTree`) or the public `Music/Musik` folder (`MediaStore` on Android 10+).
 */
class TrackDownloader(
    private val context: Context,
    private val repo: MusikRepository,
    private val httpClient: OkHttpClient,
    private val settingsStore: SettingsStore,
    private val json: Json,
) {
    private val appContext = context.applicationContext
    private val indexFile = File(appContext.filesDir, "downloads_index.json")

    private val _downloads = MutableStateFlow<Map<String, DownloadedTrack>>(loadIndex())
    val downloads: StateFlow<Map<String, DownloadedTrack>> = _downloads.asStateFlow()

    private val _downloadingIds = MutableStateFlow<Set<String>>(emptySet())
    val downloadingIds: StateFlow<Set<String>> = _downloadingIds.asStateFlow()

    private fun loadIndex(): Map<String, DownloadedTrack> {
        if (!indexFile.exists()) return emptyMap()
        return runCatching {
            val list = json.decodeFromString<List<DownloadedTrack>>(indexFile.readText())
            list.filter { isUriReadable(it.uri) }.associateBy { it.track.id }
        }.getOrDefault(emptyMap())
    }

    private fun persistIndex(map: Map<String, DownloadedTrack>) {
        runCatching {
            indexFile.writeText(json.encodeToString(map.values.toList()))
        }
    }

    private fun isUriReadable(rawUri: String): Boolean {
        val uri = runCatching { Uri.parse(rawUri) }.getOrNull() ?: return false
        return if (uri.scheme == "file") {
            uri.path?.let { File(it).isFile } == true
        } else {
            runCatching {
                appContext.contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length != 0L }
            }.getOrDefault(false) ?: false
        }
    }

    fun getPlayableOfflineUri(trackId: String): Uri? {
        val entry = _downloads.value[trackId] ?: return null
        if (!isUriReadable(entry.uri)) {
            val updated = _downloads.value - trackId
            _downloads.value = updated
            persistIndex(updated)
            return null
        }
        return Uri.parse(entry.uri)
    }

    suspend fun downloadTrack(track: Track): Result<DownloadedTrack> = withContext(Dispatchers.IO) {
        _downloads.value[track.id]?.let { existing ->
            if (isUriReadable(existing.uri)) return@withContext Result.success(existing)
        }
        _downloadingIds.update { it + track.id }
        try {
            val dataSaver = settingsStore.state.value.dataSaver
            val stream = repo.resolveStream(track.id, dataSaver = dataSaver, bypassCache = false)
                .getOrElse { return@withContext Result.failure(it) }

            val cleanMime = stream.mime
                .substringBefore(';')
                .substringBefore(" (")
                .trim()
                .ifBlank { "audio/webm" }
            val ext = if (cleanMime.contains("mp4") || cleanMime.contains("m4a")) "m4a" else "webm"
            val rawBase = if (track.artists.isEmpty()) {
                track.title.trim()
            } else {
                "${track.artistDisplay} - ${track.title}".trim().trim('-')
            }
            val safeBase = rawBase
                .replace(Regex("[\\\\/:*?\"<>|]"), "_")
                .take(96)
                .ifBlank { track.id }
            val fileName = "$safeBase.$ext"

            val req = Request.Builder().url(stream.playUrl).build()
            val saved = httpClient.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    error("HTTP ${resp.code}")
                }
                val body = resp.body ?: error("Empty stream body")
                val treeRaw = settingsStore.state.value.downloadTreeUri
                if (!treeRaw.isNullOrBlank()) {
                    writeToSafTree(Uri.parse(treeRaw), fileName, cleanMime, body.byteStream())
                } else {
                    writeToDefaultMusicDir(fileName, cleanMime, body.byteStream())
                }
            }

            val entry = DownloadedTrack(
                track = track,
                uri = saved.first,
                fileName = fileName,
                sizeBytes = saved.second,
                downloadedAtMs = System.currentTimeMillis(),
            )
            _downloads.update { prev ->
                val next = prev + (track.id to entry)
                persistIndex(next)
                next
            }
            Result.success(entry)
        } catch (err: Throwable) {
            Log.w(TAG, "Download failed for ${track.id}: ${err.message}")
            Result.failure(err)
        } finally {
            _downloadingIds.update { it - track.id }
        }
    }

    suspend fun removeDownload(trackId: String): Boolean = withContext(Dispatchers.IO) {
        val entry = _downloads.value[trackId] ?: return@withContext false
        val uri = runCatching { Uri.parse(entry.uri) }.getOrNull()
        if (uri != null) {
            runCatching {
                when (uri.scheme) {
                    "file" -> uri.path?.let { File(it).delete() }
                    else -> {
                        if (DocumentsContract.isDocumentUri(appContext, uri)) {
                            DocumentsContract.deleteDocument(appContext.contentResolver, uri)
                        } else {
                            appContext.contentResolver.delete(uri, null, null)
                        }
                    }
                }
            }
        }
        _downloads.update { prev ->
            val next = prev - trackId
            persistIndex(next)
            next
        }
        true
    }

    private fun writeToSafTree(
        treeUri: Uri,
        fileName: String,
        mime: String,
        input: java.io.InputStream,
    ): Pair<String, Long> {
        val resolver = appContext.contentResolver
        val treeDocId = DocumentsContract.getTreeDocumentId(treeUri)
        val parentDocUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, treeDocId)
        val docUri = DocumentsContract.createDocument(resolver, parentDocUri, mime, fileName)
            ?: error("Cannot create file in selected folder")
        var total = 0L
        try {
            resolver.openOutputStream(docUri)?.use { out ->
                val buf = ByteArray(16 * 1024)
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    out.write(buf, 0, read)
                    total += read
                }
            } ?: error("Cannot open output stream")
        } catch (err: Throwable) {
            runCatching { DocumentsContract.deleteDocument(resolver, docUri) }
            throw err
        }
        return docUri.toString() to total
    }

    private fun writeToDefaultMusicDir(
        fileName: String,
        mime: String,
        input: java.io.InputStream,
    ): Pair<String, Long> {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val resolver = appContext.contentResolver
            val values = ContentValues().apply {
                put(MediaStore.Audio.Media.DISPLAY_NAME, fileName)
                put(MediaStore.Audio.Media.MIME_TYPE, mime)
                put(MediaStore.Audio.Media.RELATIVE_PATH, "${Environment.DIRECTORY_MUSIC}/Musik")
                put(MediaStore.Audio.Media.IS_PENDING, 1)
            }
            val itemUri = resolver.insert(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, values)
                ?: error("Cannot insert MediaStore download")
            var total = 0L
            try {
                resolver.openOutputStream(itemUri)?.use { out ->
                    val buf = ByteArray(16 * 1024)
                    while (true) {
                        val read = input.read(buf)
                        if (read <= 0) break
                        out.write(buf, 0, read)
                        total += read
                    }
                } ?: error("Cannot open MediaStore output stream")
                values.clear()
                values.put(MediaStore.Audio.Media.IS_PENDING, 0)
                resolver.update(itemUri, values, null, null)
            } catch (err: Throwable) {
                runCatching { resolver.delete(itemUri, null, null) }
                throw err
            }
            return itemUri.toString() to total
        } else {
            val dir = File(
                appContext.getExternalFilesDir(Environment.DIRECTORY_MUSIC) ?: appContext.filesDir,
                "Musik",
            )
            dir.mkdirs()
            val outFile = File(dir, fileName)
            var total = 0L
            outFile.outputStream().use { out ->
                val buf = ByteArray(16 * 1024)
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    out.write(buf, 0, read)
                    total += read
                }
            }
            return Uri.fromFile(outFile).toString() to total
        }
    }

    companion object {
        private const val TAG = "TrackDownloader"
    }
}
