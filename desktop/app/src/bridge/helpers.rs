use super::*;

pub(super) fn extract_hwnd(window: &slint::Window) -> Option<isize> {
    let mut found = None;
    let _ = window.with_winit_window(|winit_win| {
        if let Ok(handle) = winit_win.window_handle()
            && let RawWindowHandle::Win32(win32) = handle.as_raw()
        {
            found = Some(win32.hwnd.get());
        }
    });
    found
}

pub(super) fn resolve_dark_mode(mode: ThemeMode) -> bool {
    match mode {
        ThemeMode::System => is_system_dark_mode(),
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
    }
}

pub(super) fn apply_accent_globals(
    app: &AppWindow,
    mini: Option<&MiniPlayerWindow>,
    tray_menu: Option<&TrayMenuWindow>,
    rgb: Rgb,
) {
    let color = Color::from_rgb_u8(rgb.r, rgb.g, rgb.b);
    let fg = best_on_accent(rgb);
    let on_accent = Color::from_rgb_u8(fg.r, fg.g, fg.b);
    let t = app.global::<Theme>();
    t.set_accent(color);
    t.set_text_on_accent(on_accent);
    if let Some(m) = mini {
        let mt = m.global::<Theme>();
        mt.set_accent(color);
        mt.set_text_on_accent(on_accent);
    }
    if let Some(tm) = tray_menu {
        let tt = tm.global::<Theme>();
        tt.set_accent(color);
        tt.set_text_on_accent(on_accent);
    }
}

pub(super) fn apply_theme_globals(
    app: &AppWindow,
    mini: &MiniPlayerWindow,
    tray_menu: Option<&TrayMenuWindow>,
    dark: bool,
    dwm_active: bool,
    animations: bool,
    sys_accent: Rgb,
) {
    let sa = Color::from_rgb_u8(sys_accent.r, sys_accent.g, sys_accent.b);
    for t in [app.global::<Theme>(), mini.global::<Theme>()] {
        t.set_dark(dark);
        t.set_dwm_active(dwm_active);
        t.set_animations_enabled(animations);
        t.set_system_accent(sa);
    }
    if let Some(tm) = tray_menu {
        let tt = tm.global::<Theme>();
        tt.set_dark(dark);
        tt.set_dwm_active(dwm_active);
        tt.set_animations_enabled(animations);
        tt.set_system_accent(sa);
    }
}

pub(super) fn rgba_to_slint_image(width: u32, height: u32, rgba: &[u8]) -> Image {
    if width == 0 || height == 0 || rgba.len() < (width as usize) * (height as usize) * 4 {
        return Image::default();
    }
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba, width, height);
    Image::from_rgba8(buf)
}

/// Downscales an RGBA buffer to fit within `max_dim × max_dim` so cached cover buffers
/// used solely for backdrop blur and accent extraction never retain full-resolution bitmaps.
pub(super) fn downscale_rgba_max(
    width: u32,
    height: u32,
    rgba: &[u8],
    max_dim: u32,
) -> (u32, u32, Vec<u8>) {
    if width == 0
        || height == 0
        || max_dim == 0
        || rgba.len() < (width as usize) * (height as usize) * 4
        || (width <= max_dim && height <= max_dim)
    {
        return (width, height, rgba.to_vec());
    }
    let (tw, th) = if width >= height {
        (
            max_dim,
            ((u64::from(height) * u64::from(max_dim)) / u64::from(width)).max(1) as u32,
        )
    } else {
        (
            ((u64::from(width) * u64::from(max_dim)) / u64::from(height)).max(1) as u32,
            max_dim,
        )
    };
    let mut out = vec![0u8; (tw as usize) * (th as usize) * 4];
    let sw = width as usize;
    for y in 0..th as usize {
        let sy =
            ((y as u64 * u64::from(height)) / u64::from(th)).min(u64::from(height - 1)) as usize;
        for x in 0..tw as usize {
            let sx =
                ((x as u64 * u64::from(width)) / u64::from(tw)).min(u64::from(width - 1)) as usize;
            let src_i = (sy * sw + sx) * 4;
            let dst_i = (y * tw as usize + x) * 4;
            out[dst_i..dst_i + 4].copy_from_slice(&rgba[src_i..src_i + 4]);
        }
    }
    (tw, th, out)
}

