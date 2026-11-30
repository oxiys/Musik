package com.musik.app.playback

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes as PlatformAudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.util.Log
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionParameters
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import com.musik.app.MainActivity
import com.musik.app.MusikApplication

/**
 * Low-RAM, battery-optimized background audio service backed by AndroidX Media3:
 * - Audio-only buffer strictly capped at 4 MiB (`DefaultLoadControl`) so playback never bloats RAM.
 * - Smart hardware DSP `AudioOffloadPreferences`: enabled during normal playback for low battery
 *   drain, and automatically bypassed (`PCM`) while in a VoIP/phone call (`MODE_IN_COMMUNICATION`)
 *   so AudioFlinger mixes audio cleanly without stalling.
 * - Polite custom AudioFocus: pauses other media apps on Play and respects focus loss/ducking from
 *   other music apps, while NEVER silently blocking explicit user playback if a VoIP app holds LOCK focus.
 * - Triggers the Windows-style Dynamic Island overlay on background track swaps (auto-disappears).
 */
class MusikPlaybackService : MediaSessionService() {

    private var mediaSession: MediaSession? = null
    private var audioManager: AudioManager? = null
    private var focusRequest: AudioFocusRequest? = null
    private var hasAudioFocus: Boolean = false
    private var offloadCurrentlyEnabled: Boolean = true
    private var lastIslandMediaId: String? = null
    private var islandOverlay: DynamicIslandOverlay? = null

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
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                hasAudioFocus = false
                if (player.isPlaying) player.pause()
            }
            AudioManager.AUDIOFOCUS_LOSS -> {
                hasAudioFocus = false
                if (player.isPlaying) player.pause()
            }
        }
    }

    @OptIn(UnstableApi::class)
    override fun onCreate() {
        super.onCreate()
        audioManager = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        islandOverlay = DynamicIslandOverlay(this)

        val loadControl = DefaultLoadControl.Builder()
            .setBufferDurationsMs(
                /* minBufferMs = */ 15_000,
                /* maxBufferMs = */ 30_000,
                /* bufferForPlaybackMs = */ 1_200,
                /* bufferForPlaybackAfterRebufferMs = */ 2_500,
            )
            .setTargetBufferBytes(4 * 1024 * 1024) // Strict 4 MiB audio buffer cap (~3 min Opus)
            .setPrioritizeTimeOverSizeThresholds(false)
            .build()

        val audioAttrs = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()

        // Manage AudioFocus politely ourselves so active VoIP calls (LOCK focus) never silently
        // refuse explicit user Play taps while normal music-app handoffs still work cleanly.
        val player = ExoPlayer.Builder(this)
            .setLoadControl(loadControl)
            .setAudioAttributes(audioAttrs, /* handleAudioFocus = */ false)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()

        applyTrackParams(player, allowOffload = !isVoiceCallActive())

        player.addListener(object : Player.Listener {
            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
                if (playWhenReady) {
                    applyTrackParams(player, allowOffload = !isVoiceCallActive())
                    requestPoliteAudioFocus()
                }
            }

            override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
                val id = mediaItem?.mediaId ?: return
                applyTrackParams(player, allowOffload = !isVoiceCallActive())
                if (id != lastIslandMediaId) {
                    lastIslandMediaId = id
                    val app = applicationContext as? MusikApplication
                    if (app?.isAppInForeground == false) {
                        val md = mediaItem.mediaMetadata
                        islandOverlay?.showTrackSwap(
                            title = md.title?.toString().orEmpty(),
                            artist = md.artist?.toString().orEmpty(),
                            artworkUrl = md.artworkUri?.toString(),
                        )
                    }
                }
            }
        })

        val openAppIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        mediaSession = MediaSession.Builder(this, player)
            .setSessionActivity(openAppIntent)
            .build()
    }

    private fun isVoiceCallActive(): Boolean {
        val mode = audioManager?.mode ?: AudioManager.MODE_NORMAL
        return mode == AudioManager.MODE_IN_COMMUNICATION ||
            mode == AudioManager.MODE_IN_CALL ||
            mode == AudioManager.MODE_RINGTONE
    }

    @OptIn(UnstableApi::class)
    private fun applyTrackParams(player: ExoPlayer, allowOffload: Boolean) {
        if (offloadCurrentlyEnabled == allowOffload &&
            player.trackSelectionParameters.disabledTrackTypes.contains(C.TRACK_TYPE_VIDEO)
        ) {
            return
        }
        offloadCurrentlyEnabled = allowOffload
        val offloadMode = if (allowOffload) {
            TrackSelectionParameters.AudioOffloadPreferences.AUDIO_OFFLOAD_MODE_ENABLED
        } else {
            TrackSelectionParameters.AudioOffloadPreferences.AUDIO_OFFLOAD_MODE_DISABLED
        }
        val offloadPrefs = TrackSelectionParameters.AudioOffloadPreferences.Builder()
            .setAudioOffloadMode(offloadMode)
            .setIsGaplessSupportRequired(false)
            .setIsSpeedChangeSupportRequired(false)
            .build()
        player.trackSelectionParameters = player.trackSelectionParameters
            .buildUpon()
            .setAudioOffloadPreferences(offloadPrefs)
            .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, true)
            .build()
        Log.i(TAG, "AudioOffload enabled=$allowOffload (callMode=${audioManager?.mode})")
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
        mediaSession

    override fun onTaskRemoved(rootIntent: Intent?) {
        val player = mediaSession?.player
        if (player == null || !player.playWhenReady || player.mediaItemCount == 0) {
            stopSelf()
        }
    }

    override fun onDestroy() {
        islandOverlay?.dismissImmediate()
        islandOverlay = null
        abandonAudioFocus()
        mediaSession?.run {
            player.release()
            release()
        }
        mediaSession = null
        super.onDestroy()
    }

    companion object {
        private const val TAG = "MusikPlaybackService"
    }
}
