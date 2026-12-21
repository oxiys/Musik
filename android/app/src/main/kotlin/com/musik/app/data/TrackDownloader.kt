package com.musik.app.data

import android.content.ContentValues
import android.content.Context
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.util.Log
import java.util.Locale
import com.musik.app.core.MusikNative
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.IOException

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
        dynamicIslandEnabled = prefs.getBoolean("dynamic_island_enabled", true),
        downloadTreeUri = prefs.getString("download_tree_uri", null),
        downloadFolderLabel = prefs.getString("download_folder_label", "").orEmpty(),
        language = prefs.getString("language", "system").orEmpty().ifBlank { "system" },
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

    fun setDynamicIslandEnabled(enabled: Boolean) {
        prefs.edit().putBoolean("dynamic_island_enabled", enabled).apply()
        _state.update { it.copy(dynamicIslandEnabled = enabled) }
    }

    fun setDownloadTreeUri(uri: String?, label: String) {
        prefs.edit()
            .putString("download_tree_uri", uri)
            .putString("download_folder_label", label)
            .apply()
        _state.update { it.copy(downloadTreeUri = uri, downloadFolderLabel = label) }
    }

    fun setLanguage(language: String) {
        val normalized = normalizeLanguageCode(language)
        prefs.edit().putString("language", normalized).apply()
        _state.update { it.copy(language = normalized) }
    }

    companion object {
        const val PREFS_NAME = "musik_settings"
        const val KEY_LANGUAGE = "language"

        fun normalizeLanguageCode(raw: String?): String = when (raw?.trim()?.lowercase()) {
            "en" -> "en"
            "it" -> "it"
            else -> "system"
        }

        fun resolveLocale(rawCode: String?): Locale = when (normalizeLanguageCode(rawCode)) {
            "en" -> Locale.ENGLISH
            "it" -> Locale.ITALIAN
            else -> Locale.getDefault()
        }

        fun wrapContextWithSavedLanguage(base: Context): Context {
            val prefs = base.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            val code = normalizeLanguageCode(prefs.getString(KEY_LANGUAGE, "system"))
            if (code == "system") return base
            val locale = resolveLocale(code)
            val cfg = Configuration(base.resources.configuration)
            cfg.setLocale(locale)
            return base.createConfigurationContext(cfg)
        }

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
    ioScope: CoroutineScope? = null,
) {
    private val appContext = context.applicationContext
    private val indexFile = File(appContext.filesDir, "downloads_index.json")

    private val _downloads = MutableStateFlow<Map<String, DownloadedTrack>>(emptyMap())
    val downloads: StateFlow<Map<String, DownloadedTrack>> = _downloads.asStateFlow()

    private val _downloadingIds = MutableStateFlow<Set<String>>(emptySet())
    val downloadingIds: StateFlow<Set<String>> = _downloadingIds.asStateFlow()

    init {
        // Parse and validate offline URIs off the Main thread so cold start performs zero
        // synchronous ContentResolver Binder IPC calls.
        ioScope?.launch {
            val loaded = loadIndex()
            if (loaded.isNotEmpty()) {
                _downloads.update { current -> loaded + current }
            }
        }
    }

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
            MusikNative.ensureInitialized(appContext).getOrThrow()
            val dataSaver = settingsStore.state.value.dataSaver
            var lastErr: Throwable? = null
            for (attempt in 0..1) {
                val bypassCache = attempt > 0
                if (bypassCache) {
                    MusikNative.resetNetworkIfReady()
                }
                val res = runCatching {
                    downloadOnce(track, dataSaver = dataSaver, bypassCache = bypassCache)
                }
                val entry = res.getOrNull()
                if (entry != null) {
                    _downloads.update { prev ->
                        val next = prev + (track.id to entry)
                        persistIndex(next)
                        next
                    }
                    return@withContext Result.success(entry)
                }
                val err = res.exceptionOrNull()
                if (err is CancellationException) throw err
                lastErr = err
                Log.w(TAG, "Download attempt ${attempt + 1} failed for ${track.id}: ${err?.message}")
            }
            Result.failure(lastErr ?: IOException("Download failed"))
        } catch (ce: CancellationException) {
            throw ce
        } catch (err: Throwable) {
            Log.w(TAG, "Download failed for ${track.id}: ${err.message}")
            Result.failure(err)
        } finally {
            _downloadingIds.update { it - track.id }
        }
    }

    private suspend fun downloadOnce(
        track: Track,
        dataSaver: Boolean,
        bypassCache: Boolean,
    ): DownloadedTrack {
        val stream = repo.resolveStream(
            trackId = track.id,
            dataSaver = dataSaver,
            bypassCache = bypassCache,
            preferMp4 = true,
            warmChunk0 = false,
        ).getOrThrow()

        val cleanMime = stream.mime
            .substringBefore(';')
            .substringBefore(" (")
            .trim()
            .ifBlank { "audio/webm" }
        val isMp4 = cleanMime.contains("mp4") || cleanMime.contains("m4a")
        val ext = if (isMp4) "m4a" else "webm"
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

        val treeRaw = settingsStore.state.value.downloadTreeUri
        val saved = if (!treeRaw.isNullOrBlank()) {
            writeToSafTree(Uri.parse(treeRaw), fileName, cleanMime) { out ->
                downloadResumable(track, stream, dataSaver, out)
            }
        } else {
            writeToDefaultMusicDir(fileName, cleanMime) { out ->
                downloadResumable(track, stream, dataSaver, out)
            }
        }

        return DownloadedTrack(
            track = track,
            uri = saved.first,
            fileName = fileName,
            sizeBytes = saved.second,
            downloadedAtMs = System.currentTimeMillis(),
        )
    }

    /**
     * Streams a track into `out` with seamless HTTP `Range: bytes=<offset>-` resumption so
     * transient YouTube CDN resets (`ProtocolException: unexpected end of stream`) continue
     * from the exact byte offset instead of aborting or redownloading from byte 0.
     */
    private suspend fun downloadResumable(
        track: Track,
        initialStream: ResolvedStreamInfo,
        dataSaver: Boolean,
        out: java.io.OutputStream,
    ): Long {
        var stream = initialStream
        var downloaded = 0L
        var expectedTotal = -1L
        var consecutiveNoProgress = 0
        var totalRetries = 0
        val maxRetries = 6
        val buf = ByteArray(16 * 1024)

        while (true) {
            val reqBuilder = Request.Builder().url(stream.playUrl)
            if (downloaded > 0L) {
                reqBuilder.header("Range", "bytes=$downloaded-")
            }
            val beforeOffset = downloaded
            var retryErr: Throwable? = null
            try {
                httpClient.newCall(reqBuilder.build()).execute().use { resp ->
                    if (!resp.isSuccessful) {
                        throw IOException("HTTP ${resp.code}")
                    }
                    val body = resp.body ?: throw IOException("Empty stream body")
                    val bodyLen = body.contentLength()
                    val input = body.byteStream()

                    if (downloaded == 0L) {
                        if (bodyLen > 0L) expectedTotal = bodyLen
                    } else if (resp.code == 206) {
                        if (expectedTotal <= 0L) {
                            val cr = resp.header("Content-Range")
                            val parsedTotal = cr?.substringAfterLast('/')?.toLongOrNull()
                            if (parsedTotal != null && parsedTotal > 0L) {
                                expectedTotal = parsedTotal
                            } else if (bodyLen > 0L) {
                                expectedTotal = downloaded + bodyLen
                            }
                        }
                    } else if (resp.code == 200) {
                        // Upstream ignored Range header and restarted from byte 0: skip prefix safely
                        if (expectedTotal <= 0L && bodyLen > 0L) expectedTotal = bodyLen
                        var toSkip = downloaded
                        while (toSkip > 0L) {
                            val n = input.read(buf, 0, minOf(buf.size.toLong(), toSkip).toInt())
                            if (n <= 0) throw IOException("Unexpected EOF skipping resume prefix")
                            toSkip -= n
                        }
                    }

                    while (true) {
                        val read = input.read(buf)
                        if (read <= 0) break
                        out.write(buf, 0, read)
                        downloaded += read
                    }
                }
            } catch (ce: CancellationException) {
                throw ce
            } catch (io: IOException) {
                retryErr = io
                Log.w(TAG, "Download interrupted at $downloaded/$expectedTotal for ${track.id}: ${io.message}")
            }

            if (retryErr == null && downloaded > 0L && (expectedTotal <= 0L || downloaded >= expectedTotal)) {
                out.flush()
                return downloaded
            }

            if (downloaded > beforeOffset) {
                consecutiveNoProgress = 0
            } else {
                consecutiveNoProgress++
            }
            totalRetries++
            if (totalRetries > maxRetries) {
                throw retryErr ?: IOException("Incomplete download ($downloaded / $expectedTotal bytes)")
            }

            val isProxyUpstreamFail = retryErr?.message?.contains("HTTP 502") == true
            delay(if (consecutiveNoProgress >= 2 || isProxyUpstreamFail) 350L else 180L)

            if (consecutiveNoProgress >= 2 || isProxyUpstreamFail) {
                MusikNative.resetNetworkIfReady()
                val refreshed = repo.resolveStream(
                    trackId = track.id,
                    dataSaver = dataSaver,
                    bypassCache = true,
                    preferMp4 = true,
                    warmChunk0 = false,
                ).getOrNull()
                if (refreshed != null) {
                    if (downloaded > 0L && refreshed.itag != stream.itag) {
                        // Container/codec changed (e.g. M4A -> WebM): abort so outer retry recreates file cleanly
                        throw retryErr ?: IOException("Format changed on resume (${stream.itag} -> ${refreshed.itag})")
                    }
                    stream = refreshed
                    consecutiveNoProgress = 0
                }
            }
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

    private suspend fun writeToSafTree(
        treeUri: Uri,
        fileName: String,
        mime: String,
        writer: suspend (java.io.OutputStream) -> Long,
    ): Pair<String, Long> {
        val resolver = appContext.contentResolver
        val treeDocId = DocumentsContract.getTreeDocumentId(treeUri)
        val parentDocUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, treeDocId)
        val docUri = DocumentsContract.createDocument(resolver, parentDocUri, mime, fileName)
            ?: error("Cannot create file in selected folder")
        val total = try {
            resolver.openOutputStream(docUri)?.use { out ->
                writer(out)
            } ?: error("Cannot open output stream")
        } catch (err: Throwable) {
            runCatching { DocumentsContract.deleteDocument(resolver, docUri) }
            throw err
        }
        return docUri.toString() to total
    }

    private suspend fun writeToDefaultMusicDir(
        fileName: String,
        mime: String,
        writer: suspend (java.io.OutputStream) -> Long,
    ): Pair<String, Long> {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val resolver = appContext.contentResolver
            // Android 10-16 MediaStore.Audio.Media rejects `.webm` (`audio/webm`) with
            // IllegalArgumentException because MimeMap classifies `.webm` as video/webm.
            // Use MediaStore.Audio.Media (`Music/Musik`) for M4A/MP3/OGG/AAC/FLAC, and
            // seamlessly fall back to MediaStore.Downloads (`Download/Musik`) for WebM or if
            // the OEM MediaStore rejects the audio collection insert.
            val useAudioTable = !fileName.endsWith(".webm", ignoreCase = true) &&
                !mime.contains("webm", ignoreCase = true)

            val inserted = if (useAudioTable) {
                runCatching {
                    val audioValues = ContentValues().apply {
                        put(MediaStore.Audio.Media.DISPLAY_NAME, fileName)
                        put(MediaStore.Audio.Media.MIME_TYPE, mime)
                        put(MediaStore.Audio.Media.RELATIVE_PATH, "${Environment.DIRECTORY_MUSIC}/Musik")
                        put(MediaStore.Audio.Media.IS_PENDING, 1)
                    }
                    resolver.insert(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, audioValues)
                }.getOrNull()
            } else {
                null
            }

            val itemUri = inserted ?: runCatching {
                val dlValues = ContentValues().apply {
                    put(MediaStore.Downloads.DISPLAY_NAME, fileName)
                    put(MediaStore.Downloads.MIME_TYPE, mime)
                    put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/Musik")
                    put(MediaStore.Downloads.IS_PENDING, 1)
                }
                resolver.insert(
                    MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY),
                    dlValues,
                )
            }.getOrNull()

            if (itemUri != null) {
                val total = try {
                    val bytes = resolver.openOutputStream(itemUri)?.use { out ->
                        writer(out)
                    } ?: error("Cannot open MediaStore output stream")
                    val ready = ContentValues().apply {
                        put(MediaStore.MediaColumns.IS_PENDING, 0)
                    }
                    resolver.update(itemUri, ready, null, null)
                    bytes
                } catch (err: Throwable) {
                    runCatching { resolver.delete(itemUri, null, null) }
                    throw err
                }
                return itemUri.toString() to total
            }
        }

        val dir = File(
            appContext.getExternalFilesDir(Environment.DIRECTORY_MUSIC) ?: appContext.filesDir,
            "Musik",
        )
        dir.mkdirs()
        val outFile = File(dir, fileName)
        val total = try {
            outFile.outputStream().use { out ->
                writer(out)
            }
        } catch (err: Throwable) {
            runCatching { outFile.delete() }
            throw err
        }
        return Uri.fromFile(outFile).toString() to total
    }

    companion object {
        private const val TAG = "TrackDownloader"
    }
}
