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
    g.script.throws = true;
    let mut seen: Vec<(&str, usize)> = Vec::new();
    let mut played = Vec::new();
    for _ in 0..60 * 16 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        for attack in windups(&g) {
            let marks = g.cues.iter().filter(|c| c.name == "warning_start").count();
            let fresh = g.fx.iter().filter(|f| f.kind == 7 && f.age < 0.02).count();
            assert_eq!(marks, fresh);
            seen.push((attack, marks));
        }
        // The clip and its middle picture on the tick of the blow. A throw's
        // stones land later: its arm is still on the throw.
        let boss = g.enemies.iter().find(|e| e.id == id).unwrap();
        for c in g.cues.iter().filter(|c| c.name == "boss_impact") {
            if played.last() != Some(&(c.attack, boss.act)) {
                played.push((c.attack, boss.act));
            }
        }
    }
    // A foot and a throw by turns, then the row; every foot is the stomp clip.
    assert_eq!(seen[..5], [("slam", 1), ("volley", 5), ("stomp", 1), ("row", 3), ("slam", 1)]);
    for (attack, clip) in played {
        let throws = attack == "volley";
        assert!(if throws { clip != 2 } else { clip == 2 }, "{attack} on clip {clip}");
    }
}

#[test]
fn the_stomp_is_centred_on_the_foot_and_erupts_as_the_foot_lands() {
    let (mut g, id) = duel(3.);
    let (mut warned, mut landed, mut before) = (None, None, 0.);
    let mut marked = Vec2::ZERO;
    for _ in 0..60 * 9 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        let boss = g.enemies.iter().find(|e| e.id == id).unwrap();
        for cue in &g.cues {
            if cue.name == "boss_windup" && cue.attack == "stomp" {
                let mark = g.fx.iter().find(|f| f.kind == 7).unwrap();
                assert_eq!((mark.radius, mark.life), (STOMP_RADIUS, STOMP_WARN));
                assert_eq!((cue.at, cue.id), (mark.to, id));
                marked = mark.to;
                warned = Some(g.t);
            }
            if cue.name == "stomp_foot_down" {
                // The foot comes down on the clip's middle frame on this
                // very tick, not before, and the eruption is born with it.
                assert!(before < 0.5 && on_the_blow(boss));
                // On the very ground the warning showed since it began.
                assert!(foot_down(boss).distance(marked) < 0.02, "{} {marked}", foot_down(boss));
                assert!(g.fx.iter().any(|f| f.kind == 16 && f.from == foot_down(boss)));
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
    g.script.throws = true;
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
                // A guardian's blow leaves from its foot, wherever the body is.
                let at = if guardian { foot_down(e) } else { e.pos };
                e.striking() && (e.kind >= 3) == guardian && at.distance(f.from) < if guardian { 1e-3 } else { 1. }
            };
            // A thrown stone lands after the hand has let go.
            if attack != Attack::Volley {
                let on_frame = g.enemies.iter().any(|e| owner(e) && if guardian { on_the_blow(e) } else { e.phase == 0.5 });
                assert!(on_frame, "{attack:?} of a {}", if guardian { "guardian" } else { "lesser enemy" });
            }
        }
    }
    assert!(blows.iter().all(|&n| n > 0) && lesser > 3, "{blows:?} {lesser}");
}

#[test]
fn a_far_mage_is_slammed_instead_of_stomped_and_the_ward_takes_every_blow() {
    let (mut g, _) = duel(8.5);
    g.script.throws = true;
    g.step(DT, Vec2::ZERO, false, Some(0), None, false);
    let mut names = Vec::new();
    let mut held = 0;
    for _ in 0..60 * 12 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        names.extend(windups(&g));
        held += g.cues.iter().filter(|c| c.name == "ward_hit").count();
    }
    // It walks up to her first, so by itself it always has her in reach.
    assert_eq!(names[..4], ["slam", "volley", "stomp", "row"]);
    assert!(held >= 4 && g.hp == g.max);
    // One she could not be reached by is a slam at her instead.
    let e = &mut g.enemies[0];
    e.attacks = 2;
    assert_eq!(choose(e, &g.script), Attack::Stomp);
    // It may not begin with her out of reach, however well it shows.
    let all = view::View::default();
    let out = (e.pos + vec2(0., STOMP_RADIUS), Vec2::ZERO);
    let mut waited = 0.;
    while choose(e, &g.script) == Attack::Stomp {
        assert!(!e.may_begin(&all, &g.script, Attack::Stomp, out, DT));
        waited += DT;
    }
    assert!((waited - SEARCH).abs() < 0.05, "{waited}");
    // Then it strikes otherwise, and the stomp is still to come.
    let other = choose(e, &g.script);
    assert!(e.may_begin(&all, &g.script, other, out, DT));
    e.attacks += 1;
    assert_eq!(choose(e, &g.script), Attack::Stomp);
}

