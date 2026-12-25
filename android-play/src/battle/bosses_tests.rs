//! Tests of the guardian blows in `bosses.rs`.
use super::*;

const DT: f32 = 1. / 60.;

// Stand the mage beside the first guardian's camp and let it fight alone.
fn duel(distance: f32) -> (Game, usize) {
    let mut g = Game::new(7);
    let boss = g.enemies.iter().find(|e| e.kind == 3).unwrap();
    let (id, pos) = (boss.id, boss.pos);
    g.enemies.retain(|e| e.id == id);
    g.pos = ground(pos - Vec2::Y * distance);
    // These tests are of all four blows; the phone's two have their own.
    g.script.four = true;
    (g, id)
}

fn windups(g: &Game) -> impl Iterator<Item = &'static str> + '_ {
    g.cues
        .iter()
        .filter(|c| c.name == "boss_windup")
        .map(|c| c.attack)
}

#[test]
fn a_guardian_works_through_four_different_blows_with_their_own_clips() {
    let (mut g, id) = duel(3.);
    let mut seen: Vec<(&str, usize, usize)> = Vec::new();
    for _ in 0..60 * 14 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        for attack in windups(&g) {
            let marks = g.cues.iter().filter(|c| c.name == "warning_start").count();
            let fresh = g.fx.iter().filter(|f| f.kind == 7 && f.age < 0.02).count();
            assert_eq!(marks, fresh);
            let clip = g.enemies.iter().find(|e| e.id == id).unwrap().act;
            seen.push((attack, marks, clip));
        }
    }
    assert_eq!(
        seen[..4],
        [("slam", 1, 3), ("row", 3, 6), ("stomp", 1, 2), ("volley", 5, 4)]
    );
    assert_eq!(seen[4].0, "slam");
}

#[test]
fn the_stomp_is_centred_on_the_guardian_and_erupts_as_the_foot_lands() {
    let (mut g, id) = duel(3.);
    let (mut warned, mut landed, mut before) = (None, None, 0.);
    for _ in 0..60 * 9 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        let boss = g.enemies.iter().find(|e| e.id == id).unwrap();
        for cue in &g.cues {
            if cue.name == "boss_windup" && cue.attack == "stomp" {
                let mark = g.fx.iter().find(|f| f.kind == 7).unwrap();
                assert_eq!(
                    (mark.from, mark.to, mark.radius, mark.life),
                    (boss.pos, boss.pos, STOMP_RADIUS, STOMP_WARN)
                );
                assert_eq!((cue.at, cue.id, boss.act), (boss.pos, id, 2));
                warned = Some(g.t);
            }
            if cue.name == "stomp_foot_down" {
                // The foot comes down on the clip's middle frame on this
                // very tick, not before, and the eruption is born with it.
                assert!(before < 0.5 && boss.phase == 0.5);
                assert!(g.fx.iter().any(|f| f.kind == 16
                    && f.age == 0.
                    && f.to == cue.at
                    && Attack::of(f) == Attack::Stomp));
                assert!(g.cues.iter().any(|c| c.name == "eruption_start"));
                landed = Some(g.t);
            }
        }
        before = boss.phase;
        if landed.is_some() {
            break;
        }
    }
    let waited = landed.unwrap() - warned.unwrap();
    assert!((waited - STOMP_WARN).abs() < 0.035, "{waited}");
}

#[test]
fn every_blow_of_every_enemy_lands_on_its_clips_middle_frame() {
    // A guardian with its pack around it: slams, rows, throws and stomps.
    let mut g = Game::new(7);
    g.script.four = true;
    let home = g.enemies.iter().find(|e| e.kind == 3).unwrap().pos;
    let spot = ground(home - Vec2::Y * 3.);
    let (mut blows, mut lesser) = ([0; 4], 0);
    for _ in 0..60 * 16 {
        // She is held beside the guardian, so that it also stomps.
        g.pos = spot;
        g.step(DT, Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        let landed = |f: &&Fx| f.kind == 16 && f.age == 0. && f.radius > 0.;
        for f in g.fx.iter().filter(landed) {
            let attack = Attack::of(f);
            // Whose blow it is: the one guardian here, or one of the pack
            // standing where the warning began.
            let guardian = f.palm.y > 0.;
            if guardian {
                blows[attack.index() as usize] += 1;
            } else {
                lesser += 1;
            }
            let owner = |e: &Enemy| {
                e.striking() && (e.kind >= 3) == guardian && e.pos.distance(f.from) < 1.
            };
            // A thrown stone lands after the hand has let go.
            if attack != Attack::Volley {
                let on_frame = g.enemies.iter().any(|e| owner(e) && e.phase == 0.5);
                assert!(on_frame, "{attack:?} of a {}", if guardian { "guardian" } else { "lesser enemy" });
            }
        }
    }
    assert!(blows.iter().all(|&n| n > 0) && lesser > 3, "{blows:?} {lesser}");
}

#[test]
fn a_far_mage_is_slammed_instead_of_stomped_and_the_ward_takes_every_blow() {
    let (mut g, _) = duel(8.5);
    g.step(DT, Vec2::ZERO, false, Some(0), None, false);
    let mut names = Vec::new();
    let mut held = 0;
    for _ in 0..60 * 12 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        names.extend(windups(&g));
        held += g.cues.iter().filter(|c| c.name == "ward_hit").count();
    }
    assert_eq!(names[..4], ["slam", "row", "slam", "volley"]);
    assert!(held >= 4 && g.hp == g.max);
}

