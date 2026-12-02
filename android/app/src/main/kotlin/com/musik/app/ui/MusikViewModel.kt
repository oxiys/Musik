package com.musik.app.ui

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.musik.app.MusikApplication
import com.musik.app.connect.ConnectUiState
import com.musik.app.connect.MusikConnectClient
import com.musik.app.core.MusikNative
import com.musik.app.data.AlbumDetail
import com.musik.app.data.ArtistDetail
import com.musik.app.data.LocalPlaylist
import com.musik.app.data.MusikRepository
import com.musik.app.data.PlaylistDetail
import com.musik.app.data.SavedCollection
import com.musik.app.data.SearchResultsUi
import com.musik.app.data.ShelfItemUi
import com.musik.app.data.ShelfUi
import com.musik.app.data.Track
import com.musik.app.data.computeInlineCompletionSuffix
import com.musik.app.playback.LocalPlaybackState
import com.musik.app.playback.PlaybackManager
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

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

data class MusikUiState(
    val activeTab: String = "home",
    val engineReady: Boolean = false,
    val engineError: String? = null,
    val nowPlayingOpen: Boolean = false,
    val toast: String? = null,

    // Home & Explore
    val feedMode: Int = 0, // 0 = Home, 1 = Esplora
    val homeLoading: Boolean = true,
    val homeShelves: List<ShelfUi> = emptyList(),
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
    val localPlaylists: List<LocalPlaylist> = emptyList(),
    val savedCollections: List<SavedCollection> = emptyList(),

    // Detail overlay
    val detail: DetailUiState = DetailUiState(),
)

class MusikViewModel(application: Application) : AndroidViewModel(application) {
    private val app = application as MusikApplication
    private val repo = app.repository
    private val playback = app.playbackManager
    val connect = MusikConnectClient(app, app.sharedHttpClient, repo.json)

    private val _ui = MutableStateFlow(MusikUiState())
    val ui: StateFlow<MusikUiState> = _ui.asStateFlow()
    val playbackState: StateFlow<LocalPlaybackState> = playback.state
    val connectState: StateFlow<ConnectUiState> = connect.state

    private var searchSuggestionsJob: Job? = null
    private var liveSearchJob: Job? = null
    private var activeSearchJob: Job? = null

    init {
        playback.attach()
        bootstrap()
        viewModelScope.launch {
            var first = true
            playback.historyRevision.collect {
                if (first) {
                    first = false
                } else {
                    repo.recentTracks().onSuccess { tracks ->
                        _ui.update { it.copy(recentTracks = tracks) }
                    }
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
                            engineError = err.message ?: "Errore avvio motore Musik",
                        )
                    }
                }
        }
    }

    fun selectTab(tab: String) {
        _ui.update { it.copy(activeTab = tab, detail = DetailUiState()) }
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

    fun refreshHome() {
        viewModelScope.launch {
            _ui.update { it.copy(homeLoading = true, homeError = null) }
            repo.homeFeed()
                .onSuccess { shelves -> _ui.update { it.copy(homeLoading = false, homeShelves = shelves) } }
                .onFailure { e -> _ui.update { it.copy(homeLoading = false, homeError = e.message) } }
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
            repo.localPlaylists().onSuccess { pls ->
                _ui.update { it.copy(localPlaylists = pls) }
            }
            repo.savedCollections().onSuccess { cols ->
                _ui.update { it.copy(savedCollections = cols) }
            }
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
    fun clearPlaybackError() = playback.clearError()

    fun openNowPlaying(open: Boolean) {
        _ui.update { it.copy(nowPlayingOpen = open) }
    }

    fun toggleLike(track: Track) {
        viewModelScope.launch {
            repo.toggleLike(track).onSuccess { res ->
                _ui.update {
                    it.copy(
                        likedIds = res.likedIds.toSet(),
                        toast = if (res.liked) "Aggiunto ai Mi piace" else "Rimosso dai Mi piace",
                    )
                }
                refreshLibrary()
            }
        }
    }

    fun createPlaylist(name: String) {
        viewModelScope.launch {
            repo.createPlaylist(name).onSuccess { pl ->
                showToast("Playlist «${pl.name}» creata")
                refreshLibrary()
            }
        }
    }

    fun deletePlaylist(id: Long) {
        viewModelScope.launch {
            repo.deletePlaylist(id).onSuccess {
                showToast("Playlist eliminata")
                closeDetail()
                refreshLibrary()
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
                        toast = if (saved) "Salvato in Libreria" else "Rimosso dalla Libreria",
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
            showToast("Collega prima il PC nella scheda Connect")
            return
        }
        playback.pause()
        connect.handoffTrackToPc(cur)
        showToast("Inviato a ${connectState.value.remote.deviceName}")
    }

    fun handoffPcToPhone() {
        val remote = connectState.value.remote
        val remoteTrack = remote.nowPlaying ?: return
        connect.pause()
        playSingleWithRadio(remoteTrack.toDomainTrack(), startPosMs = remote.posMs)
        _ui.update { it.copy(nowPlayingOpen = true) }
        showToast("Ascolto trasferito sul telefono")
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
