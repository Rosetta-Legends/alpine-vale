use super::*;
const DT: f32 = 1. / 60.;

fn of(g: &Game, n: usize) -> Vec<&Enemy> {
    g.enemies.iter().filter(|e| e.camp == FINAL + 1 + n).collect()
}

#[test]
fn every_horde_is_whole_spaced_and_on_open_ground_and_the_old_camps_stay() {
    for seed in 0..60 {
        let g = Game::new(seed);
        for (n, h) in HORDES.iter().enumerate() {
            let all = of(&g, n);
            assert_eq!(all.len(), h.2, "seed {seed} horde {n}");
            assert!(all.iter().all(|e| e.kind < 3 && ground(e.pos) == e.pos));
            for (i, a) in all.iter().enumerate() {
                assert!(all[..i].iter().all(|b| a.pos.distance(b.pos) >= CLOSEST), "seed {seed} horde {n}");
            }
        }
        // Everyone else comes first, as before: the last of them is the final guardian.
        let old = g.enemies.iter().take_while(|e| e.camp <= FINAL).count();
        assert!(g.enemies[old - 1].kind == 4 && g.enemies[old..].iter().all(|e| e.camp > FINAL));
    }
}

#[test]
fn nobody_wakes_before_she_moves() {
    for seed in 0..200 {
        let mut g = Game::new(seed);
        let near = g.enemies.iter().map(|e| e.pos.distance(g.pos)).fold(99., f32::min);
        assert!(near > 11.1, "seed {seed}: {near}");
        for _ in 0..60 {
            g.step(DT, Vec2::ZERO, false, None, None, false);
        }
        assert!(g.enemies.iter().all(|e| !e.awake));
    }
}

/// She walks up to the first horde and stands. `cast` is what she does then.
fn meet(seed: u64, cast: impl Fn(&Game) -> Option<usize>, seconds: f32) -> (Game, f32, Option<f32>) {
    let mut g = Game::new(seed);
    let (mut low, mut first) = (g.hp, None);
    while g.t < seconds && g.hp > 0. {
        let near = g.enemies.iter().filter(|e| e.hp > 0.).map(|e| e.pos.distance(g.pos)).fold(99., f32::min);
        let walk = if near > 7. { Vec2::Y } else { Vec2::ZERO };
        let spell = if near < 9. { cast(&g) } else { None };
        g.step(DT, walk, true, spell, None, false);
        low = low.min(g.hp);
        if first.is_none() && g.struck.iter().any(|s| s.killed) {
            first = Some(g.t);
        }
    }
    (g, low, first)
}

#[test]
fn a_new_player_survives_the_first_horde() {
    for seed in 0..40 {
        // One who only knows the big button.
        let (g, low, first) = meet(seed, |g| (g.cd[3] < 0.001).then_some(3), 12.);
        let left = of(&g, 0).iter().filter(|e| e.hp > 0.).count();
        println!("seed {seed}: bolt only: lowest health {low:.0} of {:.0}, first kill {first:.2?} s, {left} left", g.max);
        assert!(low > g.max * 0.5 && left == 0 && first.is_some_and(|t| t < 5.));
        // One who stands there and does nothing for eight seconds.
        let (g, low, _) = meet(seed, |_| None, 8.);
        println!("seed {seed}: does nothing: lowest health {low:.0} of {:.0}", g.max);
        assert!(low > 0.);
    }
}

#[test]
#[ignore = "a measurement: prints the cost of the whole valley"]
fn cost_of_a_step_with_every_horde() {
    let mut g = Game::new(7);
    println!("{} enemies in the valley", g.enemies.len());
    g.pos = vec2(8., 164.);
    let (mut worst, mut sum) = (0f32, 0f32);
    for _ in 0..600 {
        g.hp = g.max;
        let t = std::time::Instant::now();
        g.step(DT, Vec2::ZERO, false, None, None, false);
        let ms = t.elapsed().as_secs_f32() * 1000.;
        (worst, sum) = (worst.max(ms), sum + ms);
    }
    println!("beside the horde of 40, awake: mean {:.4} ms, worst {worst:.4} ms", sum / 600.);
}

#[test]
#[ignore = "a measurement: prints how often a run up each trail wakes a fight"]
fn how_often_she_meets_a_fight() {
    let camps: Vec<(f32, f32, usize)> = CAMPS.iter().map(|&(y, x)| (y, x, 6)).chain(HORDES).chain([(189., 0., 1)]).collect();
    for (name, side) in [("road", 0.), ("left", -37.), ("right", 36.)] {
        let mut on: Vec<_> = camps.iter().filter(|c| (c.1 - side).abs() < 14.).collect();
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut last = 0.;
        for c in on {
            println!("{name}: {:.0} m, {} stand there, {:.1} s of running from the one before", c.0, c.2, (c.0 - last) / 5.3);
            last = c.0;
        }
    }
}

