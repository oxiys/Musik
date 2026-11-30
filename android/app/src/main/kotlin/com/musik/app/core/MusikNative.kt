package com.musik.app.core

import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Thin JNI gateway to `libmusik_core.so` (shared Rust crates: core, yt, lyrics, store).
 * All calls run off the main thread on `Dispatchers.IO`.
 */
object MusikNative {
    private val loaded = AtomicBoolean(false)
    private val initialized = AtomicBoolean(false)
    private val initMutex = Mutex()

    private fun ensureLibraryLoaded() {
        if (loaded.compareAndSet(false, true)) {
            System.loadLibrary("musik_core")
        }
    }

    suspend fun ensureInitialized(context: Context): Result<Unit> = withContext(Dispatchers.IO) {
        if (initialized.get()) return@withContext Result.success(Unit)
        initMutex.withLock {
            if (initialized.get()) return@withContext Result.success(Unit)
            runCatching {
                ensureLibraryLoaded()
                val appCtx = context.applicationContext
                val resp = nativeInit(appCtx, appCtx.filesDir.absolutePath)
                if (!resp.contains("\"ok\":true")) {
                    error("Native init failed: $resp")
                }
                initialized.set(true)
            }
        }
    }

    suspend fun call(method: String, payloadJson: String = "{}"): String =
        withContext(Dispatchers.IO) {
            if (!initialized.get()) {
                return@withContext """{"ok":false,"error":"Engine not initialized"}"""
            }
            nativeCall(method, payloadJson)
        }

    fun trimMemoryIfReady() {
        if (initialized.get()) {
            runCatching { nativeCall("trim_memory", "{}") }
        }
    }

    @JvmStatic
    private external fun nativeInit(context: Context, dataDir: String): String

    @JvmStatic
    private external fun nativeCall(method: String, payloadJson: String): String
}
