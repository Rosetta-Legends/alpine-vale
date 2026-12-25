use super::*;
const DT: f32 = 1. / 60.;

fn tick(g: &mut Game) {
    g.step(DT, Vec2::ZERO, false, None, None, false);
}

// Cast at a field of tough enemies and stop on the tick the sparks leave.
fn slammed(seed: u64, places: &[Vec2]) -> Game {
    let mut g = Game::new(seed);
    g.enemies.retain(|e| e.kind < 3);
    g.enemies.truncate(places.len());
    for (e, &p) in g.enemies.iter_mut().zip(places) {
        (e.pos, e.home, e.hp, e.max) = (p, p, 900., 900.);
        // Plain grunts: a caster would walk back out of the storm's reach.
        (e.kind, e.role, e.body) = (1, 0, 1);
    }
    assert_eq!(g.enemies.len(), places.len());
    g.max = 1e6;
    g.hp = 1e6;
    g.step(DT, Vec2::ZERO, false, Some(1), None, false);
    while g.storm.sparks.is_empty() {
        // So many on so little ground would part before the storm is there.
        for (e, &p) in g.enemies.iter_mut().zip(places) {
            e.pos = p;
        }
        tick(&mut g);
    }
    g
}

fn ring(n: usize, near: f32, far: f32) -> Vec<Vec2> {
    (0..n)
        .map(|i| Vec2::from_angle(i as f32 * 2.4) * (near + (far - near) * i as f32 / n as f32))
        .collect()
}

#[test]
fn every_enemy_in_range_gets_one_spark_and_is_hurt_when_it_arrives() {
    for (n, seed) in [(1, 7), (5, 7), (14, 11), (40, 23)] {
        let mut g = slammed(seed, &ring(n, 1.4, 4.6));
        assert_eq!(g.storm.sparks.len(), SPARKS.max(n));
        let aimed: Vec<usize> = g.storm.sparks.iter().filter_map(|s| s.aim).collect();
        assert_eq!(aimed.len(), n, "one spark for each enemy in range");
        let mut hits = vec![];
        for _ in 0..260 {
            let before: Vec<(usize, f32)> = g.enemies.iter().map(|e| (e.id, e.hp)).collect();
            // On the tick the sparks leave, one may already stand on a body.
            for s in &g.struck {
                let spark = g.storm.sparks.iter().find(|k| k.id == s.by).unwrap();
                let body = g.enemies.iter().find(|e| e.id == s.id).unwrap();
                assert!(spark.struck && spark.ended == Some(g.t), "hurt before it arrived");
                let reach = body.footprint().max(0.45) + 0.001;
                assert!(spark.head().distance(s.pos) <= reach);
                // The spark is still drawn on the body on this tick.
                let f = g.fx.iter().find(|f| f.id == s.by).unwrap();
                assert!(f.landed().is_some() && f.to == spark.head());
                assert!(g.storm.owns(s.mark) && g.storm.grip(s.id, g.t) == 1.);
                hits.push(s.id);
            }
            tick(&mut g);
            for (id, hp) in before {
                let now = g.enemies.iter().find(|e| e.id == id).unwrap().hp;
                assert_eq!(now < hp, g.struck.iter().any(|s| s.id == id));
            }
        }
        hits.sort_unstable();
        let whole = hits.len();
        hits.dedup();
        assert_eq!((whole, hits.len()), (n, n), "each is shocked once a cast");
        assert!(g.enemies.iter().all(|e| e.hp == 900. - DAMAGE[1]));
        assert!(g.fx.iter().all(|f| f.kind != 1), "no spark is left over");
    }
}

#[test]
fn sparks_crawl_at_five_metres_a_second_and_hits_come_no_sooner() {
    let mut g = slammed(7, &[vec2(0., 4.6)]);
    let start = g.t;
    while g.struck.is_empty() {
        tick(&mut g);
        assert!(g.t - start < 2.);
    }
    let e = &g.enemies[0];
    let gap = e.pos.distance(vec2(0., 0.6)) - 0.15 - e.footprint().max(0.45);
    assert!(g.t - start >= gap / SPEED - 0.03, "{} s for {gap} m", g.t - start);
}

#[test]
fn free_sparks_turn_sharply_and_die_at_the_edge_of_the_range() {
    let mut g = Game::new(7);
    g.enemies.clear();
    g.step(DT, Vec2::ZERO, false, Some(1), None, false);
    let mut peak = 0;
    for _ in 0..130 {
        tick(&mut g);
        peak = peak.max(g.fx.iter().filter(|f| f.kind == 1).count());
    }
    assert_eq!((peak, g.storm.sparks.len()), (SPARKS, SPARKS));
    let mut turns = 0;
    for s in &g.storm.sparks {
        assert!(s.ended.is_some() && !s.struck);
        assert!(s.head().distance(s.centre) <= RANGE[1] + 0.1);
        let way = |i: usize| (s.path[i + 1] - s.path[i]).normalize();
        turns += (1..s.path.len() - 1).filter(|&i| way(i).dot(way(i - 1)) < 0.8).count();
    }
    assert!(turns >= SPARKS * 4, "{turns} sharp turns");
    for _ in 0..200 {
        tick(&mut g);
    }
    assert!(g.storm.sparks.is_empty() && g.storm.slams.is_empty(), "the marks cooled");
}

#[test]
fn the_same_seed_runs_the_same_storm_and_each_cast_looks_new() {
    let run = || {
        let mut g = slammed(7, &ring(9, 1.5, 4.5));
        let mut log = vec![];
        for _ in 0..150 {
            tick(&mut g);
            log.extend(g.struck.iter().map(|s| (g.t.to_bits(), s.id)));
        }
        let paths: Vec<Vec<Vec2>> = g.storm.sparks.iter().map(|s| s.path.clone()).collect();
        (log, paths)
    };
    assert_eq!(run(), run());
    let turns = |cast| (0..SPARKS).map(|i| heading(i, cast)).collect::<Vec<_>>();
    assert_ne!(turns(0), turns(1));
}
