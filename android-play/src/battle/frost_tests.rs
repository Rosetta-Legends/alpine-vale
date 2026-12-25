use super::*;

/// A bolt on its way to the first of `places`, who falls to another spell
/// before it is there. Everyone else is gone.
fn orphaned(places: &[Vec2]) -> (Game, Vec<usize>) {
    const DT: f32 = 1. / 60.;
    let mut g = Game::new(7);
    g.enemies.retain(|e| e.kind == 1);
    g.enemies.truncate(places.len());
    for (e, &p) in g.enemies.iter_mut().zip(places) {
        (e.pos, e.camp) = (g.pos + p, 0);
    }
    let ids: Vec<_> = g.enemies.iter().map(|e| e.id).collect();
    g.step(DT, Vec2::ZERO, false, Some(3), Some(places[0]), false);
    while !g.fx.iter().any(|f| f.kind == 3) {
        g.step(DT, Vec2::ZERO, false, None, None, false);
    }
    g.strike(ids[0], 999., Element::Shock, 4, 0, None);
    (g, ids)
}

#[test]
fn a_bolt_whose_enemy_fell_on_the_way_turns_to_the_nearest_one_there() {
    let (mut g, ids) = orphaned(&[vec2(0., 7.), vec2(3., 8.), vec2(-2., 7.5)]);
    let mut seen: Option<Vec2> = None;
    for _ in 0..120 {
        g.step(1. / 60., Vec2::ZERO, false, None, None, false);
        // It never jumps on the way.
        if let Some(f) = g.fx.iter().find(|f| f.kind == 3 && f.landed().is_none()) {
            let at = f.from.lerp(f.to, f.age / f.life);
            assert!(seen.is_none_or(|p| p.distance(at) < 0.6), "{seen:?} {at:?}");
            seen = Some(at);
        }
        if let Some(s) = g.struck.iter().find(|s| s.slot == 3) {
            assert_eq!(s.id, ids[2], "not the nearest");
            assert!(s.killed);
            return;
        }
    }
    panic!("the bolt was lost");
}

#[test]
fn with_nobody_near_it_bursts_there_and_still_splits() {
    let (mut g, ids) = orphaned(&[vec2(0., 5.), vec2(0., 12.)]);
    let spot = g.pos + vec2(0., 5.);
    let mut burst = false;
    for _ in 0..120 {
        g.step(1. / 60., Vec2::ZERO, false, None, None, false);
        burst |= g.fx.iter().any(|f| f.kind == 10 && f.to.distance(spot) < 0.7 && f.life == 0.29);
        if let Some(s) = g.struck.iter().find(|s| s.slot == 3) {
            assert!(burst && s.id == ids[1]);
            return;
        }
    }
    panic!("no shard of it came down (burst: {burst})");
}
