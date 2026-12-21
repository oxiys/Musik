package com.musik.app.connect

import android.content.Context
import android.net.Uri
import com.musik.app.R
import com.musik.app.data.RemoteState
import com.musik.app.data.Track
import com.musik.app.data.WsServerMessage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener

fun isLoopbackHost(rawHost: String): Boolean {
    val host = rawHost.trim().trim('[', ']').lowercase()
    return host == "127.0.0.1" || host == "localhost" || host == "::1"
}

/** True for loopback, RFC1918 IPv4, link-local IPv4, or mDNS `.local` hosts (zero DNS lookup). */
fun isPrivateLanHost(rawHost: String): Boolean {
    val host = rawHost.trim().trim('[', ']').lowercase()
    if (host.isEmpty()) return false
    if (isLoopbackHost(host) || host.endsWith(".local")) return true
    val parts = host.split('.')
    if (parts.size != 4) return false
    val octets = parts.map { p -> p.toIntOrNull()?.takeIf { it in 0..255 } ?: return false }
    return octets[0] == 10 ||
        (octets[0] == 172 && octets[1] in 16..31) ||
        (octets[0] == 192 && octets[1] == 168) ||
        (octets[0] == 169 && octets[1] == 254)
}

enum class ConnectStatus {
    DISCONNECTED,
    CONNECTING,
    CONNECTED,
    AUTH_REVOKED,
    ERROR,
}

data class ConnectUiState(
    val status: ConnectStatus = ConnectStatus.DISCONNECTED,
    val host: String = "",
    val port: Int = 47123,
    val token: String = "",
    val errorMessage: String? = null,
    val remote: RemoteState = RemoteState(),
) {
    val isConnected: Boolean get() = status == ConnectStatus.CONNECTED
    val hasSavedPeer: Boolean get() = host.isNotBlank() && token.isNotBlank()
}

/**
 * Zero-idle-battery WebSocket client for Musik Desktop (`crates/connect` protocol v1).
 * Connects strictly on user request (QR scan or "Connetti al PC") and closes cleanly on disconnect.
 */
