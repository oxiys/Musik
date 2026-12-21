package com.musik.app.ui

import android.app.Application
import android.content.Intent
import android.net.Uri
import android.os.SystemClock
import android.provider.OpenableColumns
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.musik.app.MusikApplication
import com.musik.app.R
import com.musik.app.connect.ConnectUiState
import com.musik.app.connect.MusikConnectClient
import com.musik.app.core.MusikNative
import com.musik.app.data.AlbumDetail
import com.musik.app.data.AppSettingsUi
import com.musik.app.data.ArtistDetail
import com.musik.app.data.DownloadedTrack
import com.musik.app.data.ImportProgressUi
import com.musik.app.data.ImportSummaryUi
import com.musik.app.data.LocalPlaylist
import com.musik.app.data.MusikRepository
import com.musik.app.data.PlaylistDetail
import com.musik.app.data.SavedCollection
import com.musik.app.data.SearchResultsUi
import com.musik.app.data.SettingsStore
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.ShelfUi
import com.musik.app.data.Track
import com.musik.app.data.UpdateUiState
import com.musik.app.data.computeInlineCompletionSuffix
import com.musik.app.playback.LocalPlaybackState
import com.musik.app.playback.PlaybackManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

sealed class DetailDestination {
    data class Album(val id: String) : DetailDestination()
    data class Playlist(val id: String) : DetailDestination()
    data class Artist(val id: String) : DetailDestination()
    data class LocalPlaylistDest(val id: Long) : DetailDestination()
}

data class DetailUiState(
    val destination: DetailDestination? = null,
    val loading: Boolean = false,
    val error: String? = null,
    val album: AlbumDetail? = null,
    val playlist: PlaylistDetail? = null,
    val artist: ArtistDetail? = null,
    val localPlaylist: LocalPlaylist? = null,
    val localTracks: List<Track> = emptyList(),
    val saved: Boolean = false,
)

data class HomeArtistPill(
    val name: String,
    val artistId: String?,
    val thumbUrl: String,
    val seedTrack: Track,
)

enum class TrackMenuContext {
    GENERAL,
    LOCAL_PLAYLIST,
    RECENT,
}

data class TrackMenuState(
    val track: Track? = null,
    val context: TrackMenuContext = TrackMenuContext.GENERAL,
    val localPlaylistPos: Int? = null,
    val playlistMode: Boolean = false,
    val membershipLoading: Boolean = false,
    val savingPlaylists: Boolean = false,
    val initialPlaylistIds: Set<Long> = emptySet(),
    val selectedPlaylistIds: Set<Long> = emptySet(),
    val playlistThumbs: Map<Long, String> = emptyMap(),
)

data class MusikUiState(
    val activeTab: String = "home",
    val engineReady: Boolean = false,
    val engineError: String? = null,
    val nowPlayingOpen: Boolean = false,
    val connectOpen: Boolean = false,
    val toast: String? = null,

    // Home & Explore (with zero-overhead local taste profiling)
    val feedMode: Int = 0, // 0 = Home, 1 = Esplora
    val homeLoading: Boolean = true,
    val homeShelves: List<ShelfUi> = emptyList(),
    val homeQuickPicks: List<Track> = emptyList(),
    val homeTopArtists: List<HomeArtistPill> = emptyList(),
    val homeForYouSeedLabel: String = "",
    val homeForYouTracks: List<Track> = emptyList(),
    val homeHeavyRotation: List<Track> = emptyList(),
    val homeError: String? = null,
    val exploreLoading: Boolean = false,
    val exploreShelves: List<ShelfUi> = emptyList(),
    val exploreError: String? = null,

    // Search
    val searchQuery: String = "",
    val searchFilter: String = "all",
    val searchLoading: Boolean = false,
    val searchError: String? = null,
    val searchResults: SearchResultsUi? = null,
    val searchHistory: List<String> = emptyList(),
    val searchSuggestions: List<String> = emptyList(),
    val searchSuggestionItems: List<ShelfItemUi> = emptyList(),
    val searchInlineSuffix: String = "",

    // Library
    val likedTracks: List<Track> = emptyList(),
    val likedIds: Set<String> = emptySet(),
    val recentTracks: List<Track> = emptyList(),
    val mostPlayedTracks: List<Track> = emptyList(),
    val localPlaylists: List<LocalPlaylist> = emptyList(),
    val localPlaylistCovers: Map<Long, List<String>> = emptyMap(),
    val savedCollections: List<SavedCollection> = emptyList(),

    // Detail overlay
    val detail: DetailUiState = DetailUiState(),

    // Library Import progress
    val importProgress: ImportProgressUi = ImportProgressUi(),

    // Track context menu & multi-select playlist picker
    val trackMenu: TrackMenuState = TrackMenuState(),
)

class MusikViewModel(application: Application) : AndroidViewModel(application) {
    private val app = application as MusikApplication
    private val repo = app.repository
    private val playback = app.playbackManager
    val connect = MusikConnectClient(app, app.lanHttpClient, repo.json)
    val settingsState: StateFlow<AppSettingsUi> = app.settingsStore.state
    val downloadsState: StateFlow<Map<String, DownloadedTrack>> = app.trackDownloader.downloads
    val downloadingIds: StateFlow<Set<String>> = app.trackDownloader.downloadingIds
    val updateState: StateFlow<UpdateUiState> = app.appUpdater.state

    private val _ui = MutableStateFlow(MusikUiState())
    val ui: StateFlow<MusikUiState> = _ui.asStateFlow()
    val playbackState: StateFlow<LocalPlaybackState> = playback.state
    val positionMs: StateFlow<Long> = playback.positionMs
    val connectState: StateFlow<ConnectUiState> = connect.state

