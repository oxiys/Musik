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
 * - One shared OkHttpClient (4 idle sockets, 30s keep-alive) reused by Coil and Musik Connect.
 * - Coil ImageLoader strictly capped at 8 MB RAM (RGB_565 thumbnails) + 80 MB disk cache.
 * - Automatic memory trim when UI moves to background (`TRIM_MEMORY_UI_HIDDEN`).
 */
class MusikApplication : Application(), SingletonImageLoader.Factory {

    private val appScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    @Volatile
    var isAppInForeground: Boolean = false

    val sharedHttpClient: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .connectionPool(ConnectionPool(4, 30, TimeUnit.SECONDS))
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(15, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .pingInterval(25, TimeUnit.SECONDS)
            .build()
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
            SingletonImageLoader.get(this).memoryCache?.clear()
            appScope.launch {
                MusikNative.trimMemoryIfReady()
            }
        }
    }

    override fun onLowMemory() {
        super.onLowMemory()
        SingletonImageLoader.get(this).memoryCache?.clear()
        appScope.launch {
            MusikNative.trimMemoryIfReady()
        }
    }
}
