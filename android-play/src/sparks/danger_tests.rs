//! Tests of the ground warnings in `danger.rs`.
use super::*;

const SCREEN: (Vec2, f32, Vec2) = (Vec2::new(960., 621.), 80., Vec2::new(1920., 1080.));

// A guardian works through its blows on a mage three metres away.
fn fight(four: bool, mut judge: impl FnMut(&Game)) {
    let mut g = Game::new(7);
    let boss = g.enemies.iter().find(|e| e.kind == 3).unwrap();
    let (id, spot) = (boss.id, boss.pos - Vec2::Y * 3.);
    g.enemies.retain(|e| e.id == id);
    g.film_four_blows(four);
    for _ in 0..60 * 12 {
        g.pos = spot;
        g.step(1. / 60., Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        judge(&g);
    }
}

// Where each drawn grain lies: metres from the middle of the mark, along the
// ground, with how much it hides or lights.
fn grains(floor: &Floor, g: &Game, f: &Fx) -> Vec<(Vec2, f32, f32)> {
    let mid = crate::project(f.to - g.pos);
    floor
        .meshes
        .iter()
        .flat_map(|m| m.vertices.chunks_exact(4))
        .map(|q| {
            let at = (q[0].position + q[2].position).truncate() * 0.5;
            let d = (at - SCREEN.0) / SCREEN.1 - mid;
            let c = q[0].color;
            let light = (c[0] as f32 + c[1] as f32 + c[2] as f32) / 330.;
            let wide = (q[1].position.x - q[0].position.x) * 0.5 / SCREEN.1;
            (vec2(d.x, d.y / 0.788), light, wide)
        })
        .collect()
}

#[test]
fn a_guardians_warning_fills_its_damage_area_to_the_edge_within_015_s() {
    for four in [false, true] {
        let mut seen = [0u32; 4];
        let mut floor = Floor::bare();
        let mut pattern = 0;
        fight(four, |g| {
            let marks: Vec<&Fx> = g.fx.iter().filter(|f| f.kind == 7).collect();
            // One mark on its own, so every grain drawn is its own.
            for f in marks.into_iter().filter(|f| (0.133..0.15).contains(&f.age)) {
                let mut alone = Game::new(7);
                alone.pos = g.pos;
                alone.t = g.t;
                // Numbered here: the game's own numbers depend on what other
                // tests run at the same time.
                pattern += 1;
                alone.fx = vec![*f];
                alone.fx[0].id = pattern;
                floor.compose(&alone, SCREEN.0, SCREEN.1, SCREEN.2 * 4.);
                let all = grains(&floor, &alone, f);
                // Light on the ground, in twelve sectors of the last 15 %.
                let mut rim = [0; 12];
                let mut inner = [0; 12];
                for (at, light, _) in all.iter().filter(|q| q.1 > 0.3) {
                    let sector = ((at.y.atan2(at.x).rem_euclid(TAU) / TAU * 12.) as usize) % 12;
                    let out = at.length() / f.radius;
                    if (0.85..=1.02).contains(&out) {
                        rim[sector] += 1;
                    } else if out < 0.85 {
                        inner[sector] += 1;
                    }
                    let _ = light;
                }
                let blow = Attack::of(f);
                assert!(rim.iter().all(|&n| n >= 4), "{blow:?} rim {rim:?}");
                assert!(inner.iter().all(|&n| n >= 10), "{blow:?} inside {inner:?}");
                // Nothing lies on safe ground to the sides or below; upward
                // only what rises off the struck ground.
                let over = all.iter().filter(|q| q.0.length() > f.radius + 0.12 && q.0.y > 0.).count();
                assert_eq!(over, 0, "{blow:?} marks safe ground");
                // Small grains only: no disc, no decal.
                assert!(all.iter().all(|q| q.2 < 0.4), "{blow:?} drew a patch");
                seen[Attack::ALL.iter().position(|&a| a == blow).unwrap()] += 1;
            }
        });
        let used = seen.iter().filter(|&&n| n > 0).count();
        assert_eq!(used, if four { Attack::USED } else { 2 }, "{seen:?}");
    }
}

#[test]
fn a_warning_brightens_to_its_blow_and_is_gone_on_the_tick_it_lands() {
    let mut floor = Floor::bare();
    let (mut early, mut late, mut landings) = (0f32, 0f32, 0);
    let mut before = 0;
    fight(false, |g| {
        floor.compose(g, SCREEN.0, SCREEN.1, SCREEN.2 * 4.);
        let marks = g.fx.iter().filter(|f| f.kind == 7).count();
        assert_eq!(marks > 0, floor.used > 0, "drawn exactly while it warns");
        landings += u32::from(before > 0 && marks == 0);
        before = marks;
        let Some(f) = g.fx.iter().find(|f| f.kind == 7) else { return };
        let mean = |v: Vec<(Vec2, f32, f32)>| v.iter().map(|q| q.1).sum::<f32>() / v.len() as f32;
        if (0.2..0.217).contains(&f.age) {
            early = early.max(mean(grains(&floor, g, f)));
        } else if f.life - f.age < 0.02 {
            late = late.max(mean(grains(&floor, g, f)));
        }
    });
    assert!(landings >= 3, "{landings}");
    assert!(late > early * 1.15, "early {early} late {late}");
}

#[test]
fn the_mark_glows_ahead_of_the_ice_and_is_gone_behind_it() {
    let mut floor = Floor::bare();
    let (mut ahead, mut landings, mut last) = (0, 0, None);
    fight(true, |g| {
        let Some(f) = g.fx.iter().find(|f| icy(f)) else { return };
        if f.age == 0. || last.is_none_or(|id| id != f.id) {
            landings += 1;
            last = Some(f.id);
        }
        let mut alone = Game::new(7);
        (alone.pos, alone.t, alone.fx) = (g.pos, g.t, vec![*f]);
        // The warning's own last frame lays the ground that the ice crosses.
        let mut warned = *f;
        (warned.kind, warned.age, warned.life) = (7, STOMP_WARN, STOMP_WARN);
        alone.fx = vec![warned];
        floor.compose(&alone, SCREEN.0, SCREEN.1, SCREEN.2 * 4.);
        let cracks = floor.laid[0].cracks.len();
        alone.fx[0] = *f;
        alone.fx[0].id += 1;
        floor.compose(&alone, SCREEN.0, SCREEN.1, SCREEN.2 * 4.);
        let lit: Vec<Vec2> = grains(&floor, &alone, f)
            .into_iter()
            .filter(|q| q.1 > 0.02)
            .map(|q| vec2(q.0.x, -q.0.y) + f.to - f.from)
            .collect();
        // Metres the ice has run; a grain is drawn up to 0.06 m off its spot.
        let far = f.age * SURGE;
        assert!(lit.iter().all(|q| q.length() > far - PASS - 0.1), "glows behind the ice at {far}");
        if far < f.from.distance(f.to) - f.radius {
            assert!(lit.len() > cracks, "{} of {cracks} lit at {far}", lit.len());
            ahead += 1;
        }
        if far > f.from.distance(f.to) + f.radius + PASS {
            assert_eq!(floor.used, 0, "still drawn at {far}");
            assert!(floor.laid.is_empty());
        }
    });
    assert!(landings >= 3 && ahead > 0, "{landings} landings, {ahead} ticks ahead of the ice");
}

#[test]
#[ignore = "report: size and build time of each blow's warning"]
fn report_warning_cost() {
    let mut floor = Floor::bare();
    let mut done = [false; 4];
    fight(true, |g| {
        let Some(f) = g.fx.iter().find(|f| f.kind == 7 && f.age > 0.5) else { return };
        let n = Attack::ALL.iter().position(|&a| a == Attack::of(f)).unwrap();
        if std::mem::replace(&mut done[n], true) {
            return;
        }
        let first = std::time::Instant::now();
        let mut fresh = Floor::bare();
        fresh.compose(g, SCREEN.0, SCREEN.1, SCREEN.2 * 4.);
        let first = first.elapsed().as_secs_f64() * 1000.;
        let start = std::time::Instant::now();
        for _ in 0..200 {
            floor.compose(g, SCREEN.0, SCREEN.1, SCREEN.2 * 4.);
        }
        let each = start.elapsed().as_secs_f64() * 5.;
        println!("COST {:?}: {} grains, {each:.3} ms a frame, first frame {first:.2} ms", Attack::of(f), floor.used);
    });
}

// One fresh warning of this blow and size, with the pattern of this number.
fn mark(blow: usize, radius: f32, id: u32) -> Game {
    let mut g = Game::new(7);
    let mut f = Fx::new(7, Vec2::ZERO, g.pos + vec2(0.4, 0.3), 0.95, radius);
    (f.id, f.age, f.palm.x) = (id, 0.14, blow as f32);
    g.t = id as f32 * 0.37;
    g.fx = vec![f];
    g
}

// How many light grains show in each twelfth of the outer 15 %.
fn rim(floor: &mut Floor, g: &Game) -> [u32; 12] {
    floor.compose(g, SCREEN.0, SCREEN.1, SCREEN.2 * 4.);
    let f = &g.fx[0];
    let mut rim = [0; 12];
    for (at, light, _) in grains(floor, g, f) {
        let out = at.length() / f.radius;
        if light > 0.3 && (0.85..=1.02).contains(&out) {
            rim[((at.y.atan2(at.x).rem_euclid(TAU) / TAU * 12.) as usize) % 12] += 1;
        }
    }
    rim
}

// Each blow in the sizes of both guardians.
const SIZES: [(usize, f32); 7] = [(0, 2.15), (0, 2.6), (1, 2.15), (1, 2.6), (2, 4.2), (3, 1.18), (3, 1.43)];

#[test]
fn every_pattern_the_ground_can_break_into_shows_the_whole_rim() {
    let mut floor = Floor::bare();
    for (blow, radius) in SIZES {
        // The last three left a volley's rim thin before it was filled.
        for id in (1..=300).chain([922, 1383, 1606]) {
            let rim = rim(&mut floor, &mark(blow, radius, id));
            assert!(rim.iter().all(|&n| n >= 4), "blow {blow}, {radius} m, pattern {id}: {rim:?}");
        }
    }
}

#[test]
#[ignore = "report: the thinnest rim over thousands of patterns"]
fn report_thinnest_rim() {
    let mut floor = Floor::bare();
    for (blow, radius) in SIZES {
        let mut least: Vec<(u32, u32)> = (1..=4000u32)
            .map(|id| (*rim(&mut floor, &mark(blow, radius, id)).iter().min().unwrap(), id))
            .collect();
        least.sort();
        let thin = least.iter().filter(|n| n.0 < 4).count();
        println!("RIM blow {blow} {radius}: {thin} of 4000 below 4, thinnest {:?}, middle {}", &least[..3], least[2000].0);
    }
}
