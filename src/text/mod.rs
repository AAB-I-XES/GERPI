mod font;
mod glyph;
mod rasterizer;
mod shaping;

pub use font::FontManager;
pub use shaping::shape_text;

use std::sync::{Mutex, OnceLock};

static FONT_MANAGER: OnceLock<Result<Mutex<FontManager>, String>> = OnceLock::new();

pub fn measure_text(text: &str, size: f32) -> i32 {
    measure_text_with_family(text, size, None)
}

pub fn measure_text_with_family(text: &str, size: f32, family: Option<&str>) -> i32 {
    let Ok(manager) = font_manager() else {
        return 0;
    };
    let Ok(manager) = manager.lock() else {
        return 0;
    };
    let Some(face) = manager.select(family) else {
        return 0;
    };
    shape_text(face, text, size)
        .iter()
        .map(|glyph| glyph.bitmap.metrics.advance_width.round() as i32)
        .sum()
}

pub fn register_font_bytes(family: &str, bytes: &[u8]) -> Result<(), String> {
    let manager = font_manager()?;
    let mut manager = manager
        .lock()
        .map_err(|_| "Font manager lock was poisoned.".to_string())?;
    manager.load_bytes(family, bytes)
}

pub fn register_font_file(family: &str, path: impl AsRef<std::path::Path>) -> Result<(), String> {
    let manager = font_manager()?;
    let mut manager = manager
        .lock()
        .map_err(|_| "Font manager lock was poisoned.".to_string())?;
    manager.load_file(family, path)
}

pub fn draw_text(
    frame: &mut [u8],
    width: i32,
    height: i32,
    x: i32,
    baseline: i32,
    text: &str,
    size: f32,
    color: [u8; 4],
) -> Result<(), String> {
    draw_text_with_family(frame, width, height, x, baseline, text, size, color, None)
}

pub fn draw_text_with_family(
    frame: &mut [u8],
    width: i32,
    height: i32,
    x: i32,
    baseline: i32,
    text: &str,
    size: f32,
    color: [u8; 4],
    family: Option<&str>,
) -> Result<(), String> {
    let manager = font_manager()?;
    let manager = manager
        .lock()
        .map_err(|_| "Font manager lock was poisoned.".to_string())?;
    let face = manager
        .select(family)
        .ok_or_else(|| "No registered fallback font is available.".to_string())?;
    let glyphs = shape_text(face, text, size);

    for glyph in glyphs {
        let top = baseline - glyph.bitmap.metrics.height as i32 - glyph.bitmap.metrics.ymin;
        for row in 0..glyph.bitmap.metrics.height {
            for column in 0..glyph.bitmap.metrics.width {
                let coverage = glyph.bitmap.coverage[row * glyph.bitmap.metrics.width + column];
                if coverage == 0 {
                    continue;
                }

                let px = x + glyph.x + column as i32;
                let py = top + row as i32;
                if px < 0 || py < 0 || px >= width || py >= height {
                    continue;
                }

                let index = ((py * width + px) * 4) as usize;
                if index + 3 >= frame.len() {
                    continue;
                }
                let alpha = u16::from(coverage);
                for channel in 0..3 {
                    let background = u16::from(frame[index + channel]);
                    let foreground = u16::from(color[channel]);
                    frame[index + channel] =
                        ((foreground * alpha + background * (255 - alpha)) / 255) as u8;
                }
                frame[index + 3] = 255;
            }
        }
    }

    Ok(())
}

fn font_manager() -> Result<&'static Mutex<FontManager>, String> {
    match FONT_MANAGER.get_or_init(|| FontManager::with_embedded_fallback().map(Mutex::new)) {
        Ok(manager) => Ok(manager),
        Err(error) => Err(error.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::{measure_text, measure_text_with_family, FontManager};

    #[test]
    fn embedded_font_loads_and_measures_text() {
        assert!(FontManager::with_embedded_fallback().is_ok());
        assert!(measure_text("Rust", 16.0) > 0);
    }

    #[test]
    fn font_manager_loads_bundled_font_bytes() {
        let bytes = include_bytes!("../../assets/fonts/SIXTY.TTF");
        let mut manager = FontManager::default();
        manager.load_bytes("Demo", bytes).unwrap();
        assert!(manager.get("demo").is_some());
    }

    #[test]
    fn selects_registered_families_and_falls_back() {
        let bytes = include_bytes!("../../assets/fonts/SIXTY.TTF");
        let mut manager = FontManager::with_embedded_fallback().unwrap();
        manager.load_bytes("Demo", bytes).unwrap();
        assert!(manager.select(Some("\"Missing\", Demo")).is_some());
        super::register_font_bytes("Test Demo", bytes).unwrap();
        assert!(measure_text_with_family("Rust", 16.0, Some("\"Test Demo\"")) > 0);
        assert!(measure_text_with_family("Rust", 16.0, Some("Missing")) > 0);
        assert!(measure_text("Rust", 16.0) > 0);
    }

    #[test]
    fn loads_font_files_into_the_shared_manager() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("fonts")
            .join("SIXTY.TTF");
        super::register_font_file("Test File", path).unwrap();
        assert!(measure_text_with_family("Browser", 14.0, Some("Test File")) > 0);
    }
}
