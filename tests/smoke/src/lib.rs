//! End-to-end extraction and libmpv playback smoke tests (Section 15 & Phase 0 Spike).
//! Excluded from regular `cargo test`; run manually with:
//! `cargo test -p glassmusic-smoke --features smoke -- --nocapture`

#[cfg(all(test, feature = "smoke"))]
mod smoke_tests {
    use glassmusic_core::{AudioQuality, SearchFilter, TrackId};
    use glassmusic_player::{MpvPlayer, PlayerCmd, PlayerEvent};
    use glassmusic_yt::{Catalog, RangeProxy, StreamResolver, YtClient};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    const SMOKE_TRACKS: &[(&str, &str)] = &[
        ("FGBhQbmPwH8", "Official track: Daft Punk - One More Time"),
        ("5NV6Rdv1a3I", "Official MV: Daft Punk - Get Lucky"),
        ("dQw4w9WgXcQ", "Classic MV: Rick Astley"),
        ("kJQP7kiw5Fk", "High-volume MV: Despacito"),
        ("fJ9rUzIMcZQ", "Classic Rock: Bohemian Rhapsody"),
        ("9bZkp7q19f0", "K-Pop MV: Gangnam Style"),
        ("JGwWNGJdvx8", "Pop Track: Shape of You"),
        ("OPf0YbXqDm0", "Funk Track: Uptown Funk"),
        ("YQHsXMglC9A", "Ballad: Hello"),
        ("CevxZvSJLk8", "Pop MV: Roar"),
    ];

    fn make_client() -> YtClient {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap();
        let tmp = std::env::temp_dir().join("glassmusic-smoke-rp");
        let _ = std::fs::create_dir_all(&tmp);
        YtClient::new(http, tmp, None, PathBuf::from("yt-dlp.exe"), None).unwrap()
    }

