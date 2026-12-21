package com.musik.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject

@Serializable
data class RpcEnvelope<T>(
    val ok: Boolean = false,
    val data: T? = null,
    val error: String? = null,
)

@Serializable
data class ArtistRef(
    val id: String? = null,
    val name: String = "",
)

@Serializable
data class AlbumRef(
    val id: String? = null,
    val title: String = "",
)

@Serializable
data class Track(
    val id: String = "",
    val title: String = "",
    val artists: List<ArtistRef> = emptyList(),
    val album: AlbumRef? = null,
    @SerialName("duration_s") val durationS: Int = 0,
    val thumb: String = "",
    val explicit: Boolean = false,
    val kind: String = "Song",
) {
    val artistDisplay: String
        get() = artists.joinToString(", ") { it.name }.ifBlank { "Unknown artist" }

    fun hasValidArtist(): Boolean = artists.any {
        val clean = it.name.trim().lowercase()
        clean.isNotEmpty() &&
            clean !in setOf(
                "song", "video", "brano", "single", "singolo", "album",
                "episode", "episodio", "podcast", "playlist", "ep",
                "artista sconosciuto", "unknown artist",
            )
    }

    val primaryArtistId: String?
        get() = artists.firstOrNull { !it.id.isNullOrBlank() }?.id

    val albumTitle: String
        get() = album?.title.orEmpty()

    val albumId: String?
        get() = album?.id

    fun sizedThumb(px: Int): String = resizeGoogleThumb(thumb, px)
}

@Serializable
data class AlbumCard(
    val id: String = "",
    val title: String = "",
    val artist: String = "",
    val year: Int? = null,
    val thumb: String = "",
) {
    fun sizedThumb(px: Int): String = resizeGoogleThumb(thumb, px)
}

@Serializable
data class PlaylistCard(
    val id: String = "",
    val title: String = "",
    val author: String = "",
    @SerialName("track_count") val trackCount: Int? = null,
    val thumb: String = "",
) {
    fun sizedThumb(px: Int): String = resizeGoogleThumb(thumb, px)
}

@Serializable
data class ArtistCard(
    val id: String = "",
    val name: String = "",
    val subscribers: String? = null,
    val thumb: String = "",
) {
    fun sizedThumb(px: Int): String = resizeGoogleThumb(thumb, px)
}

/**
 * Rust externally-tagged `ShelfItem` enum:
 * `{"Track": {...}}`, `{"Album": {...}}`, `{"Playlist": {...}}`, `{"Artist": {...}}`.
 */
sealed class ShelfItemUi {
    data class TrackItem(val track: Track) : ShelfItemUi()
    data class AlbumItem(val album: AlbumCard) : ShelfItemUi()
    data class PlaylistItem(val playlist: PlaylistCard) : ShelfItemUi()
    data class ArtistItem(val artist: ArtistCard) : ShelfItemUi()

    val id: String
        get() = when (this) {
            is TrackItem -> track.id
            is AlbumItem -> album.id
            is PlaylistItem -> playlist.id
            is ArtistItem -> artist.id
        }

    val title: String
        get() = when (this) {
            is TrackItem -> track.title
            is AlbumItem -> album.title
            is PlaylistItem -> playlist.title
            is ArtistItem -> artist.name
        }

    val subtitle: String
        get() = when (this) {
            is TrackItem -> track.artistDisplay
            is AlbumItem -> listOfNotNull(album.artist.takeIf { it.isNotBlank() }, album.year?.toString()).joinToString(" · ")
            is PlaylistItem -> playlist.author
            is ArtistItem -> artist.subscribers.orEmpty()
        }

    val thumb: String
        get() = when (this) {
            is TrackItem -> track.sizedThumb(220)
            is AlbumItem -> album.sizedThumb(220)
            is PlaylistItem -> playlist.sizedThumb(220)
            is ArtistItem -> artist.sizedThumb(220)
        }

    val isArtist: Boolean get() = this is ArtistItem
}

@Serializable
data class RawShelf(
    val title: String = "",
    val items: List<JsonObject> = emptyList(),
)

data class ShelfUi(
    val title: String,
    val items: List<ShelfItemUi>,
)

@Serializable
data class RawSearchResults(
    val query: String = "",
    @SerialName("top_result") val topResult: JsonObject? = null,
    val tracks: List<Track> = emptyList(),
    val albums: List<AlbumCard> = emptyList(),
    val artists: List<ArtistCard> = emptyList(),
    val playlists: List<PlaylistCard> = emptyList(),
)

data class SearchResultsUi(
    val query: String = "",
    val topResult: ShelfItemUi? = null,
    val tracks: List<Track> = emptyList(),
    val albums: List<AlbumCard> = emptyList(),
    val artists: List<ArtistCard> = emptyList(),
    val playlists: List<PlaylistCard> = emptyList(),
)

@Serializable
data class RawSearchSuggestions(
    val query: String = "",
    val terms: List<String> = emptyList(),
    val items: List<JsonObject> = emptyList(),
)

