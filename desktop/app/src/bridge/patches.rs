use super::*;

/// Right-sized decoded bitmap dimensions matching actual UI slot sizes (keeps crispness at
/// 125–150% DPI while cutting RGBA memory footprint ~45–55% vs oversized decodes).
const CARD_THUMB_PX: u32 = 168;
const LIST_THUMB_PX: u32 = 64;
const QUICK_THUMB_PX: u32 = 96;
const DETAIL_COVER_PX: u32 = 240;
const ARTIST_BANNER_PX: u32 = 480;
const MAX_HOME_TRACK_CACHE: usize = 256;

impl UiBridge {
    pub fn apply_patch(&mut self, patch: UiPatch) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let mini = self.mini.upgrade();

        match patch {
            UiPatch::NowPlaying { track, liked } => {
                self.current_track = track.clone();
                if let Some(ref smtc) = self.smtc {
                    let _ = smtc; // mutated below
                }
                if let Some(smtc) = self.smtc.as_mut() {
                    smtc.set_metadata(track.as_ref());
                }
                if let Some(ref tray) = self.tray {
                    if let Some(ref t) = track {
                        tray.update_now_playing(
                            &t.title,
                            &t.artist_display(),
                            self.current_play_state == PlayState::Playing,
                        );
                    } else {
                        tray.update_now_playing("", "", false);
                    }
                }
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    if let Some(ref t) = track {
                        np.set_has_track(true);
                        np.set_track_id(t.id.as_str().into());
                        np.set_title(t.title.as_str().into());
                        np.set_artist(t.artist_display().into());
                        np.set_album(t.album_title().unwrap_or("").into());
                        np.set_album_id(t.album_id().unwrap_or("").into());
                        np.set_artist_id(t.primary_artist_id().unwrap_or("").into());
                        np.set_liked(liked);
                        np.set_current_lyric("".into());
                    } else {
                        np.set_has_track(false);
                        np.set_track_id("".into());
                        let lang = UiLang::from_setting(&self.current_settings.language);
                        np.set_title(lang.pick("No track", "Nessun brano").into());
                        np.set_artist(
                            lang.pick(
                                "Pick something to listen to",
                                "Scegli qualcosa da ascoltare",
                            )
                            .into(),
                        );
                        np.set_album("".into());
                        np.set_liked(false);
                        np.set_has_cover(false);
                        np.set_current_lyric("".into());
                    }
                });
                if track.is_none() {
                    self.last_cover_rgba = None;
                    self.last_cover_accent = None;
                    self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                        np.set_codec_badge("".into());
                    });
                    self.apply_effective_accent();
                    self.recompute_backdrop();
                }
                self.sync_playing_flags_in_lists();
            }
            UiPatch::PlayState {
                state,
                play_when_ready,
            } => {
                self.current_play_state = state.clone();
                if let Some(smtc) = self.smtc.as_mut() {
                    smtc.set_playback(&state, self.current_pos_ms);
                }
                if let Some(ref tray) = self.tray
                    && let Some(ref t) = self.current_track
                {
                    tray.update_now_playing(
                        &t.title,
                        &t.artist_display(),
                        state == PlayState::Playing,
                    );
                }
                let is_playing = state == PlayState::Playing;
                let is_loading = state == PlayState::Loading;
                let is_buffering = state == PlayState::Buffering;
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    np.set_play_when_ready(play_when_ready);
                    np.set_is_playing(is_playing);
                    np.set_is_loading(is_loading);
                    np.set_is_buffering(is_buffering);
                });
            }
            UiPatch::Position { pos_ms, dur_ms } => {
                self.current_pos_ms = pos_ms;
                let pos_text: SharedString = format_duration_ms(pos_ms).into();
                let dur_text: SharedString = format_duration_ms(dur_ms).into();
                let rem_text: SharedString =
                    format!("-{}", format_duration_ms(dur_ms.saturating_sub(pos_ms))).into();
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    np.set_pos_ms(pos_ms as i32);
                    np.set_dur_ms(dur_ms as i32);
                    np.set_pos_text(pos_text.clone());
                    np.set_dur_text(dur_text.clone());
                    np.set_rem_text(rem_text.clone());
                });
                // Throttle SMTC timeline updates to every 5s
                if self.last_smtc_pos_sync.elapsed() >= Duration::from_secs(5) {
                    if let Some(smtc) = self.smtc.as_mut() {
                        smtc.set_playback(&self.current_play_state, pos_ms);
                    }
                    self.last_smtc_pos_sync = Instant::now();
                }
            }
            UiPatch::Volume { volume, muted } => {
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    np.set_volume(volume);
                    np.set_muted(muted);
                });
            }
            UiPatch::TrackInfo(info) => {
                let text = info
                    .as_ref()
                    .map(|i| {
                        format!(
                            "itag {} · {} kbps · {} · {}",
                            i.itag,
                            i.bitrate_kbps,
                            i.mime.split(';').next().unwrap_or(&i.mime),
                            i.source.label()
                        )
                    })
                    .unwrap_or_default();
                let badge = info
                    .as_ref()
                    .map(|i| {
                        let codec = if i.mime.contains("opus")
                            || i.itag == 251
                            || i.itag == 250
                            || i.itag == 249
                        {
                            "OPUS"
                        } else if i.mime.contains("mp4")
                            || i.mime.contains("aac")
                            || i.itag == 140
                            || i.itag == 139
                        {
                            "AAC"
                        } else {
                            "AUDIO"
                        };
                        if i.bitrate_kbps > 0 {
                            format!("{codec} · {}k", i.bitrate_kbps)
                        } else {
                            codec.to_owned()
                        }
                    })
                    .unwrap_or_default();
                let source_label = info.as_ref().map(|i| i.source.label()).unwrap_or_else(|| {
                    let lang = UiLang::from_setting(&self.current_settings.language);
                    String::from(lang.pick("None yet", "Nessuna riproduzione"))
                });
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    np.set_track_info_text(text.as_str().into());
                    np.set_codec_badge(badge.as_str().into());
                });
                app.global::<SettingsState>()
                    .set_last_extract_source(source_label.into());
            }
            UiPatch::Queue(snap) => {
                self.queue_tracks = snap.items.clone();
                let ui = app.global::<AppUi>();
                ui.set_queue_current_index(snap.current_index.map(|i| i as i32).unwrap_or(-1));
                ui.set_queue_radio_start(snap.radio_start_index.map(|i| i as i32).unwrap_or(-1));
                let cur_id = self.current_track.as_ref().map(|t| t.id.as_str());
                let rows: Vec<TrackRow> = snap
                    .items
                    .iter()
                    .map(|t| track_to_row(t, cur_id, &self.liked_set))
                    .collect();
                self.queue_model.set_vec(rows);
                self.spawn_list_thumbs(TrackListTarget::Queue, &snap.items, 0, LIST_THUMB_PX);

                let repeat_i = match snap.repeat {
                    RepeatMode::Off => 0,
                    RepeatMode::All => 1,
                    RepeatMode::One => 2,
                };
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    np.set_shuffle(snap.shuffle);
                    np.set_repeat_mode(repeat_i);
                });
            }
            UiPatch::Accent(rgb) => {
                self.last_cover_accent = Some(rgb);
                self.apply_effective_accent();
            }
            UiPatch::CoverBackdrop {
                width,
                height,
                rgba,
            } => {
                let img = rgba_to_slint_image(width, height, &rgba);
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    let use_b = !np.get_backdrop_use_b();
                    if use_b {
                        np.set_backdrop_b(img.clone());
                    } else {
                        np.set_backdrop_a(img.clone());
                    }
                    np.set_backdrop_use_b(use_b);
                    np.set_backdrop_has_image(true);
                });
            }
            UiPatch::CoverArt {
                width,
                height,
                rgba,
            } => {
                let img = rgba_to_slint_image(width, height, &rgba);
                self.last_cover_rgba = Some(downscale_rgba_max(width, height, &rgba, 96));
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    np.set_cover(img.clone());
                    np.set_has_cover(true);
                });
                self.recompute_backdrop();
            }
            UiPatch::Lyrics(model) => {
                self.lyrics_lines = model.lines.clone();
                let lyr = app.global::<LyricsState>();
                lyr.set_kind(model.kind.as_str().into());
                lyr.set_provider(model.provider.into());
                lyr.set_plain(model.plain.into());
                lyr.set_active_index(-1);
                let rows: Vec<LyricRow> = model
                    .lines
                    .into_iter()
                    .map(|l| LyricRow {
                        text: l.text.into(),
                        start_ms: l.start_ms as i32,
                    })
                    .collect();
                lyr.set_lines(ModelRc::from(Rc::new(VecModel::from(rows))));
                if model.kind != LyricsKind::Synced {
                    self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                        np.set_current_lyric("".into());
                    });
                }
            }
            UiPatch::LyricsActiveLine(idx) => {
                app.global::<LyricsState>().set_active_index(idx);
                let line_text = if idx >= 0 {
                    self.lyrics_lines
                        .get(idx as usize)
                        .map(|l| l.text.as_str())
                        .unwrap_or("")
                } else {
                    ""
                };
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    np.set_current_lyric(line_text.into());
                });
            }
            UiPatch::PageChanged {
                page,
                can_back,
                can_forward,
            } => {
                self.page_generation = self.page_generation.wrapping_add(1);
                let ui = app.global::<AppUi>();
                ui.set_can_back(can_back);
                ui.set_can_forward(can_forward);
                if !matches!(page, PageRef::NowPlaying) {
                    ui.set_focus_mode(false);
                }
                if !matches!(page, PageRef::Search { .. }) {
                    app.invoke_unfocus_search();
                }
                if !matches!(page, PageRef::Artist(_)) {
                    self.evict_artist_ui(&ui);
                }
                if !matches!(
                    page,
                    PageRef::Album(_) | PageRef::Playlist(_) | PageRef::LocalPlaylist(_)
                ) {
                    self.evict_detail_ui(&ui);
                }
                match page {
                    PageRef::Home => ui.set_active_page("home".into()),
                    PageRef::Explore => {
                        ui.set_active_page("explore".into());
                        if ui.get_explore_shelves().row_count() == 0 {
                            ui.set_explore_loading(true);
                        }
                    }
                    PageRef::Search { query, filter } => {
                        ui.set_active_page("search".into());
                        self.reset_library_filter(&ui);
                        if ui.get_search_query().as_str() != query.as_str() {
                            ui.set_search_query(query.as_str().into());
                        }
                        ui.set_search_filter(filter_to_int(filter));
                        if query.is_empty() {
                            self.clear_search_preview(&ui);
                        } else {
                            ui.set_search_loading(true);
                            ui.set_search_error("".into());
                            ui.set_search_empty_results(false);
                        }
                    }
                    PageRef::Album(id) => {
                        ui.set_active_page("album".into());
                        ui.set_detail_kind("album".into());
                        ui.set_detail_id(id.into());
                        ui.set_detail_loading(true);
                        ui.set_detail_error("".into());
                        self.reset_detail_filter(&ui);
                        self.detail_model.set_vec(Vec::new());
                    }
                    PageRef::Playlist(id) => {
                        ui.set_active_page("playlist".into());
                        ui.set_detail_kind("playlist".into());
                        ui.set_detail_id(id.into());
                        ui.set_detail_loading(true);
                        ui.set_detail_error("".into());
                        self.reset_detail_filter(&ui);
                        self.detail_model.set_vec(Vec::new());
                    }
                    PageRef::Artist(id) => {
                        ui.set_active_page("artist".into());
                        ui.set_artist_id(id.into());
                        ui.set_artist_loading(true);
                        ui.set_artist_error("".into());
                        ui.set_artist_show_all_tracks(false);
                    }
                    PageRef::Liked => {
                        ui.set_active_page("liked".into());
                        self.reset_library_filter(&ui);
                    }
                    PageRef::Recent => {
                        ui.set_active_page("recent".into());
                        self.reset_library_filter(&ui);
                    }
                    PageRef::LocalPlaylist(id) => {
                        ui.set_active_page("local-playlist".into());
                        ui.set_detail_kind("local".into());
                        ui.set_active_local_playlist_id(id as i32);
                        ui.set_detail_loading(true);
                        ui.set_detail_error("".into());
                        self.reset_detail_filter(&ui);
                    }
                    PageRef::NowPlaying => ui.set_active_page("now-playing".into()),
                    PageRef::Settings => ui.set_active_page("settings".into()),
                }
            }
            UiPatch::SearchPageActivated {
                can_back,
                can_forward,
            } => {
                self.page_generation = self.page_generation.wrapping_add(1);
                let ui = app.global::<AppUi>();
                ui.set_can_back(can_back);
                ui.set_can_forward(can_forward);
                ui.set_focus_mode(false);
                self.evict_artist_ui(&ui);
                self.evict_detail_ui(&ui);
                ui.set_active_page("search".into());
                self.reset_library_filter(&ui);
            }
            UiPatch::SearchLoading(loading) => {
                let ui = app.global::<AppUi>();
                ui.set_search_loading(loading);
                if loading {
                    ui.set_search_error("".into());
                }
            }
            UiPatch::HomeLoaded(res) => {
                let ui = app.global::<AppUi>();
                ui.set_home_loading(false);
                match res {
                    Ok(shelves) => {
                        ui.set_home_error("".into());
                        self.home_tracks_by_id.clear();
                        let model = self.build_shelves_model(&shelves);
                        ui.set_home_shelves(ModelRc::from(model));
                        let extra: Vec<Track> = self
                            .home_heavy_rotation_cache
                            .iter()
                            .chain(self.home_for_you_cache.iter())
                            .cloned()
                            .collect();
                        for tr in extra {
                            self.insert_home_track(tr);
                        }
                        self.spawn_shelf_thumbs(ShelfFeedTarget::Home, shelves);
                    }
                    Err(err) => ui.set_home_error(err.into()),
                }
            }
            UiPatch::HomePersonalized(personal) => {
                self.apply_home_personalization(&app, personal);
            }
            UiPatch::ExploreLoaded(res) => {
                let ui = app.global::<AppUi>();
                ui.set_explore_loading(false);
                match res {
                    Ok(shelves) => {
                        ui.set_explore_error("".into());
                        let model = self.build_shelves_model(&shelves);
                        ui.set_explore_shelves(ModelRc::from(model));
                        self.spawn_shelf_thumbs(ShelfFeedTarget::Explore, shelves);
                    }
                    Err(err) => ui.set_explore_error(err.into()),
                }
            }
            UiPatch::SearchLoaded { result, is_live } => {
                let ui = app.global::<AppUi>();
                let current_q = ui.get_search_query().to_string();
                match result {
                    Ok(sr) => {
                        if is_live && current_q.trim() != sr.query.trim() {
                            return;
                        }
                        ui.set_search_loading(false);
                        ui.set_search_error("".into());
                        self.search_results = Some(sr);
                        self.render_search_results(&ui);
                    }
                    Err(err) => {
                        if is_live && current_q.trim().is_empty() {
                            return;
                        }
                        ui.set_search_loading(false);
                        if self.search_results.is_none() {
                            ui.set_search_has_top_result(false);
                        }
                        ui.set_search_error(err.into());
                    }
                }
            }
            UiPatch::SearchSuggestionsLoaded(sug) => {
                let ui = app.global::<AppUi>();
                let current_q = ui.get_search_query().to_string();
                if current_q.trim() != sug.query.trim() {
                    return;
                }
                self.search_suggestions = sug.terms;
                self.search_suggestion_items = sug.items;
                self.sync_search_suggestion_chips(&ui, &current_q);

                // While full search results have not loaded yet, render instant top-result & track
                // previews returned directly by YouTube Music's suggestion endpoint (exact Android parity).
                if self.search_results.is_none() {
                    self.render_search_results(&ui);
                }
            }
            UiPatch::SearchHistory(items) => {
                self.search_history_cache = items.clone();
                let vec: Vec<SharedString> = items.into_iter().map(Into::into).collect();
                let ui = app.global::<AppUi>();
                ui.set_search_history(ModelRc::from(Rc::new(VecModel::from(vec))));
                let current_q = ui.get_search_query().to_string();
                self.recompute_search_inline_suffix(&ui, &current_q);
            }
            UiPatch::AlbumLoaded(res) => {
                let ui = app.global::<AppUi>();
                ui.set_detail_loading(false);
                match res {
                    Ok((al, saved)) => {
                        ui.set_detail_error("".into());
                        ui.set_detail_kind("album".into());
                        ui.set_detail_id(al.id.as_str().into());
                        ui.set_detail_title(al.title.as_str().into());
                        let artists = al
                            .artists
                            .iter()
                            .map(|a| a.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        ui.set_detail_subtitle(artists.as_str().into());
                        let meta = match al.year {
                            Some(y) => format!("{y} · {}", format_total_duration(&al.tracks)),
                            None => format_total_duration(&al.tracks),
                        };
                        ui.set_detail_meta(meta.into());
                        ui.set_detail_saved(saved);
                        ui.set_detail_has_more(false);
                        ui.set_detail_has_cover(false);

                        self.detail_collection = Some(SavedCollection {
                            yt_id: al.id.clone(),
                            kind: "album".into(),
                            title: al.title.clone(),
                            subtitle: artists,
                            thumb: al.thumb.clone(),
                            saved_at: 0,
                        });
                        self.detail_continuation = None;
                        self.detail_tracks = al.tracks.clone();
                        self.rebuild_filtered_detail();
                        self.spawn_detail_header_cover(al.thumb);
                    }
                    Err(err) => ui.set_detail_error(err.into()),
                }
            }
            UiPatch::PlaylistLoaded(res) => {
                let ui = app.global::<AppUi>();
                ui.set_detail_loading(false);
                match res {
                    Ok((pl, saved)) => {
                        ui.set_detail_error("".into());
                        ui.set_detail_kind("playlist".into());
                        ui.set_detail_id(pl.id.as_str().into());
                        ui.set_detail_title(pl.title.as_str().into());
                        let author = pl.author.clone().unwrap_or_else(|| "YouTube Music".into());
                        ui.set_detail_subtitle(author.as_str().into());
                        ui.set_detail_meta(format_total_duration(&pl.tracks).into());
                        ui.set_detail_saved(saved);
                        ui.set_detail_has_more(pl.continuation.is_some());
                        ui.set_detail_has_cover(false);

                        self.detail_collection = Some(SavedCollection {
                            yt_id: pl.id.clone(),
                            kind: "playlist".into(),
                            title: pl.title.clone(),
                            subtitle: author,
                            thumb: pl.thumb.clone(),
                            saved_at: 0,
                        });
                        self.detail_continuation = pl.continuation;
                        self.detail_tracks = pl.tracks.clone();
                        self.rebuild_filtered_detail();
                        self.spawn_detail_header_cover(pl.thumb);
                    }
                    Err(err) => ui.set_detail_error(err.into()),
                }
            }
            UiPatch::PlaylistAppended {
                tracks,
                continuation,
                ..
            } => {
                let start_idx = self.detail_tracks.len();
                self.detail_tracks.extend(tracks.clone());
                self.detail_continuation = continuation;
                let ui = app.global::<AppUi>();
                ui.set_detail_has_more(self.detail_continuation.is_some());
                ui.set_detail_meta(format_total_duration(&self.detail_tracks).into());
                if self.detail_filter.is_empty() && self.detail_sort == 0 {
                    // Incremental push (Section 9.3): NEVER replace the whole model!
                    let cur_id = self.current_track.as_ref().map(|t| t.id.as_str());
                    for (offset, t) in tracks.iter().enumerate() {
                        self.detail_view_indices.push(start_idx + offset);
                        self.detail_model
                            .push(track_to_row(t, cur_id, &self.liked_set));
                    }
                    self.spawn_list_thumbs(
                        TrackListTarget::Detail,
                        &tracks,
                        start_idx,
                        LIST_THUMB_PX,
                    );
                } else {
                    self.rebuild_filtered_detail();
                }
            }
            UiPatch::ArtistLoaded(res) => {
                let ui = app.global::<AppUi>();
                ui.set_artist_loading(false);
                match res {
                    Ok(ar) => {
                        ui.set_artist_error("".into());
                        ui.set_artist_id(ar.id.as_str().into());
                        ui.set_artist_name(ar.name.as_str().into());
                        ui.set_artist_desc(ar.description.unwrap_or_default().into());
                        ui.set_artist_has_banner(false);
                        ui.set_artist_accent(app.global::<Theme>().get_accent());

                        self.artist_tracks = ar.top_tracks.clone();
                        let cur_id = self.current_track.as_ref().map(|t| t.id.as_str());
                        self.artist_tracks_model.set_vec(
                            ar.top_tracks
                                .iter()
                                .map(|t| track_to_row(t, cur_id, &self.liked_set))
                                .collect::<Vec<_>>(),
                        );
                        self.spawn_list_thumbs(
                            TrackListTarget::Artist,
                            &ar.top_tracks,
                            0,
                            LIST_THUMB_PX,
                        );

                        let alb_m = Rc::new(VecModel::from(
                            ar.albums.iter().map(album_card_to_ui).collect::<Vec<_>>(),
                        ));
                        ui.set_artist_albums(ModelRc::from(alb_m));
                        self.spawn_card_thumbs(
                            CardListTarget::ArtistAlbums,
                            ar.albums.iter().map(|a| a.thumb.clone()).collect(),
                        );

                        let sin_m = Rc::new(VecModel::from(
                            ar.singles.iter().map(album_card_to_ui).collect::<Vec<_>>(),
                        ));
                        ui.set_artist_singles(ModelRc::from(sin_m));
                        self.spawn_card_thumbs(
                            CardListTarget::ArtistSingles,
                            ar.singles.iter().map(|a| a.thumb.clone()).collect(),
                        );

                        let sim_m = Rc::new(VecModel::from(
                            ar.similar_artists
                                .iter()
                                .map(artist_card_to_ui)
                                .collect::<Vec<_>>(),
                        ));
                        ui.set_artist_similar(ModelRc::from(sim_m));
                        self.spawn_card_thumbs(
                            CardListTarget::ArtistSimilar,
                            ar.similar_artists.iter().map(|a| a.thumb.clone()).collect(),
                        );

                        let expected_artist_id = ar.id.clone();
                        let dark_mode = self.dark_mode;
                        if !ar.thumb.is_empty() {
                            let images = self.images.clone();
                            let app_w = self.app.clone();
                            let url = ar.thumb;
                            let gen_ref = Arc::clone(&self.thumb_gen);
                            let expected_gen = gen_ref.load(Ordering::Relaxed);
                            self.rt.spawn(async move {
                                if let Some(img) = images.load(&url, ARTIST_BANNER_PX).await {
                                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                                        return;
                                    }
                                    let accent =
                                        extract_accent(&img.rgba, img.width, img.height, dark_mode);
                                    let _ = slint::invoke_from_event_loop(move || {
                                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                                            return;
                                        }
                                        if let Some(app) = app_w.upgrade() {
                                            let ui = app.global::<AppUi>();
                                            if ui.get_active_page().as_str() == "artist"
                                                && ui.get_artist_id().as_str() == expected_artist_id
                                            {
                                                ui.set_artist_banner(rgba_to_slint_image(
                                                    img.width, img.height, &img.rgba,
                                                ));
                                                ui.set_artist_has_banner(true);
                                                if let Some(rgb) = accent {
                                                    ui.set_artist_accent(Color::from_rgb_u8(
                                                        rgb.r, rgb.g, rgb.b,
                                                    ));
                                                }
                                            }
                                        }
                                    });
                                }
                            });
                        }
                    }
                    Err(err) => ui.set_artist_error(err.into()),
                }
            }
            UiPatch::LikedLoaded(tracks) => {
                self.liked_set = tracks.iter().map(|t| t.id.clone()).collect();
                self.liked_tracks = tracks;
                app.global::<AppUi>()
                    .set_liked_meta(format_total_duration(&self.liked_tracks).into());
                self.rebuild_filtered_liked();
                self.sync_liked_flags_in_lists();
                if let Some(ref cur) = self.current_track {
                    let is_liked = self.liked_set.contains(&cur.id);
                    self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                        np.set_liked(is_liked);
                    });
                }
            }
            UiPatch::RecentLoaded(tracks) => {
                self.recent_tracks = tracks;
                let ui = app.global::<AppUi>();
                ui.set_recent_meta(format_total_duration(&self.recent_tracks).into());
                self.rebuild_filtered_recent();
                self.rebuild_home_quick_items();
                let current_q = ui.get_search_query().to_string();
                self.recompute_search_inline_suffix(&ui, &current_q);
            }
            UiPatch::LocalPlaylists(pls) => {
                self.local_playlists_cache = pls.clone();
                // Preserve already-decoded covers when URL matches to avoid flicker on track add/remove
                let mut prev_covers: HashMap<String, Image> = HashMap::new();
                let existing = app.global::<AppUi>().get_local_playlists();
                if let Some(vm) = existing
                    .as_any()
                    .downcast_ref::<VecModel<PlaylistSummary>>()
                {
                    for i in 0..vm.row_count() {
                        if let Some(row) = vm.row_data(i)
                            && row.has_cover
                            && !row.thumb_url.is_empty()
                        {
                            prev_covers.insert(row.thumb_url.to_string(), row.cover);
                        }
                    }
                }
                let rows: Vec<PlaylistSummary> = pls
                    .iter()
                    .map(|p| {
                        let initial = playlist_monogram(&p.name);
                        let thumb = p.cover_thumb.clone().unwrap_or_default();
                        let existing_img = prev_covers.get(&thumb).cloned();
                        let has_cover = existing_img.is_some();
                        let unit = UiLang::from_setting(&self.current_settings.language)
                            .pick("tracks", "brani");
                        PlaylistSummary {
                            id: p.id as i32,
                            name: p.name.as_str().into(),
                            initial: initial.into(),
                            count_text: format!("{} {unit}", p.track_count).into(),
                            thumb_url: thumb.into(),
                            cover: existing_img.unwrap_or_default(),
                            has_cover,
                            selected: false,
                        }
                    })
                    .collect();
                app.global::<AppUi>()
                    .set_local_playlists(ModelRc::from(Rc::new(VecModel::from(rows))));
                if app.global::<AppUi>().get_playlist_picker_open() {
                    self.sync_picker_playlists(&app);
                }
                self.spawn_playlist_thumbs(pls);
            }
            UiPatch::PlaylistPickerLoaded {
                track,
                member_playlist_ids,
            } => {
                let ui = app.global::<AppUi>();
                ui.set_picker_track_id(track.id.as_str().into());
                ui.set_picker_track_title(track.title.as_str().into());
                ui.set_picker_track_artist(track.artist_display().into());
                ui.set_picker_track_has_cover(false);
                ui.set_picker_track_cover(Image::default());
                let thumb = track.thumb.clone();
                let tid = track.id.as_str().to_owned();
                self.picker_track = Some(track);
                self.picker_member_ids = member_playlist_ids;
                self.sync_picker_playlists(&app);
                ui.set_playlist_picker_open(true);

                if !thumb.is_empty() {
                    let images = self.images.clone();
                    let app_w = self.app.clone();
                    self.rt.spawn(async move {
                        if let Some(img) = images.load(&thumb, 96).await {
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(a) = app_w.upgrade() {
                                    let ui = a.global::<AppUi>();
                                    if ui.get_picker_track_id().as_str() == tid {
                                        ui.set_picker_track_cover(rgba_to_slint_image(
                                            img.width, img.height, &img.rgba,
                                        ));
                                        ui.set_picker_track_has_cover(true);
                                    }
                                }
                            });
                        }
                    });
                }
            }
            UiPatch::LocalPlaylistTracks { playlist, tracks } => {
                let ui = app.global::<AppUi>();
                ui.set_detail_loading(false);
                ui.set_detail_error("".into());
                ui.set_detail_kind("local".into());
                ui.set_active_local_playlist_id(playlist.id as i32);
                ui.set_detail_title(playlist.name.into());
                let lang = UiLang::from_setting(&self.current_settings.language);
                ui.set_detail_subtitle(lang.pick("Local library", "Libreria locale").into());
                ui.set_detail_meta(format_total_duration(&tracks).into());
                ui.set_detail_has_more(false);
                ui.set_detail_has_cover(false);
                self.detail_collection = None;
                self.detail_continuation = None;
                self.detail_tracks = tracks.clone();
                self.rebuild_filtered_detail();
                let cover_urls: Vec<String> = tracks.iter().map(|t| t.thumb.clone()).collect();
                self.spawn_detail_collage_cover(cover_urls);
            }
            UiPatch::SavedCollections(cols) => {
                self.saved_collections_cache = cols.clone();
                let model = Rc::new(VecModel::from(
                    cols.iter()
                        .map(|c| SavedCollectionRow {
                            yt_id: c.yt_id.as_str().into(),
                            kind: c.kind.as_str().into(),
                            title: c.title.as_str().into(),
                            subtitle: c.subtitle.as_str().into(),
                            thumb_url: c.thumb.as_str().into(),
                            cover: Image::default(),
                        })
                        .collect::<Vec<_>>(),
                ));
                app.global::<AppUi>()
                    .set_saved_collections(ModelRc::from(model));
                self.rebuild_home_quick_items();
                self.spawn_saved_collection_thumbs(cols);
            }
            UiPatch::Settings(s) => {
                let theme_changed = s.theme != self.current_settings.theme;
                let accent_mode_changed = s.accent_mode != self.current_settings.accent_mode;
                let intensity_changed = s.cover_intensity != self.current_settings.cover_intensity;
                let lang_changed = s.language != self.current_settings.language;
                let animations = s.animations;
                self.current_settings = s.clone();
                let lang_i = UiLang::setting_to_mode(&s.language);
                let theme_i = match s.theme {
                    ThemeMode::System => 0,
                    ThemeMode::Dark => 1,
                    ThemeMode::Light => 2,
                };
                let accent_i = match s.accent_mode {
                    AccentMode::Dynamic => 0,
                    AccentMode::Musik => 1,
                    AccentMode::System => 2,
                };
                let qual_i = match s.audio_quality {
                    AudioQuality::High => 0,
                    AudioQuality::DataSaver => 1,
                };
                let size_i = match s.mini_size {
                    MiniPlayerSize::Pill => 0,
                    MiniPlayerSize::Card => 1,
                    MiniPlayerSize::Square => 2,
                };
                let eq_preset_i = s.eq_preset.to_index();
                let eq = s.eq_bands;
                let apply_st = |st: SettingsState<'_>| {
                    st.set_language_mode(lang_i);
                    st.set_theme_mode(theme_i);
                    st.set_accent_mode(accent_i);
                    st.set_cover_intensity(i32::from(s.cover_intensity));
                    st.set_audio_quality(qual_i);
                    st.set_audio_only_radio(s.audio_only_radio);
                    st.set_replaygain(s.replaygain);
                    st.set_eq_preset(eq_preset_i);
                    st.set_eq_b0(i32::from(eq[0]));
                    st.set_eq_b1(i32::from(eq[1]));
                    st.set_eq_b2(i32::from(eq[2]));
                    st.set_eq_b3(i32::from(eq[3]));
                    st.set_eq_b4(i32::from(eq[4]));
                    st.set_eq_b5(i32::from(eq[5]));
                    st.set_close_to_tray(s.close_to_tray);
                    st.set_auto_start(s.auto_start);
                    st.set_mini_idle_transparency(s.mini_idle_transparency);
                    st.set_animations(s.animations);
                    st.set_mini_pinned(s.mini_pinned);
                    st.set_mini_size(size_i);
                    st.set_remote_enabled(s.remote_enabled);
                };
                apply_st(app.global::<SettingsState>());
                if lang_changed {
                    apply_i18n(
                        &app,
                        mini.as_ref(),
                        self.tray_menu.upgrade().as_ref(),
                        UiLang::from_setting(&s.language),
                    );
                }
                app.global::<Theme>().set_animations_enabled(animations);
                if let Some(ref m) = mini {
                    m.global::<Theme>().set_animations_enabled(animations);
                }
                if let Some(tm) = self.tray_menu.upgrade() {
                    tm.global::<Theme>().set_animations_enabled(animations);
                }
                app.global::<LyricsState>()
                    .set_offset_ms(s.lyrics_offset_ms);
                if let Some(ref m) = mini {
                    apply_st(m.global::<SettingsState>());
                    m.set_pinned(s.mini_pinned);
                    m.set_size_mode(size_i);
                    if m.get_window_visible() && !self.mini_initialized {
                        self.ensure_mini_window_configured(m);
                    }
                }
                if let Some(mh) = self.mini_hwnd {
                    set_window_topmost(mh as *mut c_void, s.mini_pinned);
                }
                if theme_changed {
                    self.refresh_system_theme();
                } else if accent_mode_changed {
                    self.apply_effective_accent();
                    self.recompute_backdrop();
                } else if intensity_changed {
                    self.recompute_backdrop();
                }
            }
            UiPatch::StorageStats {
                img_cache_bytes,
                db_bytes,
            } => {
                let st = app.global::<SettingsState>();
                st.set_storage_img_text(format_bytes(img_cache_bytes).into());
                st.set_storage_db_text(format_bytes(db_bytes).into());
            }
            UiPatch::HealthBanner(status) => {
                let ui = app.global::<AppUi>();
                match status {
                    Some(hs) if !hs.ok => {
                        ui.set_health_banner_text(hs.message.into());
                        ui.set_health_banner_visible(true);
                    }
                    _ => ui.set_health_banner_visible(false),
                }
            }
            UiPatch::UpdateAvailable(info) => {
                let st = app.global::<SettingsState>();
                match info {
                    Some(upd) => {
                        st.set_update_available(true);
                        st.set_update_version(upd.version.as_str().into());
                        st.set_update_changelog(upd.changelog.as_str().into());
                        st.set_update_size_text(if upd.asset_size_bytes > 0 {
                            format_bytes(upd.asset_size_bytes).into()
                        } else {
                            "".into()
                        });
                        st.set_update_has_zip(upd.download_url.is_some());
                        st.set_update_dialog_open(true);
                        self.pending_update = Some(upd);
                    }
                    None => {
                        st.set_update_available(false);
                        st.set_update_version("".into());
                        st.set_update_changelog("".into());
                        st.set_update_size_text("".into());
                        st.set_update_has_zip(false);
                        self.pending_update = None;
                    }
                }
            }
            UiPatch::UpdateStatus {
                checking,
                downloading,
                progress_pct,
                status_text,
            } => {
                let st = app.global::<SettingsState>();
                st.set_update_checking(checking);
                st.set_update_downloading(downloading);
                st.set_update_progress(i32::from(progress_pct));
                st.set_update_status_text(status_text.into());
            }
            UiPatch::PromptYtDlp => {
                app.global::<AppUi>().set_ytdlp_prompt_visible(true);
            }
            UiPatch::Toast(msg) => {
                let ui = app.global::<AppUi>();
                ui.set_toast_text(msg.into());
                ui.set_toast_visible(true);
                let app_w = self.app.clone();
                self.toast_timer
                    .start(TimerMode::SingleShot, Duration::from_secs(4), move || {
                        if let Some(a) = app_w.upgrade() {
                            a.global::<AppUi>().set_toast_visible(false);
                        }
                    });
            }
            UiPatch::ImportProgress {
                active,
                done,
                total,
                label,
            } => {
                let st = app.global::<SettingsState>();
                st.set_import_active(active);
                st.set_import_done(done as i32);
                st.set_import_total(total as i32);
                st.set_import_status(label.into());
                if !active && done > 0 && done >= total {
                    st.set_import_url("".into());
                }
            }
            UiPatch::SleepTimer {
                active,
                label,
                mode_index,
            } => {
                let text: SharedString = label.into();
                self.update_now_playing_globals(&app, mini.as_ref(), |np| {
                    np.set_sleep_timer_active(active);
                    np.set_sleep_timer_text(text.clone());
                    np.set_sleep_timer_mode(mode_index);
                });
            }
            UiPatch::RemoteStatus {
                enabled,
                listening,
                pair_url,
                display_addr,
                clients_count,
                qr_rgba,
                qr_size,
                error,
            } => {
                let st = app.global::<SettingsState>();
                st.set_remote_enabled(enabled);
                st.set_remote_listening(listening);
                st.set_remote_pair_url(pair_url.into());
                st.set_remote_addr(display_addr.into());
                st.set_remote_clients_count(clients_count as i32);
                let lang = UiLang::from_setting(&self.current_settings.language);
                let status_text = if !enabled {
                    String::from(lang.pick("Disabled", "Disattivato"))
                } else if let Some(err) = error {
                    format!("{}: {err}", lang.pick("Error", "Errore"))
                } else if !listening {
                    String::from(lang.pick("Starting…", "Avvio…"))
                } else if clients_count == 0 {
                    String::from(lang.pick("Listening on Wi-Fi", "In ascolto su Wi-Fi"))
                } else if clients_count == 1 {
                    String::from(lang.pick("1 phone connected", "1 telefono connesso"))
                } else {
                    match lang {
                        UiLang::En => format!("{clients_count} devices connected"),
                        UiLang::It => format!("{clients_count} dispositivi connessi"),
                    }
                };
                st.set_remote_status_text(status_text.into());
                if qr_size > 0 && !qr_rgba.is_empty() {
                    st.set_remote_qr(rgba_to_slint_image(qr_size, qr_size, &qr_rgba));
                    st.set_remote_has_qr(true);
                } else {
                    st.set_remote_qr(Image::default());
                    st.set_remote_has_qr(false);
                }
            }
            UiPatch::MiniPlayerVisible(show) => {
                app.global::<SettingsState>().set_mini_visible(show);
                if let Some(tm) = self.tray_menu.upgrade() {
                    tm.set_mini_visible(show);
                }
                if let Some(ref m) = mini {
                    if show {
                        let (w, h) = (ISLAND_CANVAS_W, ISLAND_CANVAS_H);
                        let size_i = match self.current_settings.mini_size {
                            MiniPlayerSize::Pill => 0,
                            MiniPlayerSize::Card => 1,
                            MiniPlayerSize::Square => 2,
                        };
                        m.set_size_mode(size_i);
                        m.set_pinned(self.current_settings.mini_pinned);
                        m.window()
                            .set_size(slint::LogicalSize::new(w as f32, h as f32));
                        let _ = m.show();
                        m.set_window_visible(true);
                        m.invoke_focus_keys();
                        self.ensure_mini_window_configured(m);
                        if let Some(mh) = self.mini_hwnd {
                            focus_window(mh as *mut c_void);
                        } else {
                            let weak_self = self.self_weak.clone();
                            let mini_w = self.mini.clone();
                            self.mini_attach_timer.start(
                                TimerMode::SingleShot,
                                Duration::from_millis(45),
                                move || {
                                    if let (Some(br_rc), Some(m)) =
                                        (weak_self.upgrade(), mini_w.upgrade())
                                    {
                                        let mut br = br_rc.borrow_mut();
                                        br.ensure_mini_window_configured(&m);
                                        if let Some(mh) = br.mini_hwnd {
                                            focus_window(mh as *mut c_void);
                                        }
                                        m.invoke_focus_keys();
                                    }
                                },
                            );
                        }
                    } else {
                        m.set_window_visible(false);
                        m.set_window_hovered(false);
                        m.invoke_reset_state();
                        self.mini_drag_anchor = None;
                        self.mini_drag_moved = false;
                        let _ = m.hide();
                    }
                }
            }
            UiPatch::ShowMainWindow => {
                self.hide_tray_menu();
                let _ = app.show();
                app.global::<NowPlaying>().set_window_visible(true);
                app.window().set_minimized(false);
                if let Some(mh) = self.main_hwnd {
                    focus_window(mh as *mut c_void);
                }
            }
            UiPatch::ReleaseHiddenUiMemory => {
                let ui = app.global::<AppUi>();
                self.release_hidden_ui_memory(&ui);
            }
            UiPatch::RestoreHiddenUiThumbs => {
                self.restore_hidden_ui_thumbs();
            }
            UiPatch::QuitApp => {
                self.hide_tray_menu();
                if let Some(ref m) = mini {
                    let _ = m.hide();
                }
                let _ = app.hide();
                let _ = slint::quit_event_loop();
            }
        }
    }

    fn ensure_mini_window_configured(&mut self, mini: &MiniPlayerWindow) {
        if self.mini_initialized {
            if let Some(mh) = self.mini_hwnd {
                configure_island_window(mh as *mut c_void, self.current_settings.mini_pinned);
                let ref_hwnd = self.main_hwnd.unwrap_or(mh);
                let (ax, ay) = island_anchor_position(
                    ref_hwnd as *mut c_void,
                    mh as *mut c_void,
                    ISLAND_CANVAS_W,
                );
                let _ = move_and_resize_window_logical(
                    mh as *mut c_void,
                    ax,
                    ay,
                    ISLAND_CANVAS_W,
                    ISLAND_CANVAS_H,
                );
                self.island_region = None;
                self.apply_island_region(
                    mini.get_target_w(),
                    mini.get_target_h(),
                    mini.get_target_r(),
                );
            }
            return;
        }
        let Some(mh) = extract_hwnd(mini.window()) else {
            return;
        };
        self.mini_hwnd = Some(mh);
        self.mini_initialized = true;

        // Install subclass BEFORE changing frame styles so WM_NCCALCSIZE / WM_NCPAINT /
        // WM_NCHITTEST are immediately suppressed from the very first SWP_FRAMECHANGED.
        let mini_w_hover = self.mini.clone();
        install_island_subclass(
            mh as *mut c_void,
            Arc::new(move |hovered| {
                let mw = mini_w_hover.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(m) = mw.upgrade() {
                        m.set_window_hovered(hovered);
                    }
                });
            }),
        );

        // Convert to pure WS_POPUP tool window with zero caption/border chrome so Windows
        // can NEVER draw a classic titlebar over the Dynamic Island on click or SetWindowRgn.
        configure_island_window(mh as *mut c_void, self.current_settings.mini_pinned);

        let (w, h) = (ISLAND_CANVAS_W, ISLAND_CANVAS_H);
        mini.window()
            .set_size(slint::LogicalSize::new(w as f32, h as f32));
        let ref_hwnd = self.main_hwnd.unwrap_or(mh);
        let (ax, ay) = island_anchor_position(ref_hwnd as *mut c_void, mh as *mut c_void, w);
        let (fx, fy) = move_and_resize_window_logical(mh as *mut c_void, ax, ay, w, h);

        // Shape the hit region to the island's current target before the first frame.
        self.island_region = None;
        self.apply_island_region(
            mini.get_target_w(),
            mini.get_target_h(),
            mini.get_target_r(),
        );
        info!(x = fx, y = fy, w, h, "Dynamic Island window configured");
    }

    /// Restricts the island window's Win32 hit region tightly to the visible rounded pill:
    /// - Updates exact `0px`-padded rounded-pill hover bounds immediately so `WM_MOUSEMOVE` never
    ///   triggers expansion while the cursor is merely near the pill.
    /// - During a grow morph, temporarily gives `12px` room for spring overshoot, then tightens
    ///   back to a `2px`-padded rounded pill (preserving anti-aliased edges while passing clicks
    ///   and hovers outside the pill straight through to windows underneath).
    pub(super) fn apply_island_region(&mut self, w: f32, h: f32, r: f32) {
        let Some(mh) = self.mini_hwnd else {
            return;
        };
        let scale = get_window_dpi_scale(mh as *mut c_void);
        let px = |v: f32| (v * scale).round() as i32;

        // Exact visible pill bounds (0px padding) for pixel-accurate hover hit-testing
        let pill_x = (ISLAND_CANVAS_W as f32 - w) / 2.0;
        set_island_hit_bounds(IslandHitBounds {
            x: px(pill_x),
            y: px(ISLAND_TOP_INSET),
            w: px(w),
            h: px(h),
            r: px(r),
        });

        let apply_tight = move |w: f32, h: f32, r: f32| {
            let scale = get_window_dpi_scale(mh as *mut c_void);
            let px = |v: f32| (v * scale).round() as i32;
            // Tight 2px AA margin around the exact rounded pill (starts at ISLAND_TOP_INSET - 2,
            // never swallowing clicks/hovers in the top 0..6px gap or wide outer margins).
            let aa_pad = 2.0;
            let rw = (w + aa_pad * 2.0).min(ISLAND_CANVAS_W as f32);
            let x0 = ((ISLAND_CANVAS_W as f32 - rw) / 2.0).max(0.0);
            let y0 = (ISLAND_TOP_INSET - aa_pad).max(0.0);
            let rh = (h + aa_pad * 2.0).min(ISLAND_CANVAS_H as f32 - y0);
            set_window_hit_region(
                mh as *mut c_void,
                px(x0),
                px(y0),
                px(rw),
                px(rh),
                px(r + aa_pad),
            );
        };

        let apply_morph_room = move |w: f32, h: f32| {
            let scale = get_window_dpi_scale(mh as *mut c_void);
            let px = |v: f32| (v * scale).round() as i32;
            // Temporary overshoot buffer strictly while growing so the spring peak isn't clipped
            let pad = 12.0;
            let rw = (w + pad * 2.0).min(ISLAND_CANVAS_W as f32);
            let x0 = ((ISLAND_CANVAS_W as f32 - rw) / 2.0).max(0.0);
            let y0 = (ISLAND_TOP_INSET - 4.0).max(0.0);
            let rh = (h + pad + 4.0).min(ISLAND_CANVAS_H as f32 - y0);
            set_window_hit_region(mh as *mut c_void, px(x0), px(y0), px(rw), px(rh), 0);
        };

        self.island_region_timer.stop();
        match self.island_region {
            None => {
                // First configuration (at rest): apply tight rounded pill immediately!
                apply_tight(w, h, r);
                self.island_region = Some((w, h, r));
            }
            Some((cw, ch, _)) if (w - cw).abs() < 0.5 && (h - ch).abs() < 0.5 => {
                apply_tight(w, h, r);
                self.island_region = Some((w, h, r));
            }
            Some((cw, ch, _)) if w >= cw - 0.5 && h >= ch - 0.5 => {
                // Growing: allow spring overshoot immediately, then tighten once settled
                apply_morph_room(w, h);
                self.island_region = Some((w, h, r));
                let weak = self.self_weak.clone();
                self.island_region_timer.start(
                    TimerMode::SingleShot,
                    Duration::from_millis(ISLAND_MORPH_MS),
                    move || {
                        apply_tight(w, h, r);
                        if let Some(b) = weak.upgrade()
                            && let Ok(mut br) = b.try_borrow_mut()
                        {
                            br.island_region = Some((w, h, r));
                        }
                    },
                );
            }
            Some(_) => {
                // Shrinking: keep existing region until morph finishes, then tighten to compact pill
                let weak = self.self_weak.clone();
                self.island_region_timer.start(
                    TimerMode::SingleShot,
                    Duration::from_millis(ISLAND_MORPH_MS),
                    move || {
                        apply_tight(w, h, r);
                        if let Some(b) = weak.upgrade()
                            && let Ok(mut br) = b.try_borrow_mut()
                        {
                            br.island_region = Some((w, h, r));
                        }
                    },
                );
            }
        }
    }

    pub(super) fn update_now_playing_globals<F>(
        &self,
        app: &AppWindow,
        mini: Option<&MiniPlayerWindow>,
        f: F,
    ) where
        F: Fn(NowPlaying<'_>),
    {
        f(app.global::<NowPlaying>());
        if let Some(m) = mini {
            f(m.global::<NowPlaying>());
        }
        if let Some(tm) = self.tray_menu.upgrade() {
            f(tm.global::<NowPlaying>());
        }
    }

    fn sync_playing_flags_in_lists(&self) {
        let cur_id = self
            .current_track
            .as_ref()
            .map(|t| t.id.as_str())
            .unwrap_or("");
        for model in [
            &self.detail_model,
            &self.search_tracks_model,
            &self.artist_tracks_model,
            &self.liked_model,
            &self.recent_model,
            &self.queue_model,
        ] {
            for i in 0..model.row_count() {
                if let Some(mut row) = model.row_data(i) {
                    let should_play = !cur_id.is_empty() && row.id.as_str() == cur_id;
                    if row.is_playing != should_play {
                        row.is_playing = should_play;
                        model.set_row_data(i, row);
                    }
                }
            }
        }
    }

    fn sync_liked_flags_in_lists(&self) {
        for model in [
            &self.detail_model,
            &self.search_tracks_model,
            &self.artist_tracks_model,
            &self.recent_model,
            &self.queue_model,
        ] {
            for i in 0..model.row_count() {
                if let Some(mut row) = model.row_data(i) {
                    let should_like = self.liked_set.contains(&TrackId::new(row.id.as_str()));
                    if row.is_liked != should_like {
                        row.is_liked = should_like;
                        model.set_row_data(i, row);
                    }
                }
            }
        }
    }

    fn insert_home_track(&mut self, track: Track) {
        insert_bounded_track(&mut self.home_tracks_by_id, track);
    }

    fn evict_artist_ui(&mut self, ui: &AppUi<'_>) {
        self.artist_tracks.clear();
        self.artist_tracks_model.set_vec(Vec::new());
        ui.set_artist_banner(Image::default());
        ui.set_artist_has_banner(false);
        ui.set_artist_albums(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
        ui.set_artist_singles(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
        ui.set_artist_similar(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
    }

    fn evict_detail_ui(&mut self, ui: &AppUi<'_>) {
        self.detail_tracks.clear();
        self.detail_view_indices.clear();
        self.detail_collection = None;
        self.detail_continuation = None;
        self.detail_model.set_vec(Vec::new());
        ui.set_detail_cover(Image::default());
        ui.set_detail_has_cover(false);
    }

    fn release_hidden_ui_memory(&mut self, ui: &AppUi<'_>) {
        // Cancel any in-flight thumbnail callbacks from before hiding to tray.
        self.thumb_gen.fetch_add(1, Ordering::Relaxed);

        ui.set_home_shelves(ModelRc::from(Rc::new(VecModel::<ShelfSection>::default())));
        ui.set_explore_shelves(ModelRc::from(Rc::new(VecModel::<ShelfSection>::default())));
        self.evict_artist_ui(ui);
        self.evict_detail_ui(ui);

        self.search_tracks.clear();
        self.search_tracks_model.set_vec(Vec::new());
        ui.set_search_albums(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
        ui.set_search_artists(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
        ui.set_search_playlists(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
        let mut top = ui.get_search_top_result();
        top.cover = Image::default();
        ui.set_search_top_result(top);

        // Preserve row entries (so sidebar badges, queue count, and metadata stay exact),
        // while releasing their decoded pixel buffers until the window is shown again.
        clear_track_model_covers(&self.liked_model);
        clear_track_model_covers(&self.recent_model);
        clear_track_model_covers(&self.queue_model);

        let quick_rc = ui.get_home_quick_items();
        if let Some(vm) = quick_rc.as_any().downcast_ref::<VecModel<CardItem>>() {
            for i in 0..vm.row_count() {
                if let Some(mut card) = vm.row_data(i) {
                    card.cover = Image::default();
                    vm.set_row_data(i, card);
                }
            }
        }
        let saved_rc = ui.get_saved_collections();
        if let Some(vm) = saved_rc
            .as_any()
            .downcast_ref::<VecModel<SavedCollectionRow>>()
        {
            for i in 0..vm.row_count() {
                if let Some(mut row) = vm.row_data(i) {
                    row.cover = Image::default();
                    vm.set_row_data(i, row);
                }
            }
        }

        self.home_tracks_by_id.clear();
        trim_process_memory();
    }

    fn restore_hidden_ui_thumbs(&mut self) {
        if let Some(app) = self.app.upgrade() {
            let ui = app.global::<AppUi>();
            match ui.get_active_page().as_str() {
                "home" if ui.get_home_shelves().row_count() == 0 => ui.set_home_loading(true),
                "explore" if ui.get_explore_shelves().row_count() == 0 => {
                    ui.set_explore_loading(true)
                }
                "artist" => ui.set_artist_loading(true),
                "album" | "playlist" | "local-playlist" => ui.set_detail_loading(true),
                "search" if !ui.get_search_query().is_empty() => ui.set_search_loading(true),
                _ => {}
            }
        }
        if !self.queue_tracks.is_empty() {
            let items = self.queue_tracks.clone();
            self.spawn_list_thumbs(TrackListTarget::Queue, &items, 0, LIST_THUMB_PX);
        }
        self.rebuild_home_quick_items();
        if !self.saved_collections_cache.is_empty() {
            let cols = self.saved_collections_cache.clone();
            self.spawn_saved_collection_thumbs(cols);
        }
    }

    fn spawn_saved_collection_thumbs(&self, cols: Vec<SavedCollection>) {
        let gen_ref = Arc::clone(&self.thumb_gen);
        let expected_gen = gen_ref.load(Ordering::Relaxed);
        for (idx, col) in cols.into_iter().enumerate() {
            if col.thumb.is_empty() {
                continue;
            }
            let images = self.images.clone();
            let app_w = self.app.clone();
            let expected_id = col.yt_id;
            let gen_ref = Arc::clone(&gen_ref);
            self.rt.spawn(async move {
                if let Some(img) = images.load(&col.thumb, CARD_THUMB_PX).await {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        if let Some(a) = app_w.upgrade() {
                            let m = a.global::<AppUi>().get_saved_collections();
                            if let Some(vm) =
                                m.as_any().downcast_ref::<VecModel<SavedCollectionRow>>()
                                && let Some(mut row) = vm.row_data(idx)
                                && row.yt_id.as_str() == expected_id
                            {
                                row.cover = rgba_to_slint_image(img.width, img.height, &img.rgba);
                                vm.set_row_data(idx, row);
                            }
                        }
                    });
                }
            });
        }
    }

    fn build_shelves_model(&mut self, shelves: &[Shelf]) -> Rc<VecModel<ShelfSection>> {
        let mut sections = Vec::with_capacity(shelves.len());
        for shelf in shelves {
            let mut cards = Vec::with_capacity(shelf.items.len());
            for item in &shelf.items {
                match item {
                    ShelfItem::Track(t) => {
                        self.insert_home_track(t.clone());
                        cards.push(CardItem {
                            id: t.id.as_str().into(),
                            kind: "track".into(),
                            title: t.title.as_str().into(),
                            subtitle: t.artist_display().into(),
                            thumb_url: t.thumb.as_str().into(),
                            cover: Image::default(),
                        });
                    }
                    ShelfItem::Album(a) => cards.push(album_card_to_ui(a)),
                    ShelfItem::Playlist(p) => cards.push(playlist_card_to_ui(p)),
                    ShelfItem::Artist(ar) => cards.push(artist_card_to_ui(ar)),
                }
            }
            sections.push(ShelfSection {
                title: shelf.title.as_str().into(),
                items: ModelRc::from(Rc::new(VecModel::from(cards))),
            });
        }
        Rc::new(VecModel::from(sections))
    }

    fn spawn_shelf_thumbs(&self, target: ShelfFeedTarget, shelves: Vec<Shelf>) {
        let gen_ref = Arc::clone(&self.thumb_gen);
        let expected_gen = gen_ref.load(Ordering::Relaxed);
        for (s_idx, shelf) in shelves.into_iter().enumerate() {
            let urls: Vec<String> = shelf
                .items
                .into_iter()
                .map(|item| match item {
                    ShelfItem::Track(t) => t.thumb,
                    ShelfItem::Album(a) => a.thumb,
                    ShelfItem::Playlist(p) => p.thumb,
                    ShelfItem::Artist(ar) => ar.thumb,
                })
                .collect();
            for (c_idx, url) in urls.into_iter().enumerate() {
                if url.is_empty() {
                    continue;
                }
                let images = self.images.clone();
                let app_w = self.app.clone();
                let gen_ref = Arc::clone(&gen_ref);
                self.rt.spawn(async move {
                    if let Some(img) = images.load(&url, CARD_THUMB_PX).await {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        let _ = slint::invoke_from_event_loop(move || {
                            if gen_ref.load(Ordering::Relaxed) != expected_gen {
                                return;
                            }
                            if let Some(a) = app_w.upgrade() {
                                let ui = a.global::<AppUi>();
                                let shelves_rc = match target {
                                    ShelfFeedTarget::Home => ui.get_home_shelves(),
                                    ShelfFeedTarget::Explore => ui.get_explore_shelves(),
                                };
                                if let Some(sec) = shelves_rc.row_data(s_idx)
                                    && let Some(vm) =
                                        sec.items.as_any().downcast_ref::<VecModel<CardItem>>()
                                    && let Some(mut card) = vm.row_data(c_idx)
                                {
                                    card.cover =
                                        rgba_to_slint_image(img.width, img.height, &img.rgba);
                                    vm.set_row_data(c_idx, card);
                                }
                            }
                        });
                    }
                });
            }
        }
    }

    fn spawn_card_thumbs(&self, target: CardListTarget, urls: Vec<String>) {
        let gen_ref = Arc::clone(&self.thumb_gen);
        let expected_gen = gen_ref.load(Ordering::Relaxed);
        for (idx, url) in urls.into_iter().enumerate() {
            if url.is_empty() {
                continue;
            }
            let images = self.images.clone();
            let app_w = self.app.clone();
            let gen_ref = Arc::clone(&gen_ref);
            self.rt.spawn(async move {
                if let Some(img) = images.load(&url, CARD_THUMB_PX).await {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        if let Some(a) = app_w.upgrade() {
                            let ui = a.global::<AppUi>();
                            if matches!(
                                target,
                                CardListTarget::ArtistAlbums
                                    | CardListTarget::ArtistSingles
                                    | CardListTarget::ArtistSimilar
                            ) && ui.get_active_page().as_str() != "artist"
                            {
                                return;
                            }
                            let model_rc = match target {
                                CardListTarget::SearchAlbums => ui.get_search_albums(),
                                CardListTarget::SearchArtists => ui.get_search_artists(),
                                CardListTarget::SearchPlaylists => ui.get_search_playlists(),
                                CardListTarget::ArtistAlbums => ui.get_artist_albums(),
                                CardListTarget::ArtistSingles => ui.get_artist_singles(),
                                CardListTarget::ArtistSimilar => ui.get_artist_similar(),
                            };
                            if let Some(vm) = model_rc.as_any().downcast_ref::<VecModel<CardItem>>()
                                && let Some(mut row) = vm.row_data(idx)
                            {
                                row.cover = rgba_to_slint_image(img.width, img.height, &img.rgba);
                                vm.set_row_data(idx, row);
                            }
                        }
                    });
                }
            });
        }
    }

    fn spawn_list_thumbs(&self, target: TrackListTarget, tracks: &[Track], offset: usize, px: u32) {
        let gen_ref = Arc::clone(&self.thumb_gen);
        let expected_gen = gen_ref.load(Ordering::Relaxed);
        // Cap immediate decode batch to first 60 visible-range items to preserve RAM budget on 500-track playlists
        for (i, tr) in tracks.iter().take(60).enumerate() {
            if tr.thumb.is_empty() {
                continue;
            }
            let idx = offset + i;
            let expected_id = tr.id.as_str().to_owned();
            let url = tr.thumb.clone();
            let images = self.images.clone();
            let app_w = self.app.clone();
            let gen_ref = Arc::clone(&gen_ref);
            self.rt.spawn(async move {
                if let Some(img) = images.load(&url, px).await {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        if let Some(a) = app_w.upgrade() {
                            let ui = a.global::<AppUi>();
                            let page = ui.get_active_page();
                            if matches!(target, TrackListTarget::Detail)
                                && !matches!(page.as_str(), "album" | "playlist" | "local-playlist")
                            {
                                return;
                            }
                            if matches!(target, TrackListTarget::Artist)
                                && page.as_str() != "artist"
                            {
                                return;
                            }
                            let page = ui.get_active_page();
                            if matches!(target, TrackListTarget::Detail)
                                && !matches!(page.as_str(), "album" | "playlist" | "local-playlist")
                            {
                                return;
                            }
                            if matches!(target, TrackListTarget::Artist)
                                && page.as_str() != "artist"
                            {
                                return;
                            }
                            let model_rc = match target {
                                TrackListTarget::Detail => ui.get_detail_tracks(),
                                TrackListTarget::Search => ui.get_search_tracks(),
                                TrackListTarget::Artist => ui.get_artist_tracks(),
                                TrackListTarget::Liked => ui.get_liked_tracks(),
                                TrackListTarget::Recent => ui.get_recent_tracks(),
                                TrackListTarget::Queue => ui.get_queue_items(),
                            };
                            if let Some(vm) = model_rc.as_any().downcast_ref::<VecModel<TrackRow>>()
                                && let Some(mut row) = vm.row_data(idx)
                                && row.id.as_str() == expected_id
                            {
                                row.cover = rgba_to_slint_image(img.width, img.height, &img.rgba);
                                vm.set_row_data(idx, row);
                            }
                        }
                    });
                }
            });
        }
    }

    fn spawn_detail_header_cover(&self, url: String) {
        if url.is_empty() {
            return;
        }
        let images = self.images.clone();
        let app_w = self.app.clone();
        let gen_ref = Arc::clone(&self.thumb_gen);
        let expected_gen = gen_ref.load(Ordering::Relaxed);
        self.rt.spawn(async move {
            if let Some(img) = images.load(&url, DETAIL_COVER_PX).await {
                if gen_ref.load(Ordering::Relaxed) != expected_gen {
                    return;
                }
                let _ = slint::invoke_from_event_loop(move || {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    if let Some(a) = app_w.upgrade() {
                        let ui = a.global::<AppUi>();
                        if matches!(
                            ui.get_active_page().as_str(),
                            "album" | "playlist" | "local-playlist"
                        ) {
                            ui.set_detail_cover(rgba_to_slint_image(
                                img.width, img.height, &img.rgba,
                            ));
                            ui.set_detail_has_cover(true);
                        }
                    }
                });
            }
        });
    }

    fn spawn_detail_collage_cover(&self, urls: Vec<String>) {
        let mut unique: Vec<String> = Vec::new();
        for u in urls {
            if !u.is_empty() && !unique.contains(&u) {
                unique.push(u);
                if unique.len() >= 4 {
                    break;
                }
            }
        }
        if unique.is_empty() {
            return;
        }
        if unique.len() == 1 {
            self.spawn_detail_header_cover(unique.remove(0));
            return;
        }
        let images = self.images.clone();
        let app_w = self.app.clone();
        let gen_ref = Arc::clone(&self.thumb_gen);
        let expected_gen = gen_ref.load(Ordering::Relaxed);
        self.rt.spawn(async move {
            let mut loaded = Vec::with_capacity(unique.len());
            for u in unique {
                if let Some(img) = images.load(&u, 120).await {
                    loaded.push(img);
                }
            }
            if loaded.is_empty() || gen_ref.load(Ordering::Relaxed) != expected_gen {
                return;
            }
            let (cw, ch, rgba) = if loaded.len() == 1 {
                let first = loaded.remove(0);
                (first.width, first.height, (*first.rgba).clone())
            } else {
                let refs: Vec<(&[u8], u32, u32)> = loaded
                    .iter()
                    .map(|img| (img.rgba.as_slice(), img.width, img.height))
                    .collect();
                build_collage_2x2(&refs, DETAIL_COVER_PX)
            };
            let _ = slint::invoke_from_event_loop(move || {
                if gen_ref.load(Ordering::Relaxed) != expected_gen {
                    return;
                }
                if let Some(a) = app_w.upgrade() {
                    let ui = a.global::<AppUi>();
                    if matches!(
                        ui.get_active_page().as_str(),
                        "album" | "playlist" | "local-playlist"
                    ) {
                        ui.set_detail_cover(rgba_to_slint_image(cw, ch, &rgba));
                        ui.set_detail_has_cover(true);
                    }
                }
            });
        });
    }

    fn reset_detail_filter(&mut self, ui: &AppUi<'_>) {
        self.detail_filter.clear();
        self.detail_sort = 0;
        ui.set_detail_filter("".into());
        ui.set_detail_sort(0);
    }

    pub(super) fn clear_search_preview(&mut self, ui: &AppUi<'_>) {
        self.search_results = None;
        self.search_suggestions.clear();
        self.search_suggestion_items.clear();
        self.search_tracks.clear();
        self.search_tracks_model.set_vec(Vec::new());
        ui.set_search_loading(false);
        ui.set_search_error("".into());
        ui.set_search_inline_suffix("".into());
        ui.set_search_has_top_result(false);
        ui.set_search_has_results(false);
        ui.set_search_empty_results(false);
        ui.set_search_suggestions(ModelRc::from(Rc::new(VecModel::<SharedString>::default())));
        ui.set_search_albums(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
        ui.set_search_artists(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
        ui.set_search_playlists(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
    }

    pub(super) fn sync_search_suggestion_chips(&self, ui: &AppUi<'_>, query: &str) {
        let trimmed = query.trim();
        let filtered_terms: Vec<SharedString> = self
            .search_suggestions
            .iter()
            .filter(|t| !t.trim().is_empty() && !t.trim().eq_ignore_ascii_case(trimmed))
            .take(8)
            .map(|t| t.as_str().into())
            .collect();
        ui.set_search_suggestions(ModelRc::from(Rc::new(VecModel::from(filtered_terms))));
        self.recompute_search_inline_suffix(ui, query);
    }

    fn set_search_top_card(&mut self, ui: &AppUi<'_>, item: Option<&ShelfItem>) -> bool {
        let Some(item) = item else {
            ui.set_search_has_top_result(false);
            return false;
        };
        let (card, thumb_url) = match item {
            ShelfItem::Track(t) => {
                self.insert_home_track(t.clone());
                (
                    CardItem {
                        id: t.id.as_str().into(),
                        kind: "track".into(),
                        title: t.title.as_str().into(),
                        subtitle: t.artist_display().into(),
                        thumb_url: t.thumb.as_str().into(),
                        cover: Image::default(),
                    },
                    t.thumb.clone(),
                )
            }
            ShelfItem::Album(a) => (album_card_to_ui(a), a.thumb.clone()),
            ShelfItem::Playlist(p) => (playlist_card_to_ui(p), p.thumb.clone()),
            ShelfItem::Artist(ar) => (artist_card_to_ui(ar), ar.thumb.clone()),
        };
        let expected_id = card.id.to_string();
        ui.set_search_top_result(card);
        ui.set_search_has_top_result(true);
        if !thumb_url.is_empty() {
            let images = self.images.clone();
            let app_w = self.app.clone();
            let gen_ref = Arc::clone(&self.thumb_gen);
            let expected_gen = gen_ref.load(Ordering::Relaxed);
            self.rt.spawn(async move {
                if let Some(img) = images.load(&thumb_url, CARD_THUMB_PX).await {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        if let Some(a) = app_w.upgrade() {
                            let ui = a.global::<AppUi>();
                            let mut cur = ui.get_search_top_result();
                            if cur.id.as_str() == expected_id {
                                cur.cover = rgba_to_slint_image(img.width, img.height, &img.rgba);
                                ui.set_search_top_result(cur);
                            }
                        }
                    });
                }
            });
        }
        true
    }

    /// Mirrors Android `SearchScreen.kt` 1:1: renders full `search_results` when present,
    /// or instant previews from `search_suggestion_items` (clearing stale albums/artists/playlists),
    /// or hides result panels so the Spotify-style vertical `SuggestionRow` list displays cleanly.
    pub(super) fn render_search_results(&mut self, ui: &AppUi<'_>) {
        if let Some(sr) = self.search_results.clone() {
            let top_item: Option<ShelfItem> = if sr.filter == SearchFilter::All {
                sr.top_result
                    .clone()
                    .or_else(|| sr.artists.first().cloned().map(ShelfItem::Artist))
                    .or_else(|| sr.tracks.first().cloned().map(ShelfItem::Track))
            } else {
                None
            };
            let has_top = self.set_search_top_card(ui, top_item.as_ref());

            self.search_tracks = sr.tracks.clone();
            let cur_id = self.current_track.as_ref().map(|t| t.id.as_str());
            let rows: Vec<TrackRow> = sr
                .tracks
                .iter()
                .map(|t| track_to_row(t, cur_id, &self.liked_set))
                .collect();
            self.search_tracks_model.set_vec(rows);
            self.spawn_list_thumbs(TrackListTarget::Search, &sr.tracks, 0, LIST_THUMB_PX);

            let albums_m = Rc::new(VecModel::from(
                sr.albums.iter().map(album_card_to_ui).collect::<Vec<_>>(),
            ));
            ui.set_search_albums(ModelRc::from(albums_m));
            self.spawn_card_thumbs(
                CardListTarget::SearchAlbums,
                sr.albums.iter().map(|a| a.thumb.clone()).collect(),
            );

            let artists_m = Rc::new(VecModel::from(
                sr.artists.iter().map(artist_card_to_ui).collect::<Vec<_>>(),
            ));
            ui.set_search_artists(ModelRc::from(artists_m));
            self.spawn_card_thumbs(
                CardListTarget::SearchArtists,
                sr.artists.iter().map(|a| a.thumb.clone()).collect(),
            );

            let playlists_m = Rc::new(VecModel::from(
                sr.playlists
                    .iter()
                    .map(playlist_card_to_ui)
                    .collect::<Vec<_>>(),
            ));
            ui.set_search_playlists(ModelRc::from(playlists_m));
            self.spawn_card_thumbs(
                CardListTarget::SearchPlaylists,
                sr.playlists.iter().map(|p| p.thumb.clone()).collect(),
            );

            let any = has_top
                || !sr.tracks.is_empty()
                || !sr.albums.is_empty()
                || !sr.artists.is_empty()
                || !sr.playlists.is_empty();
            ui.set_search_has_results(any);
            ui.set_search_empty_results(!any);
            return;
        }

        // Instant suggestion preview mode (no full search results yet): always clear stale shelves
        ui.set_search_empty_results(false);
        ui.set_search_albums(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
        ui.set_search_artists(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));
        ui.set_search_playlists(ModelRc::from(Rc::new(VecModel::<CardItem>::default())));

        let instant_top = self.search_suggestion_items.first().cloned();
        let has_top = self.set_search_top_card(ui, instant_top.as_ref());

        let instant_tracks: Vec<Track> = self
            .search_suggestion_items
            .iter()
            .filter_map(|item| match item {
                ShelfItem::Track(t) => Some(t.clone()),
                _ => None,
            })
            .collect();
        self.search_tracks = instant_tracks.clone();
        if instant_tracks.is_empty() {
            self.search_tracks_model.set_vec(Vec::new());
        } else {
            let cur_id = self.current_track.as_ref().map(|t| t.id.as_str());
            let rows: Vec<TrackRow> = instant_tracks
                .iter()
                .map(|t| track_to_row(t, cur_id, &self.liked_set))
                .collect();
            self.search_tracks_model.set_vec(rows);
            self.spawn_list_thumbs(TrackListTarget::Search, &instant_tracks, 0, LIST_THUMB_PX);
        }
        ui.set_search_has_results(has_top || !instant_tracks.is_empty());
    }

    pub(super) fn recompute_search_inline_suffix(&self, ui: &AppUi<'_>, query: &str) {
        if query.trim().is_empty() {
            ui.set_search_inline_suffix("".into());
            return;
        }
        let mut owned_artists: Vec<String> = Vec::new();
        let mut candidates: Vec<&str> = Vec::new();
        for term in &self.search_suggestions {
            candidates.push(term.as_str());
        }
        for item in &self.search_suggestion_items {
            match item {
                ShelfItem::Track(t) => candidates.push(t.title.as_str()),
                ShelfItem::Album(a) => candidates.push(a.title.as_str()),
                ShelfItem::Artist(ar) => candidates.push(ar.name.as_str()),
                ShelfItem::Playlist(p) => candidates.push(p.title.as_str()),
            }
        }
        for hist in &self.search_history_cache {
            candidates.push(hist.as_str());
        }
        for tr in &self.recent_tracks {
            candidates.push(tr.title.as_str());
            let disp = tr.artist_display();
            if !disp.is_empty() {
                owned_artists.push(disp);
            }
        }
        for artist in &owned_artists {
            candidates.push(artist.as_str());
        }
        let suffix = compute_inline_completion_suffix(query, candidates);
        ui.set_search_inline_suffix(suffix.into());
    }

    fn reset_library_filter(&mut self, ui: &AppUi<'_>) {
        let had_filter = !self.library_filter.is_empty() || self.library_sort != 0;
        self.library_filter.clear();
        self.library_sort = 0;
        ui.set_library_filter("".into());
        ui.set_library_sort(0);
        if had_filter {
            match ui.get_active_page().as_str() {
                "liked" => self.rebuild_filtered_liked(),
                "recent" => self.rebuild_filtered_recent(),
                _ => {}
            }
        }
    }

    pub(super) fn rebuild_filtered_liked(&mut self) {
        self.liked_view_indices =
            filter_and_sort_indices(&self.liked_tracks, &self.library_filter, self.library_sort);
        let cur_id = self.current_track.as_ref().map(|t| t.id.as_str());
        let visible: Vec<Track> = self
            .liked_view_indices
            .iter()
            .filter_map(|&i| self.liked_tracks.get(i).cloned())
            .collect();
        self.liked_model.set_vec(
            visible
                .iter()
                .map(|t| track_to_row(t, cur_id, &self.liked_set))
                .collect::<Vec<_>>(),
        );
        self.spawn_list_thumbs(TrackListTarget::Liked, &visible, 0, LIST_THUMB_PX);
    }

    pub(super) fn rebuild_filtered_recent(&mut self) {
        self.recent_view_indices =
            filter_and_sort_indices(&self.recent_tracks, &self.library_filter, self.library_sort);
        let cur_id = self.current_track.as_ref().map(|t| t.id.as_str());
        let visible: Vec<Track> = self
            .recent_view_indices
            .iter()
            .filter_map(|&i| self.recent_tracks.get(i).cloned())
            .collect();
        self.recent_model.set_vec(
            visible
                .iter()
                .map(|t| track_to_row(t, cur_id, &self.liked_set))
                .collect::<Vec<_>>(),
        );
        self.spawn_list_thumbs(TrackListTarget::Recent, &visible, 0, LIST_THUMB_PX);
    }

    pub(super) fn rebuild_filtered_detail(&mut self) {
        self.detail_view_indices =
            filter_and_sort_indices(&self.detail_tracks, &self.detail_filter, self.detail_sort);
        let cur_id = self.current_track.as_ref().map(|t| t.id.as_str());
        let visible: Vec<Track> = self
            .detail_view_indices
            .iter()
            .filter_map(|&i| self.detail_tracks.get(i).cloned())
            .collect();
        self.detail_model.set_vec(
            visible
                .iter()
                .map(|t| track_to_row(t, cur_id, &self.liked_set))
                .collect::<Vec<_>>(),
        );
        self.spawn_list_thumbs(TrackListTarget::Detail, &visible, 0, LIST_THUMB_PX);
    }

    fn rebuild_home_quick_items(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let mut items: Vec<(CardItem, String)> = Vec::with_capacity(6);
        let mut seen = std::collections::HashSet::new();

        for tr in self.recent_tracks.iter().take(6) {
            if seen.insert(format!("track:{}", tr.id.as_str())) {
                insert_bounded_track(&mut self.home_tracks_by_id, tr.clone());
                items.push((
                    CardItem {
                        id: tr.id.as_str().into(),
                        kind: "track".into(),
                        title: tr.title.as_str().into(),
                        subtitle: tr.artist_display().into(),
                        thumb_url: tr.thumb.as_str().into(),
                        cover: Image::default(),
                    },
                    tr.thumb.clone(),
                ));
            }
            if items.len() >= 4 {
                break;
            }
        }
        for col in &self.saved_collections_cache {
            if items.len() >= 6 {
                break;
            }
            if seen.insert(format!("{}:{}", col.kind, col.yt_id)) {
                items.push((
                    CardItem {
                        id: col.yt_id.as_str().into(),
                        kind: col.kind.as_str().into(),
                        title: col.title.as_str().into(),
                        subtitle: col.subtitle.as_str().into(),
                        thumb_url: col.thumb.as_str().into(),
                        cover: Image::default(),
                    },
                    col.thumb.clone(),
                ));
            }
        }
        if items.len() < 6 {
            for tr in &self.recent_tracks {
                if items.len() >= 6 {
                    break;
                }
                if seen.insert(format!("track:{}", tr.id.as_str())) {
                    insert_bounded_track(&mut self.home_tracks_by_id, tr.clone());
                    items.push((
                        CardItem {
                            id: tr.id.as_str().into(),
                            kind: "track".into(),
                            title: tr.title.as_str().into(),
                            subtitle: tr.artist_display().into(),
                            thumb_url: tr.thumb.as_str().into(),
                            cover: Image::default(),
                        },
                        tr.thumb.clone(),
                    ));
                }
            }
        }

        let cards: Vec<CardItem> = items.iter().map(|(c, _)| c.clone()).collect();
        let vm = Rc::new(VecModel::from(cards));
        app.global::<AppUi>()
            .set_home_quick_items(ModelRc::from(vm));

        let gen_ref = Arc::clone(&self.thumb_gen);
        let expected_gen = gen_ref.load(Ordering::Relaxed);
        for (idx, (card, url)) in items.into_iter().enumerate() {
            if url.is_empty() {
                continue;
            }
            let expected_id = card.id.to_string();
            let images = self.images.clone();
            let app_w = self.app.clone();
            let gen_ref = Arc::clone(&gen_ref);
            self.rt.spawn(async move {
                if let Some(img) = images.load(&url, QUICK_THUMB_PX).await {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        if let Some(a) = app_w.upgrade() {
                            let m = a.global::<AppUi>().get_home_quick_items();
                            if let Some(vm) = m.as_any().downcast_ref::<VecModel<CardItem>>()
                                && let Some(mut row) = vm.row_data(idx)
                                && row.id.as_str() == expected_id
                            {
                                row.cover = rgba_to_slint_image(img.width, img.height, &img.rgba);
                                vm.set_row_data(idx, row);
                            }
                        }
                    });
                }
            });
        }
    }

    fn sync_picker_playlists(&self, app: &AppWindow) {
        let ui = app.global::<AppUi>();
        let mut covers: HashMap<i32, (Image, bool)> = HashMap::new();
        let lp = ui.get_local_playlists();
        if let Some(vm) = lp.as_any().downcast_ref::<VecModel<PlaylistSummary>>() {
            for i in 0..vm.row_count() {
                if let Some(row) = vm.row_data(i) {
                    covers.insert(row.id, (row.cover, row.has_cover));
                }
            }
        }
        let rows: Vec<PlaylistSummary> = self
            .local_playlists_cache
            .iter()
            .map(|p| {
                let pid = p.id as i32;
                let (cover, has_cover) = covers.remove(&pid).unwrap_or((Image::default(), false));
                let unit =
                    UiLang::from_setting(&self.current_settings.language).pick("tracks", "brani");
                PlaylistSummary {
                    id: pid,
                    name: p.name.as_str().into(),
                    initial: playlist_monogram(&p.name).into(),
                    count_text: format!("{} {unit}", p.track_count).into(),
                    thumb_url: p.cover_thumb.clone().unwrap_or_default().into(),
                    cover,
                    has_cover,
                    selected: self.picker_member_ids.contains(&p.id),
                }
            })
            .collect();
        ui.set_picker_playlists(ModelRc::from(Rc::new(VecModel::from(rows))));
    }

    fn spawn_playlist_thumbs(&self, pls: Vec<LocalPlaylist>) {
        let gen_ref = Arc::clone(&self.thumb_gen);
        let expected_gen = gen_ref.load(Ordering::Relaxed);
        for (idx, pl) in pls.into_iter().enumerate() {
            let Some(url) = pl.cover_thumb.filter(|u| !u.is_empty()) else {
                continue;
            };
            let pid = pl.id as i32;
            let images = self.images.clone();
            let app_w = self.app.clone();
            let gen_ref = Arc::clone(&gen_ref);
            self.rt.spawn(async move {
                if let Some(img) = images.load(&url, 64).await {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        if let Some(a) = app_w.upgrade() {
                            let slint_img = rgba_to_slint_image(img.width, img.height, &img.rgba);
                            let ui = a.global::<AppUi>();
                            let lp = ui.get_local_playlists();
                            if let Some(vm) =
                                lp.as_any().downcast_ref::<VecModel<PlaylistSummary>>()
                                && let Some(mut row) = vm.row_data(idx)
                                && row.id == pid
                            {
                                row.cover = slint_img.clone();
                                row.has_cover = true;
                                vm.set_row_data(idx, row);
                            }
                            let pp = ui.get_picker_playlists();
                            if let Some(vm) =
                                pp.as_any().downcast_ref::<VecModel<PlaylistSummary>>()
                            {
                                for i in 0..vm.row_count() {
                                    if let Some(mut row) = vm.row_data(i)
                                        && row.id == pid
                                    {
                                        row.cover = slint_img.clone();
                                        row.has_cover = true;
                                        vm.set_row_data(i, row);
                                        break;
                                    }
                                }
                            }
                        }
                    });
                }
            });
        }
    }

    fn apply_home_personalization(
        &mut self,
        app: &AppWindow,
        personal: glassmusic_core::HomePersonalization,
    ) {
        let ui = app.global::<AppUi>();
        self.home_top_artists_cache = personal.top_artists.clone();
        self.home_heavy_rotation_cache = personal.heavy_rotation.clone();
        self.home_for_you_cache = personal.for_you_tracks.clone();

        for tr in personal
            .heavy_rotation
            .iter()
            .chain(personal.for_you_tracks.iter())
        {
            self.insert_home_track(tr.clone());
        }

        // 1. Top Artists horizontal pills
        let artist_rows: Vec<HomeArtistChip> = personal
            .top_artists
            .iter()
            .map(|a| HomeArtistChip {
                name: a.name.as_str().into(),
                artist_id: a.artist_id.clone().unwrap_or_default().into(),
                initial: playlist_monogram(&a.name).into(),
                thumb_url: a.thumb.as_str().into(),
                cover: Image::default(),
                has_cover: false,
                seed_track_id: a
                    .seed_track
                    .as_ref()
                    .map(|t| t.id.as_str().to_owned())
                    .unwrap_or_default()
                    .into(),
            })
            .collect();
        ui.set_home_top_artists(ModelRc::from(Rc::new(VecModel::from(artist_rows))));

        // 2. Heavy Rotation cards
        let heavy_cards: Vec<CardItem> = personal
            .heavy_rotation
            .iter()
            .map(|tr| CardItem {
                id: tr.id.as_str().into(),
                kind: "track".into(),
                title: tr.title.as_str().into(),
                subtitle: tr.artist_display().into(),
                thumb_url: tr.thumb.as_str().into(),
                cover: Image::default(),
            })
            .collect();
        ui.set_home_heavy_rotation(ModelRc::from(Rc::new(VecModel::from(heavy_cards))));

        // 3. Picked For You cards
        ui.set_home_for_you_seed(personal.for_you_seed.into());
        let fy_cards: Vec<CardItem> = personal
            .for_you_tracks
            .iter()
            .map(|tr| CardItem {
                id: tr.id.as_str().into(),
                kind: "track".into(),
                title: tr.title.as_str().into(),
                subtitle: tr.artist_display().into(),
                thumb_url: tr.thumb.as_str().into(),
                cover: Image::default(),
            })
            .collect();
        ui.set_home_for_you_items(ModelRc::from(Rc::new(VecModel::from(fy_cards))));

        // Spawn cached thumbnails asynchronously
        let gen_ref = Arc::clone(&self.thumb_gen);
        let expected_gen = gen_ref.load(Ordering::Relaxed);

        for (idx, a) in personal.top_artists.into_iter().enumerate() {
            if a.thumb.is_empty() {
                continue;
            }
            let expected_name = a.name;
            let url = a.thumb;
            let images = self.images.clone();
            let app_w = self.app.clone();
            let gen_ref = Arc::clone(&gen_ref);
            self.rt.spawn(async move {
                if let Some(img) = images.load(&url, 64).await {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        if let Some(app) = app_w.upgrade() {
                            let m = app.global::<AppUi>().get_home_top_artists();
                            if let Some(vm) = m.as_any().downcast_ref::<VecModel<HomeArtistChip>>()
                                && let Some(mut row) = vm.row_data(idx)
                                && row.name.as_str() == expected_name
                            {
                                row.cover = rgba_to_slint_image(img.width, img.height, &img.rgba);
                                row.has_cover = true;
                                vm.set_row_data(idx, row);
                            }
                        }
                    });
                }
            });
        }

        for (idx, tr) in personal.heavy_rotation.into_iter().enumerate() {
            if tr.thumb.is_empty() {
                continue;
            }
            let expected_id = tr.id.as_str().to_owned();
            let url = tr.thumb;
            let images = self.images.clone();
            let app_w = self.app.clone();
            let gen_ref = Arc::clone(&gen_ref);
            self.rt.spawn(async move {
                if let Some(img) = images.load(&url, CARD_THUMB_PX).await {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        if let Some(app) = app_w.upgrade() {
                            let m = app.global::<AppUi>().get_home_heavy_rotation();
                            if let Some(vm) = m.as_any().downcast_ref::<VecModel<CardItem>>()
                                && let Some(mut row) = vm.row_data(idx)
                                && row.id.as_str() == expected_id
                            {
                                row.cover = rgba_to_slint_image(img.width, img.height, &img.rgba);
                                vm.set_row_data(idx, row);
                            }
                        }
                    });
                }
            });
        }

        for (idx, tr) in personal.for_you_tracks.into_iter().enumerate() {
            if tr.thumb.is_empty() {
                continue;
            }
            let expected_id = tr.id.as_str().to_owned();
            let url = tr.thumb;
            let images = self.images.clone();
            let app_w = self.app.clone();
            let gen_ref = Arc::clone(&gen_ref);
            self.rt.spawn(async move {
                if let Some(img) = images.load(&url, CARD_THUMB_PX).await {
                    if gen_ref.load(Ordering::Relaxed) != expected_gen {
                        return;
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if gen_ref.load(Ordering::Relaxed) != expected_gen {
                            return;
                        }
                        if let Some(app) = app_w.upgrade() {
                            let m = app.global::<AppUi>().get_home_for_you_items();
                            if let Some(vm) = m.as_any().downcast_ref::<VecModel<CardItem>>()
                                && let Some(mut row) = vm.row_data(idx)
                                && row.id.as_str() == expected_id
                            {
                                row.cover = rgba_to_slint_image(img.width, img.height, &img.rgba);
                                vm.set_row_data(idx, row);
                            }
                        }
                    });
                }
            });
        }
    }

    pub(super) fn find_track_by_id(&self, id: &str) -> Option<Track> {
        self.current_track
            .iter()
            .chain(self.detail_tracks.iter())
            .chain(self.search_tracks.iter())
            .chain(self.artist_tracks.iter())
            .chain(self.liked_tracks.iter())
            .chain(self.recent_tracks.iter())
            .chain(self.queue_tracks.iter())
            .chain(self.home_heavy_rotation_cache.iter())
            .chain(self.home_for_you_cache.iter())
            .find(|t| t.id.as_str() == id)
            .cloned()
            .or_else(|| self.home_tracks_by_id.get(id).cloned())
    }
}

fn insert_bounded_track(map: &mut HashMap<String, Track>, track: Track) {
    if map.len() >= MAX_HOME_TRACK_CACHE && !map.contains_key(track.id.as_str()) {
        map.clear();
    }
    map.insert(track.id.as_str().to_owned(), track);
}

fn clear_track_model_covers(model: &VecModel<TrackRow>) {
    for i in 0..model.row_count() {
        if let Some(mut row) = model.row_data(i) {
            row.cover = Image::default();
            model.set_row_data(i, row);
        }
    }
}

fn playlist_monogram(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().filter(|w| !w.is_empty()).collect();
    if words.len() >= 2 {
        let mut out = String::new();
        for w in words.iter().take(2) {
            if let Some(ch) = w.chars().next() {
                for up in ch.to_uppercase() {
                    out.push(up);
                }
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    let mut out = String::new();
    for ch in name.trim().chars().take(2) {
        for up in ch.to_uppercase() {
            out.push(up);
        }
    }
    if out.is_empty() {
        "♪".to_owned()
    } else {
        out
    }
}
