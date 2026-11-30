use directories::BaseDirs;
use std::path::{Path, PathBuf};

/// Standard GlassMusic data paths under `%LocalAppData%\GlassMusic`.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub img_cache_dir: PathBuf,
    pub tools_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppPaths {
    pub fn default_app_paths() -> std::io::Result<Self> {
        let base = if let Ok(local) = std::env::var("LOCALAPPDATA") {
            PathBuf::from(local)
        } else if let Some(dirs) = BaseDirs::new() {
            dirs.data_local_dir().to_path_buf()
        } else {
            std::env::current_dir()?
        };
        Self::from_root(base.join("GlassMusic"))
    }

    pub fn from_root(root: impl AsRef<Path>) -> std::io::Result<Self> {
        let root = root.as_ref().to_path_buf();
        let data_dir = root.join("data");
        let db_path = data_dir.join("glassmusic.db");
        let img_cache_dir = root.join("cache").join("img");
        let tools_dir = root.join("tools");
        let logs_dir = root.join("logs");

        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(&img_cache_dir)?;
        std::fs::create_dir_all(&tools_dir)?;
        std::fs::create_dir_all(&logs_dir)?;

        Ok(Self {
            root,
            data_dir,
            db_path,
            img_cache_dir,
            tools_dir,
            logs_dir,
        })
    }

    pub fn yt_dlp_path(&self) -> PathBuf {
        self.tools_dir.join("yt-dlp.exe")
    }
}
