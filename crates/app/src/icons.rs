//! The toolbar icons: rasterized from `assets/icons` at build time (ADR 0008), shown at 20 pt
//! inside the toolbar's 28 pt buttons.

include!(concat!(env!("OUT_DIR"), "/icons_data.rs"));

/// The raster (1x to 3x) for a scale factor: the next size up, so it is downscaled, never softened.
fn scale_for(pixels_per_point: f32) -> usize {
    (pixels_per_point.ceil() as usize).clamp(1, 3)
}

/// The texture for the icon `name`, decoded and uploaded once per context.
pub fn texture(ctx: &egui::Context, name: &str) -> egui::TextureHandle {
    let scale = scale_for(ctx.pixels_per_point());
    let id = egui::Id::unique(("icon", name, scale));
    if let Some(texture) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return texture;
    }
    let (_, frames) = ICONS.iter().find(|(n, _)| *n == name).expect("the icon exists");
    let mut reader = png::Decoder::new(std::io::Cursor::new(frames[scale - 1])).read_info().expect("the png reads");
    let mut pixels = vec![0; reader.output_buffer_size().expect("the png buffer has a size")];
    let info = reader.next_frame(&mut pixels).expect("the png frame reads");
    let image = egui::ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &pixels);
    let texture = ctx.load_texture(format!("icon/{name}/{scale}"), image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

#[cfg(test)]
mod tests {
    use super::scale_for;

    #[test]
    fn the_raster_is_never_smaller_than_the_screen_size() {
        let picked: Vec<usize> = [1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0].map(scale_for).into();
        assert_eq!(picked, [1, 2, 2, 2, 3, 3, 3]);
    }
}
