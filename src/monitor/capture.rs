//! Optional renderer-owned screenshot for checking the application's layout.
use eframe::egui;

pub(super) struct Capture {
    path: Option<std::path::PathBuf>,
    started: std::time::Instant,
    requested: bool,
}

impl Default for Capture {
    fn default() -> Self {
        let args = std::env::args().collect::<Vec<_>>();
        let path = args
            .iter()
            .position(|a| a == "--ui-snapshot")
            .and_then(|i| args.get(i + 1))
            .map(std::path::PathBuf::from);
        Self {
            path,
            started: std::time::Instant::now(),
            requested: false,
        }
    }
}

impl Capture {
    pub(super) fn update(&mut self, ctx: &egui::Context) {
        let Some(path) = self.path.as_ref() else {
            return;
        };
        let frame = ctx.input(|input| {
            input.events.iter().find_map(|event| {
                if let egui::Event::Screenshot { image, .. } = event {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(frame) = frame {
            let pixels = frame
                .pixels
                .iter()
                .flat_map(|p| p.to_array())
                .collect::<Vec<_>>();
            let result = (|| -> anyhow::Result<()> {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                image::save_buffer(
                    path,
                    &pixels,
                    frame.width() as u32,
                    frame.height() as u32,
                    image::ColorType::Rgba8,
                )?;
                Ok(())
            })();
            if let Err(error) = result {
                log::warn!("UI snapshot: {error:#}");
            }
            self.path = None;
        } else if !self.requested && self.started.elapsed().as_secs_f32() > 2. {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            self.requested = true;
        }
    }
}
