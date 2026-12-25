//! Tests of the drops: seen first, touched, and only then taken.
use super::*;

const DT: f32 = 1. / 60.;

// An empty field with one drop on the open ground by the start.
fn field(at: Vec2, ready: f32) -> Game {
    let mut g = Game::new(7);
    g.enemies.retain(|e| e.kind >= 3);
    g.loot.clear();
    g.put(1, 1, at, ready, Source::Monster);
    g
}

fn go(g: &mut Game, way: Vec2, roll: bool, ticks: usize) {
    for _ in 0..ticks {
        g.step(DT, way, true, None, None, roll);
    }
}

#[test]
fn a_hidden_drop_is_never_taken_and_is_seen_a_while_before_it_is() {
    let mut g = field(Vec2::ZERO, 1.);
    let mut seen_at = None;
    while g.bag[1] == 0 {
        go(&mut g, Vec2::ZERO, false, 1);
        if seen_at.is_none() && g.loot.first().is_some_and(|l| l.shown(g.t)) {
            seen_at = Some(g.t);
        }
        assert!(g.t < 3., "standing on it never took it");
    }
    assert!(g.t - seen_at.unwrap() >= REVEAL - 1.5 * DT);
}

#[test]
fn passing_over_a_hidden_drop_is_forgotten() {
    let mut g = field(vec2(0., 2.), 0.6);
    go(&mut g, Vec2::Y, true, 28);
    assert!(g.pos.y > 5.5);
    go(&mut g, Vec2::ZERO, false, 120);
    assert_eq!((g.bag[1], g.loot.len()), (0, 1));
    // Coming back for it takes it.
    go(&mut g, -Vec2::Y, false, 60);
    assert_eq!((g.bag[1], g.loot.len()), (1, 0));
}

#[test]
fn a_seen_drop_is_left_alone_until_her_body_touches_it() {
    let mut g = field(vec2(TOUCH + 0.05, 0.), 0.);
    go(&mut g, Vec2::ZERO, false, 180);
    assert_eq!(g.bag[1], 0, "taken from a distance");
    go(&mut g, Vec2::X, false, 1);
    assert_eq!(g.bag[1], 1);
    let taken = g.taken[0];
    assert!(taken.gap <= TOUCH && taken.gap > TOUCH - 0.1);
    assert_eq!((taken.kind, taken.count), (1, 1));
    go(&mut g, Vec2::X, false, 1);
    assert!(g.taken.is_empty());
}

#[test]
fn a_roll_takes_what_it_crosses_at_any_frame_rate_and_nothing_beside() {
    for dt in [1. / 120., 1. / 60., 1. / 20., 1. / 8., 0.45] {
        let mut g = field(vec2(0.3, 3.), 0.);
        g.put(2, 1, vec2(TOUCH + 0.1, 3.), 0., Source::Monster);
        g.t = 1.;
        g.step(dt, Vec2::Y, true, None, None, true);
        for _ in 0..(0.45 / dt) as usize {
            g.step(dt, Vec2::ZERO, false, None, None, false);
        }
        assert!(g.pos.y > 5.5, "{dt}: {}", g.pos);
        assert_eq!(g.bag, [0, 1, 0, 0], "{dt}");
    }
}

#[test]
fn finds_and_drops_never_rest_on_scenery_or_beyond_the_walkable_map() {
    for (x, y) in exploration::SITES {
        let spot = vec2(x.into(), y.into());
        assert!(reachable(safe_site(spot)), "{spot:?}");
    }
    for spot in [vec2(-4.9, 1.2), vec2(-7., 11.2), vec2(-20., 44.), vec2(80., 201.)] {
        assert!(!reachable(spot));
        let mut g = field(spot, 0.);
        assert_ne!(g.loot[0].pos, spot);
        g.drop_loot(4, spot, false);
        assert_eq!(g.loot.len(), 8);
        for l in &g.loot {
            assert!(reachable(l.pos));
            assert_eq!(crate::land::clear_rocks(l.pos), l.pos);
        }
    }
}

#[test]
fn drops_lie_apart_where_she_can_walk_to_them() {
    for seed in 0..60 {
        let mut g = Game::new(seed);
        let bodies: Vec<_> = g.enemies.iter().map(|e| (e.kind, e.pos)).collect();
        for (kind, pos) in bodies {
            let first = g.loot.len();
            // Twice on one spot, the worst a crowd can do.
            for _ in 0..if kind < 3 { 2 } else { 1 } {
                g.drop_loot(kind, pos, false);
            }
            for l in &g.loot[first..] {
                assert!(reachable(l.pos), "unreachable drop at {:?}", l.pos);
                assert!(open(pos, l.pos), "seed {seed}: {:?} from {pos:?}", l.pos);
                assert!(l.pos.distance(pos) < 3.2);
            }
        }
        let drops: Vec<_> = g.loot.iter().filter(|l| !l.is_find()).collect();
        for (i, a) in drops.iter().enumerate() {
            for b in &drops[..i] {
                let d = a.pos.distance(b.pos);
                assert!(d >= APART - 1e-3, "seed {seed}: {d} between {:?} {:?}", a.pos, b.pos);
                assert_ne!(a.uid, b.uid);
            }
        }
    }
}

#[test]
fn a_gem_pile_never_moves() {
    let mut g = Game::new(7);
    let mut piles: Vec<(u32, Vec2)> = vec![];
    for i in 0..600 {
        g.drop_loot(1, vec2((i % 9) as f32 * 2. - 8., (i % 5) as f32 * 2.), false);
        for &(uid, pos) in &piles {
            assert_eq!(g.loot.iter().find(|l| l.uid == uid).unwrap().pos, pos);
        }
        piles = g.loot.iter().map(|l| (l.uid, l.pos)).collect();
        if g.loot.len() > 40 {
            break;
        }
    }
    assert!(piles.len() > 5);
}
