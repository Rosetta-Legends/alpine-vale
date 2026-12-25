//! Tests of how a camp fights: restless, by turns, stepping in to strike.
use super::*;

const DT: f32 = 1. / 60.;

fn fight(seed: u64, count: usize) -> Game {
    let mut g = Game::new(seed);
    g.enemies.truncate(count);
    for (i, e) in g.enemies.iter_mut().enumerate() {
        (e.kind, e.role, e.camp, e.hp) = (1, i % 2 * 2, 0, 40.);
        e.body = FOES[e.role].body;
        e.pos = ground(vec2((i % 6) as f32 * 1.6 - 4., 8. + (i / 6) as f32 * 1.6));
    }
    g.pos = Vec2::ZERO;
    g
}

fn tick(g: &mut Game) {
    g.step(DT, Vec2::ZERO, false, None, None, false);
    g.hp = g.max;
}

#[test]
fn a_camp_never_stands_like_statues() {
    for seed in [1, 7, 42] {
        let mut g = fight(seed, 5);
        for _ in 0..60 * 6 {
            tick(&mut g);
        }
        // In any four seconds each one moves, and within twelve each one
        // steps in from its own distance, strikes, and steps back out.
        let mut blows = vec![0; 5];
        let (mut near, mut far) = (vec![9f32; 5], vec![0f32; 5]);
        for _ in 0..3 {
            let mut way = vec![0.; 5];
            for _ in 0..60 * 4 {
                let old: Vec<_> = g.enemies.iter().map(|e| (e.pos, e.attacks)).collect();
                tick(&mut g);
                let at_it = g.enemies.iter().filter(|e| e.windup > 0. || e.turn > 0.).count();
                assert!(at_it <= STRIKERS, "{at_it} at once");
                for (i, e) in g.enemies.iter().enumerate() {
                    way[i] += e.pos.distance(old[i].0);
                    blows[i] += e.attacks - old[i].1;
                    let d = e.pos.distance(g.pos);
                    near[i] = near[i].min(d);
                    far[i] = far[i].max(d);
                }
            }
            assert!(way.iter().all(|&w| w > 0.5), "seed {seed}: {way:?}");
        }
        assert!(blows.iter().all(|&n| n >= 1), "seed {seed}: {blows:?}");
        for i in 0..5 {
            let f = FOES[g.enemies[i].role];
            let hold = f.hold;
            // A caster strikes from anywhere in reach, a grunt at arm's length.
            let most = if g.enemies[i].casts() { f.reach + 1.5 } else { hold + 0.25 };
            assert!(near[i] < most && near[i] > hold - 0.01, "seed {seed}: {near:?}");
            assert!(far[i] > near[i] + 0.4, "seed {seed}: {near:?} {far:?}");
        }
    }
}

#[test]
fn they_wait_at_uneven_distances() {
    let mut g = fight(7, 5);
    let mut spread = 0.;
    for i in 0..60 * 20 {
        tick(&mut g);
        if i >= 60 * 6 {
            let d = g.enemies.iter().map(|e| e.pos.distance(g.pos));
            spread += d.clone().fold(0., f32::max) - d.fold(9., f32::min);
        }
    }
    let spread = spread / (60. * 14.);
    assert!(spread > 0.6, "{spread}");
}

#[test]
fn a_horde_of_forty_keeps_apart_and_only_a_few_strike() {
    let mut g = fight(7, 40);
    let mut least = (9., 0., Vec2::ZERO, Vec2::ZERO);
    for i in 0..60 * 25 {
        tick(&mut g);
        let at_it = g.enemies.iter().filter(|e| e.windup > 0. || e.turn > 0.).count();
        assert!(at_it <= HORDE_STRIKERS);
        assert!(g.enemies.iter().all(|e| e.pos.distance(g.pos) > 1.94));
        if i > 60 * 10 {
            for (j, a) in g.enemies.iter().enumerate() {
                for b in &g.enemies[..j] {
                    let d = a.pos.distance(b.pos);
                    if d < least.0 {
                        least = (d, g.t, a.pos, b.pos);
                    }
                }
            }
        }
    }
    let blows = g.enemies.iter().map(|e| e.attacks).sum::<u32>();
    println!("HORDE {blows} blows, nearest pair {least:?}");
    assert!(least.0 > 1.05, "{least:?}");
    assert!(blows > 25, "{blows} blows");
}

// How many of a settled group one cast of each area spell reaches.
fn reached(seed: u64, count: usize, slot: usize) -> usize {
    let mut g = fight(seed, count);
    for e in &mut g.enemies {
        (e.hp, e.max) = (9999., 9999.);
    }
    for _ in 0..60 * 9 {
        tick(&mut g);
    }
    let cast = g.aim(slot, None);
    let way = (cast.point - g.pos).normalize();
    g.launch(cast, way);
    for _ in 0..90 {
        tick(&mut g);
    }
    g.enemies.iter().filter(|e| e.hp < 9999.).count()
}

#[test]
#[ignore = "report: how much of a group each area spell reaches"]
fn report_reach_of_the_area_spells() {
    for count in [5, 7, 10] {
        for (slot, name) in [(1, "Stormcrawl"), (3, "Frost Bolt"), (4, "Storm Crown"), (5, "Lightning Strike")] {
            let hits: Vec<_> = (1..=12).map(|seed| reached(seed, count, slot)).collect();
            let mean = hits.iter().sum::<usize>() as f32 / 12.;
            println!("REACH {name}: {mean:.1} of {count} (least {})", hits.iter().min().unwrap());
        }
    }
}

#[test]
fn at_most_three_shoot_at_once_and_all_of_them_get_a_shot() {
    let mut g = fight(7, 12);
    for e in &mut g.enemies {
        (e.kind, e.role) = (2, 1);
    }
    for _ in 0..60 * 30 {
        tick(&mut g);
        assert!(g.enemies.iter().filter(|e| e.windup > 0.).count() <= SHOOTERS);
    }
    assert!(g.enemies.iter().all(|e| e.attacks >= 2));
}
