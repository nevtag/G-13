use super::{sanitize, Framebuffer};
use crate::games::GameProfiles;

pub(super) fn render(games: &GameProfiles) -> Framebuffer {
    let mut frame = Framebuffer::new();
    frame.draw_text(0, 0, crate::i18n::text("Spielprofile"), 1);
    frame.draw_text(88, 0, if games.locked { crate::i18n::text("Verriegelt") } else { crate::i18n::text("Offen") }, 1);
    frame.draw_hline(0, 8, 160);

    let selected = games.row();
    let count = games.links.len() + 1;
    let first = selected.saturating_sub(1).min(count.saturating_sub(3));
    for (line, row) in (first..count).take(3).enumerate() {
        let y = 10 + line as i32 * 8;
        let name = if row == 0 {
            crate::i18n::text("Standardbelegung")
        } else {
            games.display_name(&games.links[row - 1])
        };
        frame.draw_text(8, y, &sanitize(name), 1);
        if row == selected {
            frame.draw_text(0, y, ">", 1);
        }
    }

    // Softkey legends, left to right. The shackle has a visible gap when open.
    frame.draw_text(14, 35, "^", 1);
    frame.draw_text(56, 35, "v", 1);
    let x = 99;
    frame.fill_rect(x, 39, 8, 4, true);
    frame.draw_hline(x + 1, 35, 6);
    frame.fill_rect(x + 1, 36, 1, if games.locked { 3 } else { 1 }, true);
    frame.fill_rect(x + 6, 36, 1, 3, true);
    frame.draw_text(132, 35, "<-", 1);
    frame
}
