//! Tests that nothing out of sight strikes, on real screens.
use super::*;

const DT: f32 = 1. / 60.;
const SCREENS: [(f32, f32); 6] =
    [(1920., 1080.), (1080., 1920.), (2424., 1080.), (1080., 2424.), (2048., 1536.), (720., 1280.)];

fn view(w: f32, h: f32, zoom: f32) -> View {
    hidden_ground(&Layout::new(w, h), zoom, true)
}

#[test]
fn no_blow_starts_out_of_sight_and_all_come_into_view() {
    let mut bad = Vec::new();
    for (w, h) in SCREENS {
        for zoom in [Pad::FAR, Pad::ZOOM, Pad::NEAR] {
            for (shooters, off) in [(false, -6.), (true, -6.), (true, 9.)] {
                let mut g = Game::pack_for_test(&view(w, h, zoom), vec2(0., off), shooters);
                let mut out = 0;
                let note = format!("{w}x{h} zoom {zoom} shooters {shooters} from {off}");
                for i in 0..60 * 25 {
                    let old = g.seen_for_test(-0.02);
                    g.step(DT, Vec2::ZERO, false, None, None, false);
                    g.hp = g.max;
                    let new = g.seen_for_test(-0.05);
                    for (a, b) in old.iter().zip(&new) {
                        assert!(b.0 == a.0 || a.2, "{note}: a blow from {}", a.1);
                        out += usize::from(i > 60 * 8 && !b.2);
                    }
                }
                let all = g.seen_for_test(0.);
                let struck = all.iter().filter(|e| e.0 >= 1).count();
                println!("SIGHT {note}: {struck} of 5 struck, {} blows, {out} of 5100 out of view", all.iter().map(|e| e.0).sum::<u32>());
                // Zoomed right in there is no room beside her for all five.
                let near = zoom == Pad::NEAR;
                let fair = struck >= if near { 2 } else { 5 } && out < 60 * if near { 70 } else { 17 };
                if !fair {
                    bad.push(format!("{note}: {struck} of 5 struck, {out} of 5100 out of view"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_shooter_out_of_sight_walks_until_it_shows() {
    let mut g = Game::pack_for_test(&view(2424., 1080., Pad::ZOOM), vec2(3.2, -8.), true);
    g.enemies.truncate(1);
    let mut stood = 0;
    for _ in 0..60 * 12 {
        g.step(DT, Vec2::ZERO, false, None, None, false);
        if g.seen_for_test(0.)[0].2 {
            break;
        }
        stood += usize::from(g.enemies[0].act != 1);
    }
    assert!(g.seen_for_test(0.)[0].2, "still at {}", g.seen_for_test(0.)[0].1);
    assert!(stood < 30, "stood idle for {stood} ticks");
}

#[test]
fn the_pickup_notice_keeps_its_place_while_it_shows() {
    // It opens below when an item lies under it, and stays there.
    assert_eq!(notice_place(None, true, true), Some(true));
    assert_eq!(notice_place(Some(true), true, false), Some(true));
    assert_eq!(notice_place(Some(false), true, true), Some(false));
    // The next one chooses again.
    assert_eq!(notice_place(Some(true), false, true), None);
}

/// The hordes of the valley round a mage who stands, on real screens: they keep
/// apart and out of her shield, those at the back do not stand like statues,
/// and they do not stay where the player cannot see them.
#[test]
fn a_horde_moves_keeps_apart_and_shows() {
    for (w, h) in SCREENS {
        for (n, count) in [(0, 24), (4, 40)] {
            let mut g = Game::horde_for_test(&view(w, h, Pad::ZOOM), n);
            let start = g.enemies.len();
            assert_eq!(start, count);
            let mut rest = vec![(Vec2::ZERO, 0f32, 0); count];
            let (mut pair, mut near, mut still, mut out, mut all, mut close) = (9f32, 9f32, 0f32, 0, 0, 0);
            for i in 0..60 * 30 {
                g.step(DT, Vec2::ZERO, false, None, None, false);
                g.hp = g.max;
                if i < 60 * 10 {
                    continue;
                }
                let now = g.seen_for_test(-0.05);
                for (j, e) in now.iter().enumerate() {
                    near = near.min(e.1.length());
                    for o in &now[..j] {
                        let d = o.1.distance(e.1);
                        pair = pair.min(d);
                        close += usize::from(d < 1.);
                    }
                    if rest[j].0.distance(e.1) > 0.15 || rest[j].2 != e.0 {
                        rest[j] = (e.1, 0., e.0);
                    }
                    rest[j].1 += DT;
                    if e.2 {
                        still = still.max(rest[j].1);
                    }
                    all += 1;
                    out += usize::from(!e.2);
                }
            }
            let blows = g.seen_for_test(0.).iter().map(|e| e.0).sum::<u32>();
            let hidden = 100. * out as f32 / all as f32;
            let close = 100. * close as f32 / all as f32;
            let note = format!("{w}x{h} {count}: pair {pair:.2} m, closer than 1 m {close:.2}%, her {near:.2} m, stillest {still:.1} s, out of view {hidden:.0}%, {blows} blows");
            println!("CROWD {note}");
            assert!(pair > 0.7 && close < 0.5 && near > 1.94 && still < 4. && blows > if n == 0 { 18 } else { 25 }, "{note}");
        }
    }
}

/// Nobody the player sees stands like a statue, in a horde or in a small camp,
/// and in none of these hordes do two walk into each other.
#[test]
fn nobody_in_view_stands_longer_than_four_seconds() {
    let (mut longest, mut closest) = (0f32, 9f32);
    let mut bad = Vec::new();
    for (w, h) in SCREENS {
        let view = view(w, h, Pad::ZOOM);
        let mut games = vec![("pack".to_string(), Game::pack_for_test(&view, vec2(0., 6.), false))];
        games.push(("pack that shoots".into(), Game::pack_for_test(&view, vec2(0., 6.), true)));
        for seed in 0..24 {
            games.push((format!("24, seed {seed}"), Game::horde_of_seed(&view, 0, seed)));
            games.push((format!("40, seed {seed}"), Game::horde_of_seed(&view, 4, seed)));
        }
        for (name, mut g) in games {
            // Where each last stood, for how long, and its blows so far.
            let mut rest: Vec<_> = g.seen_for_test(0.).iter().map(|e| (e.1, 0f32, e.0)).collect();
            let mut most = 0f32;
            for i in 0..60 * 30 {
                g.step(DT, Vec2::ZERO, false, None, None, false);
                g.hp = g.max;
                let now = g.seen_for_test(0.);
                for (j, e) in now.iter().enumerate().filter(|_| i > 60 * 10) {
                    closest = now[..j].iter().fold(closest, |c, o| c.min(o.1.distance(e.1)));
                }
                for (r, e) in rest.iter_mut().zip(now) {
                    if r.0.distance(e.1) > 0.15 || r.2 != e.0 || !e.2 || i < 60 * 4 {
                        *r = (e.1, 0., e.0);
                    }
                    r.1 += DT;
                    most = most.max(r.1);
                }
            }
            if most > 4. {
                bad.push(format!("{w}x{h} {name}: {most:.1} s"));
            }
            longest = longest.max(most);
        }
    }
    println!("STILL longest {longest:.1} s, closest pair {closest:.2} m");
    assert!(closest > 0.9, "{closest}");
    assert!(bad.is_empty(), "{bad:#?}");
}

/// How evenly a waiting horde stands. In a grid everybody's nearest neighbour is
/// equally far, and the fourth hardly further than the first.
#[test]
fn a_waiting_horde_is_a_mob_and_no_grid() {
    let mut bad = Vec::new();
    for (w, h) in [(2424., 1080.), (1080., 2424.)] {
        for (n, count) in [(0, 24), (4, 40)] {
            let (mut spread, mut ratio, mut open, mut samples) = (0f32, 0f32, 0f32, 0f32);
            // Several hordes, not the luck of one.
            for seed in 0..24 {
                let mut g = Game::horde_of_seed(&view(w, h, Pad::ZOOM), n, seed);
                for i in 0..60 * 30 {
                    g.step(DT, Vec2::ZERO, false, None, None, false);
                    g.hp = g.max;
                    if i < 60 * 5 || i % 30 != 0 {
                        continue;
                    }
                    let at: Vec<Vec2> = g.seen_for_test(0.).iter().map(|e| e.1).collect();
                    let mut near = [Vec::new(), Vec::new()];
                    for a in &at {
                        let mut d: Vec<f32> = at.iter().map(|b| b.distance(*a)).collect();
                        d.sort_by(f32::total_cmp);
                        near[0].push(d[1]);
                        near[1].push(d[4]);
                    }
                    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
                    let var = |v: &[f32]| (v.iter().map(|x| (x - mean(v)).powi(2)).sum::<f32>() / v.len() as f32).sqrt() / mean(v);
                    spread += var(&near[0]);
                    ratio += mean(&near[1]) / mean(&near[0]);
                    // The widest gap between two bearings of the inner twelve.
                    let mut inner = at.clone();
                    inner.sort_by(|a, b| a.length().total_cmp(&b.length()));
                    let mut turn: Vec<f32> = inner[..12].iter().map(|a| a.to_angle()).collect();
                    turn.sort_by(f32::total_cmp);
                    turn.push(turn[0] + std::f32::consts::TAU);
                    open += turn.windows(2).map(|t| t[1] - t[0]).fold(0., f32::max).to_degrees();
                    samples += 1.;
                }
            }
            println!("EVEN {w}x{h} {count}: nearest spread {:.1}%, fourth/first {:.2}, widest opening {:.0} degrees", 100. * spread / samples, ratio / samples, open / samples);
            if spread <= 0.15 * samples || open <= 60. * samples {
                bad.push(format!("{w}x{h} {count}"));
            }
        }
    }
    assert!(bad.is_empty(), "stands like a grid: {bad:?}");
}

#[test]
#[ignore = "a measurement: how long each spell alone takes for a horde"]
fn how_fast_a_horde_goes_down() {
    for (n, count) in [(0, 24), (4, 40)] {
        for (slot, name) in [(1, "stormcrawl"), (2, "ember volley"), (3, "frost bolt"), (4, "slot 4"), (5, "slot 5")] {
            let (mut most, mut all, mut one, mut empty) = (Vec::new(), Vec::new(), 0, 0f32);
            for seed in 0..24 {
                let mut g = Game::horde_of_seed(&view(2424., 1080., Pad::ZOOM), n, seed);
                let (mut first, mut dark, mut done) = (None, 0f32, None);
                for i in 0..60 * 60 {
                    let go = i > 240 && g.cd[slot] < 0.001;
                    g.step(DT, Vec2::ZERO, false, go.then_some(slot), None, false);
                    g.hp = g.max;
                    let left = g.enemies.iter().filter(|e| e.hp > 0.).count();
                    let t = (i - 240) as f32 * DT;
                    let shows = g.enemies.iter().zip(&g.seen_for_test(0.)).any(|(e, s)| e.hp > 0. && s.2);
                    dark = if left > 0 && !shows && i > 240 { dark + DT } else { 0. };
                    empty = empty.max(dark);
                    if i == 240 + 60 { one += count - left; }
                    if first.is_none() && left * 5 <= count { first = Some(t); }
                    if left == 0 { done = Some(t); break; }
                }
                most.push(first.unwrap_or(56.));
                all.push(done.unwrap_or(56.));
            }
            let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
            println!("DOWN {count} {name}: in the first second {:.1}, four in five after {:.1} s, all after {:.1} s, longest empty {empty:.1} s", one as f32 / 24., mean(&most), mean(&all));
        }
    }
}

/// Both guardians from eight sides, on wide and upright screens, with her
/// standing still: all of the body shows from the first warning to the end of
/// every stomp, its bar too, and the foot comes down on its mark.
#[test]
fn a_whole_stomp_and_the_health_bar_stay_in_the_picture_from_every_side() {
    use crate::battle::bosses::{foot_down, Attack};
    for (w, h) in [(1920., 1080.), (2400., 1080.), (1080., 1920.), (1080., 2400.)] {
        let screen = Layout::new(w, h);
        let zoom = crate::pad::Pad::new().zoom;
        let view = hidden_ground(&screen, zoom, true);
        let ppm = screen.field(zoom).1 * screen.scale;
        let lo = view.picture.unwrap().0;
        for (kind, n) in [3, 4].into_iter().flat_map(|k| (0..8).map(move |n| (k, n))) {
            for from in [3.2, 4.5, 6.5] {
                let side = Vec2::from_angle(n as f32 * std::f32::consts::FRAC_PI_4);
                let mut g = Game::guardian_for_test(&view, kind, side * from);
                let (mut mark, mut landed, mut stomps) = (Vec2::ZERO, 0, true);
                for _ in 0..60 * 12 {
                    g.step(1. / 60., Vec2::ZERO, false, None, None, false);
                    g.hp = g.max;
                    if let Some(f) = g.fx.iter().find(|f| f.kind == 7) {
                        mark = f.to;
                        stomps = Attack::of(f) == Attack::Stomp;
                    }
                    let e = &g.enemies[0];
                    if let Some(part) = e.stomping_for_test(&view, g.pos) {
                        let least = if stomps { 0.995 } else { 0.9 };
                        assert!(part >= least, "{w}x{h} kind {kind} side {n} from {from}: {part}");
                        let feet = (crate::project(e.pos - g.pos).y - lo.y) * ppm;
                        let bar = crate::ui::guardian_bar(feet, e.height() * ppm, ppm);
                        assert!(bar >= ppm * 0.35 && bar < feet, "{w}x{h}: bar at {bar}");
                    }
                    if g.cues.iter().any(|c| c.name == "stomp_foot_down") {
                        let off = foot_down(e).distance(mark);
                        assert!(off < 0.03, "{w}x{h} kind {kind} side {n}: {off} m off");
                        landed += 1;
                    }
                }
                assert!(landed >= 2, "{w}x{h} kind {kind} side {n} from {from}: {landed} stomps");
            }
        }
    }
}

/// How the waiting looks: steps, rests, turning back and stepping together.
#[test]
#[ignore = "a measurement: how the waiting horde steps"]
fn how_the_waiting_ones_step() {
    for (name, n) in [("24", Some(0)), ("40", Some(4)), ("camp", None)] {
        let v = view(2424., 1080., Pad::ZOOM);
        let (mut walks, mut short, mut back, mut soon, mut time, mut moving, mut same, mut chance) = (0f32, 0f32, 0f32, 0f32, 0f32, 0f32, 0f32, 0f32);
        let (mut rests, mut lengths) = (Vec::new(), Vec::new());
        for seed in 0..8 {
            let mut g = match n { Some(n) => Game::horde_of_seed(&v, n, seed), None => Game::pack_for_test(&v, vec2(0., 6. + 0.3 * seed as f32), false) };
            for _ in 0..240 { g.step(DT, Vec2::ZERO, false, None, None, false); g.hp = g.max; }
            let k = g.enemies.len();
            // going, begun at, begun when, rested since, last way, when it last ended
            let mut s = vec![(false, Vec2::ZERO, 0f32, 0f32, Vec2::ZERO); k];
            let mut begun: Vec<(usize, f32, Vec2)> = Vec::new();
            for i in 0..60 * 30 {
                let t = i as f32 * DT;
                g.step(DT, Vec2::ZERO, false, None, None, false);
                g.hp = g.max;
                let shown = g.walks_for_test();
                for (j, e) in g.seen_for_test(0.).iter().enumerate() {
                    let fast = f32::from(u8::from(shown[j]));
                    if e.2 { time += DT; if fast > 0. { moving += DT; } }
                    if !s[j].0 && fast > 0. {
                        if e.2 { rests.push(t - s[j].3); begun.push((j, t, e.1)); walks += 1.; }
                        s[j] = (true, e.1, t, s[j].3, s[j].4);
                    } else if s[j].0 && fast == 0. {
                        let way = e.1 - s[j].1;
                        if e.2 {
                            lengths.push(way.length());
                            if way.length() < 0.5 { short += 1.; }
                            if way.dot(s[j].4) < -0.6 * way.length() * s[j].4.length() && s[j].4.length() > 0.2 { back += 1.; if s[j].2 - s[j].3 < 2. { soon += 1.; } }
                        }
                        s[j] = (false, e.1, t, t, way);
                    }
                }
            }
            for (a, x) in begun.iter().enumerate() {
                let near: Vec<_> = begun.iter().enumerate().filter(|(b, y)| *b != a && y.0 != x.0 && y.2.distance(x.2) < 2.2).collect();
                same += f32::from(u8::from(near.iter().any(|(_, y)| (y.1 - x.1).abs() < 0.1)));
                chance += f32::from(u8::from(near.iter().any(|(_, y)| (y.1 - x.1 - 3.).abs() < 0.1)));
            }
        }
        rests.sort_by(f32::total_cmp);
        lengths.sort_by(f32::total_cmp);
        let q = |v: &[f32], f: f32| v[((v.len() - 1) as f32 * f) as usize];
        println!("STEPS {name}: {:.1} walks a minute each, moving {:.0}% of the time, rest 10/50/90% {:.1} {:.1} {:.1} s, length 10/50/90% {:.2} {:.2} {:.2} m, under half a metre {:.0}%, straight back {:.0}% (within 2 s {:.0}%), starts with a neighbour {:.0}% (by chance {:.0}%)",
            60. * walks / time, 100. * moving / time, q(&rests, 0.1), q(&rests, 0.5), q(&rests, 0.9), q(&lengths, 0.1), q(&lengths, 0.5), q(&lengths, 0.9), 100. * short / walks, 100. * back / walks, 100. * soon / walks, 100. * same / walks, 100. * chance / walks);
    }
}
