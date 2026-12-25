//! Whose health bar is on the field. The owner's rule: a health bar stays
//! hidden until its owner has been hurt, guardians and the mage included.

/// True while a health bar is drawn: its owner lives and is below full health.
pub fn bar_shown(hp: f32, max: f32) -> bool {
    hp > 0. && hp < max
}

/// How far down the screen a guardian's bar is drawn, from its feet and its
/// height in pixels: over its head, but never above the picture while it stands
/// in it.
pub fn guardian_bar(feet: f32, tall: f32, ppm: f32) -> f32 {
    (feet - tall * 0.89).max((ppm * 0.42).min(feet))
}

#[cfg(test)]
mod tests {
    use super::bar_shown;
    use crate::battle::Game;
    use macroquad::prelude::*;

    const TICK: f32 = 1. / 60.;

    // Place, health, full health and wakefulness of one enemy while it lives.
    fn read(g: &Game, id: usize) -> Option<(Vec2, f32, f32, bool)> {
        let e = g.enemies.iter().find(|e| e.id == id && e.hp > 0.)?;
        Some((e.pos, e.hp, e.max, e.awake))
    }

    #[test]
    fn a_health_bar_waits_for_the_first_wound_guardians_included() {
        // The mini-boss (3) and the boss (4).
        for kind in [3, 4] {
            let mut g = Game::new(7);
            // A fresh run shows no bar at all: not hers, not one enemy's.
            assert!(!bar_shown(g.hp, g.max));
            assert!(g.enemies.iter().all(|e| !bar_shown(e.hp, e.max)));
            let id = g.enemies.iter().find(|e| e.kind == kind).expect("a guardian").id;
            // She walks up to it. It wakes and comes for her, unhurt: no bar.
            g.pos = read(&g, id).unwrap().0 - Vec2::Y * 6.;
            for _ in 0..30 {
                g.hp = g.max;
                g.step(TICK, Vec2::ZERO, false, None, None, false);
            }
            let (_, hp, max, awake) = read(&g, id).expect("the guardian");
            assert!(awake && hp == max, "kind {kind}: it did not wake unhurt");
            assert!(!bar_shown(hp, max), "kind {kind}: an unhurt guardian shows its bar");
            // Her first bolt lands: from that moment its bar is there.
            for _ in 0..600 {
                let Some((at, hp, max, _)) = read(&g, id) else { break };
                if hp < max {
                    break;
                }
                g.pos = at - Vec2::Y * 4.;
                g.hp = g.max;
                g.step(TICK, Vec2::ZERO, false, Some(3), Some(at), false);
            }
            let (_, hp, max, _) = read(&g, id).expect("the guardian");
            assert!(hp < max && bar_shown(hp, max), "kind {kind}: a hurt guardian hides its bar");
            // What was never hit still shows none, awake or asleep.
            assert!(g.enemies.iter().filter(|e| e.hp >= e.max).all(|e| !bar_shown(e.hp, e.max)));
            // When it falls its bar goes with it.
            assert!(!bar_shown(0., max) && !bar_shown(-3., max), "kind {kind}");
        }
        // Her own bar follows the same rule.
        let g = Game::new(7);
        assert!(!bar_shown(g.max, g.max) && bar_shown(g.max - 1., g.max) && !bar_shown(0., g.max));
    }

    #[test]
    fn the_field_draws_every_health_bar_through_this_rule() {
        // The drawing lives in lib.rs: an enemy's bar and her own both ask
        // `bar_shown`, and no guardian has an exception of its own again.
        let field = include_str!("../lib.rs");
        assert!(field.matches("ui::bar_shown(").count() >= 2, "a bar is drawn by another rule");
        assert!(!field.contains("e.awake && e.kind >= 3"), "an awake guardian shows its bar unhurt");
    }
}