data class SearchSuggestionsUi(
    val query: String = "",
    val terms: List<String> = emptyList(),
    val items: List<ShelfItemUi> = emptyList(),
)

fun computeInlineCompletionSuffix(query: String, candidates: List<String>): String {
    if (query.isBlank()) return ""
    for (candidate in candidates) {
        val clean = candidate.trim()
        if (clean.length > query.length && clean.startsWith(query, ignoreCase = true)) {
            return clean.substring(query.length)
        }
    }
    return ""
}

@Serializable
data class AlbumDetail(
    val id: String = "",
    val title: String = "",
    val artists: List<ArtistRef> = emptyList(),
    val year: Int? = null,
    val thumb: String = "",
    val tracks: List<Track> = emptyList(),
)

@Serializable
data class AlbumResponse(
    val album: AlbumDetail,
    val saved: Boolean = false,
)

@Serializable
data class PlaylistDetail(
    val id: String = "",
    val title: String = "",
    val author: String? = null,
    val thumb: String = "",
    val tracks: List<Track> = emptyList(),
    val continuation: String? = null,
)

@Serializable
data class PlaylistResponse(
    val playlist: PlaylistDetail,
    val saved: Boolean = false,
)

@Serializable
data class ArtistDetail(
    val id: String = "",
    val name: String = "",
    val description: String? = null,
    val thumb: String = "",
    @SerialName("top_tracks") val topTracks: List<Track> = emptyList(),
    val albums: List<AlbumCard> = emptyList(),
    val singles: List<AlbumCard> = emptyList(),
    @SerialName("similar_artists") val similarArtists: List<ArtistCard> = emptyList(),
)

@Serializable
data class RadioResponse(
    val tracks: List<Track> = emptyList(),
    val continuation: String? = null,
)

@Serializable
data class ResolvedStreamInfo(
    @SerialName("play_url") val playUrl: String = "",
    @SerialName("direct_url") val directUrl: String = "",
    val mime: String = "",
    val itag: Int = 0,
    @SerialName("bitrate_kbps") val bitrateKbps: Int = 0,
    val source: String = "",
) {
    val codecBadge: String
        get() {
            val codec = when {
                mime.contains("opus", ignoreCase = true) || itag == 251 || itag == 250 || itag == 249 -> "OPUS"
                mime.contains("mp4", ignoreCase = true) || mime.contains("aac", ignoreCase = true) || itag == 140 -> "AAC"
                else -> "AUDIO"
            }
            return if (bitrateKbps > 0) "$codec · ${bitrateKbps}k" else codec
        }
}

@Serializable
data class LyricLine(
    @SerialName("start_ms") val startMs: Long = 0L,
    val text: String = "",
)

@Serializable
data class LyricsModel(
    @SerialName("track_id") val trackId: String? = null,
    val kind: String = "None",
    val lines: List<LyricLine> = emptyList(),
    val plain: String = "",
    val provider: String = "",
) {
    val isSynced: Boolean get() = kind.equals("Synced", ignoreCase = true) && lines.isNotEmpty()
    val isPlain: Boolean get() = kind.equals("Plain", ignoreCase = true) && plain.isNotBlank()
}

@Serializable
data class ToggleLikeResponse(
    val liked: Boolean = false,
    @SerialName("liked_ids") val likedIds: List<String> = emptyList(),
)

@Serializable
data class LocalPlaylist(
    val id: Long = 0L,
    val name: String = "",
    @SerialName("created_at") val createdAt: Long = 0L,
    @SerialName("yt_id") val ytId: String? = null,
    @SerialName("track_count") val trackCount: Int = 0,
)

@Serializable
data class LocalPlaylistTracksResponse(
    val playlist: LocalPlaylist? = null,
    val tracks: List<Track> = emptyList(),
)

@Serializable
data class SavedCollection(
    @SerialName("yt_id") val ytId: String = "",
    val kind: String = "album",
    val title: String = "",
    val subtitle: String = "",
    val thumb: String = "",
    @SerialName("saved_at") val savedAt: Long = 0L,
)

// ---- Musik Connect Protocol v1 (Windows PC <-> Android) ----

@Serializable
data class RemoteTrack(
    val id: String = "",
    val title: String = "",
    val artist: String = "",
    val album: String = "",
    @SerialName("album_id") val albumId: String = "",
    @SerialName("artist_id") val artistId: String = "",
    @SerialName("duration_s") val durationS: Int = 0,
    @SerialName("thumb_url") val thumbUrl: String = "",
    @SerialName("cover_url") val coverUrl: String = "",
) {
    fun toDomainTrack(): Track = Track(
        id = id,
        title = title,
        artists = if (artist.isBlank()) emptyList() else listOf(
            ArtistRef(id = artistId.takeIf { it.isNotBlank() }, name = artist),
        ),
        album = album.takeIf { it.isNotBlank() }?.let {
            AlbumRef(id = albumId.takeIf { id -> id.isNotBlank() }, title = it)
        },
        durationS = durationS,
        thumb = coverUrl.ifBlank { thumbUrl },
    )
}

