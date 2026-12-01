//! Package a transparent PNG into a multi-resolution Windows icon.
use anyhow::{bail, Context, Result};
use image::{imageops::FilterType, DynamicImage, ImageFormat, RgbaImage};
use std::{env, fs, io::Cursor};

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 2 {
        bail!("Usage: make_desktop_icon source.png output.ico");
    }
    let source = image::open(&args[0]).context("open source image")?;
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut images = Vec::new();
    for size in sizes {
        let scaled = source.resize(size, size, FilterType::Lanczos3).to_rgba8();
        let mut canvas = RgbaImage::new(size, size);
        image::imageops::overlay(
            &mut canvas,
            &scaled,
            ((size - scaled.width()) / 2).into(),
            ((size - scaled.height()) / 2).into(),
        );
        let mut encoded = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(canvas).write_to(&mut encoded, ImageFormat::Png)?;
        images.push(encoded.into_inner());
    }
    // Windows supports PNG-compressed RGBA images in an ICO container.
    let mut icon = Vec::new();
    icon.extend_from_slice(&0u16.to_le_bytes());
    icon.extend_from_slice(&1u16.to_le_bytes());
    icon.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (size, data) in sizes.iter().zip(&images) {
        icon.extend_from_slice(&[*size as u8, *size as u8, 0, 0]);
        icon.extend_from_slice(&1u16.to_le_bytes());
        icon.extend_from_slice(&32u16.to_le_bytes());
        icon.extend_from_slice(&(data.len() as u32).to_le_bytes());
        icon.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for data in images {
        icon.extend(data);
    }
    fs::write(&args[1], icon).context("write icon")?;
    println!("Created {} (16, 24, 32, 48, 64, 128, 256 px)", args[1].to_string_lossy());
    Ok(())
}