class MusikConnectClient(
    context: Context,
    private val httpClient: OkHttpClient,
    private val json: Json,
) {
    private val appContext = context.applicationContext
    private val prefs = appContext.getSharedPreferences("musik_connect", Context.MODE_PRIVATE)
    private var ws: WebSocket? = null

    private val _state = MutableStateFlow(
        ConnectUiState(
            host = prefs.getString("host", "").orEmpty(),
            port = prefs.getInt("port", 47123),
            token = prefs.getString("token", "").orEmpty(),
        ),
    )
    val state: StateFlow<ConnectUiState> = _state.asStateFlow()

    /**
     * Parses a QR code or copied Musik Connect link such as:
     * `http://192.168.1.42:47123/?token=abcd1234...`
     */
    fun connectFromPairUrl(rawUrl: String): Boolean {
        val trimmed = rawUrl.trim()
        val normalized = if (trimmed.startsWith("http://") || trimmed.startsWith("https://") || trimmed.startsWith("ws://")) {
            trimmed
        } else {
            "http://$trimmed"
        }
        val uri = runCatching { Uri.parse(normalized) }.getOrNull() ?: return false
        val host = uri.host?.takeIf { it.isNotBlank() } ?: return false
        val port = if (uri.port > 0) uri.port else 47123
        val token = uri.getQueryParameter("token").orEmpty()
        if (token.isBlank()) {
            _state.update { it.copy(status = ConnectStatus.ERROR, errorMessage = appContext.getString(R.string.invalid_qr_token)) }
            return false
        }
        connect(host, port, token)
        return true
    }

    fun reconnectSaved() {
        val st = _state.value
        if (st.hasSavedPeer) {
            connect(st.host, st.port, st.token)
        }
    }

    fun connect(host: String, port: Int, token: String) {
        disconnect(keepSaved = true)

        if (!isPrivateLanHost(host)) {
            _state.update {
                it.copy(
                    status = ConnectStatus.ERROR,
                    errorMessage = appContext.getString(R.string.invalid_qr_token),
                )
            }
            return
        }

        prefs.edit()
            .putString("host", host)
            .putInt("port", port)
            .putString("token", token)
            .apply()

        _state.update {
            it.copy(
                status = ConnectStatus.CONNECTING,
                host = host,
                port = port,
                token = token,
                errorMessage = null,
            )
        }

        val wsUrl = "ws://$host:$port/ws?token=${Uri.encode(token)}"
        val req = Request.Builder().url(wsUrl).build()

        ws = httpClient.newWebSocket(
            req,
            object : WebSocketListener() {
                override fun onOpen(webSocket: WebSocket, response: Response) {
                    _state.update { it.copy(status = ConnectStatus.CONNECTED, errorMessage = null) }
                }

                override fun onMessage(webSocket: WebSocket, text: String) {
                    val env = runCatching { json.decodeFromString<WsServerMessage>(text) }.getOrNull() ?: return
                    when (env.type) {
                        "state" -> env.state?.let { remote ->
                            _state.update { it.copy(status = ConnectStatus.CONNECTED, remote = remote) }
                        }
                        "auth_revoked" -> {
                            _state.update {
                                it.copy(
                                    status = ConnectStatus.AUTH_REVOKED,
                                    errorMessage = appContext.getString(R.string.pc_token_revoked),
                                )
                            }
                            webSocket.close(1000, "revoked")
                        }
                    }
                }

                override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                    webSocket.close(1000, null)
                }

                override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                    if (ws === webSocket) {
                        ws = null
                        _state.update {
                            if (it.status == ConnectStatus.AUTH_REVOKED) it
                            else it.copy(status = ConnectStatus.DISCONNECTED)
                        }
                    }
                }

                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                    if (ws === webSocket) {
                        ws = null
                        val code = response?.code
                        val msg = if (code == 401 || code == 403) {
                            "Token non valido: inquadra il nuovo QR su Musik Desktop"
                        } else {
                            "PC non raggiungibile su $host:$port (verifica lo stesso Wi-Fi)"
                        }
                        _state.update {
                            it.copy(
                                status = if (code == 401) ConnectStatus.AUTH_REVOKED else ConnectStatus.ERROR,
                                errorMessage = msg,
                            )
                        }
                    }
                }
            },
        )
    }

    fun disconnect(keepSaved: Boolean = true) {
        ws?.close(1000, "client disconnect")
        ws = null
        if (!keepSaved) {
            prefs.edit().clear().apply()
            _state.value = ConnectUiState()
        } else {
            _state.update { it.copy(status = ConnectStatus.DISCONNECTED, errorMessage = null) }
        }
    }

    private fun send(obj: JsonObject) {
        ws?.send(json.encodeToString(JsonObject.serializer(), obj))
    }

    fun playPause() = send(buildJsonObject { put("cmd", "play_pause") })
    fun pause() = send(buildJsonObject { put("cmd", "pause") })
    fun next() = send(buildJsonObject { put("cmd", "next") })
    fun previous() = send(buildJsonObject { put("cmd", "previous") })
    fun seekMs(ms: Long) = send(buildJsonObject { put("cmd", "seek_ms"); put("ms", ms.coerceAtLeast(0L)) })
    fun setVolume(vol: Float) = send(buildJsonObject { put("cmd", "set_volume"); put("volume", vol.coerceIn(0f, 1f)) })
    fun toggleMute() = send(buildJsonObject { put("cmd", "toggle_mute") })
    fun toggleShuffle() = send(buildJsonObject { put("cmd", "toggle_shuffle") })
    fun cycleRepeat() = send(buildJsonObject { put("cmd", "cycle_repeat") })
    fun toggleLikeCurrent() = send(buildJsonObject { put("cmd", "toggle_like_current") })
    fun playQueueIndex(index: Int) = send(buildJsonObject { put("cmd", "play_queue_index"); put("index", index) })
    fun setEqPreset(preset: Int) = send(buildJsonObject { put("cmd", "set_eq_preset"); put("preset", preset) })
    fun setSleepTimer(mode: Int) = send(buildJsonObject { put("cmd", "set_sleep_timer"); put("mode", mode) })

    /** Handoff: starts playing the phone's current track on Musik Windows Desktop. */
    fun handoffTrackToPc(track: Track) = send(
        buildJsonObject {
            put("cmd", "play_track")
            put("track", json.encodeToJsonElement(track))
        },
    )
}
