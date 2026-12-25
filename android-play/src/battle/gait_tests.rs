//! Tests that no enemy slides: steps follow the ground it covers.
use super::*;

const DT: f32 = 1. / 60.;

// Watch every body through `ticks` steps and check its feet against the
// ground. Returns how many steps of the clock were spent walking.
fn watch(g: &mut Game, ticks: usize, mut lead: impl FnMut(usize) -> (Vec2, bool)) -> usize {
    let mut drift = std::collections::HashMap::new();
    let mut walked = 0;
    for i in 0..ticks {
        let old: Vec<_> = g.enemies.iter().map(|e| (e.id, e.pos, e.act, e.phase, e.pace)).collect();
        let (way, sprint) = lead(i);
        g.step(DT, way, sprint, None, None, false);
        g.hp = g.max;
        // A guardian on its heavy step moves over a planted foot instead; the
        // baker holds that foot, and bosses_tests.rs checks the ground covered.
        for e in g.enemies.iter().filter(|e| e.hp > 0. && e.frozen <= 0. && !e.step.on()) {
            let &(_, pos, act, phase, pace) = old.iter().find(|o| o.0 == e.id).unwrap();
            let moved = e.pos.distance(pos);
            let quick = FOES[e.role].speed / EASE * DT + 1e-3;
            if act == 2 && e.act == 1 && e.kind >= 3 {
                // Out of a stomp it walks at the speed the stomp ended with.
                let due = bosses::ends_at(e);
                assert!((e.pace - due).abs() < 0.2, "{} for {due}", e.pace);
                // Someone pushing past it may move it a little on that tick.
                let nudged = moved / roster::BODIES[e.body].stride;
                assert!(apart(bosses::walks_on(e), e.phase).abs() < 0.01 + nudged, "kind {} left a stomp at {}, due {}, moved {moved}, was at {phase}, pace {}, step {:?}", e.kind, e.phase, bosses::walks_on(e), e.pace, e.step);
                drift.insert(e.id, 0.);
                walked += 1;
                continue;
            }
            let planted = e.striking() || pace == 0.;
            assert!(planted || (e.pace - pace).abs() <= quick, "{} {pace} {}", e.id, e.pace);
            let slid = drift.entry(e.id).or_insert(0.);
            if e.act != 1 {
                *slid = if act == e.act { *slid + moved } else { moved };
                assert!(*slid < 0.05, "{} slid {slid} in action {} at {}", e.id, e.act, g.t);
                continue;
            }
            *slid = 0.;
            walked += 1;
            if act == 1 && moved > 0.0015 {
                let went = apart(phase, e.phase).abs();
                let due = moved / roster::BODIES[e.body].stride;
                assert!((went - due).abs() < 1e-3, "kind {}: {went} for {due}", e.kind);
            } else if act != 1 {
                let near = roster::BODIES[e.body].stands.map(|s| apart(s, e.phase).abs());
                assert!(near[0].min(near[1]) < 0.1, "set off at {}", e.phase);
            }
        }
    }
    walked
}

fn camp(seed: u64, n: usize) -> Game {
    let mut g = Game::new(seed);
    g.enemies.retain(|e| e.camp == n);
    let (y, x) = CAMPS[n];
    g.pos = ground(vec2(x, y - 6.));
    g
}

#[test]
fn steps_follow_the_ground_in_every_camp() {
    for n in 0..CAMPS.len() {
        let mut g = camp(7, n);
        assert!(watch(&mut g, 60 * 30, |_| (Vec2::ZERO, false)) > 60, "camp {n}");
    }
}

#[test]
fn nobody_slides_while_she_walks_and_runs_through_them() {
    for n in [0, 3, 5, 9] {
        for sprint in [false, true] {
            let mut g = camp(7, n);
            watch(&mut g, 60 * 30, |i| {
                (Vec2::from_angle((i / 90) as f32 * 2.4), sprint)
            });
        }
    }
}

#[test]
fn a_walk_eases_in_and_out() {
    let mut g = camp(7, 0);
    g.enemies.truncate(1);
    let mut paces = vec![];
    for _ in 0..240 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        paces.push(g.enemies[0].pace);
    }
    let full = FOES[g.enemies[0].role].speed;
    let from = paces.iter().position(|&p| p > 0.).unwrap();
    let to = paces.iter().position(|&p| p > full * 0.98).unwrap();
    assert!((7..=11).contains(&(to - from)), "{} ticks", to - from);
}

#[test]
fn one_shouldered_aside_drops_its_blow_and_the_warning_with_it() {
    let mut g = camp(7, 0);
    g.enemies.truncate(1);
    g.enemies[0].role = 0;
    g.enemies[0].kind = 1;
    for _ in 0..600 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        if g.enemies[0].windup > 0.3 {
            break;
        }
    }
    assert!(g.enemies[0].windup > 0.3);
    let hp = g.hp;
    let to = (g.enemies[0].pos - g.pos).normalize();
    for _ in 0..12 {
        g.step(DT, to, true, None, None, false);
    }
    assert!(g.enemies[0].act == 1 && g.enemies[0].windup == 0.);
    assert!(!g.fx.iter().any(|f| f.kind == 7));
    for _ in 0..20 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
    }
    assert_eq!(g.hp, hp);
}

// Blows struck and blows that hurt her, over a minute in each of five camps.
fn pressure(walks: bool) -> (usize, usize) {
    let (mut blows, mut hurt) = (0, 0);
    for seed in [1, 7, 42] {
        for n in [0, 2, 3, 5, 9] {
            let mut g = camp(seed, n);
            g.enemies.retain(|e| e.kind < 3);
            for i in 0..60 * 60 {
                let way = if walks { Vec2::from_angle((i / 90) as f32 * 2.4) } else { Vec2::ZERO };
                let old: Vec<_> = g.enemies.iter().map(|e| e.attacks).collect();
                g.step(DT, way, false, None, None, false);
                blows += g.enemies.iter().zip(old).filter(|(e, o)| e.attacks > *o).count();
                hurt += usize::from(g.hp < g.max);
                g.hp = g.max;
            }
        }
    }
    (blows / 15, hurt / 15)
}

#[test]
#[ignore = "report: how dangerous a camp is to one who stands and one who walks"]
fn report_blows_that_land() {
    for walks in [false, true] {
        let (blows, hurt) = pressure(walks);
        println!("PRESSURE walks {walks}: {blows} blows a minute, {hurt} land");
    }
}

#[test]
fn a_camp_does_not_march_in_time() {
    let mut g = camp(7, 0);
    g.enemies.retain(|e| e.fighter());
    let count = g.enemies.len();
    assert!(count >= 3);
    let (mut together, mut any, mut same) = (0, 0, 0);
    for i in 0..60 * 60 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        if i < 300 {
            continue;
        }
        let walking: Vec<_> = g.enemies.iter().filter(|e| e.act == 1).collect();
        any += usize::from(!walking.is_empty());
        together += usize::from(walking.len() == count);
        same += usize::from(walking.len() > 1
            && walking.iter().all(|e| apart(e.phase, walking[0].phase).abs() < 0.05));
    }
    println!("STEP {count} fighters: any {any}, all {together}, in step {same}");
    assert!(together * 4 < any && same * 8 < any, "{together} {same} of {any}");
}
