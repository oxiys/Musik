/// Embedded Apple-style Mobile Remote PWA assets from `mobile-remote/` + brand icon.
/// Keeps `Musik.exe` 100% self-contained while maintaining a cleanly separated mobile frontend folder.
pub const INDEX_HTML: &str = include_str!("../../../mobile-remote/index.html");
pub const STYLES_CSS: &str = include_str!("../../../mobile-remote/styles.css");
pub const APP_JS: &str = include_str!("../../../mobile-remote/app.js");
pub const MANIFEST_JSON: &str = include_str!("../../../mobile-remote/manifest.webmanifest");
pub const ICON_PNG: &[u8] = include_bytes!("../../../assets/musik-logo.png");
