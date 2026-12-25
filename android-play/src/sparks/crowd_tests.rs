//! Tests of many blows landing on one place.
use super::*;

const VIEW: (Vec2, f32, Vec2) = (Vec2::new(960., 621.), 80., Vec2::new(1920., 1080.));

fn blow(id: u32, kind: usize, to: Vec2, age: f32) -> Fx {
    let life = if kind == 7 { 1.1 } else { 0.6 };
    let mut f = Fx::new(kind, to + Vec2::Y * 2., to, life, 1.7);
    (f.id, f.age) = (id, age);
    f
}

fn scene(four: bool, fx: Vec<Fx>) -> Game {
    let mut g = Game::new(7);
    g.film_four_blows(four);
    (g.t, g.fx) = (3., fx);
    g
}

// Every lit piece: metres from the mage, its size and its light.
fn lit(batch: &Batch) -> Vec<(Vec2, f32, f32)> {
    let quads = batch.groups.iter().flat_map(|m| m.vertices.chunks_exact(4));
    quads
        .map(|q| {
            let at = (q[0].position + q[2].position).truncate() * 0.5;
            let wide = (q[2].position - q[0].position).length() * 0.5 / VIEW.1;
            ((at - VIEW.0) / VIEW.1, wide, q[0].color[3] as f32 / 255.)
        })
        .collect()
}

fn under(g: &Game) -> Vec<(Vec2, f32, f32)> {
    let mut batch = Batch::new(None);
    (batch.centre, batch.ppm, batch.bounds) = VIEW;
    batch.under(g);
    lit(&batch)
}

fn over(g: &Game) -> Vec<(Vec2, f32, f32)> {
    let mut batch = Batch::new(None);
    batch.compose(g, VIEW.0, VIEW.1, VIEW.2);
    lit(&batch)
}

#[test]
fn warnings_lie_under_the_bodies_and_none_is_drawn_over_them() {
    let g = scene(true, (0..3).map(|i| blow(i + 1, 7, Vec2::ZERO, 0.3)).collect());
    assert_eq!(under(&g).len(), motes(1.7) as usize);
    assert!(over(&g).is_empty());
}

#[test]
fn twelve_warnings_on_one_spot_look_like_the_strongest_one() {
    let at = Vec2::new(0.3, -0.2);
    let all = scene(true, (0..12).map(|i| blow(i + 1, 7, at, 0.08 * i as f32)).collect());
    let one = scene(true, vec![blow(12, 7, at, 0.88)]);
    assert_eq!(under(&all), under(&one));
    assert_eq!(under(&one).len(), motes(1.7) as usize);
}

#[test]
fn overlapping_warnings_still_show_the_whole_danger_area_to_its_edge() {
    let marks: Vec<Fx> = (0..12)
        .map(|i| blow(i + 1, 7, polar(i as f32 * 2.4) * (0.35 * (i as f32).sqrt()), 0.3 + 0.05 * i as f32))
        .collect();
    let g = scene(true, marks.clone());
    let seen: Vec<Vec2> = under(&g).iter().map(|q| vec2(q.0.x, q.0.y / 0.788)).collect();
    let safe = |p: Vec2| marks.iter().all(|f| (p - vec2(f.to.x, -f.to.y)).length() > f.radius);
    assert!(seen.iter().filter(|&&p| safe(p)).count() * 200 < seen.len());
    // Any spot in danger has motes close by.
    for f in &marks {
        for i in 0..200 {
            let p = vec2(f.to.x, -f.to.y) + polar(i as f32 * 2.4) * (f.radius * 0.97 * (i as f32 / 200.).sqrt());
            assert!(seen.iter().any(|q| q.distance(p) < 0.2), "bare ground at {p}");
        }
    }
    // One layer of motes, not twelve.
    assert!(seen.len() < motes(1.7) as usize * 3, "{}", seen.len());
}

