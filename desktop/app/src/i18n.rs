use crate::bridge::{AppWindow, I18n, MiniPlayerWindow, TrayMenuWindow};
use slint::ComponentHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiLang {
    En,
    It,
}

impl UiLang {
    pub fn from_setting(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "it" => Self::It,
            "en" => Self::En,
            _ => detect_system_lang(),
        }
    }

    pub fn setting_to_mode(raw: &str) -> i32 {
        match raw.trim().to_ascii_lowercase().as_str() {
            "en" => 1,
            "it" => 2,
            _ => 0,
        }
    }

    pub fn mode_to_setting(mode: i32) -> &'static str {
        match mode {
            1 => "en",
            2 => "it",
            _ => "system",
        }
    }

    pub fn pick<'a>(self, en: &'a str, it: &'a str) -> &'a str {
        match self {
            Self::En => en,
            Self::It => it,
        }
    }
}

#[cfg(windows)]
fn detect_system_lang() -> UiLang {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // Win32 LANGID primary language identifier 0x0010 == LANG_ITALIAN.
    let langid = unsafe { GetUserDefaultUILanguage() };
    if (langid & 0x03ff) == 0x10 {
        UiLang::It
    } else {
        UiLang::En
    }
}

#[cfg(not(windows))]
fn detect_system_lang() -> UiLang {
    let env_lang = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default()
        .to_ascii_lowercase();
    if env_lang.starts_with("it") {
        UiLang::It
    } else {
        UiLang::En
    }
}

pub fn apply_i18n(
    app: &AppWindow,
    mini: Option<&MiniPlayerWindow>,
    tray_menu: Option<&TrayMenuWindow>,
    lang: UiLang,
) {
    apply_to_global(&app.global::<I18n>(), lang);
    if let Some(m) = mini {
        apply_to_global(&m.global::<I18n>(), lang);
    }
    if let Some(t) = tray_menu {
        apply_to_global(&t.global::<I18n>(), lang);
    }
}

