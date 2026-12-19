package com.musik.app.playback

import android.content.ComponentName
import android.content.Context
import android.net.Uri
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import com.musik.app.MusikApplication
import com.musik.app.R
import com.musik.app.core.MusikNative
import com.musik.app.data.LyricsModel
import com.musik.app.data.MusikRepository
import com.musik.app.data.RepeatMode
import com.musik.app.data.Track
import com.musik.app.data.findActiveLyricLine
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
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

data class LocalPlaybackState(
    val currentTrack: Track? = null,
    val trackSwapSeq: Long = 0L,
    val queue: List<Track> = emptyList(),
    val currentIndex: Int = -1,
    val isPlaying: Boolean = false,
    val isLoading: Boolean = false,
    val posMs: Long = 0L,
    val durMs: Long = 0L,
    val shuffle: Boolean = false,
    val repeat: RepeatMode = RepeatMode.OFF,
    val codecBadge: String = "",
    val lyrics: LyricsModel = LyricsModel(),
    val lyricsLoading: Boolean = false,
    val activeLyricIndex: Int = -1,
    val lyricsOffsetMs: Int = 0,
    val error: String? = null,
)

/**
 * Application-scoped playback coordinator backed by Media3 `MusikPlaybackService` + Rust shared core:
 * - Survives Activity swipe-away so queue auto-advance, headphone/notification Next/Prev, and the
 *   background Dynamic Island keep working reliably while audio is playing (Option A).
 * - Zero background polling: runs the 250ms UI progress/lyrics loop ONLY while the UI is visible
 *   AND playing; when backgrounded/screen-off, switches to a single one-shot timer for listen
 *   history logging & 20s-before-EOF stream prefetch (zero periodic CPU wakeups!).
 */
