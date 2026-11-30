package com.musik.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import com.musik.app.ui.MusikViewModel
import com.musik.app.ui.components.DynamicIslandToast
import com.musik.app.ui.components.FloatingMiniPlayer
import com.musik.app.ui.components.Mp3BottomNavBar
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.NavTabItem
import com.musik.app.ui.screens.ConnectScreen
import com.musik.app.ui.screens.DetailScreen
import com.musik.app.ui.screens.HomeScreen
import com.musik.app.ui.screens.LibraryScreen
import com.musik.app.ui.screens.NowPlayingSheet
import com.musik.app.ui.screens.SearchScreen
import com.musik.app.ui.theme.MusikColors
import com.musik.app.ui.theme.MusikTheme

class MainActivity : ComponentActivity() {

    private val vm: MusikViewModel by viewModels()
    private var overlayGranted by mutableStateOf(false)

    private val qrLauncher = registerForActivityResult(ScanContract()) { result ->
        val contents = result.contents
        if (!contents.isNullOrBlank()) {
            val ok = vm.connect.connectFromPairUrl(contents)
            if (ok) {
                vm.showToast("Connessione a Musik PC in corso…")
            } else {
                vm.showToast("QR non riconosciuto come link Musik Connect")
            }
        }
    }

    private val notifPermLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { /* Media notification displays cleanly when granted */ }

    override fun onStart() {
        super.onStart()
        (applicationContext as? MusikApplication)?.isAppInForeground = true
        overlayGranted = Settings.canDrawOverlays(this)
    }

    override fun onResume() {
        super.onResume()
        overlayGranted = Settings.canDrawOverlays(this)
    }

    override fun onStop() {
        (applicationContext as? MusikApplication)?.isAppInForeground = false
        super.onStop()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            notifPermLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }

