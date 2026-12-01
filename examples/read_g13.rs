//! Read-only inspection of the G13 and locally stored Logitech assignments.
#[path = "../src/readout.rs"]
mod readout;
fn main() -> anyhow::Result<()> {
    let snapshot = readout::read_all();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let dir = std::path::PathBuf::from(format!("../_work/g13-readout-{stamp}"));
    std::fs::create_dir_all(&dir)?;
    let text = serde_json::to_string_pretty(&snapshot)?;
    std::fs::write(dir.join("readout.json"), &text)?;
    println!("USB: {}", serde_json::to_string_pretty(&snapshot.usb)?);
    for p in &snapshot.profiles {
        println!(
            "Logitech profile: {} ({} G13 assignments)",
            p.name,
            p.assignments.len()
        );
    }
    for warning in &snapshot.warnings {
        eprintln!("{warning}");
    }
    println!("Saved to {}", dir.display());
    Ok(())
}