@Serializable
data class RemoteState(
    val protocol: Int = 1,
    @SerialName("device_name") val deviceName: String = "Musik PC",
    @SerialName("now_playing") val nowPlaying: RemoteTrack? = null,
    val liked: Boolean = false,
    @SerialName("play_state") val playState: String = "idle",
    @SerialName("play_when_ready") val playWhenReady: Boolean = false,
    @SerialName("pos_ms") val posMs: Long = 0L,
    @SerialName("dur_ms") val durMs: Long = 0L,
    @SerialName("updated_at_ms") val updatedAtMs: Long = 0L,
    val volume: Float = 0.8f,
    val muted: Boolean = false,
    val shuffle: Boolean = false,
    val repeat: String = "off",
    @SerialName("codec_badge") val codecBadge: String = "",
    @SerialName("eq_preset") val eqPreset: Int = 0,
    @SerialName("sleep_timer_active") val sleepTimerActive: Boolean = false,
    @SerialName("sleep_timer_mode") val sleepTimerMode: Int = 0,
    @SerialName("sleep_timer_label") val sleepTimerLabel: String = "",
    val accent: List<Int> = listOf(250, 45, 72),
    val queue: List<RemoteTrack> = emptyList(),
    @SerialName("queue_index") val queueIndex: Int? = null,
    @SerialName("lyrics_kind") val lyricsKind: String = "none",
    @SerialName("lyrics_provider") val lyricsProvider: String = "",
    @SerialName("lyrics_lines") val lyricsLines: List<LyricLine> = emptyList(),
    @SerialName("lyrics_plain") val lyricsPlain: String = "",
    @SerialName("lyrics_active_index") val lyricsActiveIndex: Int = -1,
) {
    val isPlaying: Boolean get() = playState.equals("playing", ignoreCase = true)
    val isLoading: Boolean get() = playState.equals("loading", ignoreCase = true) || playState.equals("buffering", ignoreCase = true)
}

@Serializable
data class WsServerMessage(
    val type: String = "",
    val state: RemoteState? = null,
    val message: String? = null,
    val data: JsonElement? = null,
)

enum class RepeatMode {
    OFF, ALL, ONE;

    fun next(): RepeatMode = when (this) {
        OFF -> ALL
        ALL -> ONE
        ONE -> OFF
    }
}

@Serializable
data class DownloadedTrack(
    val track: Track,
    val uri: String,
    val fileName: String,
    val sizeBytes: Long = 0L,
    val downloadedAtMs: Long = 0L,
)

data class AppSettingsUi(
    val dataSaver: Boolean = false,
    val audioOnlyRadio: Boolean = true,
    val sleepTimerMinutes: Int = 0,
    val lyricsOffsetMs: Int = 0,
    val dynamicIslandEnabled: Boolean = true,
    val downloadTreeUri: String? = null,
    val downloadFolderLabel: String = "",
    val language: String = "system",
)

@Serializable
data class ImportSummaryUi(
    @SerialName("source_label") val sourceLabel: String = "",
    @SerialName("liked_added") val likedAdded: Int = 0,
    @SerialName("playlists_added") val playlistsAdded: Int = 0,
    @SerialName("playlist_tracks_added") val playlistTracksAdded: Int = 0,
    @SerialName("saved_collections_added") val savedCollectionsAdded: Int = 0,
    @SerialName("unresolved_count") val unresolvedCount: Int = 0,
)

@Serializable
data class ImportProgressUi(
    val active: Boolean = false,
    val done: Int = 0,
    val total: Int = 0,
    val label: String = "",
)

fun resizeGoogleThumb(url: String, px: Int): String {
    if (url.isBlank() || px <= 0) return url
    val idx = url.indexOf("=w")
    if (idx > 0 && url.contains("googleusercontent.com")) {
        return "${url.substring(0, idx)}=w$px-h$px-l90-rj"
    }
    return url
}

fun formatDurationMs(ms: Long): String {
    val totalSecs = (ms.coerceAtLeast(0L)) / 1000L
    val mins = totalSecs / 60L
    val secs = totalSecs % 60L
    return "$mins:${secs.toString().padStart(2, '0')}"
}

fun formatDurationSec(sec: Int): String = formatDurationMs(sec.toLong() * 1000L)

fun findActiveLyricLine(lines: List<LyricLine>, posMs: Long, offsetMs: Int = 0): Int {
    if (lines.isEmpty()) return -1
    val adjusted = (posMs - offsetMs).coerceAtLeast(0L)
    var lo = 0
    var hi = lines.size
    while (lo < hi) {
        val mid = (lo + hi) ushr 1
        if (lines[mid].startMs <= adjusted) lo = mid + 1 else hi = mid
    }
    return lo - 1
}
