package com.musik.app

import com.musik.app.connect.isLoopbackHost
import com.musik.app.connect.isPrivateLanHost
import com.musik.app.data.LyricLine
import com.musik.app.data.RemoteState
import com.musik.app.data.Track
import com.musik.app.data.computeInlineCompletionSuffix
import com.musik.app.data.findActiveLyricLine
import com.musik.app.data.formatDurationMs
import com.musik.app.data.resizeGoogleThumb
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MusikModelsTest {

    @Test
    fun testFindActiveLyricLineWithOffset() {
        val lines = listOf(
            LyricLine(1000L, "First"),
            LyricLine(5000L, "Second"),
            LyricLine(9000L, "Third"),
        )
        assertEquals(-1, findActiveLyricLine(lines, 500L))
        assertEquals(0, findActiveLyricLine(lines, 1000L))
        assertEquals(1, findActiveLyricLine(lines, 6200L))
        assertEquals(0, findActiveLyricLine(lines, 5200L, offsetMs = 500))
        assertEquals(2, findActiveLyricLine(lines, 12000L))
    }

    @Test
    fun testResizeGoogleThumbAndFormatDuration() {
        val raw = "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj"
        assertEquals("https://lh3.googleusercontent.com/abc=w168-h168-l90-rj", resizeGoogleThumb(raw, 168))
        assertEquals("0:00", formatDurationMs(0L))
        assertEquals("3:05", formatDurationMs(185_000L))
    }

    @Test
    fun testDecodeRemoteStateProtocolV1() {
        val json = Json { ignoreUnknownKeys = true }
        val raw = """
            {
              "protocol": 1,
              "device_name": "DESKTOP-OXI",
              "play_state": "playing",
              "pos_ms": 42000,
              "dur_ms": 210000,
              "volume": 0.75,
              "muted": false,
              "shuffle": true,
              "repeat": "all"
            }
        """.trimIndent()
        val st = json.decodeFromString<RemoteState>(raw)
        assertEquals("DESKTOP-OXI", st.deviceName)
        assertTrue(st.isPlaying)
        assertEquals(42000L, st.posMs)
        assertTrue(st.shuffle)
    }

    @Test
    fun testTrackEncodeDefaultsIncludesRustRequiredFields() {
        val json = Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }
        val track = Track(id = "abc123", title = "Test")
        val encoded = json.encodeToString(Track.serializer(), track)
        assertTrue(encoded.contains("\"explicit\":false"))
        assertTrue(encoded.contains("\"kind\":\"Song\""))
        assertTrue(encoded.contains("\"album\":null"))
        assertTrue(encoded.contains("\"duration_s\":0"))
    }

    @Test
    fun testComputeInlineCompletionSuffix() {
        assertEquals(
            "ychop",
            computeInlineCompletionSuffix("full", listOf("other", "fullychop", "full moon")),
        )
        assertEquals(
            " moon",
            computeInlineCompletionSuffix("Full", listOf("full moon")),
        )
        assertEquals(
            "",
            computeInlineCompletionSuffix("full", listOf("full", "ab")),
        )
        assertEquals(
            "",
            computeInlineCompletionSuffix("   ", listOf("fullychop")),
        )
    }

    @Test
    fun privateLanHostValidationAllowsOnlyLocalAddresses() {
        assertTrue(isLoopbackHost("127.0.0.1"))
        assertTrue(isLoopbackHost("localhost"))
        assertTrue(isLoopbackHost("::1"))
        assertTrue(isPrivateLanHost("192.168.1.42"))
        assertTrue(isPrivateLanHost("10.0.0.5"))
        assertTrue(isPrivateLanHost("172.16.4.8"))
        assertTrue(isPrivateLanHost("desktop.local"))
        assertFalse(isPrivateLanHost("172.32.0.1"))
        assertFalse(isPrivateLanHost("8.8.8.8"))
        assertFalse(isPrivateLanHost("example.com"))
    }
}