#[test]
fn a_volley_is_let_go_before_its_stones_land_one_after_another() {
    let (mut g, id) = duel(8.5);
    let (mut released, mut landings) = (None, Vec::new());
    for _ in 0..60 * 12 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        let boss = g.enemies.iter().find(|e| e.id == id).unwrap();
        if boss.act == 4 && boss.phase == 0.5 && released.is_none() {
            released = Some(g.t);
        }
        let stones = g.cues.iter().filter(|c| c.name == "boss_impact" && c.attack == "volley");
        landings.extend(stones.map(|_| g.t));
    }
    assert_eq!(landings.len(), 5);
    let flight = landings[0] - released.unwrap();
    assert!((flight - VOLLEY_FLIGHT).abs() < 0.035, "{flight}");
    for pair in landings.windows(2) {
        assert!((pair[1] - pair[0] - VOLLEY_STEP).abs() < 0.035);
    }
}

#[cfg(feature = "film")]
#[test]
fn a_film_orders_and_forces_blows_and_any_of_them_can_be_fatal() {
    let fatal = [
        ("slam", "boss_impact"),
        ("row", "boss_impact"),
        ("stomp", "stomp_foot_down"),
        ("volley", "boss_impact"),
    ];
    for (blow, cue) in fatal {
        let (mut g, id) = duel(3.);
        g.film_attacks(&["stomp", "row", "nonsense", "slam"]);
        assert!(!g.film_force_attack("slam", None), "nobody is awake yet");
        g.step(DT, Vec2::ZERO, false, Some(0), None, false);
        let mut names = Vec::new();
        for tick in 0..60 * 12 {
            if tick == 60 * 7 {
                assert!(g.film_force_attack(blow, None));
                assert!(!g.film_force_attack("nonsense", None));
                g.doom = true;
            }
            g.step(DT, Vec2::ZERO, false, None, None, false);
            names.extend(windups(&g));
            if g.hp <= 0. {
                // The ward was up, broke on that blow, and is seen to.
                assert!(g.cues.iter().any(|c| c.name == cue && c.id == id));
                assert!(g.cues.iter().any(|c| c.name == "ward_break"));
                assert!(g.fx.iter().any(|f| f.kind == 17));
                break;
            }
        }
        assert_eq!(names[..3], ["stomp", "row", "slam"]);
        assert_eq!(*names.last().unwrap(), blow);
        assert!(g.hp <= 0. && g.shield == 0. && !g.doom);
    }
}

#[cfg(feature = "film")]
#[test]
fn a_forced_or_ordered_stomp_is_never_swapped_for_a_slam_at_any_distance() {
    for distance in [3., 6., 8.5] {
        // Ordered: the film's own list is followed as written.
        let (mut g, _) = duel(distance);
        g.film_attacks(&["stomp"]);
        g.step(DT, Vec2::ZERO, false, Some(0), None, false);
        let mut names = Vec::new();
        for _ in 0..60 * 5 {
            g.step(DT, Vec2::ZERO, false, None, None, false);
            names.extend(windups(&g));
        }
        assert!(names.len() >= 2 && names.iter().all(|&n| n == "stomp"), "{distance} m: {names:?}");
        // Forced: it starts on the very next step, centred on the guardian.
        let (mut g, id) = duel(distance);
        g.step(DT, Vec2::ZERO, false, Some(0), None, false);
        for _ in 0..40 {
            g.step(DT, Vec2::ZERO, false, None, None, false);
        }
        assert!(g.film_force_attack("stomp", None));
        g.step(DT, Vec2::ZERO, false, None, None, false);
        assert_eq!(windups(&g).collect::<Vec<_>>(), ["stomp"], "{distance} m");
        let boss = g.enemies.iter().find(|e| e.id == id).unwrap();
        let mark = g.fx.iter().find(|f| f.kind == 7).unwrap();
        assert_eq!((mark.to, mark.radius, boss.act), (boss.pos, STOMP_RADIUS, 2));
    }
}

#[test]
fn the_phone_keeps_slam_and_row_and_the_old_burst_until_the_stomp_is_approved() {
    // Only film builds have all four blows for now.
    assert_eq!(FOUR_BLOWS, cfg!(feature = "film"));
    assert_eq!(Game::new(7).four_blows(), FOUR_BLOWS);
    let (mut g, id) = duel(3.);
    g.film_four_blows(false);
    let (mut seen, mut landed) = (Vec::new(), 0);
    for _ in 0..60 * 14 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        let boss = g.enemies.iter().find(|e| e.id == id).unwrap();
        // One clip for both blows, and nothing rises from the ground.
        assert!(matches!(boss.act, 0 | 1 | 3));
        assert!(g.fx.iter().all(|f| f.kind != 16 && f.kind != 17));
        assert!(g.cues.iter().all(|c| c.name != "eruption_start"));
        landed += g.fx.iter().filter(|f| f.kind == 8 && f.age == 0.).count();
        seen.extend(windups(&g));
    }
    assert!(seen.len() >= 6 && landed >= 10, "{seen:?} {landed}");
    for (n, attack) in seen.iter().enumerate() {
        assert_eq!(*attack, if n % 2 == 0 { "slam" } else { "row" });
    }
}
