use glassmusic_core::{LyricLine, LyricsKind, LyricsModel, Track, is_placeholder_artist_name};
use serde::Deserialize;
use std::collections::HashSet;
use std::time::Duration;
use thiserror::Error;
use tracing::debug;

const SIMPMUSIC_LYRICS_BASE: &str = "https://api-lyrics.simpmusic.org/v1";
const BETTER_LYRICS_URL: &str = "https://lyrics-api.boidu.dev/getLyrics";
const LRCLIB_BASE: &str = "https://lrclib.net";
const SIMPMUSIC_UA: &str = "SimpMusicLyrics/1.0";
const GLASSMUSIC_UA: &str = "Musik/0.1.0 (Windows; personal client)";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(7);

#[derive(Debug, Error)]
pub enum LyricsError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibRecord {
    track_name: Option<String>,
    artist_name: Option<String>,
    duration: Option<f64>,
    instrumental: Option<bool>,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
    #[serde(default)]
    lyricsfile: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct SimpMusicEnvelope {
    #[serde(default)]
    data: Option<Vec<SimpMusicRecord>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SimpMusicRecord {
    #[serde(default)]
    plain_lyric: String,
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    rich_sync_lyrics: Option<String>,
    #[serde(default)]
    vote: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct BetterLyricsResponse {
    #[serde(default)]
    ttml: String,
}

/// Unicode-safe string normalization (uses `char::is_alphanumeric()`, preserving Italian accents,
/// Japanese kana/kanji, Vietnamese diacritics, Cyrillic, etc.).
pub fn normalize_title(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_owned()
}

/// Cleans common YouTube Music suffixes like "(Official Video)", "[Remastered]", "(feat. ...)",
/// "(Bass Boosted)", "- Official Audio", etc.
pub fn clean_query_title(title: &str) -> String {
    let mut cleaned = title.to_owned();
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut cursor = 0usize;
        while let Some(rel_start) = cleaned[cursor..].find(open) {
            let start = cursor + rel_start;
            let Some(rel_end) = cleaned[start..].find(close) else {
                break;
            };
            let end = start + rel_end;
            let inside = cleaned[start + 1..end].to_ascii_lowercase();
            let is_noise = [
                "official",
                "video",
                "audio",
                "lyric",
                "visualizer",
                "visualiser",
                "hd",
                "4k",
                "remaster",
                "topic",
                "feat.",
                "ft.",
                "feat ",
                "ft ",
                "explicit",
                "clean",
                "bass boosted",
                "slowed",
                "reverb",
                "sped up",
                "nightcore",
                "prod.",
                "prod ",
                "music video",
            ]
            .iter()
            .any(|kw| inside.contains(kw));
            if is_noise {
                cleaned.replace_range(start..=end, " ");
            } else {
                cursor = end + 1;
            }
        }
    }

    // Strip trailing "- Official Video" / "| Official Audio"
    for sep in [" - ", " | ", " – ", " — "] {
        if let Some((head, tail)) = cleaned.rsplit_once(sep) {
            let tl = tail.to_ascii_lowercase();
            if ["official", "lyric", "audio", "video", "visualizer"]
                .iter()
                .any(|kw| tl.contains(kw))
            {
                cleaned = head.to_owned();
            }
        }
    }

    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cleans YouTube channel suffixes like "- Topic", "VEVO", "Official" from artist names.
pub fn clean_artist_name(raw: &str) -> String {
    let mut s = raw.trim().to_owned();
    for suffix in [" - Topic", " – Topic", " — Topic", "VEVO", "Vevo", "vevo"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.trim().to_owned();
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits a multi-artist credit string (e.g. `"Artist A, Artist B feat. Artist C"`) into
/// individual normalized artist names for accurate comparison.
fn split_artist_names(raw: &str) -> Vec<String> {
    let cleaned = clean_artist_name(raw);
    let mut parts = Vec::new();
    let lower_replaced = cleaned
        .replace(" feat. ", ",")
        .replace(" Feat. ", ",")
        .replace(" FEAT. ", ",")
        .replace(" ft. ", ",")
        .replace(" Ft. ", ",")
        .replace(" FT. ", ",")
        .replace(" featuring ", ",")
        .replace(" & ", ",")
        .replace(" x ", ",")
        .replace(" X ", ",")
        .replace([';', '/'], ",");

    for piece in lower_replaced.split(',') {
        let p = piece.trim();
        if !p.is_empty() && !is_placeholder_artist_name(p) {
            parts.push(p.to_owned());
        }
    }
    parts
}

/// Decodes common HTML / XML entities (`&apos;`, `&#39;`, `&quot;`, `&amp;`, `&lt;`, `&gt;`,
/// `&nbsp;`, numeric `&#NNN;` and hex `&#xHHH;`).
pub fn decode_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&'
            && let Some(rel_semi) = input[i..].find(';')
            && rel_semi <= 10
        {
            let entity = &input[i + 1..i + rel_semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "apos" => Some('\''),
                "quot" => Some('"'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "nbsp" => Some(' '),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                i += rel_semi + 1;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Strips inline rich-sync word timestamps (`<00:12.34>`, `<1:02.345>`) and leading voice markers
/// (`v1:`, `v2:`) so rich-synced lines render as clean human-readable lyric text.
pub fn strip_rich_sync_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input.trim();

    // Strip optional leading voice prefix like "v1:" or "v2:"
    if let Some(after_v) = rest.strip_prefix('v')
        && let Some(colon_pos) = after_v.find(':')
        && colon_pos > 0
        && colon_pos <= 3
        && after_v[..colon_pos].chars().all(|c| c.is_ascii_digit())
    {
        rest = after_v[colon_pos + 1..].trim_start();
    }

    let mut cursor = 0usize;
    while cursor < rest.len() {
        if rest.as_bytes()[cursor] == b'<'
            && let Some(rel_end) = rest[cursor..].find('>')
        {
            let inner = &rest[cursor + 1..cursor + rel_end];
            if parse_lrc_timestamp(inner).is_some() {
                // Separate words cleanly if adjacent tokens didn't already have whitespace
                if !out.is_empty() && !out.ends_with(char::is_whitespace) {
                    let next_char = rest[cursor + rel_end + 1..].chars().next();
                    if next_char.is_some_and(|c| {
                        !c.is_whitespace() && !matches!(c, ',' | '.' | '!' | '?' | '\'' | ')')
                    }) {
                        out.push(' ');
                    }
                }
                cursor += rel_end + 1;
                continue;
            }
        }
        let ch = rest[cursor..].chars().next().unwrap();
        out.push(ch);
        cursor += ch.len_utf8();
    }

    decode_html_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Cleans plain lyrics that accidentally carry rich-sync `<mm:ss.xx>` markers per line
/// (seen in some community SimpMusic entries).
fn clean_plain_lyrics(raw: &str) -> String {
    raw.lines()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                String::new()
            } else {
                strip_rich_sync_tags(trimmed)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

/// Parses an LRC or rich-sync LRC string into timestamp-sorted `Vec<LyricLine>`.
/// Handles multiple timestamps per line (`[00:12.34][01:02.50]Chorus`), centiseconds/milliseconds,
/// inline `<mm:ss.xxx>` rich-sync word tags, `v1:` voice prefixes, and escaped JSON `\n`.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let unescaped = if !lrc.contains('\n') && lrc.contains("\\n") {
        lrc.trim()
            .trim_matches('"')
            .replace("\\r\\n", "\n")
            .replace("\\n", "\n")
            .replace("\\r", "\n")
    } else {
        lrc.to_owned()
    };

    let mut lines = Vec::new();
    for raw_line in unescaped.lines() {
        let mut rest = raw_line.trim();
        if rest.is_empty() {
            continue;
        }
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            let Some(close_idx) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..close_idx];
            if let Some(ms) = parse_lrc_timestamp(tag) {
                timestamps.push(ms);
                rest = &rest[close_idx + 1..];
            } else {
                timestamps.clear();
                break;
            }
        }
        if timestamps.is_empty() {
            continue;
        }
        let text = strip_rich_sync_tags(rest);
        for start_ms in timestamps {
            lines.push(LyricLine {
                start_ms,
                text: text.clone(),
            });
        }
    }
    lines.sort_by_key(|l| l.start_ms);
    lines
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (min_str, sec_part) = tag.split_once(':')?;
    let mins: u64 = min_str.trim().parse().ok()?;
    let (sec_str, frac_str) = match sec_part
        .split_once('.')
        .or_else(|| sec_part.split_once(':'))
    {
        Some((s, f)) => (s, Some(f)),
        None => (sec_part, None),
    };
    let secs: u64 = sec_str.trim().parse().ok()?;
    if secs >= 60 {
        return None;
    }
    let ms: u64 = match frac_str {
        Some(f) => {
            let digits: String = f.chars().take_while(|c| c.is_ascii_digit()).collect();
            match digits.len() {
                0 => 0,
                1 => digits.parse::<u64>().ok()? * 100,
                2 => digits.parse::<u64>().ok()? * 10,
                _ => digits[..3].parse::<u64>().ok()?,
            }
        }
        None => 0,
    };
    Some(mins * 60_000 + secs * 1_000 + ms)
}

/// Parses TTML time attributes into milliseconds.
/// Supports `"H:MM:SS.mmm"`, `"M:SS.mmm"`, `"SS.mmm"`, `"123.4s"`, `"12345ms"`.
fn parse_ttml_time(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(ms_str) = s.strip_suffix("ms") {
        let val: f64 = ms_str.trim().parse().ok()?;
        return (val >= 0.0).then_some(val.round() as u64);
    }
    let s = s.strip_suffix('s').unwrap_or(s);
    let parts: Vec<&str> = s.split(':').collect();
    match parts.len() {
        3 => {
            let hours: u64 = parts[0].trim().parse().ok()?;
            let mins: u64 = parts[1].trim().parse().ok()?;
            let secs_ms = parse_seconds_fraction(parts[2])?;
            Some(hours * 3_600_000 + mins * 60_000 + secs_ms)
        }
        2 => {
            let mins: u64 = parts[0].trim().parse().ok()?;
            let secs_ms = parse_seconds_fraction(parts[1])?;
            Some(mins * 60_000 + secs_ms)
        }
        1 => parse_seconds_fraction(parts[0]),
        _ => None,
    }
}

fn parse_seconds_fraction(part: &str) -> Option<u64> {
    let (sec_str, frac_str) = match part.split_once('.') {
        Some((s, f)) => (s, Some(f)),
        None => (part, None),
    };
    let secs: u64 = sec_str.trim().parse().ok()?;
    let ms = match frac_str {
        Some(f) => {
            let digits: String = f.chars().take_while(|c| c.is_ascii_digit()).collect();
            match digits.len() {
                0 => 0,
                1 => digits.parse::<u64>().ok()? * 100,
                2 => digits.parse::<u64>().ok()? * 10,
                _ => digits[..3].parse::<u64>().ok()?,
            }
        }
        None => 0,
    };
    Some(secs * 1_000 + ms)
}

/// Extracts an XML attribute value (`name="value"` or `name='value'`) from an opening tag header.
fn extract_xml_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let mut cursor = 0usize;
    while let Some(rel) = attrs[cursor..].find(name) {
        let pos = cursor + rel;
        // Require whitespace or tag start before attribute name so e.g. `itunes:begin` doesn't alias `begin`
        let boundary_ok = pos == 0
            || attrs.as_bytes()[pos - 1].is_ascii_whitespace()
            || attrs.as_bytes()[pos - 1] == b'<';
        let after = pos + name.len();
        if boundary_ok && let Some(rest) = attrs.get(after..) {
            let trimmed = rest.trim_start();
            if let Some(after_eq) = trimmed.strip_prefix('=') {
                let val_start = after_eq.trim_start();
                let quote = val_start.as_bytes().first().copied()?;
                if quote == b'"' || quote == b'\'' {
                    let inner = &val_start[1..];
                    let end = inner.find(quote as char)?;
                    return Some(&inner[..end]);
                }
            }
        }
        cursor = after;
    }
    None
}

/// Strips XML tags inside a `<p>...</p>` block while ignoring inline translation/romanization spans
/// (`ttm:role="x-translation"` / `x-roman`) and decoding XML entities cleanly.
fn extract_ttml_paragraph_text(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut i = 0usize;
    let mut skip_span_depth = 0u32;

    while i < inner.len() {
        if inner.as_bytes()[i] == b'<'
            && let Some(rel_end) = inner[i..].find('>')
        {
            let tag = &inner[i + 1..i + rel_end];
            let tag_trimmed = tag.trim();
            let lower = tag_trimmed.to_ascii_lowercase();

            if lower.starts_with("/span") {
                skip_span_depth = skip_span_depth.saturating_sub(1);
            } else if lower.starts_with("span") {
                let is_self_closing = tag_trimmed.ends_with('/');
                let role = extract_xml_attr(tag_trimmed, "ttm:role")
                    .or_else(|| extract_xml_attr(tag_trimmed, "role"))
                    .unwrap_or("");
                let is_meta_span = role.eq_ignore_ascii_case("x-translation")
                    || role.eq_ignore_ascii_case("x-roman");
                if skip_span_depth > 0 && !is_self_closing {
                    skip_span_depth += 1;
                } else if is_meta_span && !is_self_closing {
                    skip_span_depth = 1;
                }
            } else if (lower.starts_with("br") || lower.starts_with("/br"))
                && skip_span_depth == 0
                && !out.ends_with(' ')
            {
                out.push(' ');
            }

            i += rel_end + 1;
            continue;
        }

        let next_lt = inner[i..].find('<').map(|r| i + r).unwrap_or(inner.len());
        if skip_span_depth == 0 {
            out.push_str(&inner[i..next_lt]);
        }
        i = next_lt;
    }

    decode_html_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parses Apple Music / BetterLyrics TTML XML into timestamp-sorted `Vec<LyricLine>`.
/// Validates optional `<body dur="...">` against `expected_dur_s` (when > 0) so wrong-cut TTML
/// never desyncs playback, and inserts `"•  •  •"` markers into long instrumental gaps (>= 4.5s).
pub fn parse_ttml(ttml: &str, expected_dur_s: u32) -> Vec<LyricLine> {
    if expected_dur_s > 0
        && let Some(body_pos) = ttml.find("<body")
        && let Some(rel_end) = ttml[body_pos..].find('>')
    {
        let body_tag = &ttml[body_pos..body_pos + rel_end];
        if let Some(dur_attr) = extract_xml_attr(body_tag, "dur")
            && let Some(body_dur_ms) = parse_ttml_time(dur_attr)
        {
            let diff_s = (body_dur_ms as f64 / 1000.0 - f64::from(expected_dur_s)).abs();
            if diff_s > 12.0 {
                debug!(
                    expected_dur_s,
                    ttml_dur_s = body_dur_ms / 1000,
                    "Rejecting BetterLyrics TTML: duration mismatch"
                );
                return Vec::new();
            }
        }
    }

    struct RawTtmlLine {
        start_ms: u64,
        end_ms: Option<u64>,
        text: String,
    }

    let mut raw_lines = Vec::new();
    let mut cursor = 0usize;

    while let Some(rel_p) = ttml[cursor..].find("<p") {
        let p_start = cursor + rel_p;
        let next_byte = ttml.as_bytes().get(p_start + 2).copied();
        // Ensure `<p` is followed by whitespace or `>` (not `<param` etc.)
        if !matches!(next_byte, Some(b' ' | b'\t' | b'\r' | b'\n' | b'>')) {
            cursor = p_start + 2;
            continue;
        }
        let Some(rel_open_end) = ttml[p_start..].find('>') else {
            break;
        };
        let open_end = p_start + rel_open_end;
        let open_tag = &ttml[p_start..open_end];
        if open_tag.ends_with('/') {
            cursor = open_end + 1;
            continue;
        }
        let Some(rel_close) = ttml[open_end + 1..].find("</p>") else {
            break;
        };
        let close_start = open_end + 1 + rel_close;
        let inner = &ttml[open_end + 1..close_start];
        cursor = close_start + 4;

        let Some(begin_str) = extract_xml_attr(open_tag, "begin") else {
            continue;
        };
        let Some(start_ms) = parse_ttml_time(begin_str) else {
            continue;
        };
        let end_ms = extract_xml_attr(open_tag, "end").and_then(parse_ttml_time);
        let text = extract_ttml_paragraph_text(inner);
        if text.is_empty() {
            continue;
        }

        raw_lines.push(RawTtmlLine {
            start_ms,
            end_ms,
            text,
        });
    }

    raw_lines.sort_by_key(|l| l.start_ms);

    // Insert Apple Music / Spotify style instrumental break dots for genuine long silences (>= 4.5s)
    const INTERLUDE_MIN_GAP_MS: u64 = 4_500;
    let mut out = Vec::with_capacity(raw_lines.len());
    for i in 0..raw_lines.len() {
        let cur = &raw_lines[i];
        out.push(LyricLine {
            start_ms: cur.start_ms,
            text: cur.text.clone(),
        });
        if let (Some(end_ms), Some(next)) = (cur.end_ms, raw_lines.get(i + 1))
            && next.start_ms >= end_ms.saturating_add(INTERLUDE_MIN_GAP_MS)
        {
            out.push(LyricLine {
                start_ms: end_ms + 900,
                text: String::new(),
            });
        }
    }
    out
}

/// Lightweight parser for LRCLIB's YAML `lyricsfile` 1.0 `lines:` section (fallback when
/// `syncedLyrics` is omitted on word-synced records).
fn parse_lrclib_lyricsfile_lines(yaml: &str) -> Vec<LyricLine> {
    let mut in_lines = false;
    let mut current_text: Option<String> = None;
    let mut current_start_ms: Option<u64> = None;
    let mut out = Vec::new();

    let flush = |text: &mut Option<String>, start: &mut Option<u64>, out: &mut Vec<LyricLine>| {
        if let (Some(t), Some(ms)) = (text.take(), start.take()) {
            out.push(LyricLine {
                start_ms: ms,
                text: strip_rich_sync_tags(&t),
            });
        } else {
            *text = None;
            *start = None;
        }
    };

    for raw in yaml.lines() {
        if !raw.starts_with(' ') && !raw.starts_with('\t') {
            if raw.trim() == "lines:" {
                in_lines = true;
                continue;
            } else if in_lines && !raw.trim().is_empty() {
                flush(&mut current_text, &mut current_start_ms, &mut out);
                break;
            }
        }
        if !in_lines {
            continue;
        }
        let indent = raw.bytes().take_while(|&b| b == b' ').count();
        let trimmed = raw.trim();
        if trimmed.starts_with("- ") && indent <= 2 {
            flush(&mut current_text, &mut current_start_ms, &mut out);
            let after_dash = trimmed[2..].trim();
            if let Some(val) = after_dash.strip_prefix("text:") {
                current_text = Some(unquote_yaml_scalar(val));
            } else if let Some(val) = after_dash.strip_prefix("start_ms:") {
                current_start_ms = val.trim().parse::<u64>().ok();
            }
        } else if indent <= 4 {
            if let Some(val) = trimmed.strip_prefix("text:") {
                current_text = Some(unquote_yaml_scalar(val));
            } else if let Some(val) = trimmed.strip_prefix("start_ms:") {
                current_start_ms = val.trim().parse::<u64>().ok();
            }
        }
    }
    flush(&mut current_text, &mut current_start_ms, &mut out);
    out.sort_by_key(|l| l.start_ms);
    out
}

fn unquote_yaml_scalar(raw: &str) -> String {
    let t = raw.trim();
    if t.len() >= 2 && t.starts_with('\'') && t.ends_with('\'') {
        t[1..t.len() - 1].replace("''", "'")
    } else if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t[1..t.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
    } else {
        t.to_owned()
    }
}

/// Parses YouTube timedtext XML captions (both classic `<text start="12.34">...</text>` and
/// srv3 `<p t="12340"><s>...</s></p>` formats) into timestamp-sorted `Vec<LyricLine>`.
pub fn parse_youtube_captions_xml(xml: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();

    // 1. Classic format: `<text start="12.34" dur="3.0">...</text>`
    let mut cursor = 0usize;
    while let Some(rel) = xml[cursor..].find("<text") {
        let start = cursor + rel;
        let Some(rel_end) = xml[start..].find('>') else {
            break;
        };
        let open_end = start + rel_end;
        let open_tag = &xml[start..open_end];
        let Some(rel_close) = xml[open_end + 1..].find("</text>") else {
            break;
        };
        let close_start = open_end + 1 + rel_close;
        let inner = &xml[open_end + 1..close_start];
        cursor = close_start + 7;

        if let Some(start_attr) = extract_xml_attr(open_tag, "start")
            && let Ok(secs) = start_attr.trim().parse::<f64>()
            && secs >= 0.0
        {
            // YouTube classic timedtext frequently double-encodes entities (`&amp;#39;`)
            let clean = decode_html_entities(&extract_ttml_paragraph_text(inner))
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if !clean.is_empty() {
                lines.push(LyricLine {
                    start_ms: (secs * 1000.0).round() as u64,
                    text: clean,
                });
            }
        }
    }

    // 2. srv3 format: `<p t="12340" d="3000"><s>word</s></p>`
    if lines.is_empty() {
        let mut cursor = 0usize;
        while let Some(rel) = xml[cursor..].find("<p") {
            let start = cursor + rel;
            let next_byte = xml.as_bytes().get(start + 2).copied();
            if !matches!(next_byte, Some(b' ' | b'\t' | b'\r' | b'\n' | b'>')) {
                cursor = start + 2;
                continue;
            }
            let Some(rel_end) = xml[start..].find('>') else {
                break;
            };
            let open_end = start + rel_end;
            let open_tag = &xml[start..open_end];
            if open_tag.ends_with('/') {
                cursor = open_end + 1;
                continue;
            }
            let Some(rel_close) = xml[open_end + 1..].find("</p>") else {
                break;
            };
            let close_start = open_end + 1 + rel_close;
            let inner = &xml[open_end + 1..close_start];
            cursor = close_start + 4;

            if let Some(t_attr) = extract_xml_attr(open_tag, "t")
                && let Ok(ms) = t_attr.trim().parse::<u64>()
            {
                let clean = decode_html_entities(&extract_ttml_paragraph_text(inner))
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !clean.is_empty() {
                    lines.push(LyricLine {
                        start_ms: ms,
                        text: clean,
                    });
                }
            }
        }
    }

    lines.sort_by_key(|l| l.start_ms);
    lines
}

/// Finds the active lyric line index via binary search (O(log N)), applying global Bluetooth
/// offset at read time (`pos - offset`) so cached lyrics are never mutated.
pub fn find_active_line(lines: &[LyricLine], pos_ms: u64, offset_ms: i32) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    let adjusted = (pos_ms as i64 - i64::from(offset_ms)).max(0) as u64;
    let idx = lines.partition_point(|line| line.start_ms <= adjusted);
    if idx == 0 { None } else { Some(idx - 1) }
}

fn similarity_score(a: &str, b: &str) -> f32 {
    let na = normalize_title(a);
    let nb = normalize_title(b);
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    if na == nb {
        return 1.0;
    }
    // Check safe containment only when lengths are reasonably close (prevents "Vultures" matching
    // an unrelated long title like "Vultures of the Night (Acoustic Live Session)").
    let min_len = na.chars().count().min(nb.chars().count()) as f32;
    let max_len = na.chars().count().max(nb.chars().count()) as f32;
    if (na.contains(&nb) || nb.contains(&na)) && (min_len / max_len) >= 0.55 {
        return 0.85;
    }
    let ta: HashSet<&str> = na.split_whitespace().collect();
    let tb: HashSet<&str> = nb.split_whitespace().collect();
    let inter = ta.intersection(&tb).count() as f32;
    let union = ta.union(&tb).count() as f32;
    if union == 0.0 { 0.0 } else { inter / union }
}

/// Computes the best artist match score between our track's artists and an LRCLIB record's `artist_name`.
fn best_artist_similarity(track_artists: &[String], rec_artist: &str) -> f32 {
    if track_artists.is_empty() || rec_artist.trim().is_empty() {
        return 0.0;
    }
    let joined = track_artists.join(", ");
    let mut best = similarity_score(&joined, rec_artist);

    let rec_parts = split_artist_names(rec_artist);
    for ta in track_artists {
        best = best.max(similarity_score(ta, rec_artist));
        for rp in &rec_parts {
            best = best.max(similarity_score(ta, rp));
        }
    }
    best
}

/// Extracts `(clean_title, real_artists)` from a `Track`.
/// Returns `None` if no real artist is known (so we never query metadata-based providers by title
/// alone and hallucinate lyrics from a completely different artist).
fn extract_query_identity(track: &Track) -> Option<(String, Vec<String>)> {
    let mut artists: Vec<String> = track
        .artists
        .iter()
        .flat_map(|a| split_artist_names(&a.name))
        .collect();
    artists.dedup_by(|a, b| a.eq_ignore_ascii_case(b));

    let raw_title = track.title.trim();
    if raw_title.is_empty() {
        return None;
    }

    // If track lacks structured artist metadata, try splitting "Artist - Title" from UGC video titles
    if artists.is_empty()
        && let Some((lhs, rhs)) = raw_title
            .split_once(" - ")
            .or_else(|| raw_title.split_once(" – "))
            .or_else(|| raw_title.split_once(" — "))
    {
        let extracted = split_artist_names(lhs);
        let clean_rhs = clean_query_title(rhs);
        if !extracted.is_empty() && !clean_rhs.is_empty() {
            return Some((clean_rhs, extracted));
        }
    }

    if artists.is_empty() {
        return None;
    }

    let clean_title = clean_query_title(raw_title);
    if clean_title.is_empty() {
        return None;
    }
    Some((clean_title, artists))
}

/// Strict candidate verification shared by BOTH `/api/get` and `/api/search` to eliminate wrong-song matches.
fn score_candidate(
    clean_title: &str,
    track_artists: &[String],
    target_dur_s: u32,
    rec: &LrcLibRecord,
) -> Option<(f32, bool)> {
    let rec_title_raw = rec.track_name.as_deref().unwrap_or("");
    let rec_artist_raw = rec.artist_name.as_deref().unwrap_or("");
    let rec_title_clean = clean_query_title(rec_title_raw);

    let title_sim = similarity_score(clean_title, rec_title_raw)
        .max(similarity_score(clean_title, &rec_title_clean));
    let artist_sim = best_artist_similarity(track_artists, rec_artist_raw);

    // Mandatory artist & title gates: NEVER accept a song by a different artist!
    if artist_sim < 0.60 || title_sim < 0.65 {
        return None;
    }

    let has_synced = rec
        .synced_lyrics
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || rec
            .lyricsfile
            .as_deref()
            .is_some_and(|y| !parse_lrclib_lyricsfile_lines(y).is_empty());
    let has_plain = rec
        .plain_lyrics
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || rec.instrumental.unwrap_or(false);
    if !has_synced && !has_plain {
        return None;
    }

    let mut allow_synced = has_synced;
    let duration_score = if target_dur_s > 0 {
        if let Some(d) = rec.duration.filter(|&v| v > 0.0) {
            let diff = (d - f64::from(target_dur_s)).abs();
            // Reject recordings whose duration differs by > 6s (different song / remix / extended edit)
            if diff > 6.0 {
                return None;
            }
            // Only use synced timestamps when duration matches closely (<= 4.0s) so karaoke stays in sync
            if diff > 4.0 {
                allow_synced = false;
                if !has_plain {
                    return None;
                }
            }
            (1.0 - (diff as f32 / 6.0)).clamp(0.0, 1.0)
        } else {
            // Candidate lacks duration metadata: require near-exact title + artist
            if title_sim < 0.85 || artist_sim < 0.80 {
                return None;
            }
            0.4
        }
    } else {
        // Track duration unknown: require very strict title + artist match
        if title_sim < 0.85 || artist_sim < 0.85 {
            return None;
        }
        0.5
    };

    let synced_bonus = if allow_synced { 0.12 } else { 0.0 };
    let score = title_sim * 0.45 + artist_sim * 0.35 + duration_score * 0.20 + synced_bonus;
    Some((score, allow_synced))
}

fn select_best_record(
    track: &Track,
    clean_title: &str,
    track_artists: &[String],
    records: Vec<LrcLibRecord>,
) -> Option<LyricsModel> {
    records
        .into_iter()
        .filter_map(|rec| {
            let (score, allow_synced) =
                score_candidate(clean_title, track_artists, track.duration_s, &rec)?;
            let model = record_to_model(track, rec, allow_synced)?;
            Some((score, model))
        })
        .max_by(|(a, _), (b, _)| a.total_cmp(b))
        .map(|(_, m)| m)
}

fn select_best_simpmusic_record(
    track: &Track,
    records: Vec<SimpMusicRecord>,
) -> Option<LyricsModel> {
    let mut best_synced: Option<(i32, LyricsModel)> = None;
    let mut best_plain: Option<(i32, LyricsModel)> = None;

    for rec in records {
        let vote = rec.vote;
        let synced_lines = rec
            .rich_sync_lyrics
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(parse_lrc)
            .filter(|l| !l.is_empty())
            .or_else(|| {
                rec.synced_lyrics
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(parse_lrc)
                    .filter(|l| !l.is_empty())
            });

        if let Some(lines) = synced_lines {
            let model = LyricsModel {
                track_id: Some(track.id.clone()),
                kind: LyricsKind::Synced,
                lines,
                plain: clean_plain_lyrics(&rec.plain_lyric),
                provider: String::from("SimpMusic"),
            };
            if best_synced.as_ref().is_none_or(|(v, _)| vote > *v) {
                best_synced = Some((vote, model));
            }
        } else {
            let plain = clean_plain_lyrics(&rec.plain_lyric);
            if !plain.is_empty() && best_plain.as_ref().is_none_or(|(v, _)| vote > *v) {
                best_plain = Some((
                    vote,
                    LyricsModel {
                        track_id: Some(track.id.clone()),
                        kind: LyricsKind::Plain,
                        lines: Vec::new(),
                        plain,
                        provider: String::from("SimpMusic"),
                    },
                ));
            }
        }
    }

    best_synced.or(best_plain).map(|(_, m)| m)
}

/// Multi-provider anonymous lyrics client mirroring SimpMusic's architecture:
/// 1. SimpMusic Lyrics API (exact YouTube `videoId` match -> synced & rich-sync)
/// 2. BetterLyrics API (Apple Music TTML -> studio word/line timings)
/// 3. LRCLIB (strict artist + title + duration verified -> synced LRC / lyricsfile / plain)
#[derive(Clone)]
pub struct LyricsClient {
    http: reqwest::Client,
}

impl LyricsClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    /// Queries the community SimpMusic Lyrics API directly by YouTube `videoId` (100% exact song match).
    pub async fn fetch_simpmusic(&self, track: &Track) -> Result<Option<LyricsModel>, LyricsError> {
        let video_id = track.id.as_str().trim();
        if video_id.is_empty() {
            return Ok(None);
        }
        let url = format!("{SIMPMUSIC_LYRICS_BASE}/{video_id}");
        debug!(url = %url, "Querying SimpMusic Lyrics API");

        let resp = self
            .http
            .get(url)
            .timeout(REQUEST_TIMEOUT)
            .header("Accept", "application/json")
            .header("User-Agent", SIMPMUSIC_UA)
            .send()
            .await?;

        if !resp.status().is_success() {
            return Ok(None);
        }

        let Ok(env) = resp.json::<SimpMusicEnvelope>().await else {
            return Ok(None);
        };
        let Some(records) = env.data else {
            return Ok(None);
        };
        Ok(select_best_simpmusic_record(track, records))
    }

    /// Queries BetterLyrics (Apple Music TTML cache) by clean title, primary artist, and duration.
    pub async fn fetch_better_lyrics(
        &self,
        track: &Track,
    ) -> Result<Option<LyricsModel>, LyricsError> {
        let Some((clean_title, track_artists)) = extract_query_identity(track) else {
            return Ok(None);
        };
        let primary_artist = &track_artists[0];

        let mut req_url = url::Url::parse(BETTER_LYRICS_URL).expect("valid BetterLyrics URL");
        {
            let mut pairs = req_url.query_pairs_mut();
            pairs.append_pair("s", &clean_title);
            pairs.append_pair("a", primary_artist);
            if track.duration_s > 0 {
                pairs.append_pair("d", &track.duration_s.to_string());
            }
        }

        debug!(url = %req_url, "Querying BetterLyrics TTML API");
        let resp = self
            .http
            .get(req_url)
            .timeout(REQUEST_TIMEOUT)
            .header("Accept", "application/json")
            .header("User-Agent", SIMPMUSIC_UA)
            .send()
            .await?;

        if !resp.status().is_success() {
            return Ok(None);
        }

        let Ok(body) = resp.json::<BetterLyricsResponse>().await else {
            return Ok(None);
        };
        if body.ttml.trim().is_empty() {
            return Ok(None);
        }

        let lines = parse_ttml(&body.ttml, track.duration_s);
        if lines.is_empty() {
            return Ok(None);
        }

        Ok(Some(LyricsModel {
            track_id: Some(track.id.clone()),
            kind: LyricsKind::Synced,
            lines,
            plain: String::new(),
            provider: String::from("BetterLyrics"),
        }))
    }

    /// Fetches verified synced/plain lyrics from LRCLIB. Returns `None` if no verified match exists.
    pub async fn fetch_lrclib(&self, track: &Track) -> Result<Option<LyricsModel>, LyricsError> {
        let Some((clean_title, track_artists)) = extract_query_identity(track) else {
            debug!(
                track = %track.id,
                title = %track.title,
                "Skipping LRCLIB: missing valid artist metadata"
            );
            return Ok(None);
        };
        let primary_artist = &track_artists[0];
        let full_artist = track_artists.join(", ");

        // 1. Exact endpoint `/api/get` (still verified against artist/title/duration!)
        let mut get_url =
            url::Url::parse(&format!("{LRCLIB_BASE}/api/get")).expect("valid base url");
        {
            let mut pairs = get_url.query_pairs_mut();
            pairs.append_pair("track_name", &clean_title);
            pairs.append_pair("artist_name", primary_artist);
            if let Some(album) = track.album_title() {
                pairs.append_pair("album_name", album);
            }
            if track.duration_s > 0 {
                pairs.append_pair("duration", &track.duration_s.to_string());
            }
        }

        debug!(url = %get_url, "Querying LRCLIB /api/get");
        let resp = self
            .http
            .get(get_url)
            .timeout(REQUEST_TIMEOUT)
            .header("User-Agent", GLASSMUSIC_UA)
            .send()
            .await?;
        if resp.status().is_success()
            && let Ok(rec) = resp.json::<LrcLibRecord>().await
            && let Some(model) = select_best_record(track, &clean_title, &track_artists, vec![rec])
        {
            return Ok(Some(model));
        }

        // 2. Structured `/api/search?track_name=...&artist_name=...` (far more accurate than `q=`)
        let mut struct_url =
            url::Url::parse(&format!("{LRCLIB_BASE}/api/search")).expect("valid base url");
        {
            let mut pairs = struct_url.query_pairs_mut();
            pairs.append_pair("track_name", &clean_title);
            pairs.append_pair("artist_name", primary_artist);
        }

        debug!(url = %struct_url, "Querying LRCLIB structured /api/search");
        let resp = self
            .http
            .get(struct_url)
            .timeout(REQUEST_TIMEOUT)
            .header("User-Agent", GLASSMUSIC_UA)
            .send()
            .await?;
        if resp.status().is_success() {
            let results: Vec<LrcLibRecord> = resp.json().await.unwrap_or_default();
            if let Some(model) = select_best_record(track, &clean_title, &track_artists, results) {
                return Ok(Some(model));
            }
        }

        // 3. Free-text fallback `/api/search?q=<title> <artist>` with strict verification
        let mut search_url =
            url::Url::parse(&format!("{LRCLIB_BASE}/api/search")).expect("valid base url");
        search_url
            .query_pairs_mut()
            .append_pair("q", &format!("{clean_title} {full_artist}"));

        debug!(url = %search_url, "Querying LRCLIB /api/search?q=");
        let resp = self
            .http
            .get(search_url)
            .timeout(REQUEST_TIMEOUT)
            .header("User-Agent", GLASSMUSIC_UA)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Ok(None);
        }

        let results: Vec<LrcLibRecord> = resp.json().await.unwrap_or_default();
        Ok(select_best_record(
            track,
            &clean_title,
            &track_artists,
            results,
        ))
    }

    /// Runs the full synced-first multi-provider cascade:
    /// SimpMusic (`videoId`) -> concurrent BetterLyrics (Apple TTML) + LRCLIB (strict).
    /// Always prefers `LyricsKind::Synced`; returns a verified `LyricsKind::Plain` fallback only if
    /// none of the online synced providers returned timed lines.
    pub async fn fetch_best(&self, track: &Track) -> Option<LyricsModel> {
        let mut plain_fallback: Option<LyricsModel> = None;

        // 1. Exact YouTube videoId lookup on SimpMusic Lyrics API
        if let Ok(Some(simp)) = self.fetch_simpmusic(track).await {
            if simp.kind == LyricsKind::Synced {
                return Some(simp);
            }
            if simp.kind == LyricsKind::Plain {
                plain_fallback = Some(simp);
            }
        }

        // 2. Query BetterLyrics (Apple Music TTML) and LRCLIB concurrently
        let (better_res, lrclib_res) =
            tokio::join!(self.fetch_better_lyrics(track), self.fetch_lrclib(track));

        if let Ok(Some(better)) = better_res
            && better.kind == LyricsKind::Synced
        {
            return Some(better);
        }

        if let Ok(Some(lrc)) = lrclib_res {
            if lrc.kind == LyricsKind::Synced {
                return Some(lrc);
            }
            if lrc.kind == LyricsKind::Plain && plain_fallback.is_none() {
                plain_fallback = Some(lrc);
            }
        }

        plain_fallback
    }
}

fn record_to_model(track: &Track, rec: LrcLibRecord, allow_synced: bool) -> Option<LyricsModel> {
    if rec.instrumental.unwrap_or(false) {
        return Some(LyricsModel {
            track_id: Some(track.id.clone()),
            kind: LyricsKind::Plain,
            lines: Vec::new(),
            plain: String::from("♪ Strumentale ♪"),
            provider: String::from("LRCLIB"),
        });
    }
    if allow_synced {
        let synced_lines = rec
            .synced_lyrics
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(parse_lrc)
            .filter(|l| !l.is_empty())
            .or_else(|| {
                rec.lyricsfile
                    .as_deref()
                    .map(parse_lrclib_lyricsfile_lines)
                    .filter(|l| !l.is_empty())
            });
        if let Some(lines) = synced_lines {
            return Some(LyricsModel {
                track_id: Some(track.id.clone()),
                kind: LyricsKind::Synced,
                lines,
                plain: rec.plain_lyrics.unwrap_or_default(),
                provider: String::from("LRCLIB"),
            });
        }
    }
    if let Some(plain) = rec.plain_lyrics.filter(|s| !s.trim().is_empty()) {
        return Some(LyricsModel {
            track_id: Some(track.id.clone()),
            kind: LyricsKind::Plain,
            lines: Vec::new(),
            plain: clean_plain_lyrics(&plain),
            provider: String::from("LRCLIB"),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use glassmusic_core::{ArtistRef, TrackId, TrackKind};

    fn make_track(title: &str, artists: &[&str], duration_s: u32) -> Track {
        Track {
            id: TrackId::new("test123"),
            title: title.into(),
            artists: artists
                .iter()
                .map(|a| ArtistRef {
                    id: None,
                    name: (*a).into(),
                })
                .collect(),
            album: None,
            duration_s,
            thumb: String::new(),
            explicit: false,
            kind: TrackKind::Song,
        }
    }

    fn make_rec(title: &str, artist: &str, duration: f64, synced: &str) -> LrcLibRecord {
        LrcLibRecord {
            track_name: Some(title.into()),
            artist_name: Some(artist.into()),
            duration: Some(duration),
            instrumental: Some(false),
            plain_lyrics: Some(String::from("Plain lyrics line")),
            synced_lyrics: Some(synced.into()),
            lyricsfile: None,
        }
    }

    #[test]
    fn test_parse_lrc_and_binary_search_with_offset() {
        let raw = r#"
[ti:One More Time]
[00:05.50]One more time
[00:10.00][00:25.00]We're gonna celebrate
[00:15.250]Oh yeah, all right
"#;
        let lines = parse_lrc(raw);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].start_ms, 5_500);
        assert_eq!(lines[1].start_ms, 10_000);
        assert_eq!(lines[2].start_ms, 15_250);
        assert_eq!(lines[3].start_ms, 25_000);

        assert_eq!(find_active_line(&lines, 4_000, 0), None);
        assert_eq!(find_active_line(&lines, 5_500, 0), Some(0));
        assert_eq!(find_active_line(&lines, 12_000, 0), Some(1));
        assert_eq!(find_active_line(&lines, 30_000, 0), Some(3));

        // Positive Bluetooth offset delays lyrics match (pos - offset)
        assert_eq!(find_active_line(&lines, 10_200, 500), Some(0));
        assert_eq!(find_active_line(&lines, 10_600, 500), Some(1));
    }

    #[test]
    fn test_unicode_normalization_multilingual() {
        assert_eq!(normalize_title("Perché sì!"), "perché sì");
        assert_eq!(normalize_title("Nơi Này Có Anh"), "nơi này có anh");
        assert_eq!(
            normalize_title("夜に駆ける (Official Video)"),
            "夜に駆ける official video"
        );
        assert_eq!(
            clean_query_title("夜に駆ける (Official Video)"),
            "夜に駆ける"
        );
        assert!(similarity_score("Nơi Này Có Anh", "nơi này có anh") > 0.99);
    }

    #[test]
    fn test_rejects_wrong_artist_same_title() {
        // Real bug report: "Vultures" by FullyChop (2:26) must NEVER match "Vultures" by The Offspring!
        let track = make_track("Vultures", &["FullyChop"], 146);
        let (clean, artists) = extract_query_identity(&track).expect("valid identity");
        let offspring = make_rec(
            "Vultures",
            "The Offspring",
            146.0,
            "[00:10.00]While in the streets of all our fears",
        );
        assert!(select_best_record(&track, &clean, &artists, vec![offspring]).is_none());
    }

    #[test]
    fn test_rejects_placeholder_song_artist() {
        let track = make_track("Vultures", &["Song"], 0);
        assert!(extract_query_identity(&track).is_none());
    }

    #[test]
    fn test_matches_multi_artist_and_topic_channel() {
        let track = make_track(
            "Jordan 5s (Official Video)",
            &["FullyChop - Topic", "2Pistolzz"],
            150,
        );
        let (clean, artists) = extract_query_identity(&track).expect("valid identity");
        assert_eq!(clean, "Jordan 5s");
        let rec = make_rec("Jordan 5s", "FullyChop", 151.0, "[00:05.00]Test line");
        let matched = select_best_record(&track, &clean, &artists, vec![rec]);
        assert!(matched.is_some());
        assert_eq!(matched.unwrap().kind, LyricsKind::Synced);
    }

    #[test]
    fn test_rejects_large_duration_mismatch() {
        let track = make_track("One More Time", &["Daft Punk"], 320);
        let (clean, artists) = extract_query_identity(&track).expect("valid identity");
        let radio_edit = make_rec(
            "One More Time",
            "Daft Punk",
            235.0,
            "[00:05.00]One more time",
        );
        assert!(select_best_record(&track, &clean, &artists, vec![radio_edit]).is_none());
    }

    #[test]
    fn test_parse_simpmusic_rich_sync_and_vote_selection() {
        let track = make_track("One More Time", &["Daft Punk"], 321);
        let records = vec![
            SimpMusicRecord {
                plain_lyric: String::from("<00:30.43>One <00:30.94>more <00:31.39>time"),
                synced_lyrics: None,
                rich_sync_lyrics: None,
                vote: 10,
            },
            SimpMusicRecord {
                plain_lyric: String::new(),
                synced_lyrics: Some(String::from("[00:30.43] One more time")),
                rich_sync_lyrics: Some(String::from(
                    "[00:30.43] v1:<00:30.43>One <00:30.94>more <00:31.39>time\n[01:04.91] <01:04.91>We&apos;re <01:05.14>gonna <01:05.60>celebrate",
                )),
                vote: 2,
            },
        ];

        let model = select_best_simpmusic_record(&track, records).expect("synced record wins");
        assert_eq!(model.kind, LyricsKind::Synced);
        assert_eq!(model.provider, "SimpMusic");
        assert_eq!(model.lines.len(), 2);
        assert_eq!(model.lines[0].start_ms, 30_430);
        assert_eq!(model.lines[0].text, "One more time");
        assert_eq!(model.lines[1].start_ms, 64_910);
        assert_eq!(model.lines[1].text, "We're gonna celebrate");

        // Plain fallback strips inline rich-sync timestamps too
        assert_eq!(
            clean_plain_lyrics("<00:30.43>One <00:30.94>more <00:31.39>time"),
            "One more time"
        );
    }

    #[test]
    fn test_parse_better_lyrics_ttml_and_interlude_and_translation_skip() {
        let ttml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata">
            <body dur="5:20.357">
                <div begin="30.437" end="48.000">
                    <p begin="30.437" end="32.126" ttm:agent="v1">
                        <span begin="30.437" end="30.949">One</span> <span begin="30.949" end="31.398">more</span> <span begin="31.398" end="32.126">time</span>
                        <span ttm:role="x-translation">Ancora una volta</span>
                    </p>
                    <p end="48.000" begin="00:46.130">We&apos;re gonna &amp; celebrate</p>
                </div>
            </body>
        </tt>"#;

        let lines = parse_ttml(ttml, 320);
        // Line 0 + interlude marker (gap 14s >= 4.5s) + Line 1
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].start_ms, 30_437);
        assert_eq!(lines[0].text, "One more time");
        assert_eq!(lines[1].text, "");
        assert_eq!(lines[1].start_ms, 33_026);
        assert_eq!(lines[2].start_ms, 46_130);
        assert_eq!(lines[2].text, "We're gonna & celebrate");

        // Reject TTML when body duration disagrees wildly (> 12s)
        assert!(parse_ttml(ttml, 146).is_empty());
    }

    #[test]
    fn test_parse_lrclib_lyricsfile_fallback() {
        let yaml = r#"version: '1.0'
metadata:
  title: Test Song
  artist: Test Artist
lines:
  - text: 'First line''s here'
    start_ms: 12500
    end_ms: 15000
    words:
      - text: 'First '
        start_ms: 12500
  - text: "Second line"
    start_ms: 18200
plain: |-
  First line's here
  Second line
"#;
        let lines = parse_lrclib_lyricsfile_lines(yaml);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].start_ms, 12_500);
        assert_eq!(lines[0].text, "First line's here");
        assert_eq!(lines[1].start_ms, 18_200);
        assert_eq!(lines[1].text, "Second line");
    }

    #[test]
    fn test_parse_youtube_captions_xml_classic_and_srv3() {
        let classic = r#"<?xml version="1.0" encoding="utf-8" ?>
<transcript>
  <text start="5.25" dur="3.1">Don&amp;#39;t stop the music</text>
  <text start="9.5" dur="2.0">Tonight &amp;amp; forever</text>
</transcript>"#;
        let lines = parse_youtube_captions_xml(classic);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].start_ms, 5_250);
        assert_eq!(lines[0].text, "Don't stop the music");
        assert_eq!(lines[1].start_ms, 9_500);
        assert_eq!(lines[1].text, "Tonight & forever");

        let srv3 = r#"<timedtext format="3"><body>
  <p t="12340" d="2500"><s>Hello </s><s>world</s></p>
  <p t="15800" d="1900">Next line</p>
</body></timedtext>"#;
        let lines2 = parse_youtube_captions_xml(srv3);
        assert_eq!(lines2.len(), 2);
        assert_eq!(lines2[0].start_ms, 12_340);
        assert_eq!(lines2[0].text, "Hello world");
        assert_eq!(lines2[1].start_ms, 15_800);
        assert_eq!(lines2[1].text, "Next line");
    }
}
