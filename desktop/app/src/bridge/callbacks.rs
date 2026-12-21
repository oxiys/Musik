use super::*;

pub(super) fn wire_callbacks(
    app: &AppWindow,
    mini: &MiniPlayerWindow,
    tray_menu: &TrayMenuWindow,
    bridge: Rc<RefCell<UiBridge>>,
) {
    // Wire NowPlaying callbacks identically on both AppWindow and MiniPlayerWindow
    let wire_np = |np: NowPlaying<'_>, b: Rc<RefCell<UiBridge>>| {
        {
            let b = Rc::clone(&b);
            np.on_play_pause(move || {
                let _ = b.borrow().cmd_tx.send(Command::PlayPause);
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_next(move || {
                let _ = b.borrow().cmd_tx.send(Command::Next);
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_previous(move || {
                let _ = b.borrow().cmd_tx.send(Command::Previous);
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_seek_ms(move |ms| {
                let _ = b
                    .borrow()
                    .cmd_tx
                    .send(Command::Seek(Duration::from_millis(ms.max(0) as u64)));
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_seek_relative_s(move |s| {
                let _ = b.borrow().cmd_tx.send(Command::SeekRelative(i64::from(s)));
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_set_volume(move |v| {
                let _ = b.borrow().cmd_tx.send(Command::SetVolume(v));
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_adjust_volume(move |d| {
                let _ = b.borrow().cmd_tx.send(Command::AdjustVolume(d));
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_toggle_mute(move || {
                let _ = b.borrow().cmd_tx.send(Command::ToggleMute);
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_toggle_shuffle(move || {
                let _ = b.borrow().cmd_tx.send(Command::ToggleShuffle);
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_cycle_repeat(move || {
                let _ = b.borrow().cmd_tx.send(Command::CycleRepeat);
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_toggle_like_current(move || {
                let br = b.borrow();
                if let Some(ref tr) = br.current_track {
                    let _ = br.cmd_tx.send(Command::ToggleLike(tr.id.clone()));
                }
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_start_radio_current(move || {
                let br = b.borrow();
                if let Some(ref tr) = br.current_track {
                    let _ = br.cmd_tx.send(Command::StartRadio(tr.clone()));
                }
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_set_sleep_timer(move |mode_i| {
                let _ = b
                    .borrow()
                    .cmd_tx
                    .send(Command::SetSleepTimer(SleepTimerMode::from_index(mode_i)));
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_open_now_playing(move || {
                let _ = b
                    .borrow()
                    .cmd_tx
                    .send(Command::Navigate(PageRef::NowPlaying));
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_toggle_mini_player(move || {
                let _ = b.borrow().cmd_tx.send(Command::ToggleMiniPlayer);
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_open_current_album(move || {
                let br = b.borrow();
                if let Some(aid) = br.current_track.as_ref().and_then(|t| t.album_id()) {
                    let _ = br
                        .cmd_tx
                        .send(Command::Navigate(PageRef::Album(aid.to_owned())));
                }
            });
        }
        {
            let b = Rc::clone(&b);
            np.on_open_current_artist(move || {
                let br = b.borrow();
                if let Some(aid) = br
                    .current_track
                    .as_ref()
                    .and_then(|t| t.primary_artist_id())
                {
                    let _ = br
                        .cmd_tx
                        .send(Command::Navigate(PageRef::Artist(aid.to_owned())));
                }
            });
        }
    };

    wire_np(app.global::<NowPlaying>(), Rc::clone(&bridge));
    wire_np(mini.global::<NowPlaying>(), Rc::clone(&bridge));
    wire_np(tray_menu.global::<NowPlaying>(), Rc::clone(&bridge));

    // ---- Apple-style TrayMenuWindow callbacks ----
    {
        let b = Rc::clone(&bridge);
        tray_menu.on_open_app(move || {
            let mut br = b.borrow_mut();
            br.hide_tray_menu();
            let _ = br.cmd_tx.send(Command::ShowMainWindow);
        });
    }
    {
        let b = Rc::clone(&bridge);
        tray_menu.on_toggle_island(move || {
            let mut br = b.borrow_mut();
            br.hide_tray_menu();
            let _ = br.cmd_tx.send(Command::ToggleMiniPlayer);
        });
    }
    {
        let b = Rc::clone(&bridge);
        tray_menu.on_cycle_sleep_timer(move || {
            let br = b.borrow();
            let cur = br
                .tray_menu
                .upgrade()
                .map(|tm| tm.global::<NowPlaying>().get_sleep_timer_mode())
                .unwrap_or(0);
            let next = match cur {
                0 => SleepTimerMode::Minutes(15),
                1 => SleepTimerMode::Minutes(30),
                2 => SleepTimerMode::Minutes(60),
                4 => SleepTimerMode::EndOfTrack,
                _ => SleepTimerMode::Off,
            };
            let _ = br.cmd_tx.send(Command::SetSleepTimer(next));
        });
    }
    {
        let b = Rc::clone(&bridge);
        tray_menu.on_dismiss(move || {
            b.borrow_mut().hide_tray_menu();
        });
    }
    {
        let b = Rc::clone(&bridge);
        tray_menu.on_quit_app(move || {
            b.borrow_mut().trigger_quit();
        });
    }
    {
        let b = Rc::clone(&bridge);
        tray_menu.window().on_close_requested(move || {
            b.borrow_mut().hide_tray_menu();
            slint::CloseRequestResponse::KeepWindowShown
        });
    }

    // ---- MiniPlayer window controls (non-modal cursor-delta drag, DPI-safe resize, close sync) ----
    {
        let b = Rc::clone(&bridge);
        mini.on_drag_started(move || {
            let mut br = b.borrow_mut();
            br.mini_drag_moved = false;
            if let Some(mh) = br.mini_hwnd
                && let (Some((cx, cy)), Some((wx, wy, _, _))) =
                    (get_cursor_pos(), get_window_rect(mh as *mut c_void))
            {
                br.mini_drag_anchor = Some((cx, cy, wx, wy));
                br.mini_last_pos = Some((wx, wy));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        mini.on_drag_moved(move || {
            let mut br = b.borrow_mut();
            if let (Some(mh), Some((sx, sy, wx, wy)), Some((cx, cy))) =
                (br.mini_hwnd, br.mini_drag_anchor, get_cursor_pos())
            {
                let dx = cx - sx;
                let dy = cy - sy;
                if dx != 0 || dy != 0 {
                    let snapped = move_window_snapped(mh as *mut c_void, wx + dx, wy + dy);
                    br.mini_last_pos = Some(snapped);
                    br.mini_drag_moved = true;
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        mini.on_drag_ended(move || {
            let mut br = b.borrow_mut();
            br.mini_drag_anchor = None;
            if br.mini_drag_moved {
                br.mini_drag_moved = false;
                if let Some((x, y)) = br.mini_last_pos {
                    let size = br.current_settings.mini_size;
                    br.current_settings.mini_x = Some(x);
                    br.current_settings.mini_y = Some(y);
                    let _ = br
                        .cmd_tx
                        .send(Command::SaveMiniPlayerPosition { x, y, size });
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        mini.on_toggle_pin(move || {
            let br = b.borrow();
            let next = !br.current_settings.mini_pinned;
            let _ = br.cmd_tx.send(Command::SetMiniPlayerPinned(next));
        });
    }
    {
        let b = Rc::clone(&bridge);
        mini.on_cycle_size(move || {
            let mut br = b.borrow_mut();
            let next = br.current_settings.mini_size.cycle();
            let (w, h) = next.dimensions();
            let size_i = match next {
                MiniPlayerSize::Pill => 0,
                MiniPlayerSize::Card => 1,
                MiniPlayerSize::Square => 2,
            };
            br.current_settings.mini_size = next;
            if let Some(m) = br.mini.upgrade() {
                m.set_size_mode(size_i);
                m.window()
                    .set_size(slint::LogicalSize::new(w as f32, h as f32));
            }
            if let Some(mh) = br.mini_hwnd {
                let (cur_x, cur_y) = get_window_rect(mh as *mut c_void)
                    .map(|(x, y, _, _)| (x, y))
                    .unwrap_or_else(|| {
                        validate_or_default_mini_rect(
                            mh as *mut c_void,
                            br.current_settings.mini_x,
                            br.current_settings.mini_y,
                            w,
                            h,
                        )
                    });
                let (fx, fy) =
                    move_and_resize_window_logical(mh as *mut c_void, cur_x, cur_y, w, h);
                br.current_settings.mini_x = Some(fx);
                br.current_settings.mini_y = Some(fy);
                let _ = br.cmd_tx.send(Command::SaveMiniPlayerPosition {
                    x: fx,
                    y: fy,
                    size: next,
                });
            }
            let _ = br.cmd_tx.send(Command::SetMiniPlayerSize(next));
        });
    }
    {
        let b = Rc::clone(&bridge);
        mini.on_restore_main(move || {
            let _ = b.borrow().cmd_tx.send(Command::ShowMainWindow);
        });
    }
    {
        let b = Rc::clone(&bridge);
        mini.on_close_mini(move || {
            let _ = b.borrow().cmd_tx.send(Command::ToggleMiniPlayer);
        });
    }
    {
        let b = Rc::clone(&bridge);
        mini.on_island_target_changed(move |w, h, r| {
            if let Ok(mut br) = b.try_borrow_mut() {
                br.apply_island_region(w, h, r);
            } else {
                // Bridge busy (change tracker fired during a patch): retry on the next tick.
                let b2 = Rc::clone(&b);
                Timer::single_shot(Duration::ZERO, move || {
                    if let Ok(mut br) = b2.try_borrow_mut() {
                        br.apply_island_region(w, h, r);
                    }
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        mini.window().on_close_requested(move || {
            let _ = b.borrow().cmd_tx.send(Command::ToggleMiniPlayer);
            slint::CloseRequestResponse::KeepWindowShown
        });
    }

    // ---- AppUi navigation & library callbacks ----
    let ui = app.global::<AppUi>();
    {
        let b = Rc::clone(&bridge);
        ui.on_navigate(move |page_str| {
            let page = match page_str.as_str() {
                "home" => PageRef::Home,
                "explore" => PageRef::Explore,
                "search" => PageRef::Search {
                    query: String::new(),
                    filter: SearchFilter::All,
                },
                "liked" => PageRef::Liked,
                "recent" => PageRef::Recent,
                "now-playing" => PageRef::NowPlaying,
                "settings" => PageRef::Settings,
                _ => PageRef::Home,
            };
            let _ = b.borrow().cmd_tx.send(Command::Navigate(page));
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_navigate_back(move || {
            let _ = b.borrow().cmd_tx.send(Command::NavigateBack);
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_navigate_forward(move || {
            let _ = b.borrow().cmd_tx.send(Command::NavigateForward);
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_open_search_page(move || {
            let _ = b.borrow().cmd_tx.send(Command::OpenSearch);
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_submit_search(move |query, filter_i| {
            let mut br = b.borrow_mut();
            let clean = query.trim().to_owned();
            if let Some(a) = br.app.upgrade() {
                let ui = a.global::<AppUi>();
                ui.set_search_inline_suffix("".into());
                ui.set_search_filter(filter_i);
                if clean.is_empty() {
                    br.clear_search_preview(&ui);
                } else {
                    if ui.get_search_query().as_str() != clean.as_str() {
                        ui.set_search_query(clean.as_str().into());
                    }
                    ui.set_search_loading(true);
                    ui.set_search_error("".into());
                    ui.set_search_empty_results(false);
                    br.sync_search_suggestion_chips(&ui, &clean);
                }
            }
            let _ = br.cmd_tx.send(Command::Search {
                query: clean,
                filter: int_to_filter(filter_i),
            });
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_set_search_filter(move |filter_i| {
            let mut br = b.borrow_mut();
            let filter = int_to_filter(filter_i);
            let clean = if let Some(a) = br.app.upgrade() {
                let ui = a.global::<AppUi>();
                ui.set_search_filter(filter_i);
                let q = ui.get_search_query().to_string();
                let trimmed = q.trim().to_owned();
                if !trimmed.is_empty() {
                    br.search_results = None;
                    ui.set_search_inline_suffix("".into());
                    ui.set_search_loading(true);
                    ui.set_search_error("".into());
                    ui.set_search_empty_results(false);
                    br.render_search_results(&ui);
                }
                trimmed
            } else {
                String::new()
            };
            let _ = br.cmd_tx.send(Command::Search {
                query: clean,
                filter,
            });
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_search_query_edited(move |query| {
            let mut br = b.borrow_mut();
            let q = query.to_string();
            let filter = if let Some(a) = br.app.upgrade() {
                let ui = a.global::<AppUi>();
                let trimmed = q.trim();
                if trimmed.is_empty() {
                    br.clear_search_preview(&ui);
                } else {
                    ui.set_search_error("".into());
                    ui.set_search_empty_results(false);
                    if trimmed.chars().count() < 2 {
                        br.search_results = None;
                        br.search_suggestion_items.clear();
                        ui.set_search_loading(false);
                        br.render_search_results(&ui);
                    } else if let Some(ref prev) = br.search_results {
                        let q_lo = trimmed.to_lowercase();
                        let prev_lo = prev.query.trim().to_lowercase();
                        if !q_lo.starts_with(&prev_lo) && !prev_lo.starts_with(&q_lo) {
                            br.search_results = None;
                            br.search_suggestion_items.clear();
                            br.render_search_results(&ui);
                        }
                    }
                    br.sync_search_suggestion_chips(&ui, &q);
                }
                int_to_filter(ui.get_search_filter())
            } else {
                SearchFilter::All
            };
            let _ = br
                .cmd_tx
                .send(Command::SearchQueryEdited { query: q, filter });
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_accept_search_suggestion(move |term| {
            let br = b.borrow();
            let clean = term.trim().to_owned();
            if clean.is_empty() {
                return;
            }
            let filter_i = if let Some(a) = br.app.upgrade() {
                let ui = a.global::<AppUi>();
                ui.set_search_query(clean.as_str().into());
                ui.set_search_inline_suffix("".into());
                ui.set_search_loading(true);
                ui.set_search_error("".into());
                ui.set_search_empty_results(false);
                br.sync_search_suggestion_chips(&ui, &clean);
                a.invoke_unfocus_search();
                ui.get_search_filter()
            } else {
                0
            };
            let _ = br.cmd_tx.send(Command::Search {
                query: clean,
                filter: int_to_filter(filter_i),
            });
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_accept_inline_completion(move || {
            let br = b.borrow();
            let accepted = if let Some(a) = br.app.upgrade() {
                let ui = a.global::<AppUi>();
                let q = ui.get_search_query().to_string();
                let suffix = ui.get_search_inline_suffix().to_string();
                if suffix.is_empty() {
                    None
                } else {
                    let full = format!("{q}{suffix}").trim().to_owned();
                    ui.set_search_query(full.as_str().into());
                    ui.set_search_inline_suffix("".into());
                    ui.set_search_loading(true);
                    ui.set_search_error("".into());
                    ui.set_search_empty_results(false);
                    br.sync_search_suggestion_chips(&ui, &full);
                    a.invoke_unfocus_search();
                    Some((full, ui.get_search_filter()))
                }
            } else {
                None
            };
            if let Some((full, filter_i)) = accepted {
                let _ = br.cmd_tx.send(Command::Search {
                    query: full,
                    filter: int_to_filter(filter_i),
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_remove_recent_track(move |track_id| {
            let _ = b
                .borrow()
                .cmd_tx
                .send(Command::RemoveRecentTrack(TrackId::new(track_id.as_str())));
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_remove_search_history_item(move |query| {
            let _ = b
                .borrow()
                .cmd_tx
                .send(Command::RemoveSearchHistoryItem(query.to_string()));
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_clear_search_history(move || {
            let _ = b.borrow().cmd_tx.send(Command::ClearSearchHistory);
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_retry_current_page(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let ui = a.global::<AppUi>();
                let page = match ui.get_active_page().as_str() {
                    "explore" => PageRef::Explore,
                    "album" => PageRef::Album(ui.get_detail_id().to_string()),
                    "playlist" => PageRef::Playlist(ui.get_detail_id().to_string()),
                    "artist" => PageRef::Artist(ui.get_artist_id().to_string()),
                    _ => PageRef::Home,
                };
                let _ = br.cmd_tx.send(Command::Navigate(page));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_open_card(move |kind, id| {
            let br = b.borrow();
            match kind.as_str() {
                "track" => {
                    if let Some(tr) = br.find_track_by_id(id.as_str()) {
                        let _ = br.cmd_tx.send(Command::StartRadio(tr));
                    }
                }
                "album" => {
                    let _ = br
                        .cmd_tx
                        .send(Command::Navigate(PageRef::Album(id.to_string())));
                }
                "playlist" => {
                    let _ = br
                        .cmd_tx
                        .send(Command::Navigate(PageRef::Playlist(id.to_string())));
                }
                "artist" => {
                    let _ = br
                        .cmd_tx
                        .send(Command::Navigate(PageRef::Artist(id.to_string())));
                }
                _ => {}
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_start_radio_card(move |kind, id| {
            let br = b.borrow();
            if kind.as_str() == "track"
                && let Some(tr) = br.find_track_by_id(id.as_str())
            {
                let _ = br.cmd_tx.send(Command::StartRadio(tr));
            } else {
                match kind.as_str() {
                    "album" => {
                        let _ = br
                            .cmd_tx
                            .send(Command::Navigate(PageRef::Album(id.to_string())));
                    }
                    "playlist" => {
                        let _ = br
                            .cmd_tx
                            .send(Command::Navigate(PageRef::Playlist(id.to_string())));
                    }
                    "artist" => {
                        let _ = br
                            .cmd_tx
                            .send(Command::Navigate(PageRef::Artist(id.to_string())));
                    }
                    _ => {}
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_play_detail_all(move |shuffle| {
            let br = b.borrow();
            let tracks: Vec<Track> = br
                .detail_view_indices
                .iter()
                .filter_map(|&i| br.detail_tracks.get(i).cloned())
                .collect();
            if tracks.is_empty() {
                return;
            }
            if shuffle {
                let _ = br.cmd_tx.send(Command::ToggleShuffle);
            }
            let _ = br.cmd_tx.send(Command::PlayTracks {
                tracks,
                index: 0,
                source: QueueSource::Playlist("detail".into()),
            });
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_play_detail_track(move |idx| {
            let br = b.borrow();
            let tracks: Vec<Track> = br
                .detail_view_indices
                .iter()
                .filter_map(|&i| br.detail_tracks.get(i).cloned())
                .collect();
            if let Some(i) = usize::try_from(idx).ok().filter(|&i| i < tracks.len()) {
                let _ = br.cmd_tx.send(Command::PlayTracks {
                    tracks,
                    index: i,
                    source: QueueSource::Playlist("detail".into()),
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_toggle_save_detail(move || {
            let br = b.borrow();
            if let Some(col) = br.detail_collection.clone() {
                if let Some(a) = br.app.upgrade() {
                    let ui = a.global::<AppUi>();
                    ui.set_detail_saved(!ui.get_detail_saved());
                }
                let _ = br.cmd_tx.send(Command::ToggleSaveCollection(col));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_load_more_playlist(move || {
            let br = b.borrow();
            if let Some(ct) = br.detail_continuation.clone() {
                let _ = br.cmd_tx.send(Command::LoadPlaylistContinuation(ct));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_play_artist_top(move || {
            let br = b.borrow();
            if !br.artist_tracks.is_empty() {
                let _ = br.cmd_tx.send(Command::PlayTracks {
                    tracks: br.artist_tracks.clone(),
                    index: 0,
                    source: QueueSource::Artist("artist".into()),
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_play_artist_radio(move || {
            let br = b.borrow();
            if let Some(first) = br.artist_tracks.first().cloned() {
                let _ = br.cmd_tx.send(Command::StartRadio(first));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_play_artist_track(move |idx| {
            let br = b.borrow();
            if let Some(i) = usize::try_from(idx)
                .ok()
                .filter(|&i| i < br.artist_tracks.len())
            {
                let _ = br.cmd_tx.send(Command::PlayTracks {
                    tracks: br.artist_tracks.clone(),
                    index: i,
                    source: QueueSource::Artist("artist".into()),
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_play_search_track(move |idx| {
            let br = b.borrow();
            if let Some(i) = usize::try_from(idx)
                .ok()
                .filter(|&i| i < br.search_tracks.len())
            {
                if let Some(a) = br.app.upgrade() {
                    a.invoke_unfocus_search();
                }
                let _ = br.cmd_tx.send(Command::PlayTracks {
                    tracks: br.search_tracks.clone(),
                    index: i,
                    source: QueueSource::Search("search".into()),
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_play_liked_track(move |idx| {
            let br = b.borrow();
            let tracks: Vec<Track> = br
                .liked_view_indices
                .iter()
                .filter_map(|&i| br.liked_tracks.get(i).cloned())
                .collect();
            if let Some(i) = usize::try_from(idx).ok().filter(|&i| i < tracks.len()) {
                let _ = br.cmd_tx.send(Command::PlayTracks {
                    tracks,
                    index: i,
                    source: QueueSource::Liked,
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_play_recent_track(move |idx| {
            let br = b.borrow();
            let tracks: Vec<Track> = br
                .recent_view_indices
                .iter()
                .filter_map(|&i| br.recent_tracks.get(i).cloned())
                .collect();
            if let Some(i) = usize::try_from(idx).ok().filter(|&i| i < tracks.len()) {
                if let Some(a) = br.app.upgrade()
                    && a.global::<AppUi>().get_active_page().as_str() == "search"
                {
                    a.invoke_unfocus_search();
                }
                let _ = br.cmd_tx.send(Command::PlayTracks {
                    tracks,
                    index: i,
                    source: QueueSource::Recent,
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_apply_library_filter(move |query, sort_i| {
            let mut br = b.borrow_mut();
            br.library_filter = query.to_string();
            br.library_sort = sort_i;
            if let Some(a) = br.app.upgrade() {
                let ui = a.global::<AppUi>();
                ui.set_library_filter(query);
                ui.set_library_sort(sort_i);
            }
            br.rebuild_filtered_liked();
            br.rebuild_filtered_recent();
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_apply_detail_filter(move |query, sort_i| {
            let mut br = b.borrow_mut();
            br.detail_filter = query.to_string();
            br.detail_sort = sort_i;
            if let Some(a) = br.app.upgrade() {
                let ui = a.global::<AppUi>();
                ui.set_detail_filter(query);
                ui.set_detail_sort(sort_i);
            }
            br.rebuild_filtered_detail();
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_open_local_playlist(move |id| {
            let _ = b
                .borrow()
                .cmd_tx
                .send(Command::Navigate(PageRef::LocalPlaylist(i64::from(id))));
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_create_local_playlist(move |name| {
            let _ = b
                .borrow()
                .cmd_tx
                .send(Command::CreatePlaylist(name.to_string()));
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_rename_local_playlist(move |id, name| {
            let _ = b.borrow().cmd_tx.send(Command::RenamePlaylist {
                id: i64::from(id),
                name: name.to_string(),
            });
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_delete_local_playlist(move |id| {
            let _ = b
                .borrow()
                .cmd_tx
                .send(Command::DeletePlaylist(i64::from(id)));
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_move_local_playlist_track(move |from, to| {
            let br = b.borrow();
            if let (Some(a), Ok(f), Ok(t)) =
                (br.app.upgrade(), usize::try_from(from), usize::try_from(to))
            {
                let pid = i64::from(a.global::<AppUi>().get_active_local_playlist_id());
                if pid > 0 {
                    let _ = br.cmd_tx.send(Command::MoveTrackInPlaylist {
                        playlist_id: pid,
                        from: f,
                        to: t,
                    });
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_remove_local_playlist_track(move |pos| {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let pid = i64::from(a.global::<AppUi>().get_active_local_playlist_id());
                if pid > 0
                    && let Ok(view_idx) = usize::try_from(pos)
                    && let Some(&orig_pos) = br.detail_view_indices.get(view_idx)
                {
                    let _ = br.cmd_tx.send(Command::RemoveTrackFromPlaylist {
                        playlist_id: pid,
                        pos: orig_pos,
                    });
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_toggle_like_track(move |id| {
            let br = b.borrow();
            if let Some(tr) = br.find_track_by_id(id.as_str()) {
                let _ = br.cmd_tx.send(Command::ToggleLikeTrack(tr));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_play_queue_index(move |idx| {
            if let Ok(i) = usize::try_from(idx) {
                let _ = b.borrow().cmd_tx.send(Command::PlayQueueIndex(i));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_move_queue_item(move |from, to| {
            if let (Ok(f), Ok(t)) = (usize::try_from(from), usize::try_from(to)) {
                let _ = b
                    .borrow()
                    .cmd_tx
                    .send(Command::MoveQueueItem { from: f, to: t });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_remove_queue_item(move |idx| {
            if let Ok(i) = usize::try_from(idx) {
                let _ = b.borrow().cmd_tx.send(Command::RemoveQueueItem(i));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_clear_queue(move || {
            let _ = b.borrow().cmd_tx.send(Command::ClearQueue);
        });
    }

    // ---- Context Menu actions ----
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_play_next(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let id = a.global::<AppUi>().get_ctx_track_id();
                if let Some(tr) = br.find_track_by_id(id.as_str()) {
                    let _ = br.cmd_tx.send(Command::Enqueue {
                        tracks: vec![tr],
                        pos: EnqueuePos::Next,
                    });
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_add_queue(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let id = a.global::<AppUi>().get_ctx_track_id();
                if let Some(tr) = br.find_track_by_id(id.as_str()) {
                    let _ = br.cmd_tx.send(Command::Enqueue {
                        tracks: vec![tr],
                        pos: EnqueuePos::End,
                    });
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_start_radio(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let id = a.global::<AppUi>().get_ctx_track_id();
                if let Some(tr) = br.find_track_by_id(id.as_str()) {
                    let _ = br.cmd_tx.send(Command::StartRadio(tr));
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_go_album(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let aid = a.global::<AppUi>().get_ctx_album_id();
                if !aid.is_empty() {
                    let _ = br
                        .cmd_tx
                        .send(Command::Navigate(PageRef::Album(aid.to_string())));
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_go_artist(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let aid = a.global::<AppUi>().get_ctx_artist_id();
                if !aid.is_empty() {
                    let _ = br
                        .cmd_tx
                        .send(Command::Navigate(PageRef::Artist(aid.to_string())));
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_copy_link(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let id = a.global::<AppUi>().get_ctx_track_id();
                if !id.is_empty() {
                    let url = format!("https://music.youtube.com/watch?v={id}");
                    if copy_text_to_clipboard(&url) {
                        let lang = crate::i18n::UiLang::from_setting(&br.current_settings.language);
                        let ui = a.global::<AppUi>();
                        ui.set_toast_text(
                            lang.pick("Link copied to clipboard", "Link copiato negli appunti")
                                .into(),
                        );
                        ui.set_toast_visible(true);
                        let app_w = br.app.clone();
                        br.toast_timer.start(
                            TimerMode::SingleShot,
                            Duration::from_secs(3),
                            move || {
                                if let Some(app) = app_w.upgrade() {
                                    app.global::<AppUi>().set_toast_visible(false);
                                }
                            },
                        );
                    }
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_open_video_browser(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let id = a.global::<AppUi>().get_ctx_track_id();
                if !id.is_empty() {
                    open_url_in_browser(&format!("https://music.youtube.com/watch?v={id}"));
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_open_home_artist(move |idx| {
            let br = b.borrow();
            if let Some(art) = br.home_top_artists_cache.get(idx as usize) {
                if let Some(ref aid) = art.artist_id
                    && !aid.is_empty()
                {
                    let _ = br
                        .cmd_tx
                        .send(Command::Navigate(PageRef::Artist(aid.clone())));
                } else {
                    let _ = br.cmd_tx.send(Command::Search {
                        query: art.name.clone(),
                        filter: SearchFilter::Artists,
                    });
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_open_playlist_picker(move |tid| {
            let br = b.borrow();
            if let Some(tr) = br.find_track_by_id(tid.as_str()) {
                let _ = br.cmd_tx.send(Command::OpenPlaylistPicker(tr));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_open_playlist_picker(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let id = a.global::<AppUi>().get_ctx_track_id();
                if let Some(tr) = br.find_track_by_id(id.as_str()) {
                    let _ = br.cmd_tx.send(Command::OpenPlaylistPicker(tr));
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_toggle_like(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let id = a.global::<AppUi>().get_ctx_track_id();
                if let Some(tr) = br.find_track_by_id(id.as_str()) {
                    let _ = br.cmd_tx.send(Command::ToggleLikeTrack(tr));
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_picker_toggle_playlist(move |pid| {
            let br = b.borrow();
            if let Some(tr) = br.picker_track.clone() {
                let _ = br.cmd_tx.send(Command::ToggleTrackInPlaylist {
                    playlist_id: i64::from(pid),
                    track: tr,
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_picker_create_and_add(move |name| {
            let br = b.borrow();
            let clean = name.trim().to_owned();
            if !clean.is_empty()
                && let Some(tr) = br.picker_track.clone()
            {
                let _ = br.cmd_tx.send(Command::CreatePlaylistAndAddTrack {
                    name: clean,
                    track: tr,
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_ctx_add_to_playlist(move |pid| {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let id = a.global::<AppUi>().get_ctx_track_id();
                if let Some(tr) = br.find_track_by_id(id.as_str()) {
                    let _ = br.cmd_tx.send(Command::AddTrackToPlaylist {
                        playlist_id: i64::from(pid),
                        track: tr,
                    });
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_confirm_ytdlp(move |ok| {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                a.global::<AppUi>().set_ytdlp_prompt_visible(false);
            }
            let _ = br.cmd_tx.send(Command::ConfirmYtDlpDownload(ok));
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_dismiss_health_banner(move || {
            if let Some(a) = b.borrow().app.upgrade() {
                a.global::<AppUi>().set_health_banner_visible(false);
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        ui.on_quit_app(move || {
            b.borrow_mut().trigger_quit();
        });
    }

    // ---- Lyrics callbacks ----
    let lyr = app.global::<LyricsState>();
    {
        let b = Rc::clone(&bridge);
        lyr.on_adjust_offset(move |delta| {
            let _ = b.borrow().cmd_tx.send(Command::AdjustLyricsOffset(delta));
        });
    }
    {
        let b = Rc::clone(&bridge);
        lyr.on_seek_to_line(move |ms| {
            let _ = b
                .borrow()
                .cmd_tx
                .send(Command::Seek(Duration::from_millis(ms.max(0) as u64)));
        });
    }

    // ---- Settings callbacks ----
    let st = app.global::<SettingsState>();
    {
        let b = Rc::clone(&bridge);
        st.on_apply_language_mode(move |mode| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.language = crate::i18n::UiLang::mode_to_setting(mode).to_owned();
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_theme_mode(move |mode| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.theme = match mode {
                1 => ThemeMode::Dark,
                2 => ThemeMode::Light,
                _ => ThemeMode::System,
            };
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_accent_mode(move |mode| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.accent_mode = match mode {
                1 => AccentMode::Musik,
                2 => AccentMode::System,
                _ => AccentMode::Dynamic,
            };
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_eq_preset(move |preset_i| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            let preset = EqPreset::from_index(preset_i);
            s.eq_preset = preset;
            if preset != EqPreset::Custom {
                s.eq_bands = preset.gains();
            }
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_eq_band(move |band_i, db_val| {
            let br = b.borrow();
            if let Ok(idx) = usize::try_from(band_i)
                && idx < 6
            {
                let mut s = br.current_settings.clone();
                s.eq_bands[idx] = db_val.clamp(-12, 12) as i8;
                s.eq_preset = EqPreset::Custom;
                let _ = br.cmd_tx.send(Command::UpdateSettings(s));
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_cover_intensity(move |val| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.cover_intensity = val.clamp(0, 100) as u8;
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_audio_quality(move |val| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.audio_quality = if val == 1 {
                AudioQuality::DataSaver
            } else {
                AudioQuality::High
            };
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_audio_only_radio(move |v| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.audio_only_radio = v;
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_replaygain(move |v| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.replaygain = v;
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_close_to_tray(move |v| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.close_to_tray = v;
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_auto_start(move |v| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.auto_start = v;
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_animations(move |v| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.animations = v;
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_mini_idle_transparency(move |v| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.mini_idle_transparency = v;
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_apply_remote_enabled(move |v| {
            let br = b.borrow();
            let mut s = br.current_settings.clone();
            s.remote_enabled = v;
            let _ = br.cmd_tx.send(Command::UpdateSettings(s));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_copy_remote_url(move || {
            let br = b.borrow();
            if let Some(a) = br.app.upgrade() {
                let url = a.global::<SettingsState>().get_remote_pair_url();
                if !url.is_empty() && copy_text_to_clipboard(url.as_str()) {
                    let lang = crate::i18n::UiLang::from_setting(&br.current_settings.language);
                    let ui = a.global::<AppUi>();
                    ui.set_toast_text(
                        lang.pick(
                            "Musik Connect link copied to clipboard",
                            "Link Musik Connect copiato negli appunti",
                        )
                        .into(),
                    );
                    ui.set_toast_visible(true);
                    let app_w = br.app.clone();
                    br.toast_timer.start(
                        TimerMode::SingleShot,
                        Duration::from_secs(3),
                        move || {
                            if let Some(app) = app_w.upgrade() {
                                app.global::<AppUi>().set_toast_visible(false);
                            }
                        },
                    );
                }
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_regenerate_remote_token(move || {
            let _ = b.borrow().cmd_tx.send(Command::RegenerateRemoteToken);
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_clear_image_cache(move || {
            let _ = b.borrow().cmd_tx.send(Command::ClearImageCache);
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_vacuum_database(move || {
            let _ = b.borrow().cmd_tx.send(Command::VacuumDatabase);
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_export_library(move || {
            let _ = b
                .borrow()
                .cmd_tx
                .send(Command::ExportLibrary(String::new()));
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_import_library(move || {
            let _ = b.borrow().cmd_tx.send(Command::ImportFromFile {
                path: String::new(),
                into_favorites: false,
            });
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_import_file(move |into_favorites| {
            let _ = b.borrow().cmd_tx.send(Command::ImportFromFile {
                path: String::new(),
                into_favorites,
            });
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_import_url_submitted(move |url, into_favorites| {
            let trimmed = url.trim().to_owned();
            if !trimmed.is_empty() {
                let _ = b.borrow().cmd_tx.send(Command::ImportFromUrl {
                    url: trimmed,
                    into_favorites,
                });
            }
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_run_health_check(move || {
            let _ = b.borrow().cmd_tx.send(Command::RunHealthCheck);
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_open_logs_folder(move || {
            let _ = b.borrow().cmd_tx.send(Command::OpenLogsFolder);
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_check_for_updates(move || {
            let _ = b
                .borrow()
                .cmd_tx
                .send(Command::CheckForUpdates { manual: true });
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_download_and_install_update(move || {
            let _ = b.borrow().cmd_tx.send(Command::DownloadAndInstallUpdate);
        });
    }
    {
        let b = Rc::clone(&bridge);
        st.on_open_update_release_page(move || {
            let br = b.borrow();
            let url = br
                .pending_update
                .as_ref()
                .map(|u| u.html_url.as_str())
                .unwrap_or("https://github.com/oxiys/Musik/releases/latest");
            open_url_in_browser(url);
        });
    }

    // ---- Main Window close-to-tray behavior (Section 7 & 11) ----
    {
        let b = Rc::clone(&bridge);
        let app_w = app.as_weak();
        app.window().on_close_requested(move || {
            let br = b.borrow();
            if br.current_settings.close_to_tray {
                if let Some(a) = app_w.upgrade() {
                    a.global::<NowPlaying>().set_window_visible(false);
                    let _ = a.hide();
                }
                let _ = br.cmd_tx.send(Command::MainWindowVisibilityChanged(false));
                debug!("Main window hidden to tray");
                slint::CloseRequestResponse::KeepWindowShown
            } else {
                drop(br);
                b.borrow_mut().trigger_quit();
                slint::CloseRequestResponse::HideWindow
            }
        });
    }
}