#[test]
fn the_hordes_leave_gems_and_the_rare_drops_stay_with_the_camps() {
    let mut g = Game::new(7);
    let (mut gems, start) = (0, g.loot.len());
    for i in 0..g.enemies.len() {
        if holds(g.enemies[i].camp) {
            g.fell_for_test(i);
        }
    }
    for l in &g.loot[start..] {
        assert_eq!(l.kind, 0);
        gems += l.count;
    }
    assert!(gems > 0);
}

/// She meets the first horde: how many are awake at once, and what it costs
/// a poor player in twenty seconds.
#[test]
#[ignore = "a measurement"]
fn the_first_twenty_seconds() {
    type Hand = fn(&Game) -> Option<usize>;
    let hands: [(&str, Hand); 3] = [
        ("does nothing", |_| None),
        ("one bolt every 3 s", |g| (g.t % 3. < 0.1).then_some(3)),
        ("bolt whenever ready", |g| (g.cd[3] < 0.001).then_some(3)),
    ];
    for (name, hand) in hands {
        let (mut lost, mut dead) = (Vec::new(), 0);
        let mut awake = [0usize; 4];
        for seed in 0..40 {
            let mut g = Game::new(seed);
            let (mut hurt, mut last, mut met) = (0., g.hp, None);
            while g.t < 20. && g.hp > 0. {
                let near = g.enemies.iter().filter(|e| e.hp > 0.).map(|e| e.pos.distance(g.pos)).fold(99., f32::min);
                let walk = if near > 7. { Vec2::Y } else { Vec2::ZERO };
                let spell = if near < 9. { hand(&g) } else { None };
                g.step(DT, walk, true, spell, None, false);
                hurt += (last - g.hp).max(0.);
                last = g.hp;
                let up = of(&g, 0).iter().filter(|e| e.awake).count();
                if up > 0 && met.is_none() {
                    met = Some(g.t);
                }
                for (i, after) in [0., 1., 3.].into_iter().enumerate() {
                    if met.is_some_and(|m| (g.t - m - after).abs() < DT / 2.) {
                        awake[i] = awake[i].max(up);
                    }
                }
                awake[3] = awake[3].max(up);
            }
            dead += usize::from(g.hp <= 0.);
            lost.push(hurt);
        }
        lost.sort_by(f32::total_cmp);
        println!("{name}: awake at the first moment/1 s/3 s/most {awake:?}; health lost in 20 s: middle {:.0}, worst {:.0} of 200; died on {dead} of 40", lost[20], lost[39]);
    }
}

/// One Frost Bolt into each big horde, and nothing else: as it stands asleep,
/// and again when it has been round her for some seconds.
#[test]
#[ignore = "a measurement: how much of a mixed horde one bolt breaks"]
fn one_bolt_into_every_big_horde() {
    for (n, wait) in (0..5).flat_map(|n| [(n, 0), (n, 300)]) {
        let (mut share, mut kinds, mut tough, mut time) = (Vec::new(), Vec::new(), 0, 0f32);
        for seed in 0..60 {
            let mut g = Game::new(seed);
            g.enemies.retain(|e| e.camp == FINAL + 1 + n);
            let all = g.enemies.len();
            let near = g.enemies.iter().map(|e| e.pos).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
            g.pos = near - Vec2::Y * 7.;
            tough += g.enemies.iter().filter(|e| e.hp > TOUGH).count();
            let mut k: Vec<_> = g.enemies.iter().map(|e| e.body).collect();
            k.sort_unstable();
            k.dedup();
            kinds.push(k.len());
            for _ in 0..wait {
                g.hp = g.max;
                g.step(DT, Vec2::ZERO, false, None, None, false);
            }
            let began = g.t;
            g.step(DT, Vec2::ZERO, false, Some(3), None, false);
            for _ in 0..360 {
                g.hp = g.max;
                g.step(DT, Vec2::ZERO, false, None, None, false);
                if g.struck.iter().any(|s| s.killed) {
                    time = time.max(g.t - began);
                }
            }
            let left = g.enemies.iter().filter(|e| e.hp > 0.).count();
            share.push(100 * (all - left) / all);
        }
        share.sort_unstable();
        kinds.sort_unstable();
        println!("CHAIN horde {n} of {}, after {} s: broken {}% at worst, {}% in the middle; under 80% on {} of 60; kinds {}..{}; tough {:.0}%; last break by {time:.1} s",
            HORDES[n].2, wait / 60, share[0], share[30], share.iter().filter(|&&s| s < 80).count(), kinds[0], kinds[59], tough as f32 * 100. / 60. / HORDES[n].2 as f32);
    }
}

