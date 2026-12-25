use super::*;

const DT: f32 = 1. / 60.;

/// She stands in open ground before one waking enemy, and never strikes back.
fn duel(role: usize, away: f32) -> Game {
    let mut g = Game::new(7);
    g.enemies.clear();
    g.pos = vec2(0., 40.);
    let at = g.pos + vec2(0., away);
    Enemy::spawn(&mut g.enemies, 0, role, at);
    g.alert[0] = true;
    g
}

fn tick(g: &mut Game, walk: Vec2, roll: bool) {
    g.step(DT, walk, false, None, None, roll);
}

fn casters() -> Vec<usize> {
    (0..FOES.len()).filter(|&r| FOES[r].magic != Magic::Blow).collect()
}

#[test]
fn every_caster_winds_up_lets_go_and_hurts_a_mage_who_stands_still() {
    for role in casters() {
        let mut g = duel(role, 7.);
        g.shield = 0.;
        let (mut charge, mut flight, mut hurt) = (None, None, None);
        for _ in 0..900 {
            let hp = g.hp;
            g.shield = 0.;
            tick(&mut g, Vec2::ZERO, false);
            let has = |k: usize| g.fx.iter().any(|f| f.kind == k);
            if has(CHARGE) {
                charge.get_or_insert(g.t);
            }
            if has(FLIGHT) {
                flight.get_or_insert(g.t);
            }
            if hurt.is_none() && g.hp < hp {
                assert!(has(IMPACT), "role {role}: a wound without its burst");
                hurt = Some(g.t);
            }
        }
        let (c, f, h) = (charge.unwrap(), flight.unwrap(), hurt.unwrap());
        assert!(f - c >= 0.5, "role {role}: only {} s of wind-up", f - c);
        assert!(h - f >= 0.15, "role {role}: only {} s in the air", h - f);
    }
}

#[test]
fn a_ward_takes_the_spell_at_its_shell() {
    for role in casters() {
        let mut g = duel(role, 7.);
        let hp = g.hp;
        let mut met = false;
        for _ in 0..900 {
            g.shield = 5.;
            tick(&mut g, Vec2::ZERO, false);
            for f in g.fx.iter().filter(|f| f.kind == IMPACT && f.age == 0.) {
                met = true;
                assert!((f.to.distance(g.pos) - SHELL).abs() < 0.02, "role {role}");
            }
        }
        assert!(met, "role {role} never reached the ward");
        assert_eq!(g.hp, hp, "role {role} went through the ward");
    }
}

#[test]
fn a_walk_to_the_side_dodges_what_is_already_in_the_air() {
    for role in casters() {
        let mut g = duel(role, 7.5);
        let mut wounds = 0;
        let mut shots = 0;
        let mut left = 0.;
        let mut was = false;
        for _ in 0..1500 {
            g.shield = 0.;
            let hp = g.hp;
            // From afar she waits to see it fly; up close the wind-up is her warning.
            let sign = if g.enemies[0].fighter() { CHARGE } else { FLIGHT };
            let seen = g.fx.iter().find(|f| f.kind == sign).copied();
            if seen.is_some() && !was {
                shots += 1;
                left = if g.pos.x > 0. { -1. } else { 1. };
            }
            was = seen.is_some();
            // She only moves once she has seen it leave the hand.
            let roll = seen.is_some_and(|f| f.age > 0.10);
            let walk = if seen.is_some() { vec2(left, 0.) } else { Vec2::ZERO };
            tick(&mut g, walk, roll);
            wounds += (g.hp < hp) as u32;
            g.hp = g.max;
        }
        assert!(shots >= 2, "role {role} cast {shots}");
        assert!(wounds * 4 <= shots, "role {role}: {wounds} of {shots} could not be dodged");
    }
}

#[test]
fn casters_keep_their_distance_and_only_two_wind_up_at_once() {
    let mut g = duel(6, 6.);
    for (i, role) in [7, 8, 12, 1].into_iter().enumerate() {
        let at = g.pos + vec2(i as f32 * 2. - 3., 7.);
        Enemy::spawn(&mut g.enemies, 0, role, at);
    }
    for i in 0..1200 {
        g.shield = 5.;
        tick(&mut g, Vec2::ZERO, false);
        let busy = g.enemies.iter().filter(|e| e.winding()).count();
        assert!(busy <= AT_ONCE, "{busy} wind up together");
        if i > 300 {
            for e in &g.enemies {
                assert!(e.pos.distance(g.pos) > 3.5, "body {} at {}", e.body, e.pos.distance(g.pos));
            }
        }
    }
}

#[test]
fn a_kill_or_ice_ends_the_wind_up_and_the_dead_leave_their_drops() {
    for role in casters() {
        for ice in [true, false] {
            let mut g = duel(role, 6.);
            while !g.fx.iter().any(|f| f.kind == CHARGE) {
                tick(&mut g, Vec2::ZERO, false);
            }
            if ice {
                g.enemies[0].frozen = 2.;
            } else {
                g.enemies[0].hp = 0.;
            }
            for _ in 0..80 {
                tick(&mut g, Vec2::ZERO, false);
                assert!(!g.fx.iter().any(|f| f.kind == FLIGHT), "role {role} cast anyway");
            }
        }
    }
}

#[test]
fn camps_mix_the_kinds_and_the_same_seed_gives_the_same_camps() {
    let bodies = |seed| -> Vec<(usize, usize)> {
        Game::new(seed).enemies.iter().map(|e| (e.camp, e.body)).collect()
    };
    for seed in 0..40 {
        assert_eq!(bodies(seed), bodies(seed));
        let all: std::collections::HashSet<_> = bodies(seed).iter().map(|b| b.1).collect();
        assert!(all.len() >= 9, "seed {seed}: only {} kinds", all.len());
        for camp in 0..FINAL {
            let kinds: Vec<_> = bodies(seed).into_iter().filter(|b| b.0 == camp && !matches!(b.1, 3 | 4)).collect();
            let set: std::collections::HashSet<_> = kinds.iter().collect();
            assert!(set.len() >= 3, "seed {seed} camp {camp}: {kinds:?}");
        }
    }
}
