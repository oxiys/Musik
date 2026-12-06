package com.musik.app.data

import android.util.Log
import com.musik.app.core.MusikNative
import kotlinx.coroutines.CancellationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put

class MusikRepository {
    val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
        coerceInputValues = true
        // Essential when passing @Serializable Kotlin objects (Track, SavedCollection) to Rust serde
        encodeDefaults = true
    }

    private suspend inline fun <reified T> rpc(
        method: String,
        payload: JsonObject = buildJsonObject {},
    ): Result<T> = try {
        val raw = MusikNative.call(method, json.encodeToString(JsonObject.serializer(), payload))
        val env = json.decodeFromString<RpcEnvelope<T>>(raw)
        if (env.ok && env.data != null) {
            Result.success(env.data)
        } else {
            val msg = env.error ?: "Unknown error ($method)"
            Log.w("MusikRepo", "RPC '$method' returned error: $msg")
            Result.failure(IllegalStateException(msg))
        }
    } catch (ce: CancellationException) {
        throw ce
    } catch (err: Throwable) {
        Log.w("MusikRepo", "RPC '$method' failed: ${err.message}")
        Result.failure(err)
    }

    private fun decodeShelfItem(obj: JsonObject): ShelfItemUi? {
        obj["Track"]?.let { return ShelfItemUi.TrackItem(json.decodeFromJsonElement(it)) }
        obj["Album"]?.let { return ShelfItemUi.AlbumItem(json.decodeFromJsonElement(it)) }
        obj["Playlist"]?.let { return ShelfItemUi.PlaylistItem(json.decodeFromJsonElement(it)) }
        obj["Artist"]?.let { return ShelfItemUi.ArtistItem(json.decodeFromJsonElement(it)) }
        return null
    }

    private fun decodeShelves(raw: List<RawShelf>): List<ShelfUi> = raw.mapNotNull { shelf ->
        val items = shelf.items.mapNotNull(::decodeShelfItem)
        if (items.isEmpty()) null else ShelfUi(shelf.title, items)
    }

    suspend fun homeFeed(): Result<List<ShelfUi>> =
        rpc<List<RawShelf>>("home").map(::decodeShelves)

    suspend fun exploreFeed(): Result<List<ShelfUi>> =
        rpc<List<RawShelf>>("explore").map(::decodeShelves)

    suspend fun search(
        query: String,
        filter: String = "all",
        recordHistory: Boolean = true,
    ): Result<SearchResultsUi> =
        rpc<RawSearchResults>(
            "search",
            buildJsonObject {
                put("query", query)
                put("filter", filter)
                put("record_history", recordHistory)
            },
        ).map { raw ->
            SearchResultsUi(
                query = raw.query,
                topResult = raw.topResult?.let(::decodeShelfItem),
                tracks = raw.tracks,
                albums = raw.albums,
                artists = raw.artists,
                playlists = raw.playlists,
            )
        }

    suspend fun searchSuggestions(query: String): Result<SearchSuggestionsUi> =
        rpc<RawSearchSuggestions>(
            "search_suggestions",
            buildJsonObject { put("query", query) },
        ).map { raw ->
            SearchSuggestionsUi(
                query = raw.query,
                terms = raw.terms,
                items = raw.items.mapNotNull(::decodeShelfItem),
            )
        }

    suspend fun searchHistory(): Result<List<String>> = rpc("search_history")

    suspend fun clearSearchHistory(): Result<Boolean> = rpc("clear_search_history")

    suspend fun album(id: String): Result<AlbumResponse> =
        rpc("album", buildJsonObject { put("id", id) })

    suspend fun playlist(id: String): Result<PlaylistResponse> =
        rpc("playlist", buildJsonObject { put("id", id) })

    suspend fun artist(id: String): Result<ArtistDetail> =
        rpc("artist", buildJsonObject { put("id", id) })

    suspend fun radio(trackId: String, audioOnly: Boolean = true): Result<RadioResponse> =
        rpc(
            "radio",
            buildJsonObject {
                put("track_id", trackId)
                put("audio_only", audioOnly)
            },
        )

    suspend fun resolveStream(
        trackId: String,
        dataSaver: Boolean = false,
        bypassCache: Boolean = false,
        preferMp4: Boolean = false,
        warmChunk0: Boolean = !preferMp4,
    ): Result<ResolvedStreamInfo> =
        rpc(
            "resolve_stream",
            buildJsonObject {
                put("track_id", trackId)
                put("data_saver", dataSaver)
                put("bypass_cache", bypassCache)
                put("prefer_mp4", preferMp4)
                put("warm_chunk0", warmChunk0)
            },
        )

    suspend fun lyrics(track: Track, bypassCache: Boolean = false): Result<LyricsModel> =
        rpc(
            "lyrics",
            buildJsonObject {
                put("track", json.encodeToJsonElement(track))
                put("bypass_cache", bypassCache)
            },
        )

    suspend fun likedTracks(): Result<List<Track>> = rpc("liked_list")

    suspend fun toggleLike(track: Track): Result<ToggleLikeResponse> =
        rpc(
            "toggle_like",
            buildJsonObject {
                put("track", json.encodeToJsonElement(track))
            },
        )

    suspend fun recentTracks(): Result<List<Track>> = rpc("recent_list")

    suspend fun mostPlayedTracks(): Result<List<Track>> = rpc("most_played_list")

    suspend fun removeRecentTrack(trackId: String): Result<Boolean> =
        rpc("remove_recent_track", buildJsonObject { put("track_id", trackId) })

    suspend fun trackDetails(trackId: String): Result<Track> =
        rpc("track_details", buildJsonObject { put("track_id", trackId) })

    suspend fun recordPlay(track: Track, listenedS: Int): Result<Boolean> =
        rpc(
            "record_play",
            buildJsonObject {
                put("track", json.encodeToJsonElement(track))
                put("listened_s", listenedS)
            },
        )

    suspend fun localPlaylists(): Result<List<LocalPlaylist>> = rpc("playlists_list")

    suspend fun createPlaylist(name: String): Result<LocalPlaylist> =
        rpc("create_playlist", buildJsonObject { put("name", name) })

    suspend fun deletePlaylist(id: Long): Result<Boolean> =
        rpc("delete_playlist", buildJsonObject { put("id", id) })

    suspend fun localPlaylistTracks(id: Long): Result<LocalPlaylistTracksResponse> =
        rpc("playlist_tracks", buildJsonObject { put("id", id) })

    suspend fun addToPlaylist(playlistId: Long, track: Track): Result<Boolean> =
        rpc(
            "add_to_playlist",
            buildJsonObject {
                put("playlist_id", playlistId)
                put("track", json.encodeToJsonElement(track))
            },
        )

    suspend fun removeTrackFromPlaylist(playlistId: Long, pos: Int): Result<Boolean> =
        rpc(
            "playlist_remove_track",
            buildJsonObject {
                put("playlist_id", playlistId)
                put("pos", pos)
            },
        )

    suspend fun savedCollections(): Result<List<SavedCollection>> = rpc("saved_collections")

    suspend fun toggleSaveCollection(col: SavedCollection): Result<Boolean> =
        rpc(
            "toggle_save_collection",
            buildJsonObject {
                put("collection", json.encodeToJsonElement(col))
            },
        )

    suspend fun clearStreamCache(): Result<Boolean> = rpc("clear_stream_cache")

    suspend fun exportLibraryJson(): Result<String> = rpc("export_library")

    suspend fun importProgress(): Result<ImportProgressUi> = rpc("import_progress")

    suspend fun importFile(
        path: String,
        fileName: String,
        intoFavorites: Boolean,
    ): Result<ImportSummaryUi> = rpc(
        "import_file",
        buildJsonObject {
            put("path", path)
            put("file_name", fileName)
            put("into_favorites", intoFavorites)
        },
    )

    suspend fun importUrl(
        url: String,
        intoFavorites: Boolean,
    ): Result<ImportSummaryUi> = rpc(
        "import_url",
        buildJsonObject {
            put("url", url)
            put("into_favorites", intoFavorites)
        },
    )
}
