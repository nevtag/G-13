# Logitech G13 artwork

Original image files copied unchanged from the user's local Logitech Gaming
Software 9.02 installation at the user's request on 2026-11-03.

- `G13device.png`: updated device body from LGS’s local user image cache, 600 × 859 pixels, with transparency. This is smoother than the older copy under Program Files.
- `G13keys.png`: lettering/backlight overlay, 600 × 859 pixels, with transparency.
- `navigation/`: nine unchanged navigation icons from the installed LGS
  `Resources/Images` directory, added on 2026-11-04. Their individual origins and
  SHA-256 hashes are recorded in `navigation/provenance.json`.

The local application embeds these files at build time. It no longer needs the
Logitech installation or an external asset folder to display the device.

Origin and SHA-256 hashes are recorded in `provenance.json`. These are Logitech
artwork assets; copying them into this project does not relicense them under
the Rust source code's GPL license.

The renderer composites the original white backlight mask over the body in sRGB
before uploading one texture to egui, avoiding the inflated halo caused by linear
light blending of two separate textures. `cargo run --example export_artwork`
exports the exact composited texture on the current Windows window background
to `target/g13-artwork-preview.png` for visual inspection.
