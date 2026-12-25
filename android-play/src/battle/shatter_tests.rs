use super::*;
const DT: f32 = 1. / 60.;
const LESSER: [usize; 5] = [0, 1, 2, 0, 3];

/// A pack of `n` in front of the mage, at full health and `gap` metres apart.
pub fn pack(n: usize, gap: f32) -> Game {
    let mut g = Game::new(7);
    g.enemies.clear();
    for i in 0..n {
        let way = Vec2::from_angle(i as f32 * 2.399_963) * (gap * (i as f32 + 0.5).sqrt());
        Enemy::spawn(&mut g.enemies, 0, LESSER[i % 5], vec2(0., 7.) + way);
    }
    g
}

fn tick(g: &mut Game, cast: Option<usize>) {
    g.hp = g.max;
    g.step(DT, Vec2::ZERO, false, cast, None, false);
}

/// One Frost Bolt and what follows: every hit with its time.
fn one_bolt(g: &mut Game, ticks: usize) -> Vec<(f32, Strike)> {
    let mut all = vec![];
    for i in 0..ticks {
        tick(g, (i == 0).then_some(3));
        all.extend(g.struck.iter().map(|s| (g.t, *s)));
    }
    all
}

#[test]
fn a_cold_kill_breaks_the_body_on_the_tick_of_the_hit() {
    let mut g = pack(1, 1.);
    for i in 0..60 {
        tick(&mut g, (i == 0).then_some(3));
        let Some(s) = g.struck.first().copied() else { continue };
        assert!(s.killed);
        // The break is the hit's own mark, born now, where the body stands.
        let breaks: Vec<&Fx> = g.fx.iter().filter(|f| f.kind == BREAK).collect();
        assert_eq!(breaks.len(), 1);
        assert!(breaks[0].id == s.mark && breaks[0].age == 0. && breaks[0].to == s.pos);
        // Its six shards are out on this same tick, and nothing of it falls.
        assert_eq!(g.fx.iter().filter(|f| f.kind == SHARD && f.age == 0.).count(), SHARDS);
        assert!(g.enemies.iter().all(|e| e.id != s.id || e.phase >= 1.));
        tick(&mut g, None);
        assert!(g.enemies.is_empty());
        // One break and no second one.
        for _ in 0..120 {
            tick(&mut g, None);
            assert!(g.fx.iter().filter(|f| f.kind == BREAK).all(|f| f.id == s.mark));
        }
        return;
    }
    panic!("the bolt never landed");
}

#[test]
fn only_cold_kills_break_a_body_even_a_frozen_one() {
    for element in [Element::Shock, Element::Fire(Vec2::Y)] {
        let mut g = pack(6, 1.);
        g.hit(2, 1., Element::Ice);
        assert!(g.enemies[2].frozen > 0.);
        g.hit(2, 999., element);
        g.throw_shards();
        assert!(!g.fx.iter().any(|f| matches!(f.kind, BREAK | SHARD)));
        // It falls at once.
        assert!(g.enemies[2].act == 5 && g.enemies[2].phase == 0.);
    }
}

#[test]
fn a_guardian_never_breaks_is_never_sought_and_the_mage_never_breaks() {
    for role in [4, 5] {
        let mut g = pack(12, 1.);
        Enemy::spawn(&mut g.enemies, 0, role, vec2(0., 7.6));
        let id = g.enemies.last().unwrap().id;
        let hits = one_bolt(&mut g, 200);
        assert!(hits.iter().filter(|(_, s)| s.killed).count() > 3);
        assert!(g.enemies.iter().any(|e| e.id == id && e.hp > 0.));
        g.hit(id, 9999., Element::Ice);
        g.throw_shards();
        let e = g.enemies.iter().find(|e| e.id == id).unwrap();
        assert!(e.act == 5 && e.phase == 0., "a guardian falls");
        assert!(!g.fx.iter().any(|f| f.kind == BREAK && (3..=4).contains(&f.ice.kind)));
    }
    let mut g = pack(3, 1.);
    g.hp = 0.001;
    g.enemies.iter_mut().for_each(|e| e.pos = vec2(0., 1.));
    for _ in 0..200 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
    }
    assert!(g.result == -1 && !g.fx.iter().any(|f| f.kind == BREAK));
}