#[test]
fn one_warning_shows_to_its_edge_from_the_start() {
    let at = Vec2::new(3., 1.);
    for age in [0., 0.15, 1.05] {
        let motes = under(&scene(true, vec![blow(1, 7, at, age)]));
        let mid = crate::project(at);
        let out = |p: Vec2| vec2(p.x - mid.x, (p.y - mid.y) / 0.788).length() / 1.7;
        let edge: Vec<f32> = motes.iter().filter(|q| out(q.0) > 0.85).map(|q| q.2).collect();
        let mean = edge.iter().sum::<f32>() / edge.len() as f32;
        assert!(edge.len() > 200 && mean > 0.22, "{age} s: {} at {mean}", edge.len());
    }
}

#[test]
fn bursts_on_one_spot_add_up_to_one() {
    let at = Vec2::new(3., 1.);
    for (four, kind) in [(true, 16), (false, 8)] {
        let sum = |g: &Game| over(g).iter().chain(&under(g)).map(|q| q.2 * q.1 * q.1).sum::<f32>();
        let one = sum(&scene(four, vec![blow(1, kind, at, 0.1)]));
        let all = sum(&scene(four, (0..12).map(|i| blow(i + 1, kind, at, 0.04 * i as f32)).collect()));
        assert!(all < one * 1.5 && all > one * 0.4, "kind {kind}: one {one}, twelve {all}");
    }
}

#[test]
fn a_single_blow_away_from_her_is_drawn_as_before() {
    for (four, kind) in [(true, 16), (false, 8)] {
        let g = scene(four, vec![blow(1, kind, Vec2::new(3., 1.), 0.1)]);
        let mut plain = Batch::new(None);
        (plain.centre, plain.ppm, plain.bounds) = VIEW;
        plain.spell(&g.fx[0], &g);
        let mut now = under(&g);
        now.extend(over(&g));
        assert_eq!(now, lit(&plain));
    }
}

#[test]
fn blows_on_her_leave_her_body_clear() {
    for (four, kind) in [(true, 16), (false, 8)] {
        for tick in 0..36 {
            let age = tick as f32 / 60.;
            let g = scene(four, (0..12).map(|i| blow(i + 1, kind, Vec2::ZERO, (age + 0.05 * i as f32) % 0.6)).collect());
            let body = |q: &&(Vec2, f32, f32)| ((q.0 - UP * 0.56) / vec2(0.42, 0.72)).length() < 0.75;
            let most = over(&g).iter().filter(body).map(|q| q.2).fold(0., f32::max);
            assert!(most <= 0.1, "kind {kind}, {age:.2} s: {most}");
        }
    }
}

#[test]
#[ignore = "report: cost of twelve blows on one spot"]
fn report_crowd_cost() {
    let g = scene(true, (0..24).map(|i| blow(i + 1, if i % 2 == 0 { 7 } else { 16 }, Vec2::ZERO, 0.02 * i as f32)).collect());
    let mut batch = Batch::new(None);
    let start = std::time::Instant::now();
    let mut pieces = 0;
    for _ in 0..500 {
        (batch.centre, batch.ppm, batch.bounds) = VIEW;
        batch.under(&g);
        pieces = batch.used;
        batch.compose(&g, VIEW.0, VIEW.1, VIEW.2);
        pieces += batch.used;
    }
    let now = start.elapsed().as_secs_f64() * 2.;
    // As it was: every burst whole.
    let marks = scene(true, g.fx.iter().filter(|f| f.kind == 7).copied().collect());
    let start = std::time::Instant::now();
    let mut whole = 0;
    for _ in 0..500 {
        batch.under(&marks);
        g.fx.iter().filter(|f| f.kind == 16).for_each(|f| batch.spell(f, &g));
        whole = batch.used;
    }
    let was = start.elapsed().as_secs_f64() * 2.;
    println!("CROWD now {pieces} pieces, {now:.3} ms; before {whole} pieces, {was:.3} ms");
}