        setContent {
            val ui by vm.ui.collectAsState()
            val playback by vm.playbackState.collectAsState()
            val connectState by vm.connectState.collectAsState()
            val snackbarHost = remember { SnackbarHostState() }

            LaunchedEffect(ui.toast) {
                ui.toast?.let { msg ->
                    snackbarHost.showSnackbar(msg)
                    vm.consumeToast()
                }
            }

            LaunchedEffect(playback.error) {
                playback.error?.let { msg ->
                    snackbarHost.showSnackbar(msg)
                    vm.clearPlaybackError()
                }
            }

            BackHandler(enabled = ui.nowPlayingOpen || ui.detail.destination != null) {
                when {
                    ui.nowPlayingOpen -> vm.openNowPlaying(false)
                    ui.detail.destination != null -> vm.closeDetail()
                }
            }

            MusikTheme {
                val hasMiniPlayer = playback.currentTrack != null
                val bottomOverlayPad = if (hasMiniPlayer) 142.dp else 78.dp

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(MusikColors.BgBase),
                ) {
                    // Active Main Tab
                    when (ui.activeTab) {
                        "home" -> HomeScreen(
                            ui = ui,
                            pcConnected = connectState.isConnected,
                            pcName = connectState.remote.deviceName,
                            onSetFeedMode = vm::setFeedMode,
                            onRefresh = {
                                if (ui.feedMode == 0) vm.refreshHome() else vm.refreshExplore()
                            },
                            onOpenItem = vm::openShelfItem,
                            onOpenConnect = { vm.selectTab("connect") },
                            bottomPadding = bottomOverlayPad,
                        )
                        "search" -> SearchScreen(
                            ui = ui,
                            currentTrackId = playback.currentTrack?.id,
                            onQueryChange = vm::updateSearchQuery,
                            onFilterChange = vm::setSearchFilter,
                            onSubmit = { vm.submitSearch() },
                            onClearHistory = vm::clearSearchHistory,
                            onOpenItem = vm::openShelfItem,
                            onPlayTrack = { vm.playSingleWithRadio(it) },
                            onToggleLike = vm::toggleLike,
                            bottomPadding = bottomOverlayPad,
                        )
                        "library" -> LibraryScreen(
                            ui = ui,
                            currentTrackId = playback.currentTrack?.id,
                            onPlayTracks = vm::playTracks,
                            onToggleLike = vm::toggleLike,
                            onCreatePlaylist = vm::createPlaylist,
                            onDeletePlaylist = vm::deletePlaylist,
                            onOpenDetail = vm::openDetail,
                            bottomPadding = bottomOverlayPad,
                        )
                        "connect" -> ConnectScreen(
                            connectState = connectState,
                            connect = vm.connect,
                            hasPhoneTrack = playback.currentTrack != null,
                            overlayGranted = overlayGranted,
                            onRequestOverlay = ::openOverlayPermissionSettings,
                            onScanQr = ::launchQrScanner,
                            onHandoffPcToPhone = vm::handoffPcToPhone,
                            onHandoffPhoneToPc = vm::handoffPhoneToPc,
                            bottomPadding = bottomOverlayPad,
                        )
                    }

                    // Collection / Artist Detail Overlay
                    if (ui.detail.destination != null) {
                        DetailScreen(
                            detail = ui.detail,
                            likedIds = ui.likedIds,
                            currentTrackId = playback.currentTrack?.id,
                            onBack = vm::closeDetail,
                            onPlayTracks = vm::playTracks,
                            onToggleLike = vm::toggleLike,
                            onToggleSave = vm::toggleSaveCurrentCollection,
                            onOpenItem = vm::openShelfItem,
                            bottomPadding = bottomOverlayPad,
                        )
                    }

                    // Bottom Dock: Floating Mini-Player + MP3 Magnified Navigation Bar
                    Column(modifier = Modifier.align(Alignment.BottomCenter)) {
                        playback.currentTrack?.let { track ->
                            val dur = playback.durMs.coerceAtLeast(1L)
                            val prog = (playback.posMs.toFloat() / dur.toFloat()).coerceIn(0f, 1f)
                            FloatingMiniPlayer(
                                track = track,
                                isPlaying = playback.isPlaying,
                                isLoading = playback.isLoading,
                                progress = prog,
                                onOpenNowPlaying = { vm.openNowPlaying(true) },
                                onTogglePlay = vm::togglePlayPause,
                                onNext = vm::next,
                            )
                        }

                        Mp3BottomNavBar(
                            tabs = listOf(
                                NavTabItem("home", "Home", MusikIcons.Home),
                                NavTabItem("search", "Cerca", MusikIcons.Search),
                                NavTabItem("library", "Libreria", MusikIcons.Library),
                                NavTabItem("connect", "Connect", MusikIcons.Connect, badgeDot = connectState.isConnected),
                            ),
                            selectedId = ui.activeTab,
                            onSelect = vm::selectTab,
                        )
                    }

                    // Fullscreen Apple Music Now Playing Sheet (with MP3 Lyrics & PC Handoff)
                    AnimatedVisibility(
                        visible = ui.nowPlayingOpen && playback.currentTrack != null,
                        enter = slideInVertically { it },
                        exit = slideOutVertically { it },
                    ) {
                        NowPlayingSheet(
                            playback = playback,
                            likedIds = ui.likedIds,
                            pcConnected = connectState.isConnected,
                            pcDeviceName = connectState.remote.deviceName,
                            onClose = { vm.openNowPlaying(false) },
                            onTogglePlay = vm::togglePlayPause,
                            onPrev = vm::previous,
                            onNext = vm::next,
                            onSeekMs = vm::seekTo,
                            onToggleShuffle = vm::toggleShuffle,
                            onCycleRepeat = vm::cycleRepeat,
                            onToggleLike = vm::toggleLike,
                            onPlayQueueIndex = vm::playQueueIndex,
                            onAdjustLyricsOffset = vm::adjustLyricsOffset,
                            onHandoffToPc = vm::handoffPhoneToPc,
                        )
                    }

                    // Dynamic Island (Windows-style spring peek ONLY on track swap, then disappears completely)
                    DynamicIslandToast(
                        track = playback.currentTrack,
                        swapSeq = playback.trackSwapSeq,
                        isPlaying = playback.isPlaying,
                        isLoading = playback.isLoading,
                        onOpenNowPlaying = { vm.openNowPlaying(true) },
                        onTogglePlay = vm::togglePlayPause,
                        onNext = vm::next,
                        modifier = Modifier.align(Alignment.TopCenter),
                    )

                    // Toast Snackbar
                    SnackbarHost(
                        hostState = snackbarHost,
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .padding(bottom = bottomOverlayPad + 8.dp),
                    ) { data ->
                        Snackbar(
                            snackbarData = data,
                            containerColor = MusikColors.SurfaceRaised,
                            contentColor = Color.White,
                        )
                    }
                }
            }
        }
    }

    private fun launchQrScanner() {
        val opts = ScanOptions().apply {
            setDesiredBarcodeFormats(ScanOptions.QR_CODE)
            setPrompt("Inquadra il QR code di Musik Connect sul PC")
            setBeepEnabled(false)
            setOrientationLocked(false)
        }
        qrLauncher.launch(opts)
    }

    private fun openOverlayPermissionSettings() {
        val intent = Intent(
            Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
            Uri.parse("package:$packageName"),
        )
        runCatching { startActivity(intent) }
    }
}
