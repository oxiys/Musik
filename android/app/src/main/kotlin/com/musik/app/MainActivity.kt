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
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import com.musik.app.ui.MusikViewModel
import com.musik.app.ui.TrackMenuContext
import com.musik.app.ui.components.AppUpdateSheet
import com.musik.app.ui.components.FloatingMiniPlayer
import com.musik.app.ui.components.Mp3BottomNavBar
import com.musik.app.ui.components.MusikIcons
import com.musik.app.ui.components.NavTabItem
import com.musik.app.ui.components.TrackActionSheet
import com.musik.app.ui.screens.ConnectScreen
import com.musik.app.ui.screens.DetailScreen
import com.musik.app.ui.screens.HomeScreen
import com.musik.app.ui.screens.LibraryScreen
import com.musik.app.ui.screens.NowPlayingSheet
import com.musik.app.ui.screens.SearchScreen
import com.musik.app.ui.screens.SettingsScreen
import com.musik.app.ui.theme.MusikColors
import com.musik.app.ui.theme.MusikTheme

class MainActivity : ComponentActivity() {

    private val vm: MusikViewModel by viewModels()
    private var overlayGranted by mutableStateOf(false)
    private var pendingImportIntoFavorites: Boolean = false

    private val qrLauncher = registerForActivityResult(ScanContract()) { result ->
        val contents = result.contents
        if (!contents.isNullOrBlank()) {
            vm.connect.connectFromPairUrl(contents)
        }
    }