/// She walks up to the first horde and uses these spells, whichever is ready,
/// until nobody of it is left.
#[test]
fn the_first_horde_is_fair() {
    let hands: [(&str, &[usize]); 7] = [
        ("Stormcrawl", &[1]), ("Frost Bolt", &[3]), ("Storm Crown", &[4]), ("Lightning Strike", &[5]),
        ("(Ember Volley)", &[2]), ("all in turn", &[5, 4, 2, 1, 3]), ("one bolt every 3 s", &[3, 9]),
    ];
    for (name, spells) in hands {
        let mut runs: Vec<(f32, f32, f32, usize)> = (0..40)
            .map(|seed| {
                let mut g = Game::new(seed);
                let (mut low, reach) = (g.hp, spells.iter().filter(|s| **s < 9).map(|&s| RANGE[s]).fold(9., f32::min) - 0.7);
                while g.t < 90. && g.hp > 0. && of(&g, 0).iter().any(|e| e.hp > 0.) {
                    let near = of(&g, 0).iter().filter(|e| e.hp > 0.).map(|e| e.pos).min_by(|a, b| a.distance(g.pos).total_cmp(&b.distance(g.pos))).unwrap();
                    let far = near.distance(g.pos);
                    let walk = if far > reach.min(7.) { (near - g.pos).normalize() } else { Vec2::ZERO };
                    let slow = spells.contains(&9) && g.t % 3. > 0.05;
                    let spell = spells.iter().copied().find(|&s| s < 9 && !slow && g.cd[s] < 0.001 && far <= reach);
                    g.step(DT, walk, true, spell, None, false);
                    low = low.min(g.hp);
                }
                (low, g.hp, g.t, of(&g, 0).iter().filter(|e| e.hp > 0.).count())
            })
            .collect();
        runs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let slowest = runs.iter().map(|r| r.2).fold(0., f32::max);
        let end = runs.iter().map(|r| r.1).fold(999., f32::min);
        println!("FAIR {name}: lowest health {:.0} at worst, {:.0} in the middle; worst at the end {end:.0}; under 120 on {} of 40; not won on {}; slowest {slowest:.0} s",
            runs[0].0, runs[20].0, runs.iter().filter(|r| r.0 < 120.).count(), runs.iter().filter(|r| r.3 > 0).count());
        assert!(runs.iter().all(|r| r.0 >= 80. && r.3 == 0), "{name}");
    }
    let mut lasted: Vec<f32> = (0..40)
        .map(|seed| {
            let (mut g, mut woke) = (Game::new(seed), None);
            while g.t < 60. && g.hp > 0. {
                let near = g.enemies.iter().filter(|e| e.hp > 0.).map(|e| e.pos.distance(g.pos)).fold(99., f32::min);
                let walk = if woke.is_none() && near > 7. { Vec2::Y } else { Vec2::ZERO };
                g.step(DT, walk, true, None, None, false);
                if walk == Vec2::ZERO && woke.is_none() {
                    woke = Some(g.t);
                }
            }
            g.t - woke.unwrap()
        })
        .collect();
    lasted.sort_by(f32::total_cmp);
    println!("FAIR stands still: falls after {:.1} s at worst, {:.1} s in the middle, {:.1} s at best (60 is never)", lasted[0], lasted[20], lasted[39]);
    assert!(lasted[0] >= 12.);
}

/// Someone always comes at her: the first horde strikes often, and not in volleys.
#[test]
fn the_first_horde_keeps_striking() {
    let mut runs: Vec<(u32, f32, u32)> = (0..40)
        .map(|seed| {
            let mut g = Game::new(seed);
            g.enemies.retain(|e| e.camp == FINAL + 1);
            let sum = g.enemies.iter().fold(Vec2::ZERO, |s, e| s + e.pos);
            g.pos = ground(sum / g.enemies.len() as f32 - Vec2::Y * 6.);
            let mut before = 0;
            let (mut blows, mut quiet, mut longest, mut most) = (0, 0f32, 0f32, 0);
            for i in 0..60 * 40 {
                g.step(DT, Vec2::ZERO, false, None, None, false);
                g.hp = g.max;
                let now: u32 = g.enemies.iter().map(|e| e.attacks).sum();
                let new = now - before;
                before = now;
                if i < 60 * 10 {
                    continue;
                }
                blows += new;
                most = most.max(new);
                quiet = if new > 0 { 0. } else { quiet + DT };
                longest = longest.max(quiet);
            }
            (blows, longest, most)
        })
        .collect();
    runs.sort_by_key(|r| r.0);
    let quiet = runs.iter().map(|r| r.1).fold(0., f32::max);
    let most = runs.iter().map(|r| r.2).max().unwrap();
    println!("STRIKES in 30 s: {} at least, {} in the middle, {} at most; longest quiet {quiet:.1} s; {most} at once", runs[0].0, runs[20].0, runs[39].0);
    assert!(runs[0].0 >= 18 && most == 1 && quiet < 2.2);
}