class PlaybackManager(
    private val context: Context,
    private val repo: MusikRepository,
    private val scope: CoroutineScope,
) {
    private val _state = MutableStateFlow(LocalPlaybackState())
    val state: StateFlow<LocalPlaybackState> = _state.asStateFlow()

    // Decoupled playback clock flow so progress bars tick without recomposing MainActivity / screens!
    private val _positionMs = MutableStateFlow(0L)
    val positionMs: StateFlow<Long> = _positionMs.asStateFlow()

    private val _historyRevision = MutableStateFlow(0L)
    val historyRevision: StateFlow<Long> = _historyRevision.asStateFlow()

    private var controllerFuture: ListenableFuture<MediaController>? = null
    private var controller: MediaController? = null
    private var pendingPlayback: Pair<MediaItem, Long>? = null
    private var playJob: Job? = null
    private var auxFallbackJob: Job? = null
    private var radioJob: Job? = null
    private var lyricsJob: Job? = null
    private var pollJob: Job? = null
    private var bgHistoryJob: Job? = null
    private var bgChunkWarmJob: Job? = null
    private var bgIdleDetachJob: Job? = null
    private var sleepTimerJob: Job? = null
    private var pendingAuxTrack: Pair<Track, Boolean>? = null
    private var warmedChunkTrackId: String? = null
    private var loggedHistoryTrackId: String? = null
    private var retriedErrorTrackId: String? = null
    private var listenedAccumMs: Long = 0L
    private var lastObservedPosMs: Long = 0L
    private var originalQueue: List<Track> = emptyList()
    private val app: MusikApplication? = context.applicationContext as? MusikApplication
    private var dataSaver: Boolean = app?.settingsStore?.state?.value?.dataSaver ?: false
    private var audioOnlyRadio: Boolean = app?.settingsStore?.state?.value?.audioOnlyRadio ?: true

    @Volatile
    private var uiVisible: Boolean = true

    @Volatile
    private var fastPositionTick: Boolean = false

    fun setFastPositionTick(fast: Boolean) {
        fastPositionTick = fast
    }

    private val playerListener = object : Player.Listener {
        override fun onIsPlayingChanged(isPlaying: Boolean) {
            _state.update { it.copy(isPlaying = isPlaying) }
            if (isPlaying) {
                cancelBackgroundIdleDetach()
                if (uiVisible) {
                    cancelBackgroundTimers()
                    startPositionPolling()
                } else {
                    stopPositionPolling()
                    scheduleBackgroundTimers()
                }
            } else {
                stopPositionPolling()
                cancelBackgroundTimers()
                if (!uiVisible && controller?.playWhenReady != true && playJob?.isActive != true) {
                    scheduleBackgroundIdleDetach()
                }
            }
        }

        override fun onPlaybackStateChanged(playbackState: Int) {
            val loading = playbackState == Player.STATE_BUFFERING && (controller?.playWhenReady == true)
            _state.update { it.copy(isLoading = loading) }
            if (playbackState == Player.STATE_READY) {
                val dur = controller?.duration?.takeIf { it > 0L }
                if (dur != null) {
                    _state.update { it.copy(durMs = dur) }
                }
                _state.value.currentTrack?.id?.let { flushAuxiliaryFetchesFor(it) }
                if (!uiVisible && controller?.isPlaying == true) {
                    scheduleBackgroundTimers()
                }
            } else if (playbackState == Player.STATE_ENDED) {
                onTrackEnded()
            }
        }

        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            if (playWhenReady) {
                cancelBackgroundIdleDetach()
            } else {
                _state.update { it.copy(isLoading = false) }
                if (!uiVisible && controller?.isPlaying != true && playJob?.isActive != true) {
                    scheduleBackgroundIdleDetach()
                }
            }
        }

        override fun onPlayerError(error: PlaybackException) {
            val rootCause = generateSequence<Throwable>(error.cause) { it.cause }.lastOrNull()
            val detail = rootCause?.let { "${it.javaClass.simpleName}: ${it.message}" } ?: error.errorCodeName
            Log.e(TAG, "ExoPlayer error (${error.errorCodeName}): ${error.message} [$detail]", error)
            val cur = _state.value.currentTrack
            if (cur != null && retriedErrorTrackId != cur.id) {
                retriedErrorTrackId = cur.id
                val resumeMs = _positionMs.value.takeIf { it > 1000L } ?: 0L
                playTrackInternal(cur, startPosMs = resumeMs, bypassCache = true)
            } else {
                val msg = buildString {
                    append(error.localizedMessage ?: context.getString(R.string.stream_load_error))
                    val causeMsg = rootCause?.message?.takeIf { it.isNotBlank() && it != error.localizedMessage }
                    if (causeMsg != null) {
                        append(" (")
                        append(causeMsg.take(64))
                        append(")")
                    }
                }
                _state.update {
                    it.copy(
                        isLoading = false,
                        isPlaying = false,
                        error = context.getString(R.string.playback_error, msg),
                    )
                }
                if (!uiVisible) {
                    scheduleBackgroundIdleDetach()
                }
            }
        }
    }

    fun setUiVisible(visible: Boolean) {
        uiVisible = visible
        if (visible) {
            cancelBackgroundIdleDetach()
            cancelBackgroundTimers()
            // Re-attach MediaController immediately on foreground resume so ExoPlayer is already
            // hot before the user taps any track (0 ms added latency for cached/streamed songs).
            attach()
            val mc = controller
            if (mc != null) {
                val pos = mc.currentPosition.coerceAtLeast(0L)
                val dur = mc.duration.takeIf { it > 0L } ?: _state.value.durMs
                lastObservedPosMs = pos
                _positionMs.value = pos
                _state.update { st ->
                    val activeLine = if (st.lyrics.isSynced) {
                        findActiveLyricLine(st.lyrics.lines, pos, st.lyricsOffsetMs)
                    } else -1
                    st.copy(
                        isPlaying = mc.isPlaying,
                        posMs = pos,
                        durMs = dur,
                        activeLyricIndex = activeLine,
                    )
                }
                if (mc.isPlaying) {
                    startPositionPolling()
                }
            }
            val cur = _state.value.currentTrack
            val lyr = _state.value.lyrics
            if (cur != null && !lyr.isSynced && !lyr.isPlain && lyricsJob?.isActive != true) {
                fetchLyricsAsync(cur)
            }
        } else {
            stopPositionPolling()
            val mc = controller
            if (mc?.isPlaying == true || mc?.playWhenReady == true || playJob?.isActive == true) {
                cancelBackgroundIdleDetach()
                if (mc?.isPlaying == true) {
                    scheduleBackgroundTimers()
                }
            } else {
                scheduleBackgroundIdleDetach()
            }
        }
    }

    fun attach() {
        if (controllerFuture != null) return
        // Bind-only via SessionToken (no raw startService() here!): Media3 automatically promotes
        // to a started foreground service when playback begins, and releasing the controller on
        // idle lets Android immediately demote Musik to CACHED / App Freezer.
        val token = SessionToken(context, ComponentName(context, MusikPlaybackService::class.java))
        val future = MediaController.Builder(context, token).buildAsync()
        controllerFuture = future
        future.addListener(
            {
                runCatching { future.get() }.onSuccess { mc ->
                    controller = mc
                    mc.addListener(playerListener)
                    pendingPlayback?.let { (item, posMs) ->
                        pendingPlayback = null
                        mc.setMediaItem(item, posMs)
                        mc.prepare()
                        mc.play()
                    } ?: run {
                        if (mc.isPlaying) {
                            _state.update { it.copy(isPlaying = true) }
                            if (uiVisible) startPositionPolling() else scheduleBackgroundTimers()
                        }
                    }
                }.onFailure { err ->
                    Log.e(TAG, "Failed to attach MediaController", err)
                }
            },
            ContextCompat.getMainExecutor(context),
        )
    }

    fun clearError() {
        _state.update { it.copy(error = null) }
    }

    fun hasNext(): Boolean {
        val st = _state.value
        if (st.queue.isEmpty()) return false
        return (st.currentIndex + 1 in st.queue.indices) || st.repeat == RepeatMode.ALL
    }

    fun hasPrevious(): Boolean = _state.value.currentTrack != null

    fun setDataSaver(enabled: Boolean) {
        dataSaver = enabled
        app?.settingsStore?.setDataSaver(enabled)
    }

    fun setAudioOnlyRadio(enabled: Boolean) {
        audioOnlyRadio = enabled
        app?.settingsStore?.setAudioOnlyRadio(enabled)
    }

    fun setSleepTimer(minutes: Int) {
        sleepTimerJob?.cancel()
        sleepTimerJob = null
        app?.settingsStore?.setSleepTimerMinutes(minutes)
        if (minutes > 0) {
            sleepTimerJob = scope.launch {
                delay(minutes.toLong() * 60_000L)
                pause()
                app?.settingsStore?.setSleepTimerMinutes(0)
            }
        }
    }

    fun playTracks(tracks: List<Track>, startIndex: Int = 0, shuffle: Boolean = false) {
        if (tracks.isEmpty()) return
        radioJob?.cancel()
        val safeIdx = startIndex.coerceIn(0, tracks.lastIndex)
        originalQueue = tracks
        val activeQueue = if (shuffle) {
            val head = tracks[safeIdx]
            val rest = tracks.filterIndexed { i, _ -> i != safeIdx }.shuffled()
            listOf(head) + rest
        } else {
            tracks
        }
        val activeIdx = if (shuffle) 0 else safeIdx
        _state.update {
            it.copy(
                queue = activeQueue,
                currentIndex = activeIdx,
                shuffle = shuffle,
                error = null,
            )
        }
        playTrackInternal(activeQueue[activeIdx])
    }

    fun playSingleWithRadio(track: Track, startPosMs: Long = 0L) {
        originalQueue = listOf(track)
        _state.update {
            it.copy(
                queue = listOf(track),
                currentIndex = 0,
                shuffle = false,
                error = null,
            )
        }
        playTrackInternal(track, startPosMs = startPosMs, fetchRadio = true)
    }

    fun playQueueIndex(index: Int) {
        val q = _state.value.queue
        if (index !in q.indices) return
        _state.update { it.copy(currentIndex = index, error = null) }
        playTrackInternal(q[index])
    }

    fun enqueueNext(track: Track) {
        val st = _state.value
        if (st.queue.isEmpty()) {
            playTracks(listOf(track), startIndex = 0)
            return
        }
        _state.update { cur ->
            val insertAt = (cur.currentIndex + 1).coerceIn(0, cur.queue.size)
            val updated = cur.queue.toMutableList().apply { add(insertAt, track) }
            cur.copy(queue = updated)
        }
    }

    fun enqueueLast(track: Track) {
        val st = _state.value
        if (st.queue.isEmpty()) {
            playTracks(listOf(track), startIndex = 0)
            return
        }
        _state.update { cur ->
            cur.copy(queue = cur.queue + track)
        }
    }

    fun removeQueueItem(index: Int) {
        _state.update { st ->
            if (index !in st.queue.indices || index == st.currentIndex) return@update st
            val updated = st.queue.toMutableList().apply { removeAt(index) }
            val newIdx = if (index < st.currentIndex) st.currentIndex - 1 else st.currentIndex
            st.copy(queue = updated, currentIndex = newIdx)
        }
    }

    fun togglePlayPause() {
        val mc = controller ?: run {
            val cur = _state.value.currentTrack
            if (cur != null) {
                playTrackInternal(cur, startPosMs = _positionMs.value)
            } else {
                attach()
            }
            return
        }
        if (mc.isPlaying) {
            mc.pause()
        } else {
            if (mc.playbackState == Player.STATE_IDLE && _state.value.currentTrack != null) {
                playTrackInternal(_state.value.currentTrack!!, startPosMs = _positionMs.value)
            } else {
                mc.play()
            }
        }
    }

    fun pause() {
        controller?.pause()
    }

    /** Called when the user swipes Musik away from Recents: stops all coroutines & resets state. */
    fun shutdownForTaskRemoval() {
        uiVisible = false
        cancelBackgroundIdleDetach()
        stopPositionPolling()
        cancelBackgroundTimers()
        playJob?.cancel()
        auxFallbackJob?.cancel()
        pendingAuxTrack = null
        radioJob?.cancel()
        lyricsJob?.cancel()
        pendingPlayback = null
        controller?.removeListener(playerListener)
        controllerFuture?.let { MediaController.releaseFuture(it) }
        controllerFuture = null
        controller = null
        _positionMs.value = 0L
        _state.value = LocalPlaybackState()
    }

    fun seekTo(ms: Long) {
        val clamped = ms.coerceAtLeast(0L)
        controller?.seekTo(clamped)
        lastObservedPosMs = clamped
        _positionMs.value = clamped
        _state.update { st ->
            val idx = if (st.lyrics.isSynced) {
                findActiveLyricLine(st.lyrics.lines, clamped, st.lyricsOffsetMs)
            } else -1
            if (idx != st.activeLyricIndex) st.copy(activeLyricIndex = idx) else st
        }
        if (!uiVisible && controller?.isPlaying == true) {
            scheduleBackgroundTimers()
        }
    }

    fun next() {
        val st = _state.value
        if (st.queue.isEmpty()) return
        val nextIdx = st.currentIndex + 1
        if (nextIdx in st.queue.indices) {
            playQueueIndex(nextIdx)
        } else if (st.repeat == RepeatMode.ALL) {
            playQueueIndex(0)
        }
    }

    fun previous() {
        val st = _state.value
        val curPos = controller?.currentPosition?.coerceAtLeast(0L) ?: _positionMs.value
        if (curPos > 3_000L) {
            seekTo(0L)
            return
        }
        val prevIdx = st.currentIndex - 1
        if (prevIdx in st.queue.indices) {
            playQueueIndex(prevIdx)
        } else if (st.repeat == RepeatMode.ALL && st.queue.isNotEmpty()) {
            playQueueIndex(st.queue.lastIndex)
        } else {
            seekTo(0L)
        }
    }

    fun toggleShuffle() {
        _state.update { st ->
            val nextShuffle = !st.shuffle
            val cur = st.currentTrack
            if (cur == null || st.queue.size <= 1) {
                return@update st.copy(shuffle = nextShuffle)
            }
            if (nextShuffle) {
                if (originalQueue.isEmpty()) originalQueue = st.queue
                val rest = st.queue.filterIndexed { i, _ -> i != st.currentIndex }.shuffled()
                st.copy(queue = listOf(cur) + rest, currentIndex = 0, shuffle = true)
            } else {
                val restored = originalQueue.ifEmpty { st.queue }
                val idx = restored.indexOfFirst { it.id == cur.id }.coerceAtLeast(0)
                st.copy(queue = restored, currentIndex = idx, shuffle = false)
            }
        }
    }

    fun cycleRepeat() {
        _state.update { it.copy(repeat = it.repeat.next()) }
    }

    fun adjustLyricsOffset(deltaMs: Int) {
        _state.update { st ->
            val next = (st.lyricsOffsetMs + deltaMs).coerceIn(-10_000, 10_000)
            app?.settingsStore?.setLyricsOffsetMs(next)
            val line = if (st.lyrics.isSynced) {
                findActiveLyricLine(st.lyrics.lines, _positionMs.value, next)
            } else -1
            st.copy(lyricsOffsetMs = next, activeLyricIndex = line)
        }
    }

    private fun onTrackEnded() {
        val st = _state.value
        when {
            st.repeat == RepeatMode.ONE && st.currentTrack != null -> {
                seekTo(0L)
                controller?.play()
            }
            st.currentIndex + 1 in st.queue.indices -> {
                playQueueIndex(st.currentIndex + 1)
            }
            st.repeat == RepeatMode.ALL && st.queue.isNotEmpty() -> {
                playQueueIndex(0)
            }
            else -> {
                _state.update { it.copy(isPlaying = false, isLoading = false) }
                if (!uiVisible) {
                    scheduleBackgroundIdleDetach()
                }
            }
        }
    }

    private fun playTrackInternal(
        track: Track,
        startPosMs: Long = 0L,
        bypassCache: Boolean = false,
        fetchRadio: Boolean = false,
    ) {
        cancelBackgroundIdleDetach()
        attach()
        val isTrackSwap = _state.value.currentTrack?.id != track.id
        playJob?.cancel()
        auxFallbackJob?.cancel()
        if (isTrackSwap) {
            radioJob?.cancel()
            lyricsJob?.cancel()
            // Immediately stop previous stream reads so 100% of network & Tokio goes to the new track
            controller?.stop()
        }
        cancelBackgroundTimers()
        warmedChunkTrackId = null
        loggedHistoryTrackId = null
        if (!bypassCache) retriedErrorTrackId = null
        listenedAccumMs = 0L
        lastObservedPosMs = startPosMs
        _positionMs.value = startPosMs

        // Only trigger in-app Compose Dynamic Island when UI is visible; background swaps are
        // rendered directly by `MusikPlaybackService` via `DynamicIslandOverlay` (zero duplicates!).
        val shouldBumpInAppIsland = isTrackSwap && uiVisible

        _state.update {
            val keepLyrics = !isTrackSwap && (it.lyrics.isSynced || it.lyrics.isPlain)
            it.copy(
                currentTrack = track,
                trackSwapSeq = if (shouldBumpInAppIsland) it.trackSwapSeq + 1L else it.trackSwapSeq,
                isLoading = true,
                posMs = startPosMs,
                durMs = track.durationS.toLong() * 1000L,
                codecBadge = "",
                lyrics = if (keepLyrics) it.lyrics else LyricsModel(),
                lyricsLoading = if (keepLyrics) false else uiVisible,
                activeLyricIndex = if (keepLyrics) it.activeLyricIndex else -1,
                error = null,
            )
        }

        // Defer lyrics, radio, and track enrichment until audio reaches STATE_READY (zero contention
        // on DNS, radio modem, Tokio & SQLite during critical startup, and zero wasted work on skips!).
        pendingAuxTrack = track to fetchRadio

        // Resolve audio stream via Rust engine + local RangeProxy
        playJob = scope.launch {
            val offlineUri = app?.trackDownloader?.getPlayableOfflineUri(track.id)
            if (offlineUri != null) {
                ensureActive()
                if (_state.value.currentTrack?.id != track.id) return@launch
                Log.i(TAG, "Playing offline track ${track.id}: $offlineUri")
                _state.update { it.copy(codecBadge = context.getString(R.string.offline_badge)) }
                val mediaItem = MediaItem.Builder()
                    .setMediaId(track.id)
                    .setUri(offlineUri)
                    .setMediaMetadata(buildMediaMetadata(track))
                    .build()
                dispatchMediaItem(mediaItem, startPosMs)
                scheduleAuxFallback(track.id)
                return@launch
            }

            MusikNative.ensureInitialized(context)
            if (bypassCache) {
                MusikNative.call("reset_network", "{}")
            }
            val alreadyCachedOnDisk = !bypassCache && (app?.hasCachedAudioHead(track.id) == true)
            val streamRes = repo.resolveStream(
                trackId = track.id,
                dataSaver = dataSaver,
                bypassCache = bypassCache,
                warmChunk0 = !alreadyCachedOnDisk,
            )
            ensureActive()
            if (_state.value.currentTrack?.id != track.id) return@launch
            streamRes.onSuccess { info ->
                if (!isActive || _state.value.currentTrack?.id != track.id) return@onSuccess
                Log.i(TAG, "Resolved stream for ${track.id}: ${info.codecBadge} via ${info.source} -> ${info.playUrl}")
                _state.update { it.copy(codecBadge = info.codecBadge) }

                val isMuxed = info.mime.contains("(demux)")
                val cleanMime = if (isMuxed) {
                    null
                } else {
                    info.mime
                        .substringBefore(';')
                        .substringBefore(" (")
                        .trim()
                        .takeIf { it.startsWith("audio/") }
                }

                val mediaItem = MediaItem.Builder()
                    .setMediaId(track.id)
                    .setUri(info.playUrl)
                    .setCustomCacheKey("audio-${track.id}-${info.itag}")
                    .apply { if (cleanMime != null) setMimeType(cleanMime) }
                    .setMediaMetadata(buildMediaMetadata(track))
                    .build()
                dispatchMediaItem(mediaItem, startPosMs)
                scheduleAuxFallback(track.id)
            }.onFailure { err ->
                if (err is CancellationException) throw err
                if (!isActive || _state.value.currentTrack?.id != track.id) return@onFailure
                pendingAuxTrack = null
                Log.e(TAG, "resolveStream failed for ${track.id}: ${err.message}", err)
                _state.update {
                    it.copy(
                        isLoading = false,
                        isPlaying = false,
                        error = formatConciseStreamError(err.message),
                    )
                }
                if (!uiVisible) {
                    scheduleBackgroundIdleDetach()
                }
            }
        }
    }

    private fun scheduleAuxFallback(trackId: String) {
        auxFallbackJob?.cancel()
        auxFallbackJob = scope.launch {
            delay(1_200L)
            flushAuxiliaryFetchesFor(trackId)
        }
    }

    private fun flushAuxiliaryFetchesFor(trackId: String) {
        val pending = pendingAuxTrack ?: return
        if (pending.first.id != trackId) return
        pendingAuxTrack = null
        auxFallbackJob?.cancel()
        auxFallbackJob = null

        val (track, fetchRadio) = pending
        val curState = _state.value
        if (curState.currentTrack?.id != trackId) return

        val hasLyricsAlready = curState.lyrics.isSynced || curState.lyrics.isPlain
        if (uiVisible && !hasLyricsAlready) {
            fetchLyricsAsync(track, bypassCache = false)
        }

        if (fetchRadio) {
            radioJob?.cancel()
            radioJob = scope.launch(Dispatchers.IO) {
                MusikNative.ensureInitialized(context)
                repo.radio(track.id, audioOnly = audioOnlyRadio).onSuccess { radio ->
                    val extras = radio.tracks.filter { it.id != track.id }
                    if (extras.isNotEmpty()) {
                        _state.update { st ->
                            if (st.currentTrack?.id == track.id) {
                                val merged = st.queue + extras
                                originalQueue = merged
                                st.copy(queue = merged)
                            } else {
                                st
                            }
                        }
                    }
                }
            }
        }

        if (!track.hasValidArtist() || track.durationS == 0) {
            scope.launch(Dispatchers.IO) {
                repo.trackDetails(track.id).onSuccess { detailed ->
                    _state.update { st ->
                        val updatedQueue = st.queue.map { q ->
                            if (q.id == track.id) mergeTrackDetails(q, detailed) else q
                        }
                        val updatedCurrent = st.currentTrack?.let { cur ->
                            if (cur.id == track.id) mergeTrackDetails(cur, detailed) else cur
                        }
                        val durMs = if (st.currentTrack?.id == track.id && st.durMs <= 0L && detailed.durationS > 0) {
                            detailed.durationS.toLong() * 1000L
                        } else {
                            st.durMs
                        }
                        st.copy(currentTrack = updatedCurrent, queue = updatedQueue, durMs = durMs)
                    }
                }
            }
        }
    }

    private fun buildMediaMetadata(track: Track): MediaMetadata = MediaMetadata.Builder()
        .setTitle(track.title)
        .setArtist(if (track.artists.isEmpty()) context.getString(R.string.unknown_artist) else track.artistDisplay)
        .setAlbumTitle(track.albumTitle)
        .apply {
            val art = track.sizedThumb(320)
            if (art.isNotBlank()) setArtworkUri(Uri.parse(art))
        }
        .build()

    private fun dispatchMediaItem(mediaItem: MediaItem, startPosMs: Long) {
        val mc = controller
        if (mc != null) {
            pendingPlayback = null
            mc.setMediaItem(mediaItem, startPosMs)
            mc.prepare()
            mc.play()
        } else {
            Log.w(TAG, "MediaController not yet connected, queueing ${mediaItem.mediaId}")
            pendingPlayback = mediaItem to startPosMs
            attach()
        }
    }

    private fun mergeTrackDetails(cur: Track, detailed: Track): Track = cur.copy(
        artists = if (!cur.hasValidArtist() && detailed.hasValidArtist()) detailed.artists else cur.artists,
        album = cur.album ?: detailed.album,
        durationS = if (cur.durationS == 0 && detailed.durationS > 0) detailed.durationS else cur.durationS,
        thumb = cur.thumb.ifBlank { detailed.thumb },
    )

    fun retryLyrics() {
        val cur = _state.value.currentTrack ?: return
        fetchLyricsAsync(cur, bypassCache = true)
    }

    private fun fetchLyricsAsync(track: Track, bypassCache: Boolean = false) {
        lyricsJob?.cancel()
        _state.update { st ->
            if (st.currentTrack?.id != track.id) st else st.copy(lyricsLoading = true)
        }
        lyricsJob = scope.launch(Dispatchers.IO) {
            if (bypassCache) {
                MusikNative.resetNetworkIfReady()
            }
            val res = repo.lyrics(track, bypassCache = bypassCache)
            res.onSuccess { model ->
                _state.update { st ->
                    if (st.currentTrack?.id != track.id) return@update st
                    val active = if (model.isSynced) {
                        findActiveLyricLine(model.lines, _positionMs.value, st.lyricsOffsetMs)
                    } else -1
                    st.copy(lyrics = model, lyricsLoading = false, activeLyricIndex = active)
                }
            }.onFailure {
                _state.update { st ->
                    if (st.currentTrack?.id != track.id) st else st.copy(lyricsLoading = false)
                }
            }
        }
    }

    private fun formatConciseStreamError(raw: String?): String {
        val base = context.getString(R.string.stream_load_error)
        val cleaned = raw?.trim().orEmpty()
        if (cleaned.isBlank()) return base
        val firstReason = cleaned
            .substringAfter("Stream extraction failed:", cleaned)
            .substringAfter("Tutti i livelli di estrazione sono falliti:", cleaned)
            .substringBefore(';')
            .substringAfter('=', cleaned)
            .replace(Regex("https?://\\S+"), "")
            .replace(Regex("\\(\\s*\\)"), "")
            .replace(Regex("\\s+"), " ")
            .trim()
            .take(80)
        return if (firstReason.isBlank()) base else "$base ($firstReason)"
    }

    private fun startPositionPolling() {
        if (pollJob?.isActive == true) return
        pollJob = scope.launch {
            while (isActive && uiVisible) {
                val mc = controller
                if (mc != null && mc.isPlaying) {
                    val pos = mc.currentPosition.coerceAtLeast(0L)
                    val dur = mc.duration.takeIf { it > 0L } ?: _state.value.durMs
                    val delta = (pos - lastObservedPosMs).coerceIn(0L, 2_000L)
                    listenedAccumMs += delta
                    lastObservedPosMs = pos

                    // Emit ONLY to the lightweight positionMs flow (0 root Compose recompositions!).
                    _positionMs.value = pos

                    val st = _state.value
                    val activeLine = if (st.lyrics.isSynced) {
                        findActiveLyricLine(st.lyrics.lines, pos, st.lyricsOffsetMs)
                    } else -1
                    if (dur != st.durMs || activeLine != st.activeLyricIndex) {
                        _state.update { it.copy(durMs = dur, activeLyricIndex = activeLine) }
                    }

                    val cur = st.currentTrack
                    if (cur != null && listenedAccumMs >= HISTORY_MIN_MS && loggedHistoryTrackId != cur.id) {
                        logPlayHistory(cur, (listenedAccumMs / 1000L).toInt().coerceAtLeast(1))
                    }

                    // Single consolidated prefetch 12s before EOF (URL + Chunk 0 in one modem burst!)
                    if (dur > 12_000L && (dur - pos) <= 12_000L) {
                        maybeWarmNextChunk0()
                    }
                }
                // Adaptive cadence: 250ms ONLY while viewing synced karaoke lyrics, 1000ms (1 Hz) otherwise
                delay(if (fastPositionTick) 250L else 1_000L)
            }
        }
    }

    private fun stopPositionPolling() {
        pollJob?.cancel()
        pollJob = null
    }

    /**
     * Ultra-low-power background scheduling:
     * - One pure-local SQLite history write at +5s (0 network, 0 modem wakeup).
     * - At most ONE consolidated radio prefetch 12s before EOF (resolving next URL + Chunk 0 in a
     *   single burst, skipped completely if the next track is offline or already in flash cache).
     */
    private fun scheduleBackgroundTimers() {
        cancelBackgroundTimers()
        val mc = controller ?: return
        val cur = _state.value.currentTrack ?: return
        val pos = mc.currentPosition.coerceAtLeast(0L)
        val dur = mc.duration.takeIf { it > 0L } ?: _state.value.durMs

        if (loggedHistoryTrackId != cur.id) {
            val remainingForHistory = (HISTORY_MIN_MS - listenedAccumMs).coerceAtLeast(1_000L)
            bgHistoryJob = scope.launch {
                delay(remainingForHistory)
                if (controller?.isPlaying == true && _state.value.currentTrack?.id == cur.id && loggedHistoryTrackId != cur.id) {
                    logPlayHistory(cur, (HISTORY_MIN_MS / 1000L).toInt())
                }
            }
        }

        if (dur > 12_000L) {
            val delayUntilWarm = ((dur - pos) - 12_000L).coerceAtLeast(0L)
            bgChunkWarmJob = scope.launch {
                if (delayUntilWarm > 0L) delay(delayUntilWarm)
                if (controller?.isPlaying == true && _state.value.currentTrack?.id == cur.id) {
                    maybeWarmNextChunk0()
                }
            }
        }
    }

    private fun cancelBackgroundTimers() {
        bgHistoryJob?.cancel()
        bgHistoryJob = null
        bgChunkWarmJob?.cancel()
        bgChunkWarmJob = null
    }

    /**
     * Releases `MediaController` and stops `MusikPlaybackService` when Musik sits idle/paused
     * in the background so Android immediately moves the process to `CACHED` and freezes it.
     * Never fires while UI is visible, playing, buffering, or transitioning tracks (0 ms latency).
     */
    private fun scheduleBackgroundIdleDetach() {
        if (uiVisible) return
        val mc = controller
        if (mc?.isPlaying == true || mc?.playWhenReady == true || playJob?.isActive == true) return
        if (controllerFuture == null && controller == null) return
        if (bgIdleDetachJob?.isActive == true) return
        val delayMs = if (_state.value.currentTrack == null) IDLE_DETACH_NO_TRACK_MS else IDLE_DETACH_PAUSED_MS
        bgIdleDetachJob = scope.launch {
            delay(delayMs)
            detachForBackgroundIdle()
        }
    }

    private fun cancelBackgroundIdleDetach() {
        bgIdleDetachJob?.cancel()
        bgIdleDetachJob = null
    }

    private fun detachForBackgroundIdle() {
        bgIdleDetachJob = null
        if (uiVisible) return
        val mc = controller
        if (mc?.isPlaying == true || mc?.playWhenReady == true || playJob?.isActive == true) return
        val stopped = app?.onStopServiceForIdle?.invoke() ?: true
        if (!stopped) return
        app?.trimMemoryNow(cancelPendingBgTrim = true)
        cancelBackgroundTimers()
        stopPositionPolling()
        mc?.removeListener(playerListener)
        controllerFuture?.let { MediaController.releaseFuture(it) }
        controllerFuture = null
        controller = null
        pendingPlayback = null
        _state.update { it.copy(isPlaying = false, isLoading = false) }
        Log.i(TAG, "Detached idle MediaController & stopped service; process ready for Android App Freezer")
    }

    private fun logPlayHistory(track: Track, listenedS: Int) {
        if (loggedHistoryTrackId == track.id) return
        loggedHistoryTrackId = track.id
        scope.launch(Dispatchers.IO) {
            repo.recordPlay(track, listenedS)
                .onSuccess {
                    _historyRevision.update { it + 1L }
                }
                .onFailure { err ->
                    Log.w(TAG, "recordPlay failed for ${track.id}: ${err.message}")
                    if (_state.value.currentTrack?.id == track.id && loggedHistoryTrackId == track.id) {
                        loggedHistoryTrackId = null
                    }
                }
        }
    }

    /** Consolidated prefetch (12s before EOF): skips Chunk-0 warm-up on metered cellular networks to avoid extra LTE tail wakes. */
    private fun maybeWarmNextChunk0() {
        val st = _state.value
        val nextTrack = st.queue.getOrNull(st.currentIndex + 1) ?: return
        if (warmedChunkTrackId == nextTrack.id) return
        if (app?.trackDownloader?.getPlayableOfflineUri(nextTrack.id) != null) return
        val onMetered = app?.isActiveNetworkMetered() == true
        warmedChunkTrackId = nextTrack.id
        val cachedOnDisk = app?.hasCachedAudioHead(nextTrack.id) == true
        scope.launch(Dispatchers.IO) {
            repo.resolveStream(
                trackId = nextTrack.id,
                dataSaver = dataSaver,
                bypassCache = false,
                warmChunk0 = !cachedOnDisk && !onMetered,
            )
        }
    }

    companion object {
        private const val TAG = "MusikPlayback"
        private const val HISTORY_MIN_MS = 5_000L
        private const val IDLE_DETACH_NO_TRACK_MS = 5_000L
        private const val IDLE_DETACH_PAUSED_MS = 30_000L
    }
}
