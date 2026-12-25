//! After the last guardian the run stays open. A notice says why, and the
//! gold Finish button ends the run whenever the player chooses.
use super::*;

impl Ui {
    pub(super) fn cleared(&self, ui: &Layout, g: &Game) {
        if !g.cleared() || wordless() {
            return;
        }
        let at = ui.cleared_notice();
        let size = ui.cleared_size() * 2.;
        pill(at, size.x, size.y, alpha(DARK, 0.9));
        if ui.portrait {
            self.txt("All bosses defeated.", at - vec2(0., 8.5), 14., IVORY);
            self.txt("Collect your loot.", at + vec2(0., 8.5), 14., BRASS);
        } else {
            self.txt("All bosses defeated. Collect your loot.", at, 14., IVORY);
        }
        // A dark rim keeps the gold button readable on snow and on fire.
        let (button, size) = (ui.finish(), Layout::FINISH * 2.);
        pill(button, size.x + 3., size.y + 3., alpha(DARK, 0.9));
        pill(button, size.x, size.y, BRASS);
        self.txt("Finish", button, 17., Color::from_hex(0x191411));
    }
}