    private var searchSuggestionsJob: Job? = null
    private var liveSearchJob: Job? = null
    private var activeSearchJob: Job? = null
    private var forYouJob: Job? = null
    private var playlistMembershipJob: Job? = null
    private var lastForYouSeedId: String? = null
    private var lastForYouAtMs: Long = 0L
    private var forYouSeedCycle: Int = 0

    init {
        playback.attach()
        bootstrap()
        app.appUpdater.cleanupOldApks(viewModelScope)
        app.appUpdater.checkIfDue(viewModelScope)
        viewModelScope.launch {
            var first = true
            playback.historyRevision.collect {
                if (first) {
                    first = false
                } else {
                    repo.recentTracks().onSuccess { tracks ->
                        _ui.update { it.copy(recentTracks = tracks) }
                    }
                    repo.mostPlayedTracks().onSuccess { tracks ->
                        _ui.update { it.copy(mostPlayedTracks = tracks) }
                    }
                    rebuildPersonalizedHome(forceRefreshForYou = false)
                }
            }
        }
    }

    private fun bootstrap() {
        viewModelScope.launch {
            MusikNative.ensureInitialized(app)
                .onSuccess {
                    _ui.update { it.copy(engineReady = true, engineError = null) }
                    refreshHome()
                    refreshLibrary()
                    refreshSearchHistory()
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            engineReady = false,
                            homeLoading = false,
                            engineError = err.message ?: app.getString(R.string.engine_init_error),
                        )
                    }
                }
        }
    }

    fun selectTab(tab: String) {
        _ui.update { it.copy(activeTab = tab, detail = DetailUiState(), connectOpen = false) }
        when (tab) {
            "library" -> refreshLibrary()
            "search" -> {
                refreshSearchHistory()
                refreshRecentTracks()
            }
            "home" -> if (_ui.value.homeShelves.isEmpty() && !_ui.value.homeLoading) refreshHome()
        }
    }

    fun setFeedMode(mode: Int) {
        _ui.update { it.copy(feedMode = mode) }
        if (mode == 1 && _ui.value.exploreShelves.isEmpty() && !_ui.value.exploreLoading) {
            refreshExplore()
        }
    }

    fun refreshHome(forcePersonalRefresh: Boolean = false) {
        viewModelScope.launch {
            _ui.update { it.copy(homeLoading = true, homeError = null) }
            if (forcePersonalRefresh) {
                forYouSeedCycle += 1
            }
            rebuildPersonalizedHome(forceRefreshForYou = forcePersonalRefresh)
            repo.homeFeed()
                .onSuccess { shelves -> _ui.update { it.copy(homeLoading = false, homeShelves = shelves) } }
                .onFailure { e -> _ui.update { it.copy(homeLoading = false, homeError = e.message) } }
        }
    }

    /**
     * Zero-overhead local taste profiler:
     * - Computes Quick Picks, Top Artists, and Heavy Rotation synchronously in memory (<0.2ms)
     *   from SQLite history already loaded at startup (0 network, 0 battery, works offline).
     * - Fires at most ONE lightweight YouTube Music radio RPC (cached 30 min) to populate
     *   "Picked for you" with fresh songs matched to the user's #1 listening seed.
     */
    private fun rebuildPersonalizedHome(forceRefreshForYou: Boolean) {
        val snap = _ui.value
        val recent = snap.recentTracks
        val mostPlayed = snap.mostPlayedTracks
        val liked = snap.likedTracks

        // 1. Quick Picks (6 unique tracks blending recency + heavy rotation + likes)
        val seenQuick = HashSet<String>(12)
        val quickPicks = ArrayList<Track>(6)
        fun addQuick(list: List<Track>, limit: Int) {
            var added = 0
            for (t in list) {
                if (quickPicks.size >= 6 || added >= limit) break
                if (t.id.isNotBlank() && seenQuick.add(t.id)) {
                    quickPicks.add(t)
                    added++
                }
            }
        }
        addQuick(recent, 3)
        addQuick(mostPlayed, 3)
        addQuick(liked, 6)

        // 2. Weighted Top Artists from local listening profile (pure O(n), 0 network)
        data class ArtistScore(
            var score: Int,
            val name: String,
            var artistId: String?,
            val thumbUrl: String,
            val seedTrack: Track,
        )
        val artistScores = LinkedHashMap<String, ArtistScore>()
        fun ingestArtists(tracks: List<Track>, weight: Int) {
            tracks.forEachIndexed { idx, tr ->
                if (!tr.hasValidArtist()) return@forEachIndexed
                val rawName = tr.artists.firstOrNull { it.name.isNotBlank() }?.name?.trim().orEmpty()
                val primaryName = rawName
                    .split(",", "&", " feat. ", " ft. ", " x ", " X ", ignoreCase = true)
                    .firstOrNull { it.isNotBlank() }
                    ?.trim()
                    .orEmpty()
                if (primaryName.length < 2) return@forEachIndexed
                val key = primaryName.lowercase()
                val recencyBoost = (10 - idx).coerceAtLeast(1)
                val existing = artistScores[key]
                if (existing != null) {
                    existing.score += weight * recencyBoost
                    if (existing.artistId.isNullOrBlank() && !tr.primaryArtistId.isNullOrBlank()) {
                        existing.artistId = tr.primaryArtistId
                    }
                } else {
                    artistScores[key] = ArtistScore(
                        score = weight * recencyBoost,
                        name = primaryName,
                        artistId = tr.primaryArtistId,
                        thumbUrl = tr.sizedThumb(180),
                        seedTrack = tr,
                    )
                }
            }
        }
        ingestArtists(mostPlayed, 3)
        ingestArtists(recent, 2)
        ingestArtists(liked, 2)

        val topArtists = artistScores.values
            .sortedByDescending { it.score }
            .take(8)
            .map { HomeArtistPill(it.name, it.artistId, it.thumbUrl, it.seedTrack) }

        // 3. Heavy Rotation (most played tracks not already shown in Quick Picks)
        val heavyRotation = mostPlayed
            .filter { it.id.isNotBlank() && it.id !in seenQuick }
            .take(12)

        _ui.update {
            it.copy(
                homeQuickPicks = quickPicks,
                homeTopArtists = topArtists,
                homeHeavyRotation = heavyRotation,
            )
        }

        // 4. Picked For You discovery shelf — strictly capped at 1 single cached RPC (30-min TTL)
        val seedCandidates = (mostPlayed.take(4) + recent.take(3) + liked.take(2))
            .distinctBy { it.id }
            .filter { it.id.isNotBlank() }
        val seed = if (seedCandidates.isEmpty()) {
            null
        } else {
            seedCandidates[forYouSeedCycle % seedCandidates.size]
        } ?: return

        val now = SystemClock.elapsedRealtime()
        val cacheFresh = !forceRefreshForYou &&
            snap.homeForYouTracks.isNotEmpty() &&
            lastForYouSeedId == seed.id &&
            (now - lastForYouAtMs) < 30L * 60L * 1000L
        if (cacheFresh || (forYouJob?.isActive == true && !forceRefreshForYou)) return

        lastForYouSeedId = seed.id
        lastForYouAtMs = now
        val seedLabel = seed.artists.firstOrNull { it.name.isNotBlank() }?.name
            ?.split(",", "&", " feat. ", " ft. ", ignoreCase = true)
            ?.firstOrNull { it.isNotBlank() }
            ?.trim()
            ?.takeIf { it.length >= 2 }
            ?: seed.title

        forYouJob?.cancel()
        forYouJob = viewModelScope.launch {
            repo.radio(seed.id, audioOnly = settingsState.value.audioOnlyRadio)
                .onSuccess { res ->
                    val fresh = res.tracks
                        .filter { it.id.isNotBlank() && it.id != seed.id && it.id !in seenQuick }
                        .distinctBy { it.id }
                        .take(14)
                    if (fresh.isNotEmpty()) {
                        _ui.update {
                            it.copy(
                                homeForYouSeedLabel = seedLabel,
                                homeForYouTracks = fresh,
                            )
                        }
                    }
                }
        }
    }

    fun refreshExplore() {
        viewModelScope.launch {
            _ui.update { it.copy(exploreLoading = true, exploreError = null) }
            repo.exploreFeed()
                .onSuccess { shelves -> _ui.update { it.copy(exploreLoading = false, exploreShelves = shelves) } }
                .onFailure { e -> _ui.update { it.copy(exploreLoading = false, exploreError = e.message) } }
        }
    }

    fun updateSearchQuery(query: String) {
        searchSuggestionsJob?.cancel()
        liveSearchJob?.cancel()
        if (query.isBlank()) {
            activeSearchJob?.cancel()
            _ui.update {
                it.copy(
                    searchQuery = query,
                    searchLoading = false,
                    searchError = null,
                    searchResults = null,
                    searchSuggestions = emptyList(),
                    searchSuggestionItems = emptyList(),
                    searchInlineSuffix = "",
                )
            }
            return
        }

        val stateSnapshot = _ui.value
        val immediateSuffix = computeInlineCompletionSuffix(
            query,
            buildSuggestionCandidates(
                remoteTerms = stateSnapshot.searchSuggestions,
                remoteItems = stateSnapshot.searchSuggestionItems,
                history = stateSnapshot.searchHistory,
                recent = stateSnapshot.recentTracks,
            ),
        )
        _ui.update {
            it.copy(
                searchQuery = query,
                searchError = null,
                searchInlineSuffix = immediateSuffix,
            )
        }

        val trimmed = query.trim()
        searchSuggestionsJob = viewModelScope.launch {
            delay(120L)
            repo.searchSuggestions(trimmed)
                .onSuccess { res ->
                    val cur = _ui.value
                    if (cur.searchQuery.trim() != trimmed) return@onSuccess
                    val suffix = computeInlineCompletionSuffix(
                        cur.searchQuery,
                        buildSuggestionCandidates(
                            remoteTerms = res.terms,
                            remoteItems = res.items,
                            history = cur.searchHistory,
                            recent = cur.recentTracks,
                        ),
                    )
                    _ui.update {
                        it.copy(
                            searchSuggestions = res.terms,
                            searchSuggestionItems = res.items,
                            searchInlineSuffix = suffix,
                        )
                    }
                }
        }

        if (trimmed.length >= 2) {
            liveSearchJob = viewModelScope.launch {
                delay(260L)
                performSearch(trimmed, _ui.value.searchFilter, recordHistory = false, isLive = true)
            }
        } else {
            activeSearchJob?.cancel()
            _ui.update { it.copy(searchLoading = false, searchResults = null) }
        }
    }

    fun setSearchFilter(filter: String) {
        _ui.update { it.copy(searchFilter = filter) }
        val q = _ui.value.searchQuery.trim()
        if (q.isNotBlank()) submitSearch(q, filter)
    }

    fun acceptSuggestion(term: String) {
        val clean = term.trim()
        if (clean.isBlank()) return
        searchSuggestionsJob?.cancel()
        liveSearchJob?.cancel()
        _ui.update { it.copy(searchQuery = clean, searchInlineSuffix = "") }
        performSearch(clean, _ui.value.searchFilter, recordHistory = true, isLive = false)
    }

    fun acceptInlineCompletion() {
        val cur = _ui.value
        if (cur.searchInlineSuffix.isEmpty()) return
        acceptSuggestion(cur.searchQuery + cur.searchInlineSuffix)
    }

    fun submitSearch(query: String = _ui.value.searchQuery, filter: String = _ui.value.searchFilter) {
        val trimmed = query.trim()
        if (trimmed.isBlank()) return
        searchSuggestionsJob?.cancel()
        liveSearchJob?.cancel()
        _ui.update { it.copy(searchQuery = trimmed, searchFilter = filter, searchInlineSuffix = "") }
        performSearch(trimmed, filter, recordHistory = true, isLive = false)
    }

    private fun performSearch(
        trimmed: String,
        filter: String,
        recordHistory: Boolean,
        isLive: Boolean,
    ) {
        activeSearchJob?.cancel()
        _ui.update { it.copy(searchLoading = true, searchError = null) }
        activeSearchJob = viewModelScope.launch {
            repo.search(trimmed, filter, recordHistory = recordHistory)
                .onSuccess { res ->
                    if (isLive && _ui.value.searchQuery.trim() != trimmed) return@onSuccess
                    _ui.update { it.copy(searchLoading = false, searchResults = res) }
                    if (recordHistory) refreshSearchHistory()
                }
                .onFailure { e ->
                    if (isLive && _ui.value.searchQuery.trim() != trimmed) return@onFailure
                    _ui.update { it.copy(searchLoading = false, searchError = e.message) }
                }
        }
    }

    private fun buildSuggestionCandidates(
        remoteTerms: List<String>,
        remoteItems: List<ShelfItemUi>,
        history: List<String>,
        recent: List<Track>,
    ): List<String> = buildList {
        addAll(remoteTerms)
        remoteItems.forEach { add(it.title) }
        addAll(history)
        recent.forEach { tr ->
            add(tr.title)
            if (tr.artistDisplay.isNotBlank()) add(tr.artistDisplay)
        }
    }

    fun refreshRecentTracks() {
        viewModelScope.launch {
            repo.recentTracks().onSuccess { tracks ->
                _ui.update { it.copy(recentTracks = tracks) }
            }
            repo.mostPlayedTracks().onSuccess { tracks ->
                _ui.update { it.copy(mostPlayedTracks = tracks) }
            }
        }
    }

    fun refreshSearchHistory() {
        viewModelScope.launch {
            repo.searchHistory().onSuccess { hist ->
                _ui.update { it.copy(searchHistory = hist) }
            }
        }
    }

    fun clearSearchHistory() {
        viewModelScope.launch {
            repo.clearSearchHistory()
            _ui.update { it.copy(searchHistory = emptyList()) }
        }
    }

    fun refreshLibrary() {
        viewModelScope.launch {
            repo.likedTracks().onSuccess { tracks ->
                _ui.update { it.copy(likedTracks = tracks, likedIds = tracks.map { t -> t.id }.toSet()) }
            }
            repo.recentTracks().onSuccess { tracks ->
                _ui.update { it.copy(recentTracks = tracks) }
            }
            repo.mostPlayedTracks().onSuccess { tracks ->
                _ui.update { it.copy(mostPlayedTracks = tracks) }
            }
            repo.localPlaylists().onSuccess { pls ->
                val covers = withContext(Dispatchers.IO) {
                    buildMap<Long, List<String>> {
                        for (pl in pls) {
                            if (pl.trackCount <= 0) continue
                            val tracks = repo.localPlaylistTracks(pl.id).getOrNull()?.tracks.orEmpty()
                            val urls = tracks
                                .map { it.sizedThumb(112) }
                                .filter { it.isNotBlank() }
                                .distinct()
                                .take(4)
                            if (urls.isNotEmpty()) put(pl.id, urls)
                        }
                    }
                }
                _ui.update { it.copy(localPlaylists = pls, localPlaylistCovers = covers) }
            }
            repo.savedCollections().onSuccess { cols ->
                _ui.update { it.copy(savedCollections = cols) }
            }
            rebuildPersonalizedHome(forceRefreshForYou = false)
        }
    }

    fun openShelfItem(item: ShelfItemUi) {
        when (item) {
            is ShelfItemUi.TrackItem -> playSingleWithRadio(item.track)
            is ShelfItemUi.AlbumItem -> openDetail(DetailDestination.Album(item.album.id))
            is ShelfItemUi.PlaylistItem -> openDetail(DetailDestination.Playlist(item.playlist.id))
            is ShelfItemUi.ArtistItem -> openDetail(DetailDestination.Artist(item.artist.id))
        }
    }

    fun openDetail(dest: DetailDestination) {
        _ui.update { it.copy(detail = DetailUiState(destination = dest, loading = true)) }
        viewModelScope.launch {
            when (dest) {
                is DetailDestination.Album -> repo.album(dest.id)
                    .onSuccess { res ->
                        _ui.update { it.copy(detail = DetailUiState(destination = dest, album = res.album, saved = res.saved)) }
                    }
                    .onFailure { e -> _ui.update { it.copy(detail = DetailUiState(destination = dest, error = e.message)) } }

                is DetailDestination.Playlist -> repo.playlist(dest.id)
                    .onSuccess { res ->
                        _ui.update { it.copy(detail = DetailUiState(destination = dest, playlist = res.playlist, saved = res.saved)) }
                    }
                    .onFailure { e -> _ui.update { it.copy(detail = DetailUiState(destination = dest, error = e.message)) } }

                is DetailDestination.Artist -> repo.artist(dest.id)
                    .onSuccess { ar ->
                        _ui.update { it.copy(detail = DetailUiState(destination = dest, artist = ar)) }
                    }
                    .onFailure { e -> _ui.update { it.copy(detail = DetailUiState(destination = dest, error = e.message)) } }

                is DetailDestination.LocalPlaylistDest -> repo.localPlaylistTracks(dest.id)
                    .onSuccess { res ->
                        _ui.update {
                            it.copy(
                                detail = DetailUiState(
                                    destination = dest,
                                    localPlaylist = res.playlist,
                                    localTracks = res.tracks,
                                ),
                            )
                        }
                    }
                    .onFailure { e -> _ui.update { it.copy(detail = DetailUiState(destination = dest, error = e.message)) } }
            }
        }
    }

    fun closeDetail() {
        _ui.update { it.copy(detail = DetailUiState()) }
    }

    fun playTracks(tracks: List<Track>, index: Int = 0, shuffle: Boolean = false) {
        playback.playTracks(tracks, index, shuffle)
    }

    fun playSingleWithRadio(track: Track, startPosMs: Long = 0L) {
        playback.playSingleWithRadio(track, startPosMs)
    }

    fun playQueueIndex(index: Int) = playback.playQueueIndex(index)
    fun removeQueueItem(index: Int) = playback.removeQueueItem(index)
    fun togglePlayPause() = playback.togglePlayPause()
    fun next() = playback.next()
    fun previous() = playback.previous()
    fun seekTo(ms: Long) = playback.seekTo(ms)
    fun toggleShuffle() = playback.toggleShuffle()
    fun cycleRepeat() = playback.cycleRepeat()
    fun adjustLyricsOffset(deltaMs: Int) = playback.adjustLyricsOffset(deltaMs)
    fun setFastPositionTick(fast: Boolean) = playback.setFastPositionTick(fast)
    fun retryLyrics() = playback.retryLyrics()
    fun clearPlaybackError() = playback.clearError()

    fun openNowPlaying(open: Boolean) {
        _ui.update { it.copy(nowPlayingOpen = open) }
    }

    /**
     * Dismisses the full-screen Now Playing sheet and opens the track's Artist page.
     * Uses `track.primaryArtistId` directly when available, or resolves the artist channel
     * via YouTube Music artist search when only the artist display name is present.
     */
    fun openTrackArtist(track: Track) {
        val directId = track.primaryArtistId
        val rawName = track.artists.firstOrNull { it.name.isNotBlank() }?.name?.trim().orEmpty()
        val artistName = rawName
            .split(",", "&", " feat. ", " ft. ", " x ", " X ", ignoreCase = true)
            .firstOrNull { it.isNotBlank() }
            ?.trim()
            .orEmpty()
        if (directId.isNullOrBlank() && (!track.hasValidArtist() || artistName.isBlank())) return

        openNowPlaying(false)
        openConnect(false)

        if (!directId.isNullOrBlank()) {
            openDetail(DetailDestination.Artist(directId))
            return
        }

        val pendingDest = DetailDestination.Artist("")
        _ui.update { it.copy(detail = DetailUiState(destination = pendingDest, loading = true)) }
        viewModelScope.launch {
            val resolvedId = repo.search(artistName, filter = "artists")
                .getOrNull()
                ?.artists
                ?.firstOrNull { it.id.isNotBlank() }
                ?.id
            if (!resolvedId.isNullOrBlank()) {
                openDetail(DetailDestination.Artist(resolvedId))
            } else {
                closeDetail()
                selectTab("search")
                updateSearchQuery(artistName)
                setSearchFilter("artists")
                submitSearch()
            }
        }
    }

    fun toggleLike(track: Track) {
        viewModelScope.launch {
            repo.toggleLike(track).onSuccess { res ->
                _ui.update {
                    it.copy(
                        likedIds = res.likedIds.toSet(),
                    )
                }
                refreshLibrary()
            }
        }
    }

    fun createPlaylist(name: String) {
        viewModelScope.launch {
            repo.createPlaylist(name).onSuccess {
                refreshLibrary()
            }
        }
    }

    // ---- Track Action Sheet & Multi-Playlist Picker ----

    fun openTrackMenu(
        track: Track,
        context: TrackMenuContext = TrackMenuContext.GENERAL,
        localPlaylistPos: Int? = null,
        startInPlaylistPicker: Boolean = false,
    ) {
        playlistMembershipJob?.cancel()
        _ui.update {
            it.copy(
                trackMenu = TrackMenuState(
                    track = track,
                    context = context,
                    localPlaylistPos = localPlaylistPos,
                    playlistMode = startInPlaylistPicker,
                ),
            )
        }
        if (startInPlaylistPicker) {
            enterTrackPlaylistPicker()
        }
    }

    fun closeTrackMenu() {
        playlistMembershipJob?.cancel()
        _ui.update { it.copy(trackMenu = TrackMenuState()) }
    }

    fun enterTrackPlaylistPicker() {
        val target = _ui.value.trackMenu.track ?: return
        playlistMembershipJob?.cancel()
        _ui.update {
            it.copy(
                trackMenu = it.trackMenu.copy(
                    playlistMode = true,
                    membershipLoading = true,
                ),
            )
        }
        playlistMembershipJob = viewModelScope.launch {
            val (playlists, memberIds, thumbs) = withContext(Dispatchers.IO) {
                val pls = repo.localPlaylists().getOrNull() ?: _ui.value.localPlaylists
                val members = mutableSetOf<Long>()
                val coverMap = mutableMapOf<Long, String>()
                for (pl in pls) {
                    val res = repo.localPlaylistTracks(pl.id).getOrNull() ?: continue
                    res.tracks.firstOrNull()?.sizedThumb(112)
                        ?.takeIf { it.isNotBlank() }
                        ?.let { coverMap[pl.id] = it }
                    if (res.tracks.any { it.id == target.id }) {
                        members.add(pl.id)
                    }
                }
                Triple(pls, members.toSet(), coverMap.toMap())
            }
            _ui.update { st ->
                if (st.trackMenu.track?.id != target.id) {
                    st
                } else {
                    st.copy(
                        localPlaylists = playlists,
                        trackMenu = st.trackMenu.copy(
                            membershipLoading = false,
                            initialPlaylistIds = memberIds,
                            selectedPlaylistIds = memberIds,
                            playlistThumbs = thumbs,
                        ),
                    )
                }
            }
        }
    }

    fun exitTrackPlaylistPicker() {
        playlistMembershipJob?.cancel()
        _ui.update {
            it.copy(
                trackMenu = it.trackMenu.copy(
                    playlistMode = false,
                    membershipLoading = false,
                ),
            )
        }
    }

    fun togglePlaylistSelection(playlistId: Long) {
        _ui.update { st ->
            val current = st.trackMenu.selectedPlaylistIds
            val next = if (playlistId in current) current - playlistId else current + playlistId
            st.copy(trackMenu = st.trackMenu.copy(selectedPlaylistIds = next))
        }
    }

    fun createPlaylistAndSelect(name: String) {
        val trimmed = name.trim()
        if (trimmed.isBlank()) return
        viewModelScope.launch {
            repo.createPlaylist(trimmed).onSuccess { created ->
                val updated = withContext(Dispatchers.IO) {
                    repo.localPlaylists().getOrNull()
                }
                _ui.update { st ->
                    val list = updated ?: (listOf(created) + st.localPlaylists.filterNot { it.id == created.id })
                    st.copy(
                        localPlaylists = list,
                        trackMenu = st.trackMenu.copy(
                            selectedPlaylistIds = st.trackMenu.selectedPlaylistIds + created.id,
                        ),
                    )
                }
            }
        }
    }

    fun saveTrackPlaylistSelections() {
        val menu = _ui.value.trackMenu
        val track = menu.track ?: return
        if (menu.savingPlaylists) return
        val toAdd = menu.selectedPlaylistIds - menu.initialPlaylistIds
        val toRemove = menu.initialPlaylistIds - menu.selectedPlaylistIds
        if (toAdd.isEmpty() && toRemove.isEmpty()) {
            closeTrackMenu()
            return
        }
        _ui.update { it.copy(trackMenu = it.trackMenu.copy(savingPlaylists = true)) }
        viewModelScope.launch {
            var added = 0
            var removed = 0
            withContext(Dispatchers.IO) {
                for (plId in toAdd) {
                    if (repo.addToPlaylist(plId, track).isSuccess) {
                        added++
                    }
                }
                for (plId in toRemove) {
                    val tracks = repo.localPlaylistTracks(plId).getOrNull()?.tracks.orEmpty()
                    val positions = tracks.mapIndexedNotNull { idx, tr -> if (tr.id == track.id) idx else null }
                        .sortedDescending()
                    var removedAny = false
                    for (pos in positions) {
                        if (repo.removeTrackFromPlaylist(plId, pos).isSuccess) {
                            removedAny = true
                        }
                    }
                    if (removedAny) removed++
                }
            }
            refreshLibrary()
            val openDest = _ui.value.detail.destination as? DetailDestination.LocalPlaylistDest
            if (openDest != null && (openDest.id in toAdd || openDest.id in toRemove)) {
                repo.localPlaylistTracks(openDest.id).onSuccess { res ->
                    _ui.update { st ->
                        if (st.detail.destination == openDest) {
                            st.copy(
                                detail = st.detail.copy(
                                    localPlaylist = res.playlist,
                                    localTracks = res.tracks,
                                ),
                            )
                        } else {
                            st
                        }
                    }
                }
            }
            val msg = when {
                added > 0 && removed == 0 -> app.getString(R.string.toast_added_to_playlists, added)
                removed > 0 && added == 0 -> app.getString(R.string.toast_removed_from_playlists, removed)
                added > 0 || removed > 0 -> app.getString(R.string.toast_playlists_updated)
                else -> null
            }
            _ui.update { it.copy(trackMenu = TrackMenuState(), toast = msg ?: it.toast) }
        }
    }

    fun enqueueNextTrack(track: Track) {
        playback.enqueueNext(track)
        _ui.update { it.copy(toast = app.getString(R.string.toast_playing_next, track.title)) }
    }

    fun enqueueLastTrack(track: Track) {
        playback.enqueueLast(track)
        _ui.update { it.copy(toast = app.getString(R.string.toast_added_to_queue, track.title)) }
    }

    fun openTrackAlbum(track: Track) {
        val albumId = track.albumId?.takeIf { it.isNotBlank() } ?: return
        openNowPlaying(false)
        openConnect(false)
        openDetail(DetailDestination.Album(albumId))
    }

    fun handoffSpecificTrackToPc(track: Track) {
        if (!connectState.value.isConnected) return
        connect.handoffTrackToPc(track)
        val pcName = connectState.value.remote.deviceName.ifBlank { "PC" }
        _ui.update { it.copy(toast = app.getString(R.string.toast_sent_to_pc, pcName)) }
    }

    fun deletePlaylist(id: Long) {
        viewModelScope.launch {
            repo.deletePlaylist(id).onSuccess {
                closeDetail()
                refreshLibrary()
            }
        }
    }

    fun removeRecentTrack(track: Track) {
        val beforeRecent = _ui.value.recentTracks
        val beforeMost = _ui.value.mostPlayedTracks
        _ui.update {
            it.copy(
                recentTracks = beforeRecent.filterNot { tr -> tr.id == track.id },
                mostPlayedTracks = beforeMost.filterNot { tr -> tr.id == track.id },
            )
        }
        viewModelScope.launch {
            repo.removeRecentTrack(track.id)
                .onFailure {
                    _ui.update {
                        it.copy(
                            recentTracks = beforeRecent,
                            mostPlayedTracks = beforeMost,
                        )
                    }
                }
        }
    }

    fun removeTrackFromLocalPlaylist(pos: Int) {
        val detail = _ui.value.detail
        val dest = detail.destination as? DetailDestination.LocalPlaylistDest ?: return
        val beforeTracks = detail.localTracks
        if (pos !in beforeTracks.indices) return
        val afterTracks = beforeTracks.toMutableList().apply { removeAt(pos) }
        _ui.update {
            it.copy(
                detail = it.detail.copy(
                    localTracks = afterTracks,
                    localPlaylist = it.detail.localPlaylist?.copy(trackCount = afterTracks.size),
                ),
            )
        }
        viewModelScope.launch {
            repo.removeTrackFromPlaylist(dest.id, pos)
                .onSuccess {
                    refreshLibrary()
                }
                .onFailure {
                    _ui.update {
                        it.copy(
                            detail = it.detail.copy(
                                localTracks = beforeTracks,
                                localPlaylist = it.detail.localPlaylist?.copy(trackCount = beforeTracks.size),
                            ),
                        )
                    }
                }
        }
    }

    fun toggleSaveCurrentCollection() {
        val d = _ui.value.detail
        val col = when {
            d.album != null -> SavedCollection(
                ytId = d.album.id,
                kind = "album",
                title = d.album.title,
                subtitle = d.album.artists.joinToString(", ") { it.name },
                thumb = d.album.thumb,
            )
            d.playlist != null -> SavedCollection(
                ytId = d.playlist.id,
                kind = "playlist",
                title = d.playlist.title,
                subtitle = d.playlist.author ?: "YouTube Music",
                thumb = d.playlist.thumb,
            )
            else -> return
        }
        viewModelScope.launch {
            repo.toggleSaveCollection(col).onSuccess { saved ->
                _ui.update {
                    it.copy(
                        detail = it.detail.copy(saved = saved),
                    )
                }
                refreshLibrary()
            }
        }
    }

    // ---- 2-Way Handoff: Phone <-> Windows PC ----

    fun handoffPhoneToPc() {
        val cur = playbackState.value.currentTrack ?: return
        if (!connectState.value.isConnected) {
            _ui.update { it.copy(nowPlayingOpen = false, connectOpen = true) }
            return
        }
        playback.pause()
        connect.handoffTrackToPc(cur)
    }

    fun handoffPcToPhone() {
        val remote = connectState.value.remote
        val remoteTrack = remote.nowPlaying ?: return
        connect.pause()
        playSingleWithRadio(remoteTrack.toDomainTrack(), startPosMs = remote.posMs)
        _ui.update { it.copy(nowPlayingOpen = true) }
    }

    fun openConnect(open: Boolean) {
        _ui.update { it.copy(connectOpen = open) }
    }

    fun setDynamicIslandEnabled(enabled: Boolean) {
        app.settingsStore.setDynamicIslandEnabled(enabled)
        if (!enabled) {
            app.onDismissBackgroundIsland?.invoke()
        }
    }

    fun setLanguage(code: String, activity: android.app.Activity?) {
        val normalized = com.musik.app.data.SettingsStore.normalizeLanguageCode(code)
        val prev = app.settingsStore.state.value.language
        app.settingsStore.setLanguage(normalized)
        if (normalized == prev) return
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.TIRAMISU) {
            val lm = app.getSystemService(android.app.LocaleManager::class.java)
            lm?.applicationLocales = if (normalized == "system") {
                android.os.LocaleList.getEmptyLocaleList()
            } else {
                android.os.LocaleList.forLanguageTags(normalized)
            }
        } else {
            activity?.recreate()
        }
    }

    // ---- In-App GitHub Releases Updater (lazy 30-day check, 0 background drain) ----

    fun checkForUpdatesManual() {
        app.appUpdater.checkNow(
            scope = viewModelScope,
            manual = true,
            onToast = { msg -> _ui.update { it.copy(toast = msg) } },
        )
    }

    fun openUpdateDialog() = app.appUpdater.openDialog()
    fun dismissUpdateDialog() = app.appUpdater.dismissDialog()
    fun skipAvailableUpdate() = app.appUpdater.skipAvailableVersion()
    fun startUpdateDownload() = app.appUpdater.startDownloadAndInstall(viewModelScope)
    fun cancelUpdateDownload() = app.appUpdater.cancelDownload()
    fun openUpdateInstallPermission() = app.appUpdater.openInstallPermissionSettings()
    fun launchPendingUpdateInstall() = app.appUpdater.launchPendingInstall()
    fun onAppResumedForUpdate() = app.appUpdater.retryInstallIfPermitted()

    fun setDataSaver(enabled: Boolean) {
        app.settingsStore.setDataSaver(enabled)
    }

    fun setAudioOnlyRadio(enabled: Boolean) {
        playback.setAudioOnlyRadio(enabled)
    }

    fun setSleepTimer(minutes: Int) {
        playback.setSleepTimer(minutes)
    }

    fun setDownloadFolder(uri: Uri) {
        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        runCatching {
            app.contentResolver.takePersistableUriPermission(uri, flags)
        }
        val label = SettingsStore.formatTreeLabel(uri)
        app.settingsStore.setDownloadTreeUri(uri.toString(), label)
    }

    fun resetDownloadFolder() {
        app.settingsStore.setDownloadTreeUri(null, "")
    }

    fun clearCaches() {
        app.clearImageCaches()
    }

    fun exportLibraryToUri(uri: Uri) {
        viewModelScope.launch {
            MusikNative.ensureInitialized(app)
            repo.exportLibraryJson()
                .onSuccess { jsonStr ->
                    val written = runCatching {
                        withContext(Dispatchers.IO) {
                            app.contentResolver.openOutputStream(uri)?.use { out ->
                                out.write(jsonStr.toByteArray(Charsets.UTF_8))
                                out.flush()
                            } ?: error("Cannot open output stream")
                        }
                    }
                    written
                        .onSuccess { showToast(app.getString(R.string.export_success)) }
                        .onFailure { e -> showToast(app.getString(R.string.export_failed, e.message ?: "error")) }
                }
                .onFailure { e ->
                    showToast(app.getString(R.string.export_failed, e.message ?: "error"))
                }
        }
    }

    fun importLibraryFromUri(uri: Uri, intoFavorites: Boolean) {
        if (_ui.value.importProgress.active) return
        viewModelScope.launch {
            MusikNative.ensureInitialized(app)
            val displayName = queryDisplayName(uri) ?: "backup"
            _ui.update {
                it.copy(
                    importProgress = ImportProgressUi(
                        active = true,
                        done = 0,
                        total = 0,
                        label = app.getString(R.string.settings_importing),
                    ),
                )
            }
            val tmpFile = File(app.cacheDir, "import-${System.currentTimeMillis()}.tmp")
            val pollJob = launch {
                while (isActive) {
                    delay(250L)
                    repo.importProgress().onSuccess { prog ->
                        if (prog.active) {
                            _ui.update { it.copy(importProgress = prog) }
                        }
                    }
                }
            }
            try {
                withContext(Dispatchers.IO) {
                    app.contentResolver.openInputStream(uri)?.use { input ->
                        tmpFile.outputStream().use { out -> input.copyTo(out) }
                    } ?: error("Cannot read selected file")
                }
                val res = repo.importFile(tmpFile.absolutePath, displayName, intoFavorites)
                handleImportResult(res)
            } catch (err: Throwable) {
                showToast(app.getString(R.string.import_failed, (err.message ?: "error").take(72)))
            } finally {
                pollJob.cancel()
                runCatching { tmpFile.delete() }
                _ui.update { it.copy(importProgress = ImportProgressUi()) }
            }
        }
    }

    fun importLibraryFromUrl(rawUrl: String, intoFavorites: Boolean) {
        val trimmed = rawUrl.trim()
        if (trimmed.isBlank() || _ui.value.importProgress.active) return
        viewModelScope.launch {
            MusikNative.ensureInitialized(app)
            _ui.update {
                it.copy(
                    importProgress = ImportProgressUi(
                        active = true,
                        done = 0,
                        total = 0,
                        label = app.getString(R.string.settings_importing),
                    ),
                )
            }
            val pollJob = launch {
                while (isActive) {
                    delay(250L)
                    repo.importProgress().onSuccess { prog ->
                        if (prog.active) {
                            _ui.update { it.copy(importProgress = prog) }
                        }
                    }
                }
            }
            try {
                val res = repo.importUrl(trimmed, intoFavorites)
                handleImportResult(res)
            } finally {
                pollJob.cancel()
                _ui.update { it.copy(importProgress = ImportProgressUi()) }
            }
        }
    }

    private fun handleImportResult(res: Result<ImportSummaryUi>) {
        res.onSuccess { s ->
            refreshLibrary()
            val parts = buildList {
                if (s.likedAdded > 0) add("${s.likedAdded} ${app.getString(R.string.favorites_title)}")
                if (s.playlistsAdded > 0) add(app.getString(R.string.playlists_count, s.playlistsAdded))
                if (s.playlistTracksAdded > 0) add(app.getString(R.string.tracks_count, s.playlistTracksAdded))
                if (s.savedCollectionsAdded > 0) add(app.getString(R.string.collections_count, s.savedCollectionsAdded))
            }
            val body = if (parts.isEmpty()) {
                app.getString(R.string.import_nothing_new)
            } else {
                parts.joinToString(", ")
            }
            val suffix = if (s.unresolvedCount > 0) {
                app.getString(R.string.import_unresolved_suffix, s.unresolvedCount)
            } else {
                ""
            }
            showToast(app.getString(R.string.import_done_summary, s.sourceLabel, body) + suffix)
        }.onFailure { err ->
            showToast(app.getString(R.string.import_failed, (err.message ?: "error").take(72)))
        }
    }

    private fun queryDisplayName(uri: Uri): String? = runCatching {
        app.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
    }.getOrNull()

    fun toggleDownload(track: Track) {
        viewModelScope.launch {
            if (app.trackDownloader.downloads.value.containsKey(track.id)) {
                app.trackDownloader.removeDownload(track.id)
            } else {
                app.trackDownloader.downloadTrack(track).onFailure { err ->
                    val reason = (err.message ?: "error").take(72)
                    showToast(app.getString(R.string.download_failed, reason))
                }
            }
        }
    }

    fun showToast(msg: String) {
        _ui.update { it.copy(toast = msg) }
    }

    fun consumeToast() {
        _ui.update { it.copy(toast = null) }
    }

    override fun onCleared() {
        connect.disconnect(keepSaved = true)
        // Do NOT release `app.playbackManager`: it lives in Application scope so background
        // queue auto-advance, notification Next/Prev, and Dynamic Island survive swipe-away!
        super.onCleared()
    }
}