#[test]
fn a_volley_is_let_go_before_its_stones_land_one_after_another() {
    let (mut g, id) = duel(8.5);
    g.script.throws = true;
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
    for (blow, cue) in fatal.into_iter().filter(|f| THROW || f.0 != "volley") {
        let (mut g, id) = duel(3.);
        g.film_attacks(&["stomp", "row", "nonsense", "slam"]);
        assert!(!g.film_force_attack("slam", None), "nobody is awake yet");
        g.step(DT, Vec2::ZERO, false, Some(0), None, false);
        let mut names = Vec::new();
        let mut landed = None;
        for tick in 0..60 * 12 {
            if tick == 60 * 7 {
                assert!(g.film_force_attack(blow, None));
                assert!(!g.film_force_attack("nonsense", None));
                g.doom = true;
            }
            g.step(DT, Vec2::ZERO, false, None, None, false);
            names.extend(windups(&g));
            if let Some(c) = g.cues.iter().find(|c| c.name == cue && c.id == id) {
                landed = Some((g.t, foot_down(&g.enemies[0]), c.attack));
            }
            if g.hp <= 0. {
                // The ward was up, broke on that blow, and is seen to.
                // A foot's ice takes as long as its way to her; a stone none.
                let (t, foot, by) = landed.unwrap();
                let way = if blow == "volley" { 0. } else { foot.distance(g.pos) / SURGE };
                assert_eq!(by, blow);
                assert!((g.t - t - way).abs() < 0.12, "{blow}: {} for {way}", g.t - t);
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
        // Forced: it starts on the very next step, where its foot will land.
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
        let (to, id) = (mark.to, boss.id);
        assert!(mark.radius == STOMP_RADIUS && boss.step.on());
        for _ in 0..60 {
            g.step(DT, Vec2::ZERO, false, None, None, false);
            if g.cues.iter().any(|c| c.name == "stomp_foot_down") {
                break;
            }
        }
        let boss = g.enemies.iter().find(|e| e.id == id).unwrap();
        assert!(on_the_blow(boss));
        assert!(foot_down(boss).distance(to) < 0.02, "{distance} m");
    }
}

#[test]
fn the_phone_has_the_four_blows_and_a_film_can_order_the_old_two() {
    // With or without the film feature.
    const { assert!(FOUR_BLOWS) };
    assert!(Game::new(7).four_blows());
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

// How a run treats its guardians: seconds in view, seconds under fire, and
// how many stomps and throws each finished. The player hunts them with all
// six spells as fast as the cooldowns allow.
fn lifetimes(seed: u64) -> Vec<(usize, f32, f32, u32, u32)> {
    let mut g = Game::new(seed);
    // With the rule of the picture: PICTURE=wide or upright.
    g.hidden_ground.picture = match std::env::var("PICTURE").as_deref() {
        Ok("wide") => Some(WIDE),
        Ok("upright") => Some(UP),
        _ => None,
    };
    let mut seen = std::collections::BTreeMap::new();
    // Without her ward, on request.
    let bare = std::env::var("BARE").is_ok();
    // What she lost in each fight, never healed in it.
    let mut lost = std::collections::BTreeMap::new();
    let (mut previous, mut stuck, mut jog, mut side) = (g.pos, 0, 0, Vec2::X);
    let mut out = Vec::new();
    for _ in 0..60 * 240 {
        let nearest = |all: bool| {
            g.enemies
                .iter()
                .filter(|e| e.hp > 0. && (all || e.kind >= 3))
                .map(|e| e.pos)
                .min_by(|a, b| a.distance_squared(g.pos).total_cmp(&b.distance_squared(g.pos)))
        };
        let Some(goal) = nearest(false) else { break };
        let near = nearest(true).map_or(99., |p| p.distance(g.pos));
        let wish = (goal - g.pos).normalize_or_zero();
        let mut mv = if near < 7.5 { Vec2::ZERO } else { wish };
        if jog > 0 {
            mv = side;
            jog -= 1;
        }
        let cast = (near < 11.)
            .then(|| {
                [0, 4, 2, 1, 5, 3]
                    .into_iter()
                    .find(|&s| g.cd[s] < 0.001 && (s != 0 || !bare) && (![1, 5].contains(&s) || near < 5.))
            })
            .flatten();
        g.step(DT, mv, true, cast, None, false);
        // The question is the guardians' lives, not hers.
        for id in seen.keys() {
            *lost.entry(*id).or_insert(0f32) += g.max - g.hp;
        }
        g.hp = g.max;
        stuck = if mv != Vec2::ZERO && previous.distance(g.pos) < 0.02 { stuck + 1 } else { 0 };
        if stuck == 6 {
            (side, jog, stuck) = (vec2(wish.y, -wish.x), 16, 0);
        }
        previous = g.pos;
        for e in g.enemies.iter().filter(|e| e.kind >= 3) {
            // In view on a 16:9 phone at the game's own zoom.
            let off = e.pos - g.pos;
            let inside = off.x.abs() < 7. && off.y.abs() < 5.;
            if inside && e.hp > 0. {
                seen.entry(e.id).or_insert((e.kind, g.t, None, 0, 0, 0u32, 0u32));
            }
            if let Some(s) = seen.get_mut(&e.id) {
                if e.hp < e.max && s.2.is_none() {
                    s.2 = Some(g.t);
                }
            }
        }
        for c in &g.cues {
            if let Some(s) = seen.get_mut(&c.id) {
                if c.name == "boss_windup" { s.5 += 1; }
                if c.name == "stomp_foot_down" { s.6 += 1; }
                match (c.name, c.attack) {
                    ("boss_impact", "volley") => s.4 += 1,
                    ("boss_impact", "row") => s.3 += 2,
                    ("boss_impact", _) => s.3 += 6,
                    _ => {}
                }
            }
        }
        let dead: Vec<usize> = seen
            .keys()
            .copied()
            .filter(|id| !g.enemies.iter().any(|e| e.id == *id && e.hp > 0.))
            .collect();
        for id in dead {
            let (kind, from, hurt, blows, stones, begun, stomps) = seen.remove(&id).unwrap();
            let _ = blows;
            if std::env::var("A59_EACH").is_ok() { eprintln!("LIFE each {kind} {:.1}s begun {begun} stomps {} throws {}", g.t - from, stomps, stones / 5); }
            out.push((kind, g.t - from, g.t - hurt.unwrap_or(from), stomps, stones / 5));
            eprintln!("LEFT {kind} {:.0}", (g.max - lost.get(&id).copied().unwrap_or(0.)).max(0.));
        }
        if g.result != 0 {
            break;
        }
    }
    out
}

#[test]
#[ignore = "a report, not a check: how long guardians live"]
fn report_guardian_lifetimes() {
    let mut rows: Vec<(usize, f32, f32, u32, u32)> = (1..=40).flat_map(lifetimes).collect();
    rows.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
    for kind in [3, 4] {
        let of: Vec<_> = rows.iter().filter(|r| r.0 == kind).collect();
        let mid = |f: fn(&&&(usize, f32, f32, u32, u32)) -> f32| {
            let mut v: Vec<f32> = of.iter().map(|r| f(&r)).collect();
            v.sort_by(f32::total_cmp);
            (v[0], v[v.len() / 2], v[v.len() - 1])
        };
        let share = |f: fn(&(usize, f32, f32, u32, u32)) -> bool| {
            of.iter().filter(|r| f(r)).count() * 100 / of.len()
        };
        eprintln!(
            "LIFE kind {kind}: {} fights, in view {:.1?} s, under fire {:.1?} s (least, middle, most); finished a stomp {}%, a throw {}%, both {}%",
            of.len(),
            mid(|r| r.1),
            mid(|r| r.2),
            share(|r| r.3 > 0),
            share(|r| r.4 > 0),
            share(|r| r.3 > 0 && r.4 > 0),
        );
    }
}

#[test]
#[ignore = "a report, not a check: guardians cut off by the screen's edge"]
fn report_guardians_off_screen() {
    let (mut all, mut cut) = (0, 0);
    for seed in 1..=20 {
        let mut g = Game::new(seed);
        for _ in 0..60 * 120 {
            let Some(goal) = g
                .enemies
                .iter()
                .filter(|e| e.kind >= 3 && e.hp > 0.)
                .map(|e| e.pos)
                .min_by(|a, b| a.distance_squared(g.pos).total_cmp(&b.distance_squared(g.pos)))
            else {
                break;
            };
            let near = goal.distance(g.pos);
            let way = (goal - g.pos).normalize_or_zero();
            g.step(DT, if near > 7.5 { way } else { Vec2::ZERO }, true, None, None, false);
            g.hp = g.max;
            for e in g.enemies.iter().filter(|e| e.kind >= 3 && e.hp > 0. && e.windup > 0.) {
                // The default zoom on a 1920x1080 screen, in metres.
                let (x, up) = (e.pos.x - g.pos.x, (e.pos.y - g.pos.y) * 0.788);
                all += 1;
                cut += usize::from(
                    x.abs() > 6.1 || up + e.height() * 0.616 > 5.56 || up < -2.38,
                );
            }
        }
    }
    eprintln!("LIFE guardians winding up: {all} ticks, partly off screen {}%", cut * 100 / all.max(1));
}

/// What a player sees of every blow a guardian begins, and how long it was
// The two pictures of ui/covered_tests.rs, in metres from her feet.
const WIDE: (Vec2, Vec2) = (vec2(-7.06, -5.56), vec2(7.06, 2.38));
const UP: (Vec2, Vec2) = (vec2(-3.97, -6.77), vec2(3.97, 7.35));

/// kept from one, on a wide and an upright 1080p screen.
#[test]
#[ignore = "a report, not a check: blows begun in the picture"]
fn report_blows_in_the_picture() {
    // In metres from her feet, as lib.rs sets them there.
    let screen = |a: Vec2, b: Vec2| Some((a, b));
    for (name, picture) in [
        ("wide", screen(WIDE.0, WIDE.1)),
        ("upright", screen(UP.0, UP.1)),
    ] {
        for (free, roam) in [(true, 1), (false, 1), (false, 0), (false, 2), (true, 2)] {
            for kind in [3, 4] {
                let (mut blows, mut whole, mut least, mut longest, mut waits) = (0, 0, 1f32, 0f32, 0f32);
                let (mut landed, mut good, mut worst, mut missed) = (0, 0, 1f32, 0f32);
                for seed in 1..=20u64 {
                    let mut g = Game::new(seed);
                    g.hidden_ground.picture = if free { None } else { picture };
                    let Some(e) = g.enemies.iter().find(|e| e.kind == kind) else { continue };
                    let (id, home) = (e.id, e.pos);
                    let turn = seed as f32 * 0.7;
                    g.pos = home + Vec2::from_angle(turn) * 8.;
                    let (mut was, mut kept) = (0, 0f32);
                    for tick in 0..60 * 40 {
                        let t = tick as f32 / 60.;
                        let e = g.enemies.iter().find(|e| e.id == id).unwrap();
                        let to = e.pos - g.pos;
                        // Standing, or walking round it in turns of three seconds.
                        let way = if to.length() > 7.5 {
                            to.normalize_or_zero()
                        } else if roam == 2 {
                            // Running past it and back, three seconds each way.
                            Vec2::from_angle(turn) * if (t % 6.) < 3. { 1. } else { -1. }
                        } else if roam == 1 && (t % 6.) < 3. {
                            to.normalize_or_zero().perp() * if (t % 12.) < 6. { 0.7 } else { -0.7 }
                        } else {
                            Vec2::ZERO
                        };
                        g.step(DT, way, false, None, None, false);
                        g.hp = g.max;
                        let (view, hero) = (view::View { picture, ..Default::default() }, g.pos);
                        let foot = g.cues.iter().any(|c| c.id == id && c.name == "stomp_foot_down");
                        g.cues.clear();
                        let e = g.enemies.iter().find(|e| e.id == id).unwrap();
                        if e.attacks != was {
                            was = e.attacks;
                            let part = view.part(e.pos - hero, DRAWN[kind - 3][gesture::facing(e.dir)].map(|r| r * e.height()));
                            blows += 1;
                            whole += usize::from(part >= 0.99);
                            least = least.min(part);
                            waits += kept;
                        }
                        for f in g.fx.iter().filter(|f| f.kind == 16 && f.age == 0. && Attack::of(f) == Attack::Stomp) {
                            missed = missed.max(f.from.distance(f.to));
                        }
                        if foot {
                            let part = view.part(e.pos - hero, DRAWN[kind - 3][gesture::facing(e.dir)].map(|r| r * e.height()));
                            landed += 1;
                            good += usize::from(part >= 0.99);
                            worst = worst.min(part);
                        }
                        kept = e.kept;
                        longest = longest.max(kept);
                    }
                }
                eprintln!("LIFE {name} {} {} kind {kind}: {blows} begun, {whole} whole, least {:.0}%; {landed} stomps landed, {good} whole, least {:.0}%; wait mean {:.2} longest {longest:.2} s; foot at most {missed:.2} m off its mark",
                    ["standing", "circling", "running"][roam], if free { "NO RULE" } else { "rule" }, least * 100., worst * 100., waits / blows.max(1) as f32);
            }
        }
    }
}

// A guardian of this kind about to stomp, alone, with her `off` from it.
fn stomper(kind: usize, off: Vec2) -> Game {
    Game::guardian_for_test(&Default::default(), kind, off)
}

#[test]
fn a_stomping_foot_lands_on_its_mark_whoever_runs_into_the_guardian() {
    for kind in [3, 4] {
        for n in 0..16 {
            for (sprint, from) in [(true, 6.), (true, 4.5), (false, 4.)] {
                let mut g = stomper(kind, Vec2::from_angle(n as f32 * TAU / 16.) * from);
                let (mut mark, mut landed, mut turned) = (None, 0, None);
                for _ in 0..60 * 8 {
                    let to = (g.enemies[0].pos - g.pos).normalize_or_zero();
                    // She waits for the warning, then runs straight at it.
                    let way = if g.enemies[0].step.on() { to } else { Vec2::ZERO };
                    let was = g.pos;
                    g.step(DT, way, sprint, None, None, false);
                    g.hp = g.max;
                    assert!(g.pos.distance(was) < 0.24, "she jumped {}", g.pos.distance(was));
                    let e = &g.enemies[0];
                    assert!(e.pos.distance(g.pos) > e.stand_off() - 0.2, "in it: {}", e.pos.distance(g.pos));
                    if e.step.on() && turned.is_none() {
                        turned = Some(e.step.way);
                    }
                    if let Some(way) = turned.filter(|_| e.step.on()) {
                        assert_eq!(way, e.step.way, "turned");
                    }
                    if !e.step.on() {
                        turned = None;
                    }
                    if let Some(f) = g.fx.iter().find(|f| f.kind == 7) {
                        mark = Some(f.to);
                    }
                    if g.cues.iter().any(|c| c.name == "stomp_foot_down") {
                        let off = foot_down(e).distance(mark.unwrap());
                        assert!(off < 0.03, "kind {kind} from side {n}: {off} m off");
                        landed += 1;
                    }
                }
                assert!(landed >= 2, "kind {kind} side {n}: {landed}");
            }
        }
    }
}

#[test]
fn she_is_never_caught_on_a_stomping_guardian_and_rolls_out() {
    for kind in [3, 4] {
        for n in 0..16 {
            let side = Vec2::from_angle(n as f32 * TAU / 16.);
            // Running past it, half a metre beside its middle, she gets round.
            let mut g = stomper(kind, side * 4.);
            while !g.enemies[0].step.on() {
                g.step(DT, Vec2::ZERO, false, None, None, false);
                g.hp = g.max;
            }
            let start = g.pos;
            let way = (g.enemies[0].pos + side.perp() * 0.5 - start).normalize();
            for _ in 0..60 * 3 {
                g.step(DT, way, true, None, None, false);
                g.hp = g.max;
            }
            let gone = (g.pos - start).dot(way);
            assert!(gone > 7., "kind {kind} side {n}: only {gone} m in 3 s");
            // Held against it, she turns away and is off at her full pace, or
            // rolls out faster still.
            for (roll, least) in [(false, 2.4), (true, 5.)] {
            let mut g = stomper(kind, side * 4.);
            while g.enemies[0].step.gone < 0.6 {
                let to = (g.enemies[0].pos - g.pos).normalize_or_zero();
                g.step(DT, if g.enemies[0].step.on() { to } else { Vec2::ZERO }, true, None, None, false);
                g.hp = g.max;
            }
            let out = (g.pos - g.enemies[0].pos).normalize();
            let from = g.pos;
            for i in 0..30 {
                g.step(DT, out, true, None, None, roll && i == 0);
            }
            let far = (g.pos - from).dot(out);
            assert!(far > least, "kind {kind} side {n} roll {roll}: {far}");
            }
        }
    }
}

#[test]
fn no_guardian_throws_until_the_new_throw_is_approved() {
    let (mut g, _) = duel(3.);
    let mut names = Vec::new();
    for _ in 0..60 * 14 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        g.hp = g.max;
        names.extend(windups(&g));
    }
    if !THROW {
        // A stomp first and every second time, between the slam and the row.
        assert_eq!(names[..5], ["stomp", "slam", "stomp", "row", "stomp"]);
        assert!(!names.contains(&"volley"));
        // Nor may a film ask for one.
        #[cfg(feature = "film")]
        {
            g.film_attacks(&["volley"]);
            assert!(g.script.order.is_empty());
            assert!(!g.film_force_attack("volley", None));
        }
    }
}

#[test]
fn the_first_guardian_waits_for_the_first_horde_but_wakes_when_she_comes_or_hits_it() {
    // The horde lives and is in the fight; she stands `far` from the guardian.
    let near = |far: f32, hit: bool| {
        // Not every valley has a guardian behind its first horde.
        let first = |g: &Game| g.enemies.iter().any(|e| e.kind == 3 && e.camp == 0);
        let mut g = (0..40).map(Game::new).find(first).unwrap();
        let boss = g.enemies.iter().find(|e| e.kind == 3 && e.camp == 0).unwrap();
        let (id, at) = (boss.id, boss.pos);
        g.enemies.retain(|e| e.id == id || e.camp == FINAL + 1);
        g.pos = ground(at - Vec2::Y * far);
        let spot = g.pos;
        for e in g.enemies.iter_mut().filter(|e| e.id != id) {
            e.pos = ground(spot - Vec2::Y * 6.);
        }
        if hit {
            g.hit(id, 10., Element::Shock);
        }
        let mut blows = 0;
        for _ in 0..60 * 6 {
            g.pos = spot;
            g.step(DT, Vec2::ZERO, false, None, None, false);
            g.hp = g.max;
            assert!(g.enemies.iter().any(|e| e.camp == FINAL + 1 && e.hp > 0.));
            blows += g.cues.iter().filter(|c| c.name == "stomp_foot_down" || c.name == "boss_impact").count();
        }
        (g.enemies.iter().find(|e| e.id == id).unwrap().awake, blows)
    };
    assert!(!near(10., false).0, "it joins the first horde's fight");
    let (awake, blows) = near(NOTICE - 0.5, false);
    assert!(awake && blows > 0, "a statue: {blows}");
    let (awake, blows) = near(10., true);
    assert!(awake && blows > 0, "hit and asleep: {blows}");
}

#[test]
fn a_roll_beside_a_rock_still_saves_her_from_the_ice() {
    let mut rocks = Vec::new();
    for y in 0..380 {
        for x in -20..=20 {
            let inside = vec2(x as f32 * 0.4, y as f32 * 0.5);
            let edge = ground(crate::land::clear_rocks(inside));
            if edge.distance(inside) > 0.25 && crate::land::clear_rocks(edge).distance(edge) < 0.01 {
                rocks.push((inside, edge));
            }
        }
    }
    let mut tried = 0;
    for &(rock, edge) in rocks.iter().step_by((rocks.len() / 24).max(1)) {
        // The rock at her back, the guardian before her.
        let out = (edge - rock).normalize();
        for turn in [TAU / 2., TAU / 4., 0.] {
            let mut g = Game::new(7);
            g.enemies.retain(|e| e.kind == 3);
            g.enemies.truncate(1);
            g.enemies[0].pos = ground(edge + out * 3.6);
            g.pos = edge;
            g.script.order = vec![Attack::Stomp];
            let way = Vec2::from_angle(turn).rotate(out);
            let (mut foot, mut rolled) = (None, false);
            for _ in 0..60 * 8 {
                let due = foot.is_some_and(|(at, t): (Vec2, f32)| (0.0..0.12).contains(&(g.pos.distance(at) / SURGE - (g.t - t))));
                let roll = due && !rolled;
                rolled |= roll;
                let before = g.hp;
                g.step(DT, if rolled { way } else { Vec2::ZERO }, true, None, None, roll);
                if let Some(c) = g.cues.iter().find(|c| c.name == "stomp_foot_down") {
                    foot.get_or_insert((c.at, g.t));
                }
                if rolled {
                    assert_eq!(g.hp, before, "struck beside the rock at {rock}, turn {turn}");
                } else {
                    g.hp = g.max;
                }
                assert!(crate::land::clear_rocks(g.pos).distance(g.pos) < 0.05 || !rolled, "in the rock at {rock}");
                if foot.is_some_and(|(_, t)| g.t - t > 0.8) {
                    break;
                }
            }
            tried += usize::from(rolled);
        }
    }
    assert!(tried > 45, "{tried} rolls beside {} rocks", rocks.len());
}

