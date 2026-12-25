//! The interface held upright. A wide screen never reaches this file: its
//! layout and its drawing stay exactly as they were.
use super::*;

/// Half the size of the notice slot: two rows of pickups, or the opening tip.
pub(super) const NOTICE: Vec2 = Vec2::new(96., 40.);

/// Upright, the top centre belongs to the camera cut-out and the top corners
/// to the map and the gear. Notices sit beside the map and under the gear,
/// where they cover neither the fight nor a control.
pub(super) fn notice(ui: &Layout) -> Vec2 {
    vec2(ui.width - 104., 144.)
}

impl Ui {
    pub(super) fn opening_tip_upright(&self, ui: &Layout, guide: bool) {
        let p = notice(ui) - vec2(0., 13.);
        pill(p, 188., 46., alpha(DARK, 0.87));
        let (first, second) = if guide {
            ("Follow the gold arrow", "to each boss")
        } else {
            ("Tap the mini-map", "to see your route")
        };
        self.txt(first, p - vec2(0., 9.), 14., IVORY);
        self.txt(second, p + vec2(0., 9.), 14., IVORY);
    }

    // The same words and controls as the wide sheet, stacked for a narrow one.
    pub(super) fn sheet_upright(&self, ui: &Layout, g: &Game, pad: &Pad, material: Color) {
        let mid = vec2(ui.width, ui.height) * 0.5;
        let at = |x: f32, y: f32| mid + vec2(x, y);
        if g.result != 0 {
            label(self.title.as_ref(), "Defeated", at(0., -130.), 26., BRASS);
            self.txt(
                "Dodge the bright ground warnings",
                at(0., -86.),
                16.,
                IVORY,
            );
            self.txt("to avoid the next strike.", at(0., -64.), 16., IVORY);
            for (i, name) in ["Gems", "Chests", "Teleports", "Speed ups"]
                .into_iter()
                .enumerate()
            {
                let p = at((i as f32 - 1.5) * 88., -18.);
                self.icon(i + 7, p, 15., false);
                self.txt(&g.bag[i].to_string(), p + vec2(0., 31.), 17., IVORY);
                self.txt(name, p + vec2(0., 53.), 14., BRASS);
            }
            pill(ui.new_run, 212., 48., BRASS);
            self.txt("New run", ui.new_run, 17., material);
            return;
        }
        // The sheet grew by 48 units for the zoom bar: the words above the
        // loot moved up by 24, the bars and buttons below it moved down.
        label(self.title.as_ref(), "Settings", at(0., -308.), 24., BRASS);
        self.txt(
            if pad.wheel {
                "Spell stick"
            } else {
                "Spell buttons"
            },
            at(-134., -308.),
            14.,
            IVORY,
        );
        self.txt("Paused", at(150., -308.), 14., BRASS);
        let cast = if pad.wheel {
            [
                "Flick from Frost Bolt and release to cast.",
                "Return to center to cancel.",
            ]
        } else {
            [
                "Tap a spell for guided aim",
                "or drag to aim and release to cast.",
            ]
        };
        for (n, line) in [
            "Drag the left stick to run.",
            "Push farther to sprint.",
            cast[0],
            cast[1],
        ]
        .into_iter()
        .enumerate()
        {
            self.txt(line, at(0., -274. + 19. * n as f32), 14., IVORY);
        }
        self.spell_card(3, "Tap or hold", at(0., -180.), 364., (14., 14.));
        for (n, (i, direction)) in [
            (1, "Flick left"),
            (4, "Flick right"),
            (2, "Flick up"),
            (5, "Flick down"),
        ]
        .into_iter()
        .enumerate()
        {
            let p = at((n % 2) as f32 * 184. - 92., -132. + 48. * (n / 2) as f32);
            self.spell_card(
                i,
                if pad.wheel { direction } else { "Tap or drag" },
                p,
                180.,
                (14., 14.),
            );
        }
        for (n, (i, gesture)) in [(0, "Tap to shield"), (6, "Tap to roll")]
            .into_iter()
            .enumerate()
        {
            let p = at(n as f32 * 184. - 92., -36.);
            self.spell_card(i, gesture, p, 180., (14., 14.));
        }
        for (n, line) in [
            "Tap an enemy to target it.",
            "Dodge in the direction you move.",
            "Pinch anywhere on the ground to zoom.",
        ]
        .into_iter()
        .enumerate()
        {
            self.txt(line, at(0., 8. + 19. * n as f32), 14., IVORY);
        }
        for (i, count) in g.bag.iter().enumerate() {
            let p = at(-148. + i as f32 * 88., 78.);
            self.icon(i + 7, p, 13., false);
            self.txt(&count.to_string(), p + vec2(32., 0.), 15., IVORY);
        }
        self.sliders(ui, pad);
        for button in [ui.switch_mode, ui.switch_guide] {
            pill(button, 176., 48., BRASS);
            pill(button, 173., 45., material);
        }
        self.txt(
            if pad.wheel {
                "Use spell buttons"
            } else {
                "Use spell stick"
            },
            ui.switch_mode,
            16.,
            IVORY,
        );
        self.txt(
            if pad.guide {
                "Hide boss arrow"
            } else {
                "Show boss arrow"
            },
            ui.switch_guide,
            16.,
            IVORY,
        );
        pill(ui.resume, 220., 48., BRASS);
        self.txt("Resume", ui.resume, 17., material);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TALL: [(f32, f32); 6] = [
        (1080., 1920.),
        (1080., 2400.),
        (1080., 2340.),
        (720., 1280.),
        (768., 1024.),
        (1200., 1920.),
    ];

    #[test]
    fn notices_sit_between_the_map_the_gear_and_the_fight() {
        for (w, h) in TALL {
            let ui = Layout::new(w, h);
            assert!(ui.portrait);
            let slot = notice(&ui);
            // On the screen, right of the map and its badge.
            assert!(slot.x + NOTICE.x <= ui.width - 6.);
            assert!(slot.x - NOTICE.x >= ui.map.x + Layout::MAP_SIZE.x * 0.5 + 6.);
            // Under the gear, the gem counter and the ward badge.
            let ward = ui.settings + vec2(-14., 46.);
            assert!(slot.y - NOTICE.y >= ward.y + 12.5 + 4.);
            // No lower than the map's own badge, so the fight stays clear.
            assert!(slot.y + NOTICE.y <= ui.map_badge().y + 14.);
            // At every zoom the mage's head stays below the notices, with
            // room between for the boss arrow.
            for zoom in [Pad::FAR, Pad::ZOOM, Pad::NEAR] {
                let (hero, ppm) = ui.field(zoom);
                let head = hero.y - crate::battle::gesture::HEIGHT * ppm;
                assert!(slot.y + NOTICE.y + 48. < head, "{w}x{h} zoom {zoom}");
            }
        }
    }

    #[test]
    fn the_upright_sheets_fit_inside_their_frames() {
        for (w, h) in TALL {
            let ui = Layout::new(w, h);
            let mid = vec2(ui.width, ui.height) * 0.5;
            for result in [0, 2] {
                let half = ui.sheet(result) * 0.5;
                assert!(half.x + 8. <= mid.x && half.y + 8. <= mid.y, "{w}x{h}");
                let inside = |p: Vec2, reach: Vec2| {
                    ((p - mid).abs() + reach).cmple(half - Vec2::splat(6.)).all()
                };
                if result == 0 {
                    // Title row, then the last pill.
                    assert!(inside(mid - vec2(0., 308.), vec2(60., 14.)));
                    assert!(inside(ui.switch_mode, vec2(88., 24.)));
                    assert!(inside(ui.switch_guide, vec2(88., 24.)));
                    assert!(inside(ui.resume, vec2(110., 24.)));
                    for i in 0..3 {
                        let bar = ui.slider(i);
                        assert!(inside(bar - Vec2::X * 49., vec2(27., 10.)));
                        assert!(inside(bar + Vec2::X * 188., vec2(20., 10.)));
                    }
                    // Rows from top to bottom never run into each other.
                    let rows = [
                        (-308., 14.),
                        (-245.5, 36.),
                        (-108., 94.),
                        (27., 26.),
                        (78., 13.),
                        (ui.slider(0).y - mid.y, 19.),
                        (ui.slider(1).y - mid.y, 19.),
                        (ui.slider(2).y - mid.y, 19.),
                        (ui.switch_mode.y - mid.y, 24.),
                        (ui.resume.y - mid.y, 24.),
                    ];
                    for pair in rows.windows(2) {
                        assert!(pair[0].0 + pair[0].1 <= pair[1].0 - pair[1].1, "{pair:?}");
                    }
                } else {
                    assert!(inside(mid - vec2(0., 130.), vec2(70., 16.)));
                    assert!(inside(ui.new_run, vec2(106., 24.)));
                    assert!(ui.new_run.y - 24. > mid.y + 42.);
                }
            }
        }
    }
}
