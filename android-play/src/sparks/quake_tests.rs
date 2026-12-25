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

#[test]
fn every_kind_of_blow_is_shown_on_the_tick_it_lands_as_fine_points_only() {
    let mut shown = [0u32; 4];
    fight(|g, seen| {
        for f in g.fx.iter().filter(|f| f.kind == 16 && f.age == 0. && f.radius > 0.) {
            // The clear motes drawn on the struck ground.
            let centre = crate::project(f.to - g.pos);
            let on_ground = |q: &&Seen| {
                let d = q.at - centre;
                q.alpha >= 0.25 && vec2(d.x, d.y / 0.788).length() <= f.radius + 0.6
            };
            let motes: Vec<&Seen> = seen.iter().filter(on_ground).collect();
            let attack = Attack::of(f);
            assert!(motes.len() >= 20, "{attack:?} shows {} motes", motes.len());
            // Nothing wide enough to be a lit patch, a disc or a ball.
            assert!(motes.iter().all(|q| q.reach <= 0.07), "{attack:?} drew a blob");
            shown[Attack::ALL.iter().position(|&a| a == attack).unwrap()] += 1;
        }
    });
    assert!(shown.iter().all(|&n| n > 0), "{shown:?}");
}

#[test]
fn a_crystal_comes_up_point_first_with_filled_faces_and_crumbles_from_the_cap() {
    let mut stomp = sample(16, Attack::Stomp);
    assert_eq!(stomp.life, 1.3);
    let spire = Spire::new(Vec2::ZERO, Vec2::X, 3., 0., 77);
    // How many motes are drawn, and how high the highest one stands.
    let mut height = |age: f32| {
        stomp.age = age;
        let seen = drawn(|b| b.crystal(&spire, &stomp));
        (seen, stomp.age)
    };
    let top = |s: &[Seen]| s.iter().map(|q| -q.at.y).fold(0., f32::max);
    let (born, _) = height(0.);
    let (grown, _) = height(0.12);
    let (late, _) = height(1.2);
    assert!(top(&born) > 0.3 && top(&grown) > top(&born) * 1.5, "{} {}", top(&born), top(&grown));
    // A filled face: many fine points, each no wider than the step between
    // them would leave a gap, and none a blob.
    assert!(grown.len() > 600, "{}", grown.len());
    assert!(grown.iter().all(|q| q.reach <= WEAVE_STEP * 1.4));
    // Neighbours overlap: the median distance to the nearest other mote is
    // under the drawn radius, so the face reads as filled, not as beads.
    let mut gaps: Vec<f32> = grown
        .iter()
        .take(400)
        .map(|a| grown.iter().filter(|b| b.at != a.at).map(|b| a.at.distance(b.at)).fold(9., f32::min))
        .collect();
    gaps.sort_by(f32::total_cmp);
    assert!(gaps[gaps.len() / 2] < WEAVE_STEP * 1.05, "median gap {}", gaps[gaps.len() / 2]);
    // Not a grid: the gaps are spread, not all one size.
    assert!(gaps[gaps.len() * 9 / 10] - gaps[gaps.len() / 10] > WEAVE_STEP * 0.2);
    // It crumbles from the cap: fewer motes, and none as high.
    assert!(late.len() < grown.len() && top(&late) < top(&grown) * 0.8);
}

#[test]
fn the_stomp_crown_stands_on_every_side_and_leaves_mage_and_guardian_clear() {
    let mut stomp = sample(16, Attack::Stomp);
    stomp.age = 0.2;
    let foot = vec2(0., -3.);
    let all = drawn(|b| b.eruption(foot, foot, &stomp, 5));
    assert!(all.len() > 3000 && all.iter().all(|q| q.reach <= 0.06), "{}", all.len());
    for side in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        let there = all.iter().filter(|q| (q.at - foot).dot(side) > 0.8).count();
        assert!(there >= 30, "{there} motes toward {side}");
    }
    // Nothing of the crown over the mage (the dust at the foot is meant to rise round the guardian).
    let over = |who: Vec2, wide: f32, high: f32| {
        all.iter().filter(|q| (q.at.x - who.x).abs() < wide && q.at.y < who.y && q.at.y > who.y - high && q.alpha > 0.3).count()
    };
    assert_eq!(over(Vec2::ZERO, 0.4, 1.3), 0);
}

#[test]
fn a_crystal_steps_aside_from_a_body_it_would_cover() {
    let mut spire = Spire::new(vec2(0.1, 0.5), Vec2::Y, 4., 0., 3);
    spire.clear_of(Vec2::ZERO, 0.4, 1.2);
    let room = 0.4 + spire.half;
    for along in [0.0, 0.25, 0.5] {
        let x = spire.base.x + spire.axis.x * along;
        let y = spire.base.y + spire.axis.y * along;
        if y < 0.1 && y > -1.2 {
            assert!(x.abs() >= room - 1e-3, "covers the body at {along}: x {x}");
        }
    }
}

#[test]
fn a_stomp_warning_rises_round_the_foot_for_the_whole_warning() {
    let mut mark = sample(7, Attack::Stomp);
    let foot = vec2(2., -1.);
    let life = mark.life;
    let mut look = |age: f32| {
        mark.age = age;
        drawn(|b| {
            b.thin = 1.;
            b.limit = usize::MAX;
            b.gather(foot, &mark, age)
        })
    };
    let early = look(0.05);
    let late = look(life - 0.05);
    // Seen from the first tick, more by the end, all fine points.
    assert!(early.len() > 400 && late.len() > early.len(), "{} {}", early.len(), late.len());
    assert!(late.iter().all(|q| q.reach <= 0.05));
    // Round the foot, and up in the air, not on the ground.
    let near = late.iter().filter(|q| q.at.distance(foot) < 3.).count();
    assert!(near * 10 >= late.len() * 9);
    let high = late.iter().filter(|q| q.at.y < foot.y - 0.3).count();
    assert!(high * 2 >= late.len(), "{high} of {}", late.len());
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