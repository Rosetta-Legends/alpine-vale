//! The Finish button. Once the last guardian has fallen the run stays open
//! so the loot can be collected; this button ends it when the player says so.
use super::*;

impl Layout {
    /// Half the size of the Finish button. It is drawn as large as it answers.
    pub const FINISH: Vec2 = Vec2::new(62., 19.);
    /// Half the size of the notice that says why the run is still open.
    pub fn cleared_size(&self) -> Vec2 {
        if self.portrait {
            vec2(82., 19.)
        } else {
            vec2(150., 12.)
        }
    }
    /// The Finish button sits at the right edge under the gear and the ward
    /// badge, above the spell thumb, where no thumb rests.
    pub fn finish(&self) -> Vec2 {
        vec2(self.width - 78., if self.portrait { 211. } else { 119. })
    }
    /// Sideways the notice is one line under the pickup notices. Upright it
    /// is two lines beside the button, under the map.
    pub fn cleared_notice(&self) -> Vec2 {
        if self.portrait {
            vec2(108., 208.)
        } else {
            vec2(self.width * 0.5, 66.)
        }
    }
    pub(super) fn finish_hit(&self, p: Vec2) -> bool {
        (p - self.finish()).abs().cmple(Self::FINISH).all()
    }
}

#[cfg(test)]
mod tests {
    use super::super::shapes::{apart, controls, keep_clear, slab, SIDEWAYS, TALL};
    use super::super::tests::contact;
    use super::*;
    use TouchPhase::*;

    // Fell every guardian the way a player does: a Frost Bolt from close by
    // on each, with each already at its last breath.
    fn clear(g: &mut Game) {
        let guardians: Vec<_> = g.enemies.iter().filter(|e| e.kind >= 3).map(|e| e.id).collect();
        for id in guardians {
            for _ in 0..900 {
                let Some(e) = g.enemies.iter_mut().find(|e| e.id == id && e.hp > 0.) else {
                    break;
                };
                e.hp = e.hp.min(0.01);
                let at = e.pos;
                g.pos = at - Vec2::Y * 4.;
                g.hp = g.max;
                g.step(1. / 60., Vec2::ZERO, false, Some(3), Some(at), false);
            }
        }
        assert!(g.cleared() && g.result == 0, "the guardians still stand");
    }

    #[test]
    fn the_finish_button_and_its_notice_keep_clear_of_everything_in_both_shapes() {
        for (w, h) in SIDEWAYS.into_iter().chain(TALL) {
            let ui = Layout::new(w, h);
            let button = slab("Finish", ui.finish(), Layout::FINISH);
            let notice = slab("cleared notice", ui.cleared_notice(), ui.cleared_size());
            // What else can be on the screen while the loot is collected.
            let hub = ui.wheel[3];
            let name = hub - vec2(0., if ui.portrait { 137. } else { 125. });
            let pickups = if ui.portrait {
                slab("pickups", vec2(ui.width - 104., 144.), vec2(96., 40.))
            } else {
                slab("pickups", vec2(ui.width * 0.5, 30.), vec2(187., 20.))
            };
            let others = [
                slab("spell name", name, vec2(87., 14.5)),
                slab("last spell", vec2(ui.width * 0.5, ui.height - 30.), vec2(79., 13.)),
                pickups,
            ];
            for zone in [&button, &notice] {
                let (low, high) = (zone.at - zone.half, zone.at + zone.half);
                assert!(
                    low.min_element() >= 6. && high.x <= ui.width - 6. && high.y <= ui.height,
                    "{w}x{h}: the {} leaves the screen",
                    zone.name
                );
                for wheel in [true, false] {
                    for other in controls(&ui, wheel).iter().chain(&others) {
                        assert!(
                            apart(zone, other),
                            "{w}x{h}: the {} covers the {}",
                            zone.name,
                            other.name
                        );
                    }
                }
                // The mage at every camera distance. The notice may sit in
                // the air over her head, never on her or her health bar.
                for zoom in [Pad::FAR, Pad::ZOOM, Pad::NEAR] {
                    let (feet, metres) = ui.field(zoom);
                    let tall = crate::battle::gesture::HEIGHT * metres;
                    let body = slab(
                        "mage",
                        feet - Vec2::Y * tall * 0.5,
                        vec2(0.5 * metres, tall * 0.5 + 4.),
                    );
                    assert!(apart(zone, &body), "{w}x{h}: the {} covers the mage", zone.name);
                }
                for part in keep_clear(&ui) {
                    let air = part.name == "mage" && zone.name != "Finish";
                    assert!(air || apart(zone, &part), "{w}x{h}: the {} covers the {}", zone.name, part.name);
                }
            }
            assert!(apart(&button, &notice), "{w}x{h}");
            // The button is a real target, and its word is 17 units tall.
            assert!(Layout::FINISH.x * 2. >= 120. && Layout::FINISH.y * 2. >= 38.);
            // Nothing else answers there: no spell, no stick, no map, no gear.
            for corner in [vec2(-1., -1.), vec2(1., -1.), vec2(-1., 1.), vec2(1., 1.), Vec2::ZERO] {
                let p = ui.finish() + corner * Layout::FINISH;
                assert!(ui.finish_hit(p), "{w}x{h}");
                assert!(ui.button(p, true).is_none() && ui.button(p, false).is_none());
                assert!(!ui.steers(p) && !ui.map_hit(p) && p.distance(ui.settings) >= 28.);
            }
            assert!(!ui.finish_hit(ui.stick) && !ui.finish_hit(ui.settings));
            assert!(ui.wheel.iter().chain(&ui.spells).all(|&p| !ui.finish_hit(p)));
        }
    }

