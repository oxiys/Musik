package com.musik.app.core

import android.content.Context
import com.musik.app.data.SettingsStore
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.util.Locale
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
            try {
                ensureLibraryLoaded()
                val appCtx = context.applicationContext
                val prefs = appCtx.getSharedPreferences(SettingsStore.PREFS_NAME, Context.MODE_PRIVATE)
                val langCode = prefs.getString(SettingsStore.KEY_LANGUAGE, "system")
                val lang = SettingsStore.resolveLocale(langCode).language.ifBlank { "en" }
                val resp = nativeInit(appCtx, appCtx.filesDir.absolutePath, lang)
                if (!resp.contains("\"ok\":true")) {
                    error("Native init failed: $resp")
                }
                initialized.set(true)
                Result.success(Unit)
            } catch (ce: CancellationException) {
                throw ce
            } catch (err: Throwable) {
                Result.failure(err)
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

    fun resetNetworkIfReady() {
        if (initialized.get()) {
            runCatching { nativeCall("reset_network", "{}") }
        }
    }

    @JvmStatic
    private external fun nativeInit(context: Context, dataDir: String, lang: String): String

    @JvmStatic
    private external fun nativeCall(method: String, payloadJson: String): String
}
