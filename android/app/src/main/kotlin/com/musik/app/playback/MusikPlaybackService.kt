package com.musik.app.playback

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes as PlatformAudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.Process
import android.util.Log
import androidx.annotation.OptIn
import androidx.core.app.NotificationManagerCompat
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionParameters
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.decoder.ffmpeg.FfmpegAudioRenderer
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.Renderer
import androidx.media3.exoplayer.audio.AudioRendererEventListener
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.text.TextOutput
import androidx.media3.exoplayer.video.VideoRendererEventListener
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import com.musik.app.MainActivity
import com.musik.app.MusikApplication
import java.util.concurrent.TimeUnit

/**
 * Low-RAM, battery-optimized background audio service backed by AndroidX Media3:
 * - Audio-only buffer capped at 6 MiB (`DefaultLoadControl`, up to 4 min) to burst-fetch tracks
 *   and keep the cellular modem asleep.
 * - Uses in-process ARM64 NEON FFmpeg PCM decode (hardware `COMPRESS_OFFLOAD` disabled because
 *   Pixel Tensor audioserver repeatedly invalidates offload tracks with `-32 EPIPE`).
 * - Polite custom AudioFocus: pauses other media apps on Play and respects focus loss/ducking,
 *   while NEVER silently blocking explicit user Play during VoIP calls holding LOCK focus.
 * - `ForwardingPlayer` wires notification, lockscreen & Bluetooth Next/Previous directly into
 *   `MusikApplication.playbackManager`, surviving Activity swipe-away cleanly (Option A).
 * - Triggers the Windows-style `DynamicIslandOverlay` on every background track swap and trims
 *   unused native/Coil RAM on swipe-away.
 */
class MusikPlaybackService : MediaSessionService() {

    private var mediaSession: MediaSession? = null
    private var exoPlayer: ExoPlayer? = null
    private var audioManager: AudioManager? = null
    private var focusRequest: AudioFocusRequest? = null
    private var hasAudioFocus: Boolean = false
    private var lastIslandMediaId: String? = null
    private var islandOverlay: DynamicIslandOverlay? = null

    @Volatile
    private var isShuttingDown: Boolean = false

    private val focusChangeListener = AudioManager.OnAudioFocusChangeListener { focusChange ->
        val player = mediaSession?.player ?: return@OnAudioFocusChangeListener
        when (focusChange) {
            AudioManager.AUDIOFOCUS_GAIN -> {
                hasAudioFocus = true
                player.volume = 1.0f
            }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> {
                player.volume = 0.25f
            }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT,
            AudioManager.AUDIOFOCUS_LOSS,
            -> {
                hasAudioFocus = false
                if (player.isPlaying) player.pause()
            }
        }
    }

    @OptIn(UnstableApi::class)
    override fun onCreate() {
        super.onCreate()
        audioManager = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val app = applicationContext as MusikApplication
        val overlay = DynamicIslandOverlay(this)
        islandOverlay = overlay
        app.onDismissBackgroundIsland = { overlay.dismissImmediate() }
        app.onShowBackgroundIslandIfPlaying = {
            val exo = exoPlayer
            val item = exo?.currentMediaItem
            if (exo != null && item != null && (exo.playWhenReady || exo.isPlaying)) {
                maybeShowBackgroundIsland(item, app)
            }
        }
        app.onStopServiceForIdle = { stopForBackgroundIdle() }

        val loadControl = DefaultLoadControl.Builder()
            .setBufferDurationsMs(
                /* minBufferMs = */ 30_000,
                /* maxBufferMs = */ 240_000,
                /* bufferForPlaybackMs = */ 300,
                /* bufferForPlaybackAfterRebufferMs = */ 1_500,
            )
            .setTargetBufferBytes(6 * 1024 * 1024) // 6 MiB cap; burst-fetches an entire song so cellular modem sleeps
            .setPrioritizeTimeOverSizeThresholds(false)
            .build()

        val audioAttrs = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()

        val loopbackSafeHttp = app.loopbackSafeHttpClient.newBuilder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(20, TimeUnit.SECONDS)
            .build()

        val upstreamFactory = OkHttpDataSource.Factory(loopbackSafeHttp)
            .setUserAgent("Musik/0.1.11 (Android)")

        val cacheDataSourceFactory = CacheDataSource.Factory()
            .setCache(app.audioDiskCache)
            .setUpstreamDataSourceFactory(upstreamFactory)
            .setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR)

