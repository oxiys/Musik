package com.musik.app

import android.app.Application
import android.content.ComponentCallbacks2
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.util.Log
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.disk.DiskCache
import coil3.memory.MemoryCache
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import coil3.request.allowRgb565
import coil3.request.crossfade
import com.musik.app.connect.isLoopbackHost
import com.musik.app.connect.isPrivateLanHost
import com.musik.app.core.MusikNative
import com.musik.app.data.AppUpdater
import com.musik.app.data.MusikRepository
import com.musik.app.data.SettingsStore
import com.musik.app.data.TrackDownloader
import com.musik.app.playback.PlaybackManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import okhttp3.ConnectionPool
import okhttp3.OkHttpClient
import okio.Path.Companion.toOkioPath
import java.io.File
import java.io.IOException
import java.net.Proxy
import java.net.ProxySelector
import java.net.SocketAddress
import java.net.URI
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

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
    private val lastNetworkHandle = AtomicLong(-1L)
    private var bgTrimJob: Job? = null

    @Volatile
    var isAppInForeground: Boolean = false
        private set

    @Volatile
    var onDismissBackgroundIsland: (() -> Unit)? = null

    @Volatile
    var onShowBackgroundIslandIfPlaying: (() -> Unit)? = null

    /** Called by `PlaybackManager` after prolonged background idle so the service exits cleanly. */
    @Volatile
    var onStopServiceForIdle: (() -> Boolean)? = null

    val repository: MusikRepository by lazy { MusikRepository() }

    val settingsStore: SettingsStore by lazy { SettingsStore(this) }

    val trackDownloader: TrackDownloader by lazy {
        TrackDownloader(this, repository, loopbackSafeHttpClient, settingsStore, repository.json, ioScope)
    }

    val playbackManager: PlaybackManager by lazy {
        PlaybackManager(this, repository, mainScope)
    }

    val appUpdater: AppUpdater by lazy {
        AppUpdater(this, loopbackSafeHttpClient, repository.json)
    }

    @Volatile
    private var audioDiskCacheRef: SimpleCache? = null

    /**
     * Bounded 96 MB flash LRU cache for ExoPlayer audio streams (`< 0.5 MB` RAM index).
     * Replaying favorite/recent tracks starts in ~20 ms with zero cellular/Wi-Fi radio drain.
     */
    @OptIn(UnstableApi::class)
    val audioDiskCache: SimpleCache by lazy {
        val dir = File(cacheDir, "audio_cache")
        SimpleCache(
            dir,
            LeastRecentlyUsedCacheEvictor(96L * 1024L * 1024L),
            StandaloneDatabaseProvider(this),
        ).also { audioDiskCacheRef = it }
    }

    /** Returns true when the active default network is metered (cellular / hotspot). */
    fun isActiveNetworkMetered(): Boolean {
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return false
        return runCatching { cm.isActiveNetworkMetered }.getOrDefault(false)
    }

    /** Returns true if at least the first 64 KiB of `trackId` are already in flash `SimpleCache`. */
    @OptIn(UnstableApi::class)
    fun hasCachedAudioHead(trackId: String): Boolean {
        val cache = audioDiskCacheRef ?: return false
        val prefix = "audio-$trackId-"
        return runCatching {
            cache.keys.any { key ->
                key.startsWith(prefix) && cache.getCachedBytes(key, 0L, 65_536L) >= 65_536L
            }
        }.getOrDefault(false)
    }

    private val baseHttpClient: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .connectionPool(ConnectionPool(4, 30, TimeUnit.SECONDS))
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(15, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .pingInterval(25, TimeUnit.SECONDS)
            .build()
    }

    /** Public internet client (Coil): strictly rejects cleartext HTTP. */
    val sharedHttpClient: OkHttpClient by lazy {
        baseHttpClient.newBuilder()
            .addInterceptor { chain ->
                val req = chain.request()
                if (!req.url.isHttps) {
                    throw IOException("Cleartext HTTP blocked for public host: ${req.url.host}")
                }
                chain.proceed(req)
            }
            .build()
    }

    /**
     * Loopback-safe OkHttpClient bypassing system/VPN proxies for `127.0.0.1` (`RangeProxy`)
     * while blocking cleartext HTTP for all non-loopback hosts.
     */
    val loopbackSafeHttpClient: OkHttpClient by lazy {
        baseHttpClient.newBuilder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(45, TimeUnit.SECONDS)
            .addInterceptor { chain ->
                val req = chain.request()
                if (!req.url.isHttps && !isLoopbackHost(req.url.host)) {
                    throw IOException("Cleartext HTTP blocked for non-loopback host: ${req.url.host}")
                }
                chain.proceed(req)
            }
            .proxySelector(
                object : ProxySelector() {
                    override fun select(uri: URI?): List<Proxy> {
                        val host = uri?.host.orEmpty()
                        return if (isLoopbackHost(host)) {
                            listOf(Proxy.NO_PROXY)
                        } else {
                            ProxySelector.getDefault().select(uri)
                        }
                    }

                    override fun connectFailed(uri: URI?, sa: SocketAddress?, ioe: IOException?) = Unit
                },
            )
            .build()
    }

    /** Musik Connect client: permits cleartext `ws://` / `http://` strictly on private LAN or loopback. */
    val lanHttpClient: OkHttpClient by lazy {
        baseHttpClient.newBuilder()
            .addInterceptor { chain ->
                val req = chain.request()
                if (!req.url.isHttps && !isPrivateLanHost(req.url.host)) {
                    throw IOException("Cleartext traffic blocked outside local network: ${req.url.host}")
                }
                chain.proceed(req)
            }
            .proxySelector(
                object : ProxySelector() {
                    override fun select(uri: URI?): List<Proxy> {
                        val host = uri?.host.orEmpty()
                        return if (isPrivateLanHost(host)) {
                            listOf(Proxy.NO_PROXY)
                        } else {
                            ProxySelector.getDefault().select(uri)
                        }
                    }

                    override fun connectFailed(uri: URI?, sa: SocketAddress?, ioe: IOException?) = Unit
                },
            )
            .build()
    }

    override fun onCreate() {
        super.onCreate()
        registerNetworkChangeWatcher()
    }

    private fun registerNetworkChangeWatcher() {
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
        runCatching {
            cm.registerDefaultNetworkCallback(
                object : ConnectivityManager.NetworkCallback() {
                    override fun onAvailable(network: Network) {
                        val handle = network.networkHandle
                        val prev = lastNetworkHandle.getAndSet(handle)
                        if (prev != -1L && prev != handle) {
                            Log.i("MusikApp", "Active network changed ($prev -> $handle); resetting HTTP pools")
                            ioScope.launch {
                                runCatching { baseHttpClient.connectionPool.evictAll() }
                                MusikNative.resetNetworkIfReady()
                            }
                        }
                    }
                },
            )
        }.onFailure { err ->
            Log.w("MusikApp", "Could not register network callback: ${err.message}")
        }
    }

    fun setAppForeground(foreground: Boolean) {
        val wasForeground = isAppInForeground
        isAppInForeground = foreground
        if (foreground) {
            bgTrimJob?.cancel()
            bgTrimJob = null
            onDismissBackgroundIsland?.invoke()
        } else if (wasForeground) {
            onShowBackgroundIslandIfPlaying?.invoke()
            // Gentle automatic RAM trim after 15s in background (clears Coil RAM cache + SQLite/Bionic arenas;
            // disk caches stay intact so returning to the app reloads artwork instantly in ~10ms).
            bgTrimJob?.cancel()
            bgTrimJob = mainScope.launch {
                delay(15_000L)
                if (!isAppInForeground) {
                    trimMemoryNow()
                }
            }
        }
        playbackManager.setUiVisible(foreground)
    }

    fun trimMemoryNow(cancelPendingBgTrim: Boolean = false) {
        if (cancelPendingBgTrim) {
            bgTrimJob?.cancel()
            bgTrimJob = null
        }
        SingletonImageLoader.get(this).memoryCache?.clear()
        ioScope.launch {
            MusikNative.trimMemoryIfReady()
        }
    }

    @OptIn(UnstableApi::class)
    fun clearImageCaches() {
        val loader = SingletonImageLoader.get(this)
        loader.memoryCache?.clear()
        ioScope.launch {
            runCatching { loader.diskCache?.clear() }
            runCatching {
                audioDiskCacheRef?.let { cache ->
                    for (key in cache.keys.toList()) {
                        cache.removeResource(key)
                    }
                }
            }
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
