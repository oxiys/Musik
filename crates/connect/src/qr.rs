use qrcode::{Color, EcLevel, QrCode};
use rand::RngExt;
use std::net::{IpAddr, UdpSocket};

/// Generates a fresh 32-character lowercase hexadecimal pairing token (128 bits of entropy).
pub fn generate_token() -> String {
    let mut bytes = [0u8; 16];
    rand::rng().fill(&mut bytes);
    let mut out = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Constant-time string comparison to avoid timing side-channels on pairing tokens.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() || ab.is_empty() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Detects the machine's primary LAN IPv4 address without transmitting any network packets.
pub fn detect_lan_ipv4() -> String {
    for target in ["1.1.1.1:80", "192.168.1.1:80", "10.0.0.1:80"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0")
            && sock.connect(target).is_ok()
            && let Ok(local) = sock.local_addr()
            && let IpAddr::V4(v4) = local.ip()
            && !v4.is_loopback()
            && !v4.is_link_local()
        {
            return v4.to_string();
        }
    }
    String::from("127.0.0.1")
}

/// Returns a friendly desktop device label such as `"Musik · MY-PC"`.
pub fn detect_device_name() -> String {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let trimmed = host.trim();
    if trimmed.is_empty() {
        String::from("Musik Desktop")
    } else {
        format!("Musik · {trimmed}")
    }
}

/// Encodes `payload` into a crisp monochrome RGBA QR image with quiet zone, ready for `slint::Image`.
/// Returns `(size_px, rgba_bytes)`.
pub fn render_qr_rgba(payload: &str, target_px: u32) -> Option<(u32, Vec<u8>)> {
    let code = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::M).ok()?;
    let modules = code.width() as u32;
    let quiet: u32 = 3;
    let total_modules = modules + quiet * 2;
    let scale = (target_px / total_modules).max(2);
    let img_size = total_modules * scale;

    // Crisp pure white card background with deep OLED ink modules
    let mut rgba = vec![0xFFu8; (img_size * img_size * 4) as usize];
    for my in 0..modules {
        for mx in 0..modules {
            if code[(mx as usize, my as usize)] == Color::Dark {
                let x0 = (mx + quiet) * scale;
                let y0 = (my + quiet) * scale;
                for dy in 0..scale {
                    let row = ((y0 + dy) * img_size) as usize;
                    for dx in 0..scale {
                        let idx = (row + (x0 + dx) as usize) * 4;
                        rgba[idx] = 0x11;
                        rgba[idx + 1] = 0x11;
                        rgba[idx + 2] = 0x16;
                        rgba[idx + 3] = 0xFF;
                    }
                }
            }
        }
    }
    Some((img_size, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_generation_and_constant_time_compare() {
        let t1 = generate_token();
        let t2 = generate_token();
        assert_eq!(t1.len(), 32);
        assert_eq!(t2.len(), 32);
        assert_ne!(t1, t2);
        assert!(constant_time_eq(&t1, &t1));
        assert!(!constant_time_eq(&t1, &t2));
        assert!(!constant_time_eq("", ""));
    }

    #[test]
    fn test_render_qr_rgba_has_dark_and_quiet_pixels() {
        let (size, rgba) = render_qr_rgba("http://192.168.1.42:38472/?token=0123456789abcdef", 200)
            .expect("QR renders");
        assert!(size >= 100);
        assert_eq!(rgba.len(), (size * size * 4) as usize);
        // Top-left corner must be white quiet zone
        assert_eq!(&rgba[0..4], &[0xFF, 0xFF, 0xFF, 0xFF]);
        // Must contain dark finder-pattern pixels
        assert!(rgba.as_chunks::<4>().0.iter().any(|px| px[0] < 0x30));
    }
}
