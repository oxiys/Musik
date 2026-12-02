package com.musik.app

import android.app.Application
import android.content.ComponentCallbacks2
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.disk.DiskCache
import coil3.memory.MemoryCache
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import coil3.request.allowRgb565
import coil3.request.crossfade
import com.musik.app.core.MusikNative
import com.musik.app.data.MusikRepository
import com.musik.app.data.SettingsStore
import com.musik.app.data.TrackDownloader
import com.musik.app.playback.PlaybackManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import okhttp3.ConnectionPool
import okhttp3.OkHttpClient
import okio.Path.Companion.toOkioPath
import java.io.File
import java.util.concurrent.TimeUnit

/**
 * Memory-disciplined Application singleton targeting 50–100 MB RAM and minimal battery drain:
 * - Owns the shared `MusikRepository` & `PlaybackManager` so the playback queue, auto-advance,
 *   headphone/notification Next/Prev, and background Dynamic Island survive Activity swipe-away!
 * - One shared OkHttpClient (4 idle sockets, 30s keep-alive) reused by Coil and Musik Connect.
 * - Coil ImageLoader strictly capped at 8 MB RAM (RGB_565 thumbnails) + 80 MB disk cache.
 * - Automatic memory trim (Coil + SQLite shrink_memory + Bionic M_PURGE) on background / swipe-away.
 */
class MusikApplication : Application(), SingletonImageLoader.Factory {

    private val ioScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val mainScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    @Volatile
    var isAppInForeground: Boolean = false
        private set

    @Volatile
    var onDismissBackgroundIsland: (() -> Unit)? = null

    @Volatile
    var onShowBackgroundIslandIfPlaying: (() -> Unit)? = null

    val repository: MusikRepository by lazy { MusikRepository() }

    val settingsStore: SettingsStore by lazy { SettingsStore(this) }

    val trackDownloader: TrackDownloader by lazy {
        TrackDownloader(this, repository, sharedHttpClient, settingsStore, repository.json)
    }

    val playbackManager: PlaybackManager by lazy {
        PlaybackManager(this, repository, mainScope)
    }

    val sharedHttpClient: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .connectionPool(ConnectionPool(4, 30, TimeUnit.SECONDS))
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(15, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .pingInterval(25, TimeUnit.SECONDS)
            .build()
    }

    fun setAppForeground(foreground: Boolean) {
        val wasForeground = isAppInForeground
        isAppInForeground = foreground
        if (foreground) {
            onDismissBackgroundIsland?.invoke()
        } else if (wasForeground) {
            onShowBackgroundIslandIfPlaying?.invoke()
        }
        playbackManager.setUiVisible(foreground)
    }

    fun trimMemoryNow() {
        SingletonImageLoader.get(this).memoryCache?.clear()
        ioScope.launch {
            MusikNative.trimMemoryIfReady()
        }
    }

    fun clearImageCaches() {
        val loader = SingletonImageLoader.get(this)
        loader.memoryCache?.clear()
        ioScope.launch {
            runCatching { loader.diskCache?.clear() }
            repository.clearStreamCache()
            MusikNative.trimMemoryIfReady()
        }
    }

    override fun newImageLoader(context: PlatformContext): ImageLoader {
        val cacheDir = File(cacheDir, "artwork")
        return ImageLoader.Builder(context)
            .components {
                add(OkHttpNetworkFetcherFactory(callFactory = { sharedHttpClient }))
            }
            .memoryCache {
                MemoryCache.Builder()
                    .maxSizeBytes(8L * 1024L * 1024L) // Strict 8 MB decoded bitmap cap
                    .build()
            }
            .diskCache {
                DiskCache.Builder()
                    .directory(cacheDir.toOkioPath())
                    .maxSizeBytes(80L * 1024L * 1024L) // 80 MB compressed artwork cache
                    .build()
            }
            .allowRgb565(true) // Halves RAM for opaque album thumbnails
            .crossfade(160)
            .build()
    }

    @Suppress("DEPRECATION")
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level >= ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN) {
            trimMemoryNow()
        }
    }

    override fun onLowMemory() {
        super.onLowMemory()
        trimMemoryNow()
    }
}