    #[test]
    fn finish_ends_a_cleared_run_and_does_nothing_before_or_behind_a_sheet() {
        for (w, h) in [(2388., 1080.), (1280., 720.), (1080., 2400.), (1080., 1920.)] {
            let ui = Layout::new(w, h);
            let mut g = Game::new(7);
            let mut pad = Pad::new();
            // While a guardian stands there is no button: the spot is ground.
            contact(&mut pad, &ui, &g, 0, ui.finish(), Started);
            contact(&mut pad, &ui, &g, 0, ui.finish(), Ended);
            pad.tick(&mut g);
            assert!(!pad.finish && g.result == 0 && !pad.paused && !pad.map, "{w}x{h}");

            clear(&mut g);
            let drops = g.drops_left();
            assert!(drops > 0);
            // The thumbs keep their controls beside the button.
            contact(&mut pad, &ui, &g, 1, ui.stick, Started);
            contact(&mut pad, &ui, &g, 2, ui.wheel[0], Started);
            assert!(pad.knob().is_some() && pad.tap.take() == Some((0, None)) && !pad.finish);
            contact(&mut pad, &ui, &g, 1, ui.stick, Ended);
            // Behind the settings sheet and the open map it does not answer.
            contact(&mut pad, &ui, &g, 3, ui.settings, Started);
            contact(&mut pad, &ui, &g, 4, ui.finish(), Started);
            assert!(pad.paused && !pad.finish);
            contact(&mut pad, &ui, &g, 5, ui.resume, Started);
            contact(&mut pad, &ui, &g, 6, ui.map, Started);
            contact(&mut pad, &ui, &g, 7, ui.finish(), Started);
            assert!(!pad.paused && !pad.map && !pad.finish && g.result == 0);
            // One press ends the run. What lies on the ground stays there.
            let bag = g.bag;
            contact(&mut pad, &ui, &g, 8, ui.finish() + Layout::FINISH * 0.9, Started);
            assert!(pad.finish && pad.knob().is_none() && pad.tap.is_none());
            pad.tick(&mut g);
            assert!(!pad.finish && g.result == 1 && g.bag == bag, "{w}x{h}");
            assert_eq!(g.drops_left(), drops);
            // Then the victory button restarts, as after any win.
            contact(&mut pad, &ui, &g, 9, ui.victory_replay(), Started);
            assert!(pad.restart);
        }
    }
}
