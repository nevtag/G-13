//! Compose the original Logitech layers in their legacy sRGB color space.
const BODY: &[u8] = include_bytes!("../../assets/logitech-g13/G13device.png");
const KEYS: &[u8] = include_bytes!("../../assets/logitech-g13/G13keys.png");

#[cfg(test)]
fn load() -> anyhow::Result<image::RgbaImage> {
    load_colored([255, 255, 255])
}

pub(super) fn load_colored(rgb: [u8; 3]) -> anyhow::Result<image::RgbaImage> {
    let mut body = image::load_from_memory_with_format(BODY, image::ImageFormat::Png)?.into_rgba8();
    let mut keys = image::load_from_memory_with_format(KEYS, image::ImageFormat::Png)?.into_rgba8();
    anyhow::ensure!(body.dimensions() == (600, 859) && keys.dimensions() == body.dimensions(), "unexpected G13 artwork dimensions");
    // LGS/Qt blends these legacy assets in sRGB. Sending the white mask to
    // egui as a separate texture instead blends it in linear light, inflating
    // the faint halo. Compose once before uploading; keep both source PNGs intact.
    for pixel in keys.pixels_mut() {
        for channel in 0..3 { pixel[channel] = (u16::from(pixel[channel]) * u16::from(rgb[channel]) / 255) as u8; }
    }
    image::imageops::overlay(&mut body, &keys, 0, 0);
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_legends_keep_subtle_halo_and_bright_centers() {
        let image = load().unwrap();
        // Samples from the original cached body and white backlight mask.
        // Compositing the mask in linear space instead made this halo much brighter.
        assert_eq!(image.get_pixel(98, 227).0, [72, 73, 74, 255]);
        assert_eq!(image.get_pixel(98, 234).0, [243, 243, 243, 255]);
    }

    #[test]
    fn unused_rgb_outside_device_stays_transparent() {
        let image = load().unwrap();
        assert_eq!(image.get_pixel(30, 10).0[3], 0);
        assert_eq!(image.get_pixel(20, 630).0[3], 0);
    }
}
