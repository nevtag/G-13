//! Brief RGB transfer smoke test; restores the initial device-reported color.
use anyhow::{Context, Result};
use std::time::Duration;

fn main() -> Result<()> {
    let handle = rusb::open_device_with_vid_pid(0x046d, 0xc21c).context("G13 not found")?;
    let timeout = Duration::from_secs(1);
    let mut before = [0u8; 5];
    anyhow::ensure!(
        handle.read_control(0xa1, 0x01, 0x0307, 0, &mut before, timeout)? == 5,
        "Short RGB report"
    );
    let target = if before[1..4] == [0, 170, 255] {
        [255, 170, 0]
    } else {
        [0, 170, 255]
    };
    let result = (|| -> Result<()> {
        let sent = handle.write_control(
            0x21,
            0x09,
            0x0307,
            0,
            &[7, target[0], target[1], target[2], 0],
            timeout,
        )?;
        std::thread::sleep(Duration::from_millis(150));
        let mut readback = [0u8; 5];
        let received = handle.read_control(0xa1, 0x01, 0x0307, 0, &mut readback, timeout)?;
        println!(
            "Before: {before:02x?}; sent: {sent} bytes; readback ({received}): {readback:02x?}"
        );
        anyhow::ensure!(sent == 5, "Short color write");
        anyhow::ensure!(
            received == 5 && readback[1..4] == target,
            "Device did not report the test color"
        );
        Ok(())
    })();
    let restored = handle.write_control(
        0x21,
        0x09,
        0x0307,
        0,
        &[7, before[1], before[2], before[3], 0],
        timeout,
    )?;
    anyhow::ensure!(restored == 5, "Short restore write");
    println!("Initial color restored ({restored} bytes).");
    result
}
