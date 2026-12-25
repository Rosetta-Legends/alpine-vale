//! Tests of the landing blows in `quake.rs`.
use super::*;
use crate::battle::Game;

const SCREEN: (Vec2, f32, Vec2) = (Vec2::new(960., 621.), 80., Vec2::new(1920., 1080.));

// A guardian fights the mage standing three metres from it. Each frame is
// composed on a wide screen and handed to `judge` with what was drawn.
fn fight(mut judge: impl FnMut(&Game, &[Seen])) {
    let mut g = Game::new(7);
    let boss = g.enemies.iter().find(|e| e.kind == 3).unwrap();
    let (id, spot) = (boss.id, boss.pos - Vec2::Y * 3.);
    g.enemies.retain(|e| e.id == id);
    g.film_four_blows(true);
    g.test_throws();
    let mut batch = Batch::new(None);
    batch.seen = Some(Vec::new());
    for _ in 0..60 * 12 {
        g.pos = spot;
        g.step(1. / 60., Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        batch.compose(&g, SCREEN.0, SCREEN.1, SCREEN.2);
        judge(&g, batch.seen.as_deref().unwrap());
    }
}

// The first effect of this kind and blow that the fight produces.
fn sample(kind: usize, attack: Attack) -> Fx {
    let mut found = None;
    fight(|g, _| {
        let wanted = |f: &&Fx| f.kind == kind && Attack::of(f) == attack && f.radius > 0.;
        found = found.or(g.fx.iter().find(wanted).copied());
    });
    found.unwrap()
}

fn drawn(draw: impl FnOnce(&mut Batch)) -> Vec<Seen> {
    let mut batch = Batch::new(None);
    (batch.centre, batch.ppm, batch.bounds) = SCREEN;
    batch.seen = Some(Vec::new());
    draw(&mut batch);
    batch.seen.unwrap()
}

// The drawn dust of one foot: over the bodies, and under them.
fn dust(f: &Fx, foot: Vec2) -> [Vec<Seen>; 2] {
    [false, true].map(|behind| drawn(|b| b.dust(foot, f, 5, behind)))
}

#[test]
fn every_kind_of_blow_is_shown_on_the_tick_it_lands() {
    let mut shown = [0u32; 4];
    fight(|g, seen| {
        for f in g.fx.iter().filter(|f| f.kind == 16 && f.age == 0. && f.radius > 0.) {
            let attack = Attack::of(f);
            // Earth at the guardian's foot; a stone breaks on its mark.
            let at = if attack == Attack::Volley { f.to } else { f.from };
            let at = crate::project(at - g.pos);
            let mut near = seen.iter().filter(|q| q.alpha >= 0.25 && q.at.distance(at) < 1.6).count();
            if attack != Attack::Volley {
                near += dust(f, at)[1].len();
            }
            assert!(near >= 20, "{attack:?} shows {near}");
            shown[Attack::ALL.iter().position(|&a| a == attack).unwrap()] += 1;
        }
    });
    assert!(shown.iter().all(|&n| n > 0), "{shown:?}");
}

#[test]
fn a_foot_throws_earth_wide_and_low_and_it_is_gone_within_a_second() {
    let mut f = sample(16, Attack::Stomp);
    let foot = vec2(0., -3.);
    let mut at = |age: f32| {
        f.age = age;
        dust(&f, foot).concat()
    };
    let wide = |s: &[Seen]| s.iter().map(|q| (q.at.x - foot.x).abs()).fold(0., f32::max);
    let (born, burst) = (at(0.), at(0.2));
    assert!(born.len() > 150 && wide(&born) < 1.2, "{} {}", born.len(), wide(&born));
    assert!(wide(&burst) > 1.8 && wide(&burst) < 4.2, "{}", wide(&burst));
    assert!(at(1.5).is_empty());
}

#[test]
fn earth_is_never_drawn_over_a_guardian_that_faces_away_nor_thick_over_her() {
    let mut f = sample(16, Attack::Stomp);
    f.age = 0.1;
    // It faces up the screen: its foot is on the far side of its body.
    f.palm.y = 1. + std::f32::consts::FRAC_PI_2;
    let [over, under] = dust(&f, vec2(0., -3.));
    assert!(over.is_empty() && under.len() > 150);
    // It faces the camera: only what rises behind the foot is under it.
    f.palm.y = 1. + 3. * std::f32::consts::FRAC_PI_2;
    let [over, under] = dust(&f, vec2(0., -3.));
    assert!(over.len() > 60 && under.len() > 60);
    // Puffs that reach her are thin.
    let [over, _] = dust(&f, vec2(0.3, -0.4));
    let on_her = |q: &&Seen| q.reach > 0.1 && q.at.x.abs() < 0.6 && q.at.y > -1.4 && q.at.y < 0.2;
    assert!(over.iter().filter(on_her).all(|q| q.alpha <= 0.4), "{:?}", over.iter().filter(on_her).map(|q| q.alpha).fold(0., f32::max));
}

#[test]
fn a_thrown_stone_leaves_the_hand_and_comes_down_on_its_mark() {
    let mut mark = sample(7, Attack::Volley);
    let (release, life, radius) = (mark.palm.y, mark.life, mark.radius);
    let (feet, to) = (vec2(-2., -1.5), vec2(1., 0.5));
    let mut clump = |age: f32| {
        mark.age = age;
        let seen = drawn(|b| b.stone(feet, to, &mark, 9));
        let grains: Vec<Vec2> = seen.iter().take(22).map(|q| q.at).collect();
        (seen.len(), grains.iter().sum::<Vec2>() / grains.len().max(1) as f32)
    };
    assert!(release > 0.3 && release < life);
    // Nothing flies before the hand lets go.
    assert_eq!(clump(release - 0.02).0, 0);
    let hand = feet + UP * (radius * 1.75 * PITCH);
    let (count, at) = clump(release);
    assert!(count == GRAINS as usize + 10 && at.distance(hand) < 0.2, "{count} {at}");
    let (_, half) = clump((release + life) * 0.5);
    assert!(half.y < (hand.y + to.y) * 0.5, "the stone is lobbed, not slid");
    let (_, down) = clump(life);
    assert!(down.distance(to) < 0.2, "{down}");
}

#[test]
fn a_breaking_ward_starts_as_the_shell_and_flies_apart() {
    let mut burst = sample(16, Attack::Slam);
    (burst.kind, burst.life) = (17, 0.7);
    let mut spread = |age: f32| {
        burst.age = age;
        let seen = drawn(|b| b.ward_burst(Vec2::ZERO, &burst, 3));
        assert!(seen.iter().all(|q| q.reach <= 0.05));
        let far = |q: &Seen| (q.at - WARD_CENTER).length();
        (seen.len(), seen.iter().map(far).fold(0., f32::max))
    };
    let (count, shell) = spread(0.);
    assert!(count == 288 && shell <= WARD_RADIUS + 0.01, "{count} {shell}");
    assert!(spread(0.3).1 > shell * 1.6);
}

// Report: how long the processor takes to build the whole effects frame at
// the stomp's fullest moment (+0.2 s), and how many motes it holds. This is
// the batch work only, not the graphics card's drawing.
#[test]
#[ignore = "report: crystal frame build time"]
fn report_crystal_frame_build_time() {
    let mut g = Game::new(7);
    let boss = g.enemies.iter().find(|e| e.kind == 3).unwrap();
    let (id, spot) = (boss.id, boss.pos - Vec2::Y * 3.);
    g.enemies.retain(|e| e.id == id);
    g.film_four_blows(true);
    g.test_throws();
    let mut batch = Batch::new(None);
    for _ in 0..60 * 30 {
        g.pos = spot;
        g.step(1. / 60., Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        let full = g.fx.iter().any(|f| f.kind == 16 && Attack::of(f) == Attack::Stomp && f.radius > 0. && f.age >= 0.2);
        if full {
            let start = std::time::Instant::now();
            for _ in 0..200 {
                batch.compose(&g, SCREEN.0, SCREEN.1, SCREEN.2);
            }
            let each = start.elapsed().as_secs_f64() * 1000. / 200.;
            println!("crystal frame: {} motes, {each:.3} ms to build on this PC", batch.used);
            return;
        }
    }
    panic!("no stomp reached its fullest moment");
}