    private val folderPickerLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocumentTree(),
    ) { uri ->
        if (uri != null) {
            vm.setDownloadFolder(uri)
        }
    }

    private val importFileLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) {
            vm.importLibraryFromUri(uri, pendingImportIntoFavorites)
        }
    }

    private val exportLibraryLauncher = registerForActivityResult(
        ActivityResultContracts.CreateDocument("application/json"),
    ) { uri ->
        if (uri != null) {
            vm.exportLibraryToUri(uri)
        }
    }

    private val notifPermLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { /* Media notification displays cleanly when granted */ }

    override fun attachBaseContext(newBase: android.content.Context) {
        val wrapped = if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            com.musik.app.data.SettingsStore.wrapContextWithSavedLanguage(newBase)
        } else {
            newBase
        }
        super.attachBaseContext(wrapped)
    }

    override fun onStart() {
        super.onStart()
        (applicationContext as? MusikApplication)?.setAppForeground(true)
        overlayGranted = Settings.canDrawOverlays(this)
    }

    override fun onResume() {
        super.onResume()
        overlayGranted = Settings.canDrawOverlays(this)
        vm.onAppResumedForUpdate()
    }

    override fun onStop() {
        if (!isChangingConfigurations) {
            (applicationContext as? MusikApplication)?.setAppForeground(false)
        }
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
            val ui by vm.ui.collectAsStateWithLifecycle()
            val playback by vm.playbackState.collectAsStateWithLifecycle()
            val connectState by vm.connectState.collectAsStateWithLifecycle()
            val settings by vm.settingsState.collectAsStateWithLifecycle()
            val downloads by vm.downloadsState.collectAsStateWithLifecycle()
            val downloadingIds by vm.downloadingIds.collectAsStateWithLifecycle()
            val updateState by vm.updateState.collectAsStateWithLifecycle()
            val downloadedIds = remember(downloads) { downloads.keys }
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

            BackHandler(
                enabled = updateState.dialogOpen || ui.trackMenu.track != null || ui.nowPlayingOpen || ui.connectOpen || ui.detail.destination != null,
            ) {
                when {
                    updateState.dialogOpen -> vm.dismissUpdateDialog()
                    ui.trackMenu.track != null && ui.trackMenu.playlistMode -> vm.exitTrackPlaylistPicker()
                    ui.trackMenu.track != null -> vm.closeTrackMenu()
                    ui.nowPlayingOpen -> vm.openNowPlaying(false)
                    ui.connectOpen -> vm.openConnect(false)
                    ui.detail.destination != null -> vm.closeDetail()
                }
            }

            MusikTheme {
                val hasMiniPlayer = playback.currentTrack != null
                val contentBottomPad = if (hasMiniPlayer) 76.dp else 12.dp
                val navBottomPad = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
                val snackbarBottomPad = navBottomPad + if (hasMiniPlayer) 144.dp else 80.dp

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(MusikColors.BgBase),
                ) {
                    Column(modifier = Modifier.fillMaxSize()) {
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth(),
                        ) {
                            // Active Main Tab (lightweight RenderThread fade-through, 0% idle CPU)
                            AnimatedContent(
                                targetState = ui.activeTab,
                                transitionSpec = {
                                    (
                                        fadeIn(tween(180, easing = FastOutSlowInEasing)) +
                                            scaleIn(initialScale = 0.985f, animationSpec = tween(180, easing = FastOutSlowInEasing))
                                        ) togetherWith fadeOut(tween(110))
                                },
                                label = "mainTab",
                            ) { activeTab ->
                                when (activeTab) {
                                    "home" -> HomeScreen(
                                        ui = ui,
                                        currentTrackId = playback.currentTrack?.id,
                                        pcConnected = connectState.isConnected,
                                        onSetFeedMode = vm::setFeedMode,
                                        onRefresh = {
                                            if (ui.feedMode == 0) vm.refreshHome(forcePersonalRefresh = true) else vm.refreshExplore()
                                        },
                                        onOpenItem = vm::openShelfItem,
                                        onPlayTrack = { vm.playSingleWithRadio(it) },
                                        onTrackMore = { vm.openTrackMenu(it) },
                                        onOpenArtist = vm::openTrackArtist,
                                        onOpenConnect = { vm.openConnect(true) },
                                        bottomPadding = contentBottomPad,
                                    )
                                    "search" -> SearchScreen(
                                        ui = ui,
                                        currentTrackId = playback.currentTrack?.id,
                                        downloadedIds = downloadedIds,
                                        downloadingIds = downloadingIds,
                                        onQueryChange = vm::updateSearchQuery,
                                        onFilterChange = vm::setSearchFilter,
                                        onSubmit = { vm.submitSearch() },
                                        onAcceptSuggestion = vm::acceptSuggestion,
                                        onAcceptInline = vm::acceptInlineCompletion,
                                        onClearHistory = vm::clearSearchHistory,
                                        onOpenItem = vm::openShelfItem,
                                        onPlayTrack = { vm.playSingleWithRadio(it) },
                                        onToggleLike = vm::toggleLike,
                                        onToggleDownload = vm::toggleDownload,
                                        onRemoveRecent = vm::removeRecentTrack,
                                        onTrackMore = { tr, ctx -> vm.openTrackMenu(tr, context = ctx) },
                                        bottomPadding = contentBottomPad,
                                    )
                                    "library" -> LibraryScreen(
                                        ui = ui,
                                        currentTrackId = playback.currentTrack?.id,
                                        downloads = downloads,
                                        downloadedIds = downloadedIds,
                                        downloadingIds = downloadingIds,
                                        onPlayTracks = vm::playTracks,
                                        onToggleLike = vm::toggleLike,
                                        onToggleDownload = vm::toggleDownload,
                                        onCreatePlaylist = vm::createPlaylist,
                                        onDeletePlaylist = vm::deletePlaylist,
                                        onRemoveRecent = vm::removeRecentTrack,
                                        onOpenDetail = vm::openDetail,
                                        onTrackMore = { tr, ctx -> vm.openTrackMenu(tr, context = ctx) },
                                        bottomPadding = contentBottomPad,
                                    )
                                    "settings" -> SettingsScreen(
                                        settings = settings,
                                        downloads = downloads,
                                        importProgress = ui.importProgress,
                                        updateState = updateState,
                                        lyricsOffsetMs = playback.lyricsOffsetMs,
                                        pcConnected = connectState.isConnected,
                                        pcDeviceName = connectState.remote.deviceName,
                                        overlayGranted = overlayGranted,
                                        onPickDownloadFolder = { folderPickerLauncher.launch(null) },
                                        onResetDownloadFolder = vm::resetDownloadFolder,
                                        onClearCaches = vm::clearCaches,
                                        onImportFile = { intoFav ->
                                            pendingImportIntoFavorites = intoFav
                                            importFileLauncher.launch(arrayOf("*/*"))
                                        },
                                        onImportUrl = vm::importLibraryFromUrl,
                                        onExportLibrary = { exportLibraryLauncher.launch("musik-backup.json") },
                                        onSetDataSaver = vm::setDataSaver,
                                        onSetAudioOnlyRadio = vm::setAudioOnlyRadio,
                                        onSetSleepTimer = vm::setSleepTimer,
                                        onAdjustLyricsOffset = vm::adjustLyricsOffset,
                                        onSetDynamicIslandEnabled = vm::setDynamicIslandEnabled,
                                        onSetLanguage = { code -> vm.setLanguage(code, this@MainActivity) },
                                        onRequestOverlay = ::openOverlayPermissionSettings,
                                        onOpenConnect = { vm.openConnect(true) },
                                        onCheckUpdates = vm::checkForUpdatesManual,
                                        onOpenUpdateSheet = vm::openUpdateDialog,
                                        bottomPadding = contentBottomPad,
                                    )
                                }
                            }

                            // Collection / Artist Detail Overlay (smooth slide + fade, retains state on exit)
                            var lastDetail by remember { mutableStateOf(ui.detail) }
                            if (ui.detail.destination != null) {
                                lastDetail = ui.detail
                            }
                            androidx.compose.animation.AnimatedVisibility(
                                visible = ui.detail.destination != null,
                                enter = slideInHorizontally(tween(220, easing = FastOutSlowInEasing)) { it / 6 } +
                                    fadeIn(tween(190)),
                                exit = slideOutHorizontally(tween(160, easing = FastOutSlowInEasing)) { it / 6 } +
                                    fadeOut(tween(140)),
                            ) {
                                val shownDetail = if (ui.detail.destination != null) ui.detail else lastDetail
                                DetailScreen(
                                    detail = shownDetail,
                                    likedIds = ui.likedIds,
                                    currentTrackId = playback.currentTrack?.id,
                                    downloadedIds = downloadedIds,
                                    downloadingIds = downloadingIds,
                                    onBack = vm::closeDetail,
                                    onPlayTracks = vm::playTracks,
                                    onToggleLike = vm::toggleLike,
                                    onToggleDownload = vm::toggleDownload,
                                    onToggleSave = vm::toggleSaveCurrentCollection,
                                    onOpenItem = vm::openShelfItem,
                                    onRemoveLocalTrack = vm::removeTrackFromLocalPlaylist,
                                    onTrackMore = { tr, ctx, pos ->
                                        vm.openTrackMenu(tr, context = ctx, localPlaylistPos = pos)
                                    },
                                    bottomPadding = contentBottomPad,
                                )
                            }

                            // Musik Connect Overlay (smooth vertical slide + fade)
                            androidx.compose.animation.AnimatedVisibility(
                                visible = ui.connectOpen,
                                enter = slideInVertically(tween(220, easing = FastOutSlowInEasing)) { it / 10 } +
                                    fadeIn(tween(190)),
                                exit = slideOutVertically(tween(160, easing = FastOutSlowInEasing)) { it / 10 } +
                                    fadeOut(tween(140)),
                            ) {
                                ConnectScreen(
                                    connectState = connectState,
                                    connect = vm.connect,
                                    hasPhoneTrack = playback.currentTrack != null,
                                    onBack = { vm.openConnect(false) },
                                    onScanQr = ::launchQrScanner,
                                    onHandoffPcToPhone = vm::handoffPcToPhone,
                                    onHandoffPhoneToPc = vm::handoffPhoneToPc,
                                    bottomPadding = contentBottomPad,
                                )
                            }

                            // Floating Mini-Player (slides cleanly in/out; unmounted while opaque NowPlayingSheet covers screen)
                            var lastMiniTrack by remember { mutableStateOf(playback.currentTrack) }
                            if (playback.currentTrack != null) {
                                lastMiniTrack = playback.currentTrack
                            }
                            androidx.compose.animation.AnimatedVisibility(
                                visible = !ui.nowPlayingOpen && playback.currentTrack != null,
                                enter = slideInVertically(tween(220, easing = FastOutSlowInEasing)) { it } + fadeIn(tween(180)),
                                exit = slideOutVertically(tween(150, easing = FastOutSlowInEasing)) { it } + fadeOut(tween(120)),
                                modifier = Modifier.align(Alignment.BottomCenter),
                            ) {
                                val miniTrack = playback.currentTrack ?: lastMiniTrack
                                if (miniTrack != null) {
                                    FloatingMiniPlayer(
                                        track = miniTrack,
                                        isPlaying = playback.isPlaying,
                                        isLoading = playback.isLoading,
                                        durMs = playback.durMs,
                                        positionMsFlow = vm.positionMs,
                                        onOpenNowPlaying = { vm.openNowPlaying(true) },
                                        onTogglePlay = vm::togglePlayPause,
                                        onNext = vm::next,
                                        onPrevious = vm::previous,
                                    )
                                }
                            }
                        }

                        // Solid Bottom Navigation Bar occupying its own layout space
                        Mp3BottomNavBar(
                            tabs = listOf(
                                NavTabItem("home", stringResource(R.string.nav_home), MusikIcons.Home),
                                NavTabItem("search", stringResource(R.string.nav_search), MusikIcons.Search),
                                NavTabItem("library", stringResource(R.string.nav_library), MusikIcons.Library),
                                NavTabItem("settings", stringResource(R.string.nav_settings), MusikIcons.Settings),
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
                            positionMsFlow = vm.positionMs,
                            likedIds = ui.likedIds,
                            downloadedIds = downloadedIds,
                            downloadingIds = downloadingIds,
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
                            onToggleDownload = vm::toggleDownload,
                            onPlayQueueIndex = vm::playQueueIndex,
                            onAdjustLyricsOffset = vm::adjustLyricsOffset,
                            onFastTickChanged = vm::setFastPositionTick,
                            onRetryLyrics = vm::retryLyrics,
                            onHandoffToPc = vm::handoffPhoneToPc,
                            onOpenArtist = vm::openTrackArtist,
                            onOpenTrackMenu = { vm.openTrackMenu(it) },
                        )
                    }

                    // Track Context Menu & Multi-Playlist Picker (floats cleanly above everything)
                    var lastTrackMenu by remember { mutableStateOf(ui.trackMenu) }
                    if (ui.trackMenu.track != null) {
                        lastTrackMenu = ui.trackMenu
                    }
                    AnimatedVisibility(
                        visible = ui.trackMenu.track != null,
                        enter = fadeIn(tween(150)),
                        exit = fadeOut(tween(120)),
                    ) {
                        val activeMenu = if (ui.trackMenu.track != null) ui.trackMenu else lastTrackMenu
                        val menuTrack = activeMenu.track
                        if (menuTrack != null) {
                            TrackActionSheet(
                                menu = activeMenu,
                                playlists = ui.localPlaylists,
                                playlistCovers = ui.localPlaylistCovers,
                                isLiked = menuTrack.id in ui.likedIds,
                                isDownloaded = menuTrack.id in downloadedIds,
                                isDownloading = menuTrack.id in downloadingIds,
                                pcConnected = connectState.isConnected,
                                pcDeviceName = connectState.remote.deviceName,
                                onDismiss = vm::closeTrackMenu,
                                onOpenPlaylistPicker = vm::enterTrackPlaylistPicker,
                                onExitPlaylistPicker = vm::exitTrackPlaylistPicker,
                                onTogglePlaylist = vm::togglePlaylistSelection,
                                onCreatePlaylist = vm::createPlaylistAndSelect,
                                onSavePlaylists = vm::saveTrackPlaylistSelections,
                                onToggleLike = vm::toggleLike,
                                onToggleDownload = vm::toggleDownload,
                                onPlayNext = vm::enqueueNextTrack,
                                onAddToQueue = vm::enqueueLastTrack,
                                onStartRadio = { vm.playSingleWithRadio(it) },
                                onOpenArtist = vm::openTrackArtist,
                                onOpenAlbum = vm::openTrackAlbum,
                                onSendToPc = vm::handoffSpecificTrackToPc,
                                onRemoveContextual = {
                                    when (activeMenu.context) {
                                        TrackMenuContext.LOCAL_PLAYLIST ->
                                            activeMenu.localPlaylistPos?.let(vm::removeTrackFromLocalPlaylist)
                                        TrackMenuContext.RECENT ->
                                            vm.removeRecentTrack(menuTrack)
                                        TrackMenuContext.GENERAL -> Unit
                                    }
                                },
                            )
                        }
                    }

                    // In-App GitHub Releases Update Sheet (lazy 30-day check / manual check)
                    AnimatedVisibility(
                        visible = updateState.dialogOpen && updateState.available != null,
                        enter = fadeIn(tween(150)),
                        exit = fadeOut(tween(120)),
                    ) {
                        AppUpdateSheet(
                            state = updateState,
                            onDismiss = vm::dismissUpdateDialog,
                            onSkipVersion = vm::skipAvailableUpdate,
                            onDownloadAndInstall = vm::startUpdateDownload,
                            onCancelDownload = vm::cancelUpdateDownload,
                            onGrantInstallPermission = vm::openUpdateInstallPermission,
                            onLaunchPendingInstall = vm::launchPendingUpdateInstall,
                        )
                    }

                    // Toast Snackbar (strictly bounded to 3 lines so errors never obscure the screen)
                    SnackbarHost(
                        hostState = snackbarHost,
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .padding(horizontal = 16.dp)
                            .padding(bottom = snackbarBottomPad),
                    ) { data ->
                        Snackbar(
                            containerColor = MusikColors.SurfaceRaised,
                            contentColor = MusikColors.Text1,
                            shape = RoundedCornerShape(14.dp),
                        ) {
                            Text(
                                text = data.visuals.message,
                                maxLines = 3,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
    }

    private fun launchQrScanner() {
        val opts = ScanOptions().apply {
            setDesiredBarcodeFormats(ScanOptions.QR_CODE)
            setPrompt(getString(R.string.scan_qr_prompt))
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