fn apply_to_global(s: &I18n<'_>, lang: UiLang) {
    let p = |en, it| lang.pick(en, it).into();

    s.set_cancel(p("Cancel", "Annulla"));
    s.set_save(p("Save", "Salva"));
    s.set_create(p("Create", "Crea"));
    s.set_done(p("Done", "Fine"));
    s.set_close(p("Close", "Chiudi"));
    s.set_retry(p("Retry", "Riprova"));
    s.set_play(p("Play", "Riproduci"));
    s.set_shuffle(p("Shuffle", "Casuale"));
    s.set_rename(p("Rename", "Rinomina"));
    s.set_delete(p("Delete", "Elimina"));
    s.set_clear(p("Clear", "Svuota"));
    s.set_reset(p("Reset", "Reset"));
    s.set_off(p("Off", "Off"));
    s.set_end_short(p("End", "Fine"));
    s.set_no_track(p("No track", "Nessun brano"));
    s.set_pick_something(p(
        "Pick something to listen to",
        "Scegli qualcosa da ascoltare",
    ));
    s.set_no_items(p("No items", "Nessun elemento"));

    s.set_nav_search(p("Search", "Cerca"));
    s.set_nav_home(p("Home", "Home"));
    s.set_nav_explore(p("Explore", "Esplora"));
    s.set_nav_liked(p("Liked", "Mi piace"));
    s.set_nav_recent(p("Recent", "Recenti"));
    s.set_nav_playlists(p("PLAYLISTS", "PLAYLIST"));
    s.set_nav_create_playlist(p("Create a playlist", "Crea una playlist"));
    s.set_nav_settings(p("Settings", "Impostazioni"));
    s.set_search_placeholder(p(
        "Search songs, albums, artists, playlists…",
        "Cerca brani, album, artisti, playlist…",
    ));
    s.set_liked_empty_title(p("No liked tracks yet", "Nessun brano nei Mi piace"));
    s.set_liked_empty_sub(p(
        "Tap the heart on any song to save it to your local library.",
        "Tocca il cuore su un brano per salvarlo nella tua libreria locale.",
    ));
    s.set_recent_empty_title(p("No recent listening history", "Nessun ascolto recente"));
    s.set_recent_empty_sub(p(
        "Tracks you play will show up here automatically.",
        "I brani riprodotti compariranno qui automaticamente.",
    ));

    s.set_tray_open(p("Open Musik", "Apri Musik"));
    s.set_tray_island_on(p("Active", "Attiva"));
    s.set_tray_island_off(p("Off", "Spenta"));
    s.set_tray_mute(p("Mute audio", "Disattiva audio"));
    s.set_tray_unmute(p("Unmute audio", "Riattiva audio"));
    s.set_tray_quit(p("Quit Musik", "Esci da Musik"));

    s.set_ctx_add_playlist(p("Add to playlist…", "Aggiungi a playlist…"));
    s.set_ctx_like(p("Add to Liked", "Aggiungi ai Mi piace"));
    s.set_ctx_unlike(p("Remove from Liked", "Rimuovi dai Mi piace"));
    s.set_ctx_play_next(p("Play next", "Riproduci dopo"));
    s.set_ctx_add_queue(p("Add to queue", "Aggiungi in coda"));
    s.set_ctx_start_radio(p("Start radio", "Avvia radio"));
    s.set_ctx_go_album(p("Go to album", "Vai all'album"));
    s.set_ctx_go_artist(p("Go to artist", "Vai all'artista"));
    s.set_ctx_copy_link(p("Copy link", "Copia link"));
    s.set_ctx_open_ytm(p("Open in YouTube Music", "Apri su YouTube Music"));

    s.set_home_empty_title(p("No content available", "Nessun contenuto disponibile"));
    s.set_home_empty_sub(p(
        "Press Ctrl+F to search songs, albums, or artists.",
        "Premi Ctrl+F per cercare brani, album o artisti.",
    ));
    s.set_home_quick_picks(p("Jump back in", "Riprendi ad ascoltare"));
    s.set_home_hero_kicker(p("FEATURED TODAY", "IN EVIDENZA OGGI"));
    s.set_explore_hero_kicker(p("DISCOVER NEW MUSIC", "SCOPRI NUOVA MUSICA"));
    s.set_home_listen_now(p("Play now", "Ascolta subito"));
    s.set_home_start_radio(p("Start radio", "Avvia radio"));
    s.set_home_top_artists(p("Your top artists", "I tuoi artisti preferiti"));
    s.set_home_heavy_rotation(p("Heavy rotation", "Più ascoltati"));

    s.set_search_filter_all(p("All", "Tutti"));
    s.set_search_filter_songs(p("Songs", "Brani"));
    s.set_search_filter_albums(p("Albums", "Album"));
    s.set_search_filter_artists(p("Artists", "Artisti"));
    s.set_search_filter_playlists(p("Playlists", "Playlist"));
    s.set_search_filter_videos(p("Videos", "Video"));
    s.set_search_recent_title(p("Recent searches", "Ricerche recenti"));
    s.set_search_clear_history(p("Clear history", "Cancella cronologia"));
    s.set_search_recently_played(p("Recently played", "Ascoltati di recente"));
    s.set_search_empty_title(p("Search YouTube Music", "Cerca su YouTube Music"));
    s.set_search_empty_sub(p(
        "Press Ctrl+F to search songs, albums, artists, or playlists.",
        "Premi Ctrl+F per cercare brani, album, artisti o playlist.",
    ));
    s.set_search_no_results_title(p("No results", "Nessun risultato"));
    s.set_search_no_results_sub(p(
        "Try a different keyword or filter.",
        "Prova con un'altra parola chiave o cambia filtro.",
    ));
    s.set_search_suggestions(p("Suggestions", "Suggerimenti"));
    s.set_search_top_result(p("Top result", "Risultato migliore"));

    s.set_artist_start_radio(p("Start artist radio", "Avvia radio artista"));
    s.set_artist_overview(p("Overview", "Panoramica"));
    s.set_artist_albums(p("Albums", "Album"));
    s.set_artist_singles(p("Singles & EPs", "Singoli ed EP"));
    s.set_artist_similar(p("Similar artists", "Artisti simili"));
    s.set_artist_popular(p("Popular tracks", "Brani più popolari"));
    s.set_artist_show_less(p("Show less", "Mostra meno"));
    s.set_artist_show_more(p("Show more", "Mostra altri"));
    s.set_artist_about(p("About", "Informazioni"));
    s.set_detail_saved(p("Saved", "Salvato"));
    s.set_detail_save(p("Save to library", "Salva in libreria"));
    s.set_detail_filter_placeholder(p("Filter this list…", "Filtra in questa lista…"));
    s.set_detail_no_tracks_found(p("No matching tracks", "Nessun brano trovato"));
    s.set_detail_no_tracks(p("No tracks", "Nessun brano"));
    s.set_detail_load_more(p("Load more tracks", "Carica altri brani"));
    s.set_detail_local_badge(p("LOCAL PLAYLIST", "PLAYLIST LOCALE"));
    s.set_detail_clear_filter_hint(p(
        "Try clearing the filter to view all tracks.",
        "Prova a svuotare il filtro per rivedere tutti i brani.",
    ));
    s.set_detail_add_tracks_hint(p(
        "Add tracks from the context menu (right-click or ⋯).",
        "Aggiungi brani dal menu contestuale (clic destro o ⋯).",
    ));
    s.set_badge_artist(p("ARTIST", "ARTISTA"));
    s.set_badge_song(p("SONG", "BRANO"));
    s.set_library_play_all(p("Play all", "Riproduci tutto"));
    s.set_library_filter_placeholder(p(
        "Filter by title, artist, or album…",
        "Filtra per titolo, artista o album…",
    ));
    s.set_library_saved_title(p("Saved albums & playlists", "Album e playlist salvati"));
    s.set_library_new_playlist(p("New local playlist", "Nuova playlist locale"));
    s.set_library_playlist_placeholder(p("Playlist name…", "Nome della playlist…"));

    s.set_lyrics_synced_prefix(p("Synced lyrics", "Testi sincronizzati"));
    s.set_lyrics_synced_short(p("Synced", "Sincronizzati"));
    s.set_lyrics_plain_short(p("Lyrics", "Testo"));
    s.set_lyrics_plain_none(p("Plain lyrics", "Testo non sincronizzato"));
    s.set_lyrics_not_found(p(
        "No lyrics found for this track",
        "Nessun testo trovato per questo brano",
    ));
    s.set_np_focus(p("Focus", "Focus"));
    s.set_np_exit_focus(p("Exit Focus", "Esci Focus"));
    s.set_np_lyrics_tab(p("Lyrics", "Testi"));
    s.set_np_up_next(p("Up next", "Prossimi brani"));
    s.set_queue_tab(p("Queue", "Coda"));
    s.set_queue_empty(p("Queue is empty", "La coda è vuota"));
    s.set_queue_from_radio(p("FROM RADIO", "DALLA RADIO"));
    s.set_queue_clear(p("Clear queue", "Svuota coda"));

    s.set_rename_playlist_title(p("Rename playlist", "Rinomina playlist"));
    s.set_rename_playlist_placeholder(p("New playlist name…", "Nuovo nome playlist…"));
    s.set_eq_title(p("Equalizer", "Equalizzatore"));
    s.set_eq_reset_flat(p("Reset Flat", "Reset Flat"));
    s.set_eq_night(p("Night", "Notte"));
    s.set_eq_treble(p("Treble", "Alti"));
    s.set_shortcuts_title(p("Keyboard shortcuts", "Scorciatoie da tastiera"));
    s.set_shortcuts_playback(p("PLAYBACK", "RIPRODUZIONE"));
    s.set_shortcuts_navigation(p("NAVIGATION & VIEWS", "NAVIGAZIONE E VISTE"));
    s.set_sc_play_pause(p("Play / Pause", "Riproduci / Pausa"));
    s.set_sc_space_key(p("Space", "Spazio"));
    s.set_sc_seek(p("Seek -5s / +5s", "Indietro / Avanti 5s"));
    s.set_sc_prev_next(p("Previous / Next track", "Brano prec. / succ."));
    s.set_sc_volume(p("Volume up / down", "Alza / Abbassa volume"));
    s.set_sc_like(p("Like current track", "Mi piace brano attivo"));
    s.set_sc_audio(p("Audio EQ & Sleep Timer", "Audio EQ & Sleep Timer"));
    s.set_sc_search(p("Focus search", "Cerca subito"));
    s.set_sc_sidebar(p("Expand / Collapse sidebar", "Espandi / Comprimi sidebar"));
    s.set_sc_history(p("Back / Forward page", "Indietro / Avanti pagina"));
    s.set_sc_lyrics(p("Toggle Lyrics pane", "Apri / Chiudi Testi"));
    s.set_sc_queue(p("Toggle Queue pane", "Apri / Chiudi Coda"));
    s.set_sc_focus(p("Focus Karaoke mode", "Modalità Focus Karaoke"));
    s.set_sc_island(p("Dynamic Island", "Dynamic Island"));
    s.set_sc_help(p("Show shortcuts", "Mostra scorciatoie"));
    s.set_sc_esc(p("Close overlays / Exit", "Chiudi pannelli / Esci"));
    s.set_picker_title(p("Save to playlists", "Salva nelle playlist"));
    s.set_picker_placeholder(p("New playlist…", "Nuova playlist…"));
    s.set_picker_empty(p(
        "No local playlists yet. Create one above to save this track.",
        "Nessuna playlist locale. Creane una qui sopra per salvare subito il brano.",
    ));
    s.set_update_title(p("Update available", "Aggiornamento disponibile"));
    s.set_update_default_notes(p(
        "Performance improvements, stability fixes, and new features.",
        "Miglioramenti alle prestazioni, stabilità e nuove funzioni.",
    ));
    s.set_update_open_github(p("Open on GitHub", "Apri su GitHub"));
    s.set_update_later(p("Later", "Più tardi"));
    s.set_update_download(p("Download & update", "Scarica e aggiorna"));
    s.set_update_downloading(p("Downloading…", "Scaricamento…"));
    s.set_ytdlp_title(p(
        "Download yt-dlp as fallback (Tier 3)?",
        "Scaricare yt-dlp come ripiego (Livello 3)?",
    ));
    s.set_ytdlp_desc(p(
        "Tiers L1 and L2 could not resolve this track. Musik can download yt-dlp.exe to %LocalAppData%\\GlassMusic\\tools to retry extraction.",
        "I livelli L1 e L2 non hanno potuto risolvere questo brano. Musik può scaricare yt-dlp.exe in %LocalAppData%\\GlassMusic\\tools per tentare l'estrazione.",
    ));
    s.set_ytdlp_confirm(p("Download yt-dlp", "Scarica yt-dlp"));

    s.set_st_title(p("Settings", "Impostazioni"));
    s.set_st_connect_title(p(
        "Musik Connect · Phone remote",
        "Musik Connect · Telecomando telefono",
    ));
    s.set_st_connect_enable(p(
        "Enable Musik Connect on local Wi-Fi",
        "Abilita Musik Connect su Wi-Fi locale",
    ));
    s.set_st_connect_desc(p(
        "Control playback, volume, search, queue, and synced lyrics from your phone (no account or cloud).",
        "Controlla riproduzione, volume, cerca brani, coda e testi sincronizzati dal telefono (nessun account o cloud).",
    ));
    s.set_st_connect_scan_title(p(
        "Scan the QR code with your phone",
        "Inquadra il QR dal telefono",
    ));
    s.set_st_connect_scan_desc(p(
        "Connect your phone to the same Wi-Fi network and scan with your camera. On Android/Chrome you can tap \"Add to Home Screen\" to use it as an app.",
        "Collega lo smartphone allo stesso Wi-Fi del PC e scansiona il codice con la fotocamera. Su Android/Chrome puoi toccare \"Aggiungi a schermata Home\" per usarla come app.",
    ));
    s.set_st_connect_copy(p("Copy link", "Copia link"));
    s.set_st_connect_regen(p("Regenerate QR", "Rigenera QR"));
    s.set_st_appearance_title(p("Appearance & glass", "Aspetto e vetro"));
    s.set_st_language(p("Language", "Lingua"));
    s.set_st_language_desc(p(
        "Follow Windows system language or force English / Italian.",
        "Segui la lingua di Windows oppure forza inglese o italiano.",
    ));
    s.set_st_system(p("System", "Sistema"));
    s.set_st_theme(p("Theme", "Tema"));
    s.set_st_theme_desc(p(
        "Follow Windows 11 or force dark / light theme.",
        "Segui Windows 11 oppure forza tema scuro o chiaro.",
    ));
    s.set_st_dark(p("Dark", "Scuro"));
    s.set_st_light(p("Light", "Chiaro"));
    s.set_st_accent(p("Accent color", "Colore accento"));
    s.set_st_accent_desc(p(
        "Dynamic from the active cover, Musik purple-magenta, or Windows accent.",
        "Dinamico dalla copertina attiva, viola-magenta Musik o accento di Windows.",
    ));
    s.set_st_dynamic(p("Dynamic", "Dinamico"));
    s.set_st_cover_intensity_prefix(p("Cover intensity", "Intensità copertina"));
    s.set_st_cover_intensity_desc(p(
        "0% = neutral/Mica backdrop; 80% = cover-tinted glass.",
        "0% = sfondo neutro/Mica; 80% = vetro tinto dalla copertina.",
    ));
    s.set_st_animations(p("Animations", "Animazioni"));
    s.set_st_animations_desc(p(
        "UI transitions and micro-animations, even if Windows animation effects are disabled.",
        "Transizioni e micro-animazioni dell'interfaccia, anche con gli effetti di animazione di Windows disattivati.",
    ));
    s.set_st_playback_title(p("Playback & Equalizer", "Riproduzione ed Equalizzatore"));
    s.set_st_audio_quality(p("Audio quality", "Qualità audio"));
    s.set_st_audio_quality_desc(p(
        "In-process libmpv · FFmpeg WASAPI decoder. High: Opus 160k (251) → AAC 128k (140). Saver: 50–70k.",
        "Decoder in-process libmpv · FFmpeg WASAPI. Alta: Opus 160k (251) → AAC 128k (140). Risparmio: 50–70k.",
    ));
    s.set_st_quality_high(p("High", "Alta"));
    s.set_st_quality_saver(p("Data saver", "Risparmio"));
    s.set_st_audio_only_radio(p("Audio-only radio", "Solo audio nella radio"));
    s.set_st_audio_only_radio_desc(p(
        "Prefers official audio tracks (Song) over UGC music videos.",
        "Preferisce tracce ufficiali (Song) rispetto a video musicali UGC.",
    ));
    s.set_st_replaygain(p(
        "Volume normalization (ReplayGain)",
        "Normalizzazione volume (ReplayGain)",
    ));
    s.set_st_replaygain_desc(p(
        "Applies replaygain=track in libmpv.",
        "Applica replaygain=track su libmpv.",
    ));
    s.set_st_eq(p(
        "Audio equalizer (6-band)",
        "Equalizzatore audio (6 bande)",
    ));
    s.set_st_eq_desc(p(
        "Native libmpv DSP filter at zero extra RAM. Pick a preset or fine-tune in dB.",
        "Filtro DSP nativo libmpv a costo RAM zero. Preset o regolazione fine in dB.",
    ));
    s.set_st_general_title(p(
        "General, Sleep Timer & lyrics",
        "Generale, Sleep Timer e testi",
    ));
    s.set_st_sleep_active_prefix(p("Sleep Timer (active:", "Sleep Timer (attivo:"));
    s.set_st_sleep_desc(p(
        "Automatically pauses playback when the timer expires.",
        "Mette automaticamente in pausa la riproduzione allo scadere del timer.",
    ));
    s.set_st_lyrics_offset_prefix(p("Global lyrics offset", "Offset globale testi"));
    s.set_st_lyrics_offset_desc(p(
        "Compensates Bluetooth audio latency without changing cached lyrics.",
        "Compensa la latenza Bluetooth senza alterare la cache dei testi.",
    ));
    s.set_st_island_title(p("Dynamic Island on desktop", "Dynamic Island sul desktop"));
    s.set_st_island_desc(p(
        "Shows the floating pill at the top-center of your screen (shortcut Ctrl+M).",
        "Mostra la pillola flottante in alto al centro dello schermo (scorciatoia Ctrl+M).",
    ));
    s.set_st_close_tray(p(
        "Minimize to tray on close",
        "Riduci nel tray alla chiusura",
    ));
    s.set_st_close_tray_desc(p(
        "Closing the window keeps playback running in the background.",
        "Chiudere la finestra continua la riproduzione in background.",
    ));
    s.set_st_autostart(p(
        "Launch automatically with Windows",
        "Avvio automatico con Windows",
    ));
    s.set_st_autostart_desc(p(
        "Registers Musik in HKCU\\…\\Run (current user only).",
        "Registra Musik in HKCU\\…\\Run (solo utente corrente).",
    ));
    s.set_st_shortcuts(p("Keyboard shortcuts", "Scorciatoie da tastiera"));
    s.set_st_shortcuts_desc(p(
        "View all keyboard shortcuts (Space, L, Q, H, F, E, Ctrl+F, ?).",
        "Visualizza l'elenco completo dei tasti rapidi (Spazio, L, Q, H, F, E, Ctrl+F, ?).",
    ));
    s.set_st_shortcuts_btn(p("Show shortcuts (?)", "Mostra scorciatoie (?)"));
    s.set_st_library_title(p(
        "Library, import & backup",
        "Libreria, importazione e backup",
    ));
    s.set_st_import_title(p(
        "Import from file or export backup",
        "Importa da file o esporta backup",
    ));
    s.set_st_import_desc(p(
        "Auto-detects SimpMusic / Metrolist / InnerTune / OuterTune (.backup), RiMusic / ViMusic (.db), Spotify CSV (Exportify), .m3u, and Musik (.json).",
        "Auto-rileva SimpMusic / Metrolist / InnerTune / OuterTune (.backup), RiMusic / ViMusic (.db), Spotify CSV (Exportify), .m3u e Musik (.json).",
    ));
    s.set_st_import_file_btn(p("Import file", "Importa file"));
    s.set_st_export_btn(p("Export JSON", "Esporta JSON"));
    s.set_st_import_link_title(p(
        "Import from Spotify or YouTube Music link",
        "Importa da link Spotify o YouTube Music",
    ));
    s.set_st_import_link_desc(p(
        "Paste a public Spotify playlist/album URL (no login needed) or a YouTube Music playlist URL.",
        "Incolla l'URL pubblico di una playlist o album Spotify (senza login) oppure di una playlist YouTube Music.",
    ));
    s.set_st_import_dest_playlist(p("Playlist", "Playlist"));
    s.set_st_import_dest_liked(p("Liked", "Mi piace"));
    s.set_st_import_link_placeholder(p(
        "https://open.spotify.com/playlist/... or https://music.youtube.com/playlist?list=...",
        "https://open.spotify.com/playlist/... oppure https://music.youtube.com/playlist?list=...",
    ));
    s.set_st_import_link_btn(p("Import link", "Importa link"));
    s.set_st_importing(p("Importing…", "Importazione…"));
    s.set_st_cache_prefix(p("Image disk cache:", "Cache immagini su disco:"));
    s.set_st_db_desc_prefix(p("SQLite database:", "Database SQLite:"));
    s.set_st_db_desc_suffix(p("(200 MB cap).", "(tetto 200 MB)."));
    s.set_st_clear_cache(p("Clear cache", "Svuota cache"));
    s.set_st_vacuum_db(p("Optimize DB", "Ottimizza DB"));
    s.set_st_about_title(p("About & diagnostics", "Informazioni e diagnostica"));
    s.set_st_update_avail_prefix(p("Update available: v", "Aggiornamento disponibile: v"));
    s.set_st_update_row_title(p(
        "App updates (GitHub Releases)",
        "Aggiornamenti app (GitHub Releases)",
    ));
    s.set_st_update_row_desc(p(
        "Silent automatic check every 30 days on launch (zero background tasks).",
        "Controllo automatico silenzioso ogni 30 giorni all'avvio (zero processi in background).",
    ));
    s.set_st_update_open_prefix(p("Open v", "Apri v"));
    s.set_st_update_check(p("Check for updates", "Verifica aggiornamenti"));
    s.set_st_update_checking(p("Checking…", "Controllo…"));
    s.set_st_engine_desc_prefix(p(
        "Audio engine: libmpv FFmpeg WASAPI · Last extraction:",
        "Motore audio: libmpv FFmpeg WASAPI · Ultima estrazione:",
    ));
    s.set_st_open_logs(p("Open logs", "Apri log"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lang_mapping() {
        assert_eq!(UiLang::from_setting("en"), UiLang::En);
        assert_eq!(UiLang::from_setting("it"), UiLang::It);
        assert_eq!(UiLang::setting_to_mode("system"), 0);
        assert_eq!(UiLang::setting_to_mode("en"), 1);
        assert_eq!(UiLang::setting_to_mode("it"), 2);
        assert_eq!(UiLang::mode_to_setting(0), "system");
        assert_eq!(UiLang::mode_to_setting(1), "en");
        assert_eq!(UiLang::mode_to_setting(2), "it");
    }
}