        val dataSourceFactory = DefaultDataSource.Factory(this, cacheDataSourceFactory)

        // Pure-audio RenderersFactory with in-process ARM64 NEON FFmpeg decoder FIRST:
        // Decodes AAC, Opus, Vorbis, MP3, FLAC, and ALAC in-process (ZERO MediaCodec Binder IPC
        // to media.swcodec!), falls back to MediaCodecAudioRenderer if needed, and skips allocating
        // Video, Text, and CameraMotion renderers completely.
        val renderersFactory = object : DefaultRenderersFactory(this) {
            override fun buildAudioRenderers(
                context: Context,
                extensionRendererMode: Int,
                mediaCodecSelector: MediaCodecSelector,
                enableDecoderFallback: Boolean,
                audioSink: AudioSink,
                eventHandler: Handler,
                eventListener: AudioRendererEventListener,
                out: ArrayList<Renderer>,
            ) {
                out.add(FfmpegAudioRenderer(eventHandler, eventListener, audioSink))
                super.buildAudioRenderers(
                    context,
                    EXTENSION_RENDERER_MODE_OFF,
                    mediaCodecSelector,
                    enableDecoderFallback,
                    audioSink,
                    eventHandler,
                    eventListener,
                    out,
                )
            }

            override fun buildVideoRenderers(
                context: Context,
                extensionRendererMode: Int,
                mediaCodecSelector: MediaCodecSelector,
                enableDecoderFallback: Boolean,
                eventHandler: Handler,
                eventListener: VideoRendererEventListener,
                allowedVideoJoiningTimeMs: Long,
                out: ArrayList<Renderer>,
            ) = Unit

            override fun buildTextRenderers(
                context: Context,
                output: TextOutput,
                outputLooper: Looper,
                extensionRendererMode: Int,
                out: ArrayList<Renderer>,
            ) = Unit

            override fun buildCameraMotionRenderers(
                context: Context,
                extensionRendererMode: Int,
                out: ArrayList<Renderer>,
            ) = Unit
        }.setEnableDecoderFallback(true)

        val exo = ExoPlayer.Builder(this, renderersFactory)
            .setMediaSourceFactory(DefaultMediaSourceFactory(dataSourceFactory))
            .setLoadControl(loadControl)
            .setAudioAttributes(audioAttrs, /* handleAudioFocus = */ false)
            .setHandleAudioBecomingNoisy(true)
            // WAKE_MODE_LOCAL holds only a CPU partial wake lock during playback (zero continuous Wi-Fi lock!)
            .setWakeMode(C.WAKE_MODE_LOCAL)
            .build()
        exoPlayer = exo

