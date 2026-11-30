use glassmusic_core::{normalize_thumb_key, resize_thumb_url};
use image::imageops::FilterType;
use lru::LruCache;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use tracing::{debug, warn};

const DEFAULT_RAM_BUDGET_BYTES: usize = 6 * 1024 * 1024; // 6 MB decoded RGBA pixels (disk SSD cache decodes in <1ms)
const DEFAULT_DISK_BUDGET_BYTES: u64 = 200 * 1024 * 1024; // 200 MB compressed images

#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

impl DecodedImage {
    pub fn byte_len(&self) -> usize {
        self.rgba.len()
    }
}

struct RamCacheInner {
    lru: LruCache<String, DecodedImage>,
    used_bytes: usize,
    budget_bytes: usize,
}

impl RamCacheInner {
    fn new(budget_bytes: usize) -> Self {
        Self {
            lru: LruCache::new(NonZeroUsize::new(256).unwrap()),
            used_bytes: 0,
            budget_bytes,
        }
    }

    fn get(&mut self, key: &str) -> Option<DecodedImage> {
        self.lru.get(key).cloned()
    }

    fn put(&mut self, key: String, img: DecodedImage) {
        let img_bytes = img.byte_len();
        if img_bytes > self.budget_bytes {
            return;
        }
        if let Some(prev) = self.lru.pop(&key) {
            self.used_bytes = self.used_bytes.saturating_sub(prev.byte_len());
        }
        while self.used_bytes + img_bytes > self.budget_bytes {
            if let Some((_, evicted)) = self.lru.pop_lru() {
                self.used_bytes = self.used_bytes.saturating_sub(evicted.byte_len());
            } else {
                break;
            }
        }
        self.used_bytes += img_bytes;
        self.lru.put(key, img);
    }

    fn clear(&mut self) {
        self.lru.clear();
        self.used_bytes = 0;
    }
}

/// Two-level image cache:
/// - RAM LRU with strict byte budget (6 MB default) for decoded RGBA images
/// - Disk LRU with 200 MB cap for compressed downloads
/// - Deduplicates by normalized URL key (stripping `=wNNN-hNNN`) + target pixel size
#[derive(Clone)]
pub struct ImageCache {
    http: reqwest::Client,
    disk_dir: PathBuf,
    disk_budget_bytes: u64,
    ram: Arc<Mutex<RamCacheInner>>,
}

impl ImageCache {
    pub fn new(http: reqwest::Client, disk_dir: impl AsRef<Path>) -> Self {
        let disk_dir = disk_dir.as_ref().to_path_buf();
        let _ = std::fs::create_dir_all(&disk_dir);
        Self {
            http,
            disk_dir,
            disk_budget_bytes: DEFAULT_DISK_BUDGET_BYTES,
            ram: Arc::new(Mutex::new(RamCacheInner::new(DEFAULT_RAM_BUDGET_BYTES))),
        }
    }

    pub fn cache_key(url: &str, target_px: u32) -> String {
        format!("{}@{target_px}", normalize_thumb_key(url))
    }

    fn disk_path_for_key(&self, key: &str) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        self.disk_dir.join(format!("{:016x}.img", hasher.finish()))
    }

    /// Fetches (RAM -> Disk -> HTTP), decodes, and downscales to `target_px` square.
    pub async fn load(&self, url: &str, target_px: u32) -> Option<DecodedImage> {
        if url.is_empty() || target_px == 0 {
            return None;
        }
        let key = Self::cache_key(url, target_px);

        // 1. RAM LRU hit
        if let Ok(mut ram) = self.ram.lock()
            && let Some(img) = ram.get(&key)
        {
            return Some(img);
        }

        // 2. Disk cache hit or HTTP fetch
        let disk_path = self.disk_path_for_key(&key);
        let raw_bytes = match tokio::fs::read(&disk_path).await {
            Ok(bytes) if !bytes.is_empty() => bytes,
            _ => {
                let fetch_url = resize_thumb_url(url, target_px);
                let resp = match self.http.get(&fetch_url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    Ok(r) => {
                        debug!(status = %r.status(), url = %fetch_url, "Image HTTP error");
                        return None;
                    }
                    Err(err) => {
                        debug!(error = %err, url = %fetch_url, "Image fetch failed");
                        return None;
                    }
                };
                let bytes = resp.bytes().await.ok()?.to_vec();
                if bytes.is_empty() {
                    return None;
                }
                let _ = tokio::fs::write(&disk_path, &bytes).await;
                self.maybe_prune_disk_async();
                bytes
            }
        };

        // 3. Decode + resize on blocking pool to avoid starving Tokio async workers
        let decoded = tokio::task::spawn_blocking(move || decode_and_resize(&raw_bytes, target_px))
            .await
            .ok()??;

        if let Ok(mut ram) = self.ram.lock() {
            ram.put(key, decoded.clone());
        }
        Some(decoded)
    }

    /// Releases all decoded images from RAM (called when window is hidden/minimized).
    pub fn clear_ram_cache(&self) {
        if let Ok(mut ram) = self.ram.lock() {
            ram.clear();
        }
    }

    pub fn ram_used_bytes(&self) -> usize {
        self.ram.lock().map(|r| r.used_bytes).unwrap_or(0)
    }

    pub fn disk_used_bytes(&self) -> u64 {
        let Ok(entries) = std::fs::read_dir(&self.disk_dir) else {
            return 0;
        };
        entries
            .filter_map(Result::ok)
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum()
    }

    pub fn clear_disk_cache(&self) -> std::io::Result<()> {
        self.clear_ram_cache();
        if let Ok(entries) = std::fs::read_dir(&self.disk_dir) {
            for entry in entries.flatten() {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        Ok(())
    }

    fn maybe_prune_disk_async(&self) {
        let dir = self.disk_dir.clone();
        let budget = self.disk_budget_bytes;
        tokio::task::spawn_blocking(move || {
            if let Err(err) = prune_disk_lru(&dir, budget) {
                warn!("Disk image cache prune failed: {err}");
            }
        });
    }
}

fn decode_and_resize(bytes: &[u8], target_px: u32) -> Option<DecodedImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let resized = if img.width() > target_px || img.height() > target_px {
        img.resize_to_fill(target_px, target_px, FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(DecodedImage {
        width,
        height,
        rgba: Arc::new(rgba.into_raw()),
    })
}

fn prune_disk_lru(dir: &Path, budget_bytes: u64) -> std::io::Result<()> {
    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total: u64 = 0;

    for entry in std::fs::read_dir(dir)?.flatten() {
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            let len = meta.len();
            let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            total += len;
            files.push((entry.path(), len, mtime));
        }
    }

    if total <= budget_bytes {
        return Ok(());
    }

    // Oldest first
    files.sort_by_key(|(_, _, t)| *t);
    let target = (budget_bytes * 85) / 100;
    for (path, len, _) in files {
        if total <= target {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ram_lru_enforces_byte_budget() {
        let mut cache = RamCacheInner::new(100);
        cache.put(
            "a".into(),
            DecodedImage {
                width: 4,
                height: 4,
                rgba: Arc::new(vec![0; 64]),
            },
        );
        assert_eq!(cache.used_bytes, 64);

        // Adding another 64-byte image must evict "a"
        cache.put(
            "b".into(),
            DecodedImage {
                width: 4,
                height: 4,
                rgba: Arc::new(vec![1; 64]),
            },
        );
        assert_eq!(cache.used_bytes, 64);
        assert!(cache.get("a").is_none());
        assert!(cache.get("b").is_some());
    }
}
