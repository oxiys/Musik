use glassmusic_core::AudioQuality;
use rustypipe::model::AudioStream;

#[derive(Debug, Clone)]
pub struct SelectedAudio<'a> {
    pub url: &'a str,
    pub itag: u32,
    pub bitrate_kbps: u32,
    pub mime: &'a str,
    pub content_length: Option<u64>,
}

/// Returns all playable audio-only streams ordered by quality preference (Section 5.2).
/// Strictly ignores streams without a direct URL (e.g. pure SABR placeholders).
pub fn ordered_audio_streams<'a>(
    streams: &'a [AudioStream],
    quality: AudioQuality,
) -> Vec<SelectedAudio<'a>> {
    ordered_audio_streams_with_preference(streams, quality, false)
}

/// Like [`ordered_audio_streams`], with an optional `prefer_mp4` mode for offline downloads so
/// Android `MediaStore.Audio.Media` (`Music/Musik`) receives native `.m4a` AAC streams (`140`/`139`)
/// whenever available instead of WebM/Opus.
pub fn ordered_audio_streams_with_preference<'a>(
    streams: &'a [AudioStream],
    quality: AudioQuality,
    prefer_mp4: bool,
) -> Vec<SelectedAudio<'a>> {
    let playable: Vec<&AudioStream> = streams
        .iter()
        .filter(|s| {
            s.url.as_deref().is_some_and(|u| {
                !u.is_empty() && !u.contains(".m3u8") && !u.contains("manifest.googlevideo.com")
            })
        })
        .collect();

    let mut ordered = Vec::with_capacity(playable.len());
    let mut used = vec![false; playable.len()];

    let preferred_itags: &[u32] = if prefer_mp4 {
        match quality {
            AudioQuality::High => &[140, 141, 139, 251, 250, 249],
            AudioQuality::DataSaver => &[139, 140, 250, 249, 251],
        }
    } else {
        quality.preferred_itags()
    };

    for &wanted_itag in preferred_itags {
        for (idx, s) in playable.iter().enumerate() {
            if !used[idx] && s.itag == wanted_itag {
                used[idx] = true;
                ordered.push(to_selected(s));
            }
        }
    }

    let mut rest: Vec<&AudioStream> = playable
        .into_iter()
        .enumerate()
        .filter_map(|(i, s)| (!used[i]).then_some(s))
        .collect();

    match quality {
        AudioQuality::High => rest.sort_by_key(|s| std::cmp::Reverse(s.bitrate)),
        AudioQuality::DataSaver => rest.sort_by_key(|s| s.bitrate),
    }

    for s in rest {
        ordered.push(to_selected(s));
    }
    ordered
}

/// Selects the highest-priority audio-only stream matching the requested quality profile.
pub fn select_best_audio_stream<'a>(
    streams: &'a [AudioStream],
    quality: AudioQuality,
) -> Option<SelectedAudio<'a>> {
    ordered_audio_streams(streams, quality).into_iter().next()
}

fn to_selected(s: &AudioStream) -> SelectedAudio<'_> {
    let bps = if s.average_bitrate > 0 {
        s.average_bitrate
    } else {
        s.bitrate
    };
    SelectedAudio {
        url: s.url.as_deref().unwrap_or_default(),
        itag: s.itag,
        bitrate_kbps: bps / 1000,
        mime: &s.mime,
        content_length: (s.size > 0).then_some(s.size),
    }
}

/// Parses the `expire=` Unix timestamp query parameter from a GoogleVideo stream URL,
/// falling back to `now + 5 hours` if not present.
pub fn parse_url_expiry_utc(stream_url: &str, fallback_now_utc: i64) -> i64 {
    if let Ok(parsed) = url::Url::parse(stream_url) {
        for (k, v) in parsed.query_pairs() {
            if k == "expire"
                && let Ok(ts) = v.parse::<i64>()
            {
                return ts;
            }
        }
    }
    fallback_now_utc + 5 * 3600
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustypipe::model::{AudioCodec, AudioFormat};

    fn dummy_stream(itag: u32, bitrate: u32, url: Option<&str>) -> AudioStream {
        // Construct via serde_json since AudioStream may be #[non_exhaustive]
        let json = serde_json::json!({
            "url": url,
            "itag": itag,
            "bitrate": bitrate,
            "average_bitrate": bitrate,
            "size": 1024,
            "last_modified": null,
            "index_range": null,
            "init_range": null,
            "duration_ms": 180000,
            "mime": "audio/webm",
            "format": AudioFormat::Webm,
            "codec": AudioCodec::Opus,
            "channels": 2,
            "is_drc": false,
            "drm_systems": [],
            "track": null
        });
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn test_format_selection_high_and_datasaver() {
        let streams = vec![
            dummy_stream(249, 50_000, Some("https://cdn/249")),
            dummy_stream(250, 70_000, Some("https://cdn/250")),
            dummy_stream(140, 128_000, Some("https://cdn/140")),
            dummy_stream(251, 160_000, Some("https://cdn/251")),
            dummy_stream(774, 256_000, None), // no URL -> skipped
        ];

        let high = select_best_audio_stream(&streams, AudioQuality::High).unwrap();
        assert_eq!(high.itag, 251);
        assert_eq!(high.url, "https://cdn/251");

        let saver = select_best_audio_stream(&streams, AudioQuality::DataSaver).unwrap();
        assert_eq!(saver.itag, 250);

        let mp4_high = ordered_audio_streams_with_preference(&streams, AudioQuality::High, true);
        assert_eq!(mp4_high[0].itag, 140);
    }

    #[test]
    fn test_parse_url_expiry() {
        let url = "https://rr1.googlevideo.com/videoplayback?expire=1800000000&itag=251";
        assert_eq!(parse_url_expiry_utc(url, 1700000000), 1800000000);
    }
}
