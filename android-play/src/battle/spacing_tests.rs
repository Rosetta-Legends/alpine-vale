//! Tests of the room between bodies over long fights with whole camps.
use super::*;

const DT: f32 = 1. / 60.;

fn living(g: &Game) -> impl Iterator<Item = &Enemy> + '_ {
    g.enemies.iter().filter(|e| e.hp > 0. && e.kind < 3)
}

// She stands in open ground with camp `n` of `seed` woken around her.
fn camp(seed: u64, n: usize) -> Game {
    let mut g = Game::new(seed);
    g.enemies.retain(|e| e.camp == n);
    let (y, x) = CAMPS[n];
    g.pos = ground(vec2(x, y - 5.));
    g
}

fn tick(g: &mut Game, way: Vec2, sprint: bool, roll: bool) {
    let before: Vec<_> = g.enemies.iter().map(|e| (e.id, e.pos)).collect();
    let was = g.pos;
    g.step(DT, way, sprint, None, None, roll);
    g.hp = g.max;
    // Nobody jumps: at most a quick step between two frames.
    for e in &g.enemies {
        let old = before.iter().find(|b| b.0 == e.id).unwrap().1;
        assert!(e.pos.distance(old) < 0.32, "{} jumped {}", e.id, e.pos.distance(old));
    }
    assert!(g.pos.distance(was) < 0.24, "she jumped");
}

#[test]
fn a_full_camp_keeps_its_distance_and_spreads_through_a_long_fight() {
    for seed in [1, 3, 7, 11, 23, 42] {
        for n in [0, 2, 5, 9] {
            let mut g = camp(seed, n);
            let (mut blows, mut twitches) = (0, 0);
            let mut flipped = std::collections::HashMap::new();
            for i in 0..60 * 40 {
                let old: Vec<_> = g.enemies.iter().map(|e| e.act).collect();
                tick(&mut g, Vec2::ZERO, false, false);
                // A blow that lands, or a spell that ends, whatever it meets.
                blows += g.fx.iter().filter(|f| matches!(f.kind, 8 | 22) && f.age == 0.).count();
                for e in living(&g) {
                    let d = e.pos.distance(g.pos);
                    assert!(d >= 1.94 || g.t < 0.5, "seed {seed} camp {n} t {}: {d}", g.t);
                }
                if i < 60 * 10 {
                    continue;
                }
                // Settled: nobody overlaps, and nobody shuffles on the spot.
                let all: Vec<_> = living(&g).collect();
                for (j, a) in all.iter().enumerate() {
                    for b in &all[..j] {
                        let d = a.pos.distance(b.pos);
                        assert!(d > 1.2, "seed {seed} camp {n} t {}: {d} apart", g.t);
                    }
                }
                // A start or stop straight after another is a twitch.
                for (e, &act) in g.enemies.iter().zip(&old) {
                    if (e.act == 1) != (act == 1) {
                        let last = flipped.insert(e.id, g.t).unwrap_or(0.);
                        twitches += usize::from(g.t - last < 0.1);
                    }
                }
            }
            assert!(blows > 20, "seed {seed} camp {n}: only {blows} blows");
            assert!(twitches < 12, "seed {seed} camp {n}: {twitches} twitches");
        }
    }
}

#[test]
fn she_walks_out_of_a_closed_ring_in_any_direction() {
    for way in 0..12 {
        for sprint in [false, true] {
            let way = Vec2::from_angle(way as f32 * TAU / 12.);
            let mut g = Game::new(7);
            g.enemies.truncate(9);
            g.pos = Vec2::ZERO;
            for (i, e) in g.enemies.iter_mut().enumerate() {
                (e.kind, e.role, e.camp, e.hp) = (1, i % 2 * 2, 0, 40.);
        e.body = FOES[e.role].body;
                e.pos = Vec2::from_angle(i as f32 * TAU / 9.) * 2.35;
            }
            for _ in 0..90 {
                tick(&mut g, way, sprint, false);
                for e in living(&g) {
                    let d = e.pos.distance(g.pos);
                    assert!(d > 1.85, "{way} {sprint}: {d}");
                }
            }
            // Within a tenth of the way she makes on open ground.
            let free = 1.5 * if sprint { 5.3 } else { 3.95 };
            assert!(g.pos.length() > free * 0.9, "{way}: only {}", g.pos.length());
        }
    }
}

