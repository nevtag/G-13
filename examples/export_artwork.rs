//! Export exactly the device texture uploaded by the application for visual QA.
#[path = "../src/monitor/artwork.rs"]
mod artwork;
#[path = "../src/monitor/theme.rs"]
#[allow(dead_code)]
mod theme;

fn main() -> anyhow::Result<()> {
    let ctx = eframe::egui::Context::default();
    theme::SystemTheme::default().refresh(&ctx);
    let visuals = &ctx.style().visuals;
    let mut preview = image::RgbaImage::from_pixel(600, 859,
        image::Rgba(visuals.extreme_bg_color.to_array()));
    image::imageops::overlay(&mut preview, &artwork::load_colored([255, 255, 255])?, 0, 0);
    preview.save("target/g13-artwork-preview.png")?;
    println!("Native Windows palette: window={:?}, panel={:?}, text={:?}, selection={:?}, selected text={:?}",
        visuals.extreme_bg_color, visuals.panel_fill, visuals.text_color(),
        visuals.selection.bg_fill, visuals.selection.stroke.color);
    Ok(())
}
