//! The toolbar icons: rasterized from `assets/icons` at build time (ADR 0007), shown at 20 pt
//! inside the toolbar's 28 pt buttons.

use std::sync::Mutex;

include!(concat!(env!("OUT_DIR"), "/icons_data.rs"));

/// The decoded rasters, so each PNG is decoded once per process instead of once per frame.
static DECODED: Mutex<Vec<(usize, usize, egui::ColorImage)>> = Mutex::new(Vec::new());

/// The texture for the icon `name`, at the raster nearest the window's scale factor.
pub fn texture(ctx: &egui::Context, name: &str) -> egui::TextureHandle {
    let scale = (ctx.pixels_per_point().round() as usize).clamp(1, 3);
    let (index, frames) = ICONS.iter().enumerate().find(|(_, (n, _))| *n == name).expect("the icon exists");
    let image = {
        let mut cache = DECODED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match cache.iter().find(|(i, s, _)| *i == index && *s == scale) {
            Some((_, _, image)) => image.clone(),
            None => {
                let mut reader = png::Decoder::new(std::io::Cursor::new(frames.1[scale - 1])).read_info().expect("the png reads");
                let mut pixels = vec![0; reader.output_buffer_size().expect("the png buffer has a size")];
                let info = reader.next_frame(&mut pixels).expect("the png frame reads");
                let image = egui::ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &pixels);
                cache.push((index, scale, image.clone()));
                image
            },
        }
    };
    ctx.load_texture_cached(format!("icon/{name}/{scale}"), egui::Id::unique((name, scale)), image, egui::TextureOptions::LINEAR)
}