#[test]
fn every_chained_death_has_its_shard_on_it_on_that_tick() {
    let mut g = pack(30, 0.95);
    let mut chained = 0;
    for i in 0..300 {
        tick(&mut g, (i == 0).then_some(3));
        for s in g.struck.iter().filter(|s| s.killed) {
            let by = g.fx.iter().find(|f| f.id == s.by).expect("the hit names what dealt it");
            assert!(matches!(by.kind, 3 | 13 | SHARD) && by.landed().is_some());
            assert!(by.to.distance(s.pos) < 0.01);
            chained += usize::from(by.kind == SHARD);
        }
    }
    assert!(chained >= 15, "{chained}");
}

#[test]
fn a_chain_sweeps_a_horde_outward_and_stops_at_its_caps() {
    for n in [20, 30, 40] {
        let mut g = pack(n, 0.95);
        let hits = one_bolt(&mut g, 360);
        let kills: Vec<f32> = hits.iter().filter(|(_, s)| s.killed).map(|h| h.0).collect();
        let first = kills[0];
        let steps: std::collections::BTreeSet<u32> = kills.iter().map(|t| (t * 60.) as u32).collect();
        let half = kills[kills.len() / 2] - first;
        println!("{n}: {} die, half by {half:.2} s, last at {:.2} s, on {} ticks", kills.len(), kills.last().unwrap() - first, steps.len());
        assert!(kills.len() * 10 >= n * 8 && kills.len() <= BODIES as usize);
        assert!(steps.len() >= n / 5, "they must not all go at once");
    }
    // Far more than one bolt may ever break.
    let mut g = pack(90, 0.95);
    let hits = one_bolt(&mut g, 500);
    assert!(hits.iter().filter(|(_, s)| s.killed).count() <= BODIES as usize + 10);
}

#[test]
fn the_same_seed_gives_the_same_chain() {
    let run = || {
        let mut g = pack(30, 0.95);
        let hits = one_bolt(&mut g, 300);
        let kept: Vec<_> = hits.iter().map(|(t, s)| (t.to_bits(), s.id, s.killed)).collect();
        (kept, g.loot.iter().map(|l| (l.kind, l.count, l.pos.x.to_bits())).collect::<Vec<_>>())
    };
    assert_eq!(run(), run());
}

#[test]
#[ignore = "a measurement: run alone, in release"]
fn simulation_cost_of_forty_in_a_full_chain() {
    let mut worst = 0f32;
    let mut sum = 0f32;
    let mut n = 0;
    for _ in 0..20 {
        let mut g = pack(40, 0.95);
        for i in 0..150 {
            let t = std::time::Instant::now();
            tick(&mut g, (i == 0).then_some(3));
            let ms = t.elapsed().as_secs_f32() * 1000.;
            worst = worst.max(ms);
            sum += ms;
            n += 1;
        }
    }
    println!("40 enemies, full chain: mean {:.4} ms a step, worst {worst:.4} ms", sum / n as f32);
}

#[test]
#[ignore = "a measurement: prints how one bolt sweeps packs of each size"]
fn how_one_bolt_sweeps_a_pack() {
    for gap in [0.95, 1.2, 1.5] {
        for n in [20, 30, 40] {
            let mut g = pack(n, gap);
            let hits = one_bolt(&mut g, 300);
            let dead: Vec<f32> = hits.iter().filter(|(_, s)| s.killed).map(|(t, _)| *t).collect();
            let (first, half) = (dead[0], dead[dead.len() / 2]);
            println!("gap {gap} pack {n}: killed {} half by {:.2} s last {:.2} s", dead.len(), half - first, dead[dead.len() - 1] - first);
        }
    }
}
