use super::*;

// Forty enemies shocked at once and two casts on the ground: the budget
// of quads is never reached, and the processor's share stays small.
#[test]
fn a_horde_of_forty_stays_inside_the_phone_budget() {
    let mut g = Game::new(7);
    g.enemies.retain(|e| e.kind < 3);
    g.enemies.truncate(40);
    for (i, e) in g.enemies.iter_mut().enumerate() {
        e.pos = polar(i as f32 * 2.4) * (1.4 + 0.08 * i as f32);
        (e.hp, e.max) = (900., 900.);
    }
    let mut batch = Batch::new(None);
    (batch.centre, batch.ppm, batch.bounds) = (vec2(960., 621.), 80., vec2(1920., 1080.));
    let (mut most, mut slowest, mut total, mut frames) = (0, 0f64, 0f64, 0);
    for n in 0..240 {
        (g.hp, g.max) = (1e6, 1e6);
        g.step(1. / 60., Vec2::ZERO, false, (n % 70 == 0).then_some(1), None, false);
        batch.lit.floor.clear();
        batch.lit.air.clear();
        let clock = std::time::Instant::now();
        batch.storm_floor(&g);
        batch.storm_air(&g);
        let ms = clock.elapsed().as_secs_f64() * 1000.;
        (slowest, total, frames) = (slowest.max(ms), total + ms, frames + 1);
        most = most.max(batch.lit.floor.used + batch.lit.air.used);
    }
    eprintln!("forty enemies: most quads {most}, mean {:.3} ms, slowest {slowest:.3} ms", total / frames as f64);
    assert!(most > 1500 && most < 9000, "{most} quads");
}