    #[tokio::test]
    async fn spike_01_search_resolve_and_head_check() {
        let client = make_client();
        let search = client
            .search("Daft Punk One More Time", SearchFilter::Songs)
            .await
            .expect("YouTube Music search failed");
        assert!(!search.tracks.is_empty(), "Expected search results");
        let first = &search.tracks[0];
        println!(
            "[Spike 0.1] Found: '{}' by '{}' (id={})",
            first.title,
            first.artist_display(),
            first.id
        );

        let outcome = client
            .resolve_stream(&first.id, AudioQuality::High, false)
            .await
            .expect("Stream extraction failed");
        println!(
            "[Spike 0.1] Resolved via {:?} | itag={} | {} kbps | mime={} | clen={:?}",
            outcome.stream.source,
            outcome.stream.itag,
            outcome.stream.bitrate_kbps,
            outcome.stream.mime,
            outcome.stream.content_length
        );

        let (status, _) = client
            .verify_stream_url(&outcome.stream.url, outcome.stream.user_agent.as_deref())
            .await
            .expect("HEAD/Range verification failed");
        println!("[Spike 0.1] Range 0-1 CDN HTTP status = {status}");
        assert!(status == 200 || status == 206);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spike_02_mpv_playback_and_time_pos() {
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .with_test_writer()
            .try_init();

        let client = make_client();
        let proxy = RangeProxy::start(client.http_client().clone())
            .await
            .expect("RangeProxy bind failed");

        let outcome = client
            .resolve_stream(&TrackId::new("FGBhQbmPwH8"), AudioQuality::High, false)
            .await
            .expect("Stream resolution failed");
        let playback_url = proxy
            .register(&outcome.stream)
            .unwrap_or_else(|| outcome.stream.url.clone());
        println!(
            "[Spike 0.2] Playing via RangeProxy: {playback_url} (itag={}, clen={:?})",
            outcome.stream.itag, outcome.stream.content_length
        );

        let mut player = MpvPlayer::spawn(None).expect("Failed to load libmpv-2.dll");
        let rx = player.event_receiver();
        player.send(PlayerCmd::SetVolume(0.05)).unwrap();
        player
            .send(PlayerCmd::LoadUrl {
                url: playback_url,
                user_agent: None,
                start_paused: false,
                start_pos_s: None,
            })
            .unwrap();

        let deadline = Instant::now() + Duration::from_secs(12);
        let mut saw_position = false;
        let mut did_seek_60 = false;
        let mut did_seek_240 = false;
        let mut saw_post_seek = false;

        while Instant::now() < deadline {
            if let Ok(ev) = rx.recv_timeout(Duration::from_millis(150)) {
                println!("[Spike 0.2] PlayerEvent: {ev:?}");
                if let PlayerEvent::Position { pos_ms, dur_ms } = ev {
                    if pos_ms > 200 && dur_ms > 0 && !did_seek_60 {
                        saw_position = true;
                        did_seek_60 = true;
                        println!("[Spike 0.2] Testing instant seek to 60.0s...");
                        player.send(PlayerCmd::SeekAbsolute(60.0)).unwrap();
                    } else if did_seek_60 && !did_seek_240 && pos_ms >= 59_000 {
                        did_seek_240 = true;
                        println!("[Spike 0.2] Testing late-track seek to 240.0s (75%)...");
                        player.send(PlayerCmd::SeekAbsolute(240.0)).unwrap();
                    } else if did_seek_240 && pos_ms >= 239_000 {
                        saw_post_seek = true;
                        break;
                    }
                }
                if let PlayerEvent::TrackError(err) = ev {
                    panic!("libmpv reported TrackError: {err}");
                }
            }
        }

        player.send(PlayerCmd::SetPaused(true)).unwrap();
        player.shutdown();
        assert!(
            saw_position,
            "Expected non-zero time-pos events from libmpv"
        );
        assert!(
            saw_post_seek,
            "Expected late-track seek to 240s to succeed cleanly"
        );
    }

    #[tokio::test]
    async fn smoke_suite_ten_tracks() {
        let client = make_client();
        let mut ok_count = 0usize;
        for (id, desc) in SMOKE_TRACKS {
            match client
                .resolve_stream(&TrackId::new(*id), AudioQuality::High, false)
                .await
            {
                Ok(outcome) => {
                    ok_count += 1;
                    println!(
                        "PASS | {id} | {desc} | {:?} | itag={}",
                        outcome.stream.source, outcome.stream.itag
                    );
                }
                Err(err) => {
                    println!("FAIL | {id} | {desc} | {err}");
                }
            }
        }
        println!("Smoke suite passed {ok_count}/{}", SMOKE_TRACKS.len());
        assert!(
            ok_count >= 7,
            "Expected at least 7/10 smoke tracks to succeed"
        );
    }

    #[tokio::test]
    async fn smoke_download_prefer_mp4_via_proxy() {
        let client = make_client();
        let proxy = RangeProxy::start(client.http_client().clone())
            .await
            .unwrap();
        let tracks = [
            ("rwNFmGQ-fE8", "Or Sum"),
            ("3S8ppIHWDew", "LEGGENDA"),
            ("FGBhQbmPwH8", "One More Time"),
            ("5NV6Rdv1a3I", "Get Lucky"),
            ("JGwWNGJdvx8", "Shape of You"),
        ];
        for (id, name) in tracks {
            let t0 = Instant::now();
            let outcome = client
                .resolve_stream_with_options(&TrackId::new(id), AudioQuality::High, false, true)
                .await
                .unwrap_or_else(|e| panic!("resolve_stream failed for {name} ({id}): {e}"));
            let resolve_ms = t0.elapsed().as_millis();
            let local = proxy
                .register_with_warmup(&outcome.stream, false)
                .expect("RangeProxy register failed");
            let t_dl = Instant::now();
            let resp = client
                .http_client()
                .get(&local)
                .send()
                .await
                .unwrap_or_else(|e| panic!("proxy GET failed for {name}: {e}"));
            let status = resp.status();
            let hdr_len = resp.content_length();
            let bytes = resp
                .bytes()
                .await
                .unwrap_or_else(|e| panic!("proxy read body failed for {name}: {e}"));
            let dl_ms = t_dl.elapsed().as_millis();
            println!(
                "{name:15} ({id}) | resolve={resolve_ms:4}ms dl={dl_ms:4}ms | {:?} itag={} | st={status} | clen={hdr_len:?} read={}",
                outcome.stream.source,
                outcome.stream.itag,
                bytes.len()
            );
            assert!(status.is_success(), "Expected 2xx for {name}, got {status}");
            if let Some(expected) = hdr_len {
                assert_eq!(
                    bytes.len() as u64,
                    expected,
                    "Truncated download for {name}: got {} of {expected}",
                    bytes.len()
                );
            }
        }
    }
}