pub(super) fn track_to_row(
    t: &Track,
    current_id: Option<&str>,
    liked: &std::collections::HashSet<TrackId>,
) -> TrackRow {
    TrackRow {
        id: t.id.as_str().into(),
        title: t.title.as_str().into(),
        artist: t.artist_display().into(),
        album: t.album_title().unwrap_or("").into(),
        duration: if t.duration_s > 0 {
            format_duration_s(t.duration_s).into()
        } else {
            "".into()
        },
        thumb_url: t.thumb.as_str().into(),
        cover: Image::default(),
        is_playing: current_id == Some(t.id.as_str()),
        is_liked: liked.contains(&t.id),
        is_video: matches!(t.kind, TrackKind::Video | TrackKind::Ugc),
        album_id: t.album_id().unwrap_or("").into(),
        artist_id: t.primary_artist_id().unwrap_or("").into(),
    }
}

pub(super) fn album_card_to_ui(a: &AlbumCard) -> CardItem {
    let sub = match a.year {
        Some(y) if !a.artist.is_empty() => format!("{} · {y}", a.artist),
        Some(y) => y.to_string(),
        None => a.artist.clone(),
    };
    CardItem {
        id: a.id.as_str().into(),
        kind: "album".into(),
        title: a.title.as_str().into(),
        subtitle: sub.into(),
        thumb_url: a.thumb.as_str().into(),
        cover: Image::default(),
    }
}

pub(super) fn playlist_card_to_ui(p: &PlaylistCard) -> CardItem {
    let sub = match p.track_count {
        Some(n) => format!("{} · {n} brani", p.author),
        None => p.author.clone(),
    };
    CardItem {
        id: p.id.as_str().into(),
        kind: "playlist".into(),
        title: p.title.as_str().into(),
        subtitle: sub.into(),
        thumb_url: p.thumb.as_str().into(),
        cover: Image::default(),
    }
}

pub(super) fn artist_card_to_ui(ar: &ArtistCard) -> CardItem {
    CardItem {
        id: ar.id.as_str().into(),
        kind: "artist".into(),
        title: ar.name.as_str().into(),
        subtitle: ar.subscribers.as_deref().unwrap_or("Artista").into(),
        thumb_url: ar.thumb.as_str().into(),
        cover: Image::default(),
    }
}

pub(super) fn filter_to_int(f: SearchFilter) -> i32 {
    match f {
        SearchFilter::All => 0,
        SearchFilter::Songs => 1,
        SearchFilter::Albums => 2,
        SearchFilter::Artists => 3,
        SearchFilter::Playlists => 4,
        SearchFilter::Videos => 5,
    }
}

pub(super) fn int_to_filter(i: i32) -> SearchFilter {
    match i {
        1 => SearchFilter::Songs,
        2 => SearchFilter::Albums,
        3 => SearchFilter::Artists,
        4 => SearchFilter::Playlists,
        5 => SearchFilter::Videos,
        _ => SearchFilter::All,
    }
}

pub(super) fn filter_and_sort_indices(tracks: &[Track], query: &str, sort: i32) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();
    let mut indices: Vec<usize> = tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            if q.is_empty() {
                return true;
            }
            t.title.to_ascii_lowercase().contains(&q)
                || t.artist_display().to_ascii_lowercase().contains(&q)
                || t.album_title()
                    .is_some_and(|al| al.to_ascii_lowercase().contains(&q))
        })
        .map(|(i, _)| i)
        .collect();

    match sort {
        1 => indices.sort_by(|&a, &b| {
            tracks[a]
                .title
                .to_ascii_lowercase()
                .cmp(&tracks[b].title.to_ascii_lowercase())
        }),
        2 => indices.sort_by(|&a, &b| {
            tracks[a]
                .artist_display()
                .to_ascii_lowercase()
                .cmp(&tracks[b].artist_display().to_ascii_lowercase())
        }),
        3 => indices.sort_by_key(|&i| tracks[i].duration_s),
        _ => {}
    }
    indices
}

pub(super) fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}