        // Disable hardware COMPRESS_OFFLOAD and video tracks:
        // Pixel Tensor audioserver repeatedly invalidates (-32 EPIPE) offload HE-AAC/AAC AudioTracks
        // causing an infinite start->invalidate->recreate loop. Standard PCM decode avoids this completely.
        val offloadPrefs = TrackSelectionParameters.AudioOffloadPreferences.Builder()
            .setAudioOffloadMode(TrackSelectionParameters.AudioOffloadPreferences.AUDIO_OFFLOAD_MODE_DISABLED)
            .build()
        exo.trackSelectionParameters = exo.trackSelectionParameters
            .buildUpon()
            .setAudioOffloadPreferences(offloadPrefs)
            .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, true)
            .build()

        exo.addListener(object : Player.Listener {
            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
                if (isShuttingDown) return
                if (playWhenReady) {
                    requestPoliteAudioFocus()
                }
                islandOverlay?.setPlaying(isActivelyPlaying())
            }

            override fun onIsPlayingChanged(isPlaying: Boolean) {
                if (isShuttingDown) return
                islandOverlay?.setPlaying(isActivelyPlaying())
            }

            override fun onPlaybackStateChanged(playbackState: Int) {
                if (isShuttingDown) return
                islandOverlay?.setPlaying(isActivelyPlaying())
            }

            override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
                if (isShuttingDown) return
                val id = mediaItem?.mediaId ?: return
                if (id != lastIslandMediaId) {
                    lastIslandMediaId = id
                    maybeShowBackgroundIsland(mediaItem, app)
                }
            }
        })

        // Wrap ExoPlayer so Notification, Lockscreen & Bluetooth Next/Previous drive our real queue
        val sessionPlayer = MusikSessionPlayer(exo, app.playbackManager)

        val openAppIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        mediaSession = MediaSession.Builder(this, sessionPlayer)
            .setSessionActivity(openAppIntent)
            .build()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (isShuttingDown) {
            stopSelfResult(startId)
            return START_NOT_STICKY
        }
        super.onStartCommand(intent, flags, startId)
        // Never restart automatically if the user swipes Musik away from Recents
        return START_NOT_STICKY
    }

    private fun requestPoliteAudioFocus() {
        val am = audioManager ?: return
        val req = focusRequest ?: AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(
                PlatformAudioAttributes.Builder()
                    .setUsage(PlatformAudioAttributes.USAGE_MEDIA)
                    .setContentType(PlatformAudioAttributes.CONTENT_TYPE_MUSIC)
                    .build(),
            )
            .setAcceptsDelayedFocusGain(false)
            .setOnAudioFocusChangeListener(focusChangeListener)
            .build()
            .also { focusRequest = it }

        val res = am.requestAudioFocus(req)
        hasAudioFocus = res == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        if (!hasAudioFocus) {
            Log.i(TAG, "AudioFocus request returned $res (likely active VoIP call); allowing explicit playback")
        }
    }

    private fun abandonAudioFocus() {
        val am = audioManager ?: return
        val req = focusRequest ?: return
        if (hasAudioFocus) {
            am.abandonAudioFocusRequest(req)
            hasAudioFocus = false
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? =
        if (isShuttingDown) null else mediaSession

    override fun onTaskRemoved(rootIntent: Intent?) {
        Log.i(TAG, "onTaskRemoved: tearing down playback, notification, and Musik process")
        isShuttingDown = true

        val app = applicationContext as? MusikApplication
        app?.onShowBackgroundIslandIfPlaying = null
        app?.onStopServiceForIdle = null
        app?.setAppForeground(false)
        app?.onDismissBackgroundIsland = null

        islandOverlay?.dismissImmediate()
        islandOverlay = null
        abandonAudioFocus()

        exoPlayer?.let { exo ->
            runCatching {
                exo.playWhenReady = false
                exo.pause()
                exo.stop()
                exo.clearMediaItems()
            }
        }

        mediaSession?.let { session ->
            runCatching { removeSession(session) }
            runCatching { session.release() }
        }
        mediaSession = null

        exoPlayer?.let { exo ->
            runCatching { exo.release() }
        }
        exoPlayer = null

        app?.playbackManager?.shutdownForTaskRemoval()

        runCatching { stopForeground(STOP_FOREGROUND_REMOVE) }
        runCatching { NotificationManagerCompat.from(this).cancelAll() }
        stopSelf()

        // Allow Binder/ActivityManager calls (removeSession + cancelAll + stopForeground + stopSelf)
        // to flush cleanly before killing the PID so zero audio, notification, or process remains.
        Handler(Looper.getMainLooper()).postDelayed(
            { Process.killProcess(Process.myPid()) },
            150L,
        )
    }

    private fun isActivelyPlaying(): Boolean {
        val exo = exoPlayer ?: return false
        return exo.isPlaying || (exo.playWhenReady && exo.playbackState == Player.STATE_BUFFERING)
    }

    private fun maybeShowBackgroundIsland(mediaItem: MediaItem?, app: MusikApplication) {
        if (isShuttingDown || app.isAppInForeground) return
        if (!app.settingsStore.state.value.dynamicIslandEnabled) return
        val item = mediaItem ?: return
        val pm = getSystemService(Context.POWER_SERVICE) as? PowerManager
        if (pm?.isInteractive == false) return
        val md = item.mediaMetadata
        islandOverlay?.showTrackSwap(
            title = md.title?.toString().orEmpty(),
            artist = md.artist?.toString().orEmpty(),
            artworkUrl = md.artworkUri?.toString(),
            isPlaying = isActivelyPlaying(),
        )
    }

    /**
     * Cleanly stops this service when Musik has been paused/idle in the background so Android can
     * immediately demote the app process to CACHED and freeze it (0 background hours overnight).
     * Unlike `onTaskRemoved()`, the process stays warm in memory and seamlessly rebinds on resume.
     */
    private fun stopForBackgroundIdle(): Boolean {
        if (isShuttingDown || isActivelyPlaying()) return false
        Log.i(TAG, "Background idle timeout: stopping MusikPlaybackService so Android can freeze process")
        islandOverlay?.dismissImmediate()
        abandonAudioFocus()
        exoPlayer?.let { exo ->
            runCatching {
                exo.playWhenReady = false
                exo.pause()
                exo.stop()
                exo.clearMediaItems()
            }
        }
        runCatching { stopForeground(STOP_FOREGROUND_REMOVE) }
        runCatching { NotificationManagerCompat.from(this).cancelAll() }
        stopSelf()
        return true
    }

    override fun onDestroy() {
        isShuttingDown = true
        val app = applicationContext as? MusikApplication
        app?.onDismissBackgroundIsland = null
        app?.onShowBackgroundIslandIfPlaying = null
        app?.onStopServiceForIdle = null
        islandOverlay?.dismissImmediate()
        islandOverlay = null
        abandonAudioFocus()
        mediaSession?.let { session ->
            runCatching { removeSession(session) }
            runCatching { session.release() }
        }
        mediaSession = null
        exoPlayer?.let { exo ->
            runCatching { exo.release() }
        }
        exoPlayer = null
        runCatching { stopForeground(STOP_FOREGROUND_REMOVE) }
        runCatching { NotificationManagerCompat.from(this).cancelAll() }
        super.onDestroy()
    }

    /**
     * Bridges MediaSession transport controls (Notification, Lockscreen, Bluetooth headsets)
     * directly to `PlaybackManager` so Next/Previous always navigate the real Musik queue.
     */
    @OptIn(UnstableApi::class)
    private class MusikSessionPlayer(
        player: Player,
        private val playback: PlaybackManager,
    ) : ForwardingPlayer(player) {

        override fun getAvailableCommands(): Player.Commands =
            super.getAvailableCommands()
                .buildUpon()
                .addAll(
                    COMMAND_SEEK_TO_NEXT,
                    COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                    COMMAND_SEEK_TO_PREVIOUS,
                    COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
                )
                .build()

        override fun isCommandAvailable(command: Int): Boolean =
            when (command) {
                COMMAND_SEEK_TO_NEXT,
                COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                COMMAND_SEEK_TO_PREVIOUS,
                COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
                -> true
                else -> super.isCommandAvailable(command)
            }

        override fun hasNextMediaItem(): Boolean = playback.hasNext()
        override fun hasPreviousMediaItem(): Boolean = playback.hasPrevious()

        override fun seekToNext() {
            playback.next()
        }

        override fun seekToNextMediaItem() {
            playback.next()
        }

        override fun seekToPrevious() {
            playback.previous()
        }

        override fun seekToPreviousMediaItem() {
            playback.previous()
        }
    }

    companion object {
        private const val TAG = "MusikPlaybackService"
    }
}