#[test]
fn a_roll_passes_through_a_ring_and_it_opens_again_smoothly() {
    let mut g = Game::new(7);
    g.enemies.truncate(9);
    for (i, e) in g.enemies.iter_mut().enumerate() {
        (e.kind, e.role, e.camp, e.hp) = (1, 0, 0, 40.);
        e.pos = Vec2::from_angle(i as f32 * TAU / 9.) * 2.35;
    }
    tick(&mut g, Vec2::Y, true, true);
    for _ in 0..27 {
        tick(&mut g, Vec2::ZERO, false, false);
    }
    assert!((g.pos.y - 6.).abs() < 0.05, "{}", g.pos);
    for _ in 0..20 {
        tick(&mut g, Vec2::ZERO, false, false);
    }
    assert!(living(&g).all(|e| e.pos.distance(g.pos) > 1.94));
}

#[test]
fn guardians_stay_clear_of_the_ward_even_when_she_runs_at_them() {
    for kind in [3, 4] {
        let mut g = Game::new(7);
        g.enemies.retain(|e| e.kind == kind);
        g.enemies.truncate(1);
        let hold = g.enemies[0].stand_off();
        g.pos = ground(g.enemies[0].pos - Vec2::Y * 7.);
        for _ in 0..240 {
            let to = (g.enemies[0].pos - g.pos).normalize();
            tick(&mut g, to, true, false);
            assert!(g.enemies[0].pos.distance(g.pos) > hold - 0.1);
        }
        // A roll into it ends with a glide apart, not a jump.
        let to = (g.enemies[0].pos - g.pos).normalize();
        tick(&mut g, to, true, true);
        for _ in 0..70 {
            tick(&mut g, Vec2::ZERO, false, false);
        }
        assert!(g.enemies[0].pos.distance(g.pos) > hold - 0.05);
    }
}

#[test]
fn nobody_walks_through_her_on_the_way_home() {
    let mut g = camp(7, 0);
    for _ in 0..240 {
        tick(&mut g, Vec2::ZERO, false, false);
    }
    // The valley is cleared: they turn for home while she stands on it.
    g.bosses = 0;
    g.put(1, 1, vec2(0., 150.), 0., Source::Monster);
    let home = g.enemies[0].home;
    for _ in 0..60 * 12 {
        let to = home - g.pos;
        let way = if to.length() > 0.2 { to } else { Vec2::ZERO };
        tick(&mut g, way, false, false);
        assert!(living(&g).all(|e| e.pos.distance(g.pos) > 1.9));
    }
}

#[test]
fn casters_stand_further_off_than_grunts() {
    let hold = FOES.map(|f| f.hold);
    assert!(hold[1] > hold[0] && hold[3] > hold[0] && hold[4] > hold[3] && hold[5] > hold[4]);
    assert!(FOES.iter().all(|f| f.reach >= f.hold + 0.3));
}

#[test]
fn the_pack_stays_out_of_a_guardians_legs_while_it_fights() {
    for (kind, least) in [(3, 1.7), (4, 2.)] {
        for stand in [2.6, 3.4, 5., 8.] {
            let mut g = Game::new(7);
            let boss = g.enemies.iter().position(|e| e.kind == kind).unwrap();
            g.enemies.swap(0, boss);
            g.enemies.truncate(8);
            let (den, camp) = (g.enemies[0].pos, g.enemies[0].camp);
            for (i, e) in g.enemies.iter_mut().enumerate().skip(1) {
                (e.kind, e.role, e.camp, e.hp) = (1 + i % 2, i % 4, camp, 40.);
                e.pos = ground(den + Vec2::from_angle(i as f32 * 0.9) * 2.4);
            }
            g.film_four_blows(true);
            g.pos = ground(den - Vec2::Y * stand);
            let mut blows = 0;
            for i in 0..60 * 30 {
                tick(&mut g, Vec2::ZERO, false, false);
                let boss = g.enemies.iter().find(|e| e.kind == kind).unwrap();
                blows += usize::from(boss.striking());
                for e in living(&g).filter(|_| i > 120) {
                    let d = e.pos.distance(boss.pos);
                    assert!(d >= least, "kind {kind}, her at {stand}, t {}: {d}, act {} role {} her {} off {}", g.t, e.act, e.role, e.pos.distance(g.pos), e.pos.distance(ground(e.pos)));
                    assert!(e.pos.distance(g.pos) > 1.9);
                }
            }
            assert!(blows > 600);
        }
    }
}
