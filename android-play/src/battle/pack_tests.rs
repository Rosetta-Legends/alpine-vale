use super::*;

// One cast into twelve tough lesser enemies standing 1.5 m apart in front of
// the mage: how many hits, on how many of them, each checked to be drawn
// where it lands on its own tick.
fn into_a_pack(slot: usize, seconds: f32) -> (usize, usize) {
    let mut g = Game::new(7);
    g.enemies.retain(|e| e.kind < 3);
    g.enemies.truncate(12);
    for (i, e) in g.enemies.iter_mut().enumerate() {
        e.pos = g.pos + vec2((i % 4) as f32 * 1.5 - 2.25, 2.4 + (i / 4) as f32 * 1.5);
        (e.home, e.hp, e.max) = (e.pos, 9999., 9999.);
    }
    (g.hp, g.max) = (1e6, 1e6);
    let mut hits = Vec::new();
    let mut when = Vec::new();
    let mut press = Some(slot);
    for _ in 0..(seconds * 60.) as usize {
        g.step(1. / 60., Vec2::ZERO, false, press.take(), None, false);
        for s in &g.struck {
            if slot == 3 {
                let own = g.fx.iter().find(|f| f.id == s.by).expect("its bolt is drawn");
                assert!(own.landed().is_some() && own.to.distance(s.pos) < 0.02);
            }
            when.push(g.t);
            hits.push(s.id);
        }
    }
    // The whole cast is over while the player still watches it.
    if slot != 2 {
        println!("PACK last hit after {:.2} s", when.last().unwrap());
        assert!(*when.last().unwrap() < 2.3);
    }
    let all = hits.len();
    hits.sort_unstable();
    hits.dedup();
    (all, hits.len())
}

#[test]
fn one_cast_of_every_attack_spell_reaches_a_pack_of_twelve() {
    for (slot, name, seconds, least) in [
        (1, "Stormcrawl", 5., 10),
        (3, "Frost Bolt", 2.5, 11),
        (4, "Storm Crown", 2.5, 11),
    ] {
        let (hits, bodies) = into_a_pack(slot, seconds);
        println!("PACK {name}: {hits} hits on {bodies} of 12");
        assert!(bodies >= least, "{name}: {bodies}");
    }
}

#[test]
#[ignore = "report: what the spells not yet ported reach"]
fn report_the_pack() {
    for (slot, name, seconds) in [(2, "Ember Volley", 15.), (5, "Lightning Strike", 2.5)] {
        let (hits, bodies) = into_a_pack(slot, seconds);
        println!("PACK {name}: {hits} hits on {bodies} of 12");
    }
}
