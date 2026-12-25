//! What the controls hide. Drops land clear of them, a small pointer shows an
//! item that has slipped under one, and the boss arrow keeps off enemies.
use super::*;
use crate::battle::view::View;

/// A box on the screen, in logical units: top left, bottom right.
type Box2 = (Vec2, Vec2);

// The parts of the screen the controls take for good.
fn controls(ui: &Layout, wheel: bool) -> [Box2; 4] {
    let slots = if wheel { &ui.wheel } else { &ui.spells };
    let first = slots.iter().fold(vec2(ui.width, ui.height), |a, &p| a.min(p)) - 34.;
    let far = vec2(ui.width, ui.height);
    let map = ui.map + Layout::MAP_SIZE * 0.5;
    [
        (first, far),
        (vec2(0., ui.stick.y - 62.), vec2(ui.stick.x + 62., ui.height)),
        (vec2(ui.settings.x - 112., 0.), vec2(ui.width, ui.settings.y + 62.)),
        (Vec2::ZERO, vec2(map.x, ui.map_badge().y + 14.)),
    ]
}

// Where the pickup notice shows.
fn notice(ui: &Layout) -> Box2 {
    if ui.portrait {
        let at = upright::notice(ui);
        return (at - upright::NOTICE, at + upright::NOTICE);
    }
    let mid = ui.width * 0.5;
    (vec2(mid - 190., 0.), vec2(mid + 190., 54.))
}

/// What the player sees of the ground, in metres from the mage: the picture,
/// the controls over it, and the patches no drop should land on because the
/// controls or the notice would hide it there.
pub fn hidden_ground(ui: &Layout, zoom: f32, wheel: bool) -> View {
    let (origin, ppm) = ui.field(zoom);
    let pane = |(a, b): Box2| ((a - origin) / ppm, (b - origin) / ppm);
    let covers = controls(ui, wheel).to_vec();
    let mut all = covers.clone();
    all.push(notice(ui));
    let hidden = all.into_iter().map(|(a, b)| {
        // The whole icon must show, not only the spot under it.
        let a = (a - vec2(RADIUS, 4.) - origin) / ppm;
        let b = (b + vec2(RADIUS, items::LIFT + RADIUS) - origin) / ppm;
        let tilt = -crate::project(Vec2::Y).y;
        (vec2(a.x, -b.y / tilt), vec2(b.x, -a.y / tilt))
    });
    View {
        hidden: hidden.collect(),
        picture: Some(pane((Vec2::ZERO, vec2(ui.width, ui.height)))),
        covers: covers.into_iter().map(pane).collect(),
    }
}

/// Where the pickup notice stands, true for below her. It chooses once, when
/// it appears, and keeps to that until it has gone.
pub(super) fn notice_place(kept: Option<bool>, showing: bool, covers: bool) -> Option<bool> {
    showing.then(|| kept.unwrap_or(covers))
}

/// Whether the notice at the top would lie over one of these icons.
pub(super) fn under_notice(ui: &Layout, icons: &[Vec2]) -> bool {
    let (a, b) = notice(ui);
    let r = Vec2::splat(RADIUS);
    icons
        .iter()
        .any(|&p| (p + r).cmpgt(a).all() && (p - r).cmplt(b).all())
}

/// Where to point from when a control covers the icon at `at`: the first
/// clear place on the way from it to the mage.
pub(super) fn pointer(ui: &Layout, wheel: bool, hero: Vec2, at: Vec2) -> Option<Vec2> {
    let slots = if wheel { &ui.wheel } else { &ui.spells };
    let main = if wheel { 42. } else { 34. };
    let buttons = slots
        .iter()
        .enumerate()
        .map(|(i, &p)| (p, if i == 3 { main } else { 27. }))
        .chain([(ui.stick, 56.), (ui.settings, 23.), (ui.map, 72.)]);
    let discs: Vec<_> = buttons.collect();
    let over = |p: Vec2, room: f32| discs.iter().any(|&(c, r)| p.distance(c) < r + room);
    if !over(at, -4.) {
        return None;
    }
    let way = (hero - at).normalize_or(-Vec2::Y);
    (1..60)
        .map(|n| at + way * n as f32 * 5.)
        .find(|&p| !over(p, 17.))
}

/// Slide the boss arrow out along its bearing until it is past any enemy it
/// would lie on. Where the screen leaves no room it fades instead.
pub(super) fn past_enemies(
    g: &Game,
    ui: &Layout,
    wheel: bool,
    ppm: f32,
    hero: Vec2,
    at: Vec2,
    dir: Vec2,
) -> (Vec2, f32) {
    let bodies: Vec<Box2> = g
        .enemies
        .iter()
        .filter(|e| e.hp > 0. && e.pos.distance(g.pos) < 12.)
        .map(|e| {
            let feet = hero + crate::project(e.pos - g.pos) * ppm;
            let half = e.footprint() * 1.4 * ppm + 13.;
            let tall = e.height() * 0.89 * ppm + 15.;
            (feet - vec2(half, tall), feet + vec2(half, 12.))
        })
        .collect();
    // How far along `dir` the arrow must go to leave a box, eased in over the
    // first ten units of overlap so that it never snaps.
    let exit = |p: Vec2, (a, b): Box2| {
        let deep = (p - a).min(b - p).min_element();
        if deep <= 0. {
            return 0.;
        }
        let side = |d: f32, p: f32, a: f32, b: f32| match d {
            d if d > 1e-4 => (b - p) / d,
            d if d < -1e-4 => (a - p) / d,
            _ => f32::INFINITY,
        };
        let out = side(dir.x, p.x, a.x, b.x).min(side(dir.y, p.y, a.y, b.y));
        out * (deep / 10.).min(1.)
    };
    let mut p = at;
    for _ in 0..3 {
        p += dir * bodies.iter().map(|&b| exit(p, b)).fold(0., f32::max);
    }
    let fits = |p: Vec2| {
        let size = vec2(ui.width, ui.height);
        p.min_element() > 20.
            && (size - p).min_element() > 20.
            && !controls(ui, wheel)
                .iter()
                .any(|&(a, b)| p.cmpgt(a - 10.).all() && p.cmplt(b + 10.).all())
    };
    let far = at.distance(p);
    let reach = (0..=20)
        .map(|n| far * (1. - n as f32 / 20.))
        .find(|&s| s < 0.5 || fits(at + dir * s))
        .unwrap_or(0.);
    let p = at + dir * reach;
    let deep = bodies
        .iter()
        .map(|&(a, b)| (p - a).min(b - p).min_element())
        .fold(0., f32::max);
    (p, 1. - 0.8 * (deep / 10.).min(1.))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(f32, f32); 4] = [(1920., 1080.), (1080., 1920.), (2388., 1080.), (1080., 2424.)];

    #[test]
    fn a_drop_never_lands_where_a_control_or_the_notice_hides_it() {
        for (w, h) in SIZES {
            let ui = Layout::new(w, h);
            let (hero, ppm) = ui.field(Pad::ZOOM);
            let (mut all, mut hidden, mut far) = (0, 0, 0.);
            for x in 1..12 {
                for y in 1..12 {
                    let at = vec2(ui.width * x as f32 / 12., ui.height * y as f32 / 12.);
                    let mut g = Game::new(7);
                    let e = g.enemies.iter().position(|e| e.kind == 3).unwrap();
                    let body = g.enemies[e].pos;
                    let away = (at - hero) / ppm;
                    g.pos = body - vec2(away.x, away.y / crate::project(Vec2::Y).y);
                    g.hidden_ground = hidden_ground(&ui, Pad::ZOOM, true);
                    g.fell_for_test(e);
                    for l in g.loot.iter().filter(|l| !l.is_find()) {
                        let icon = hero + crate::project(l.pos - g.pos) * ppm - Vec2::Y * items::LIFT;
                        let (wide, r) = (vec2(ui.width, ui.height), RADIUS - 0.1);
                        let on = |(a, b): Box2| {
                            (icon + r).cmpgt(a).all() && (icon - r).cmplt(b).all()
                        };
                        let boxes = controls(&ui, true).into_iter().chain([notice(&ui)]);
                        all += 1;
                        if boxes.into_iter().any(on) && icon.cmplt(wide).all() {
                            hidden += 1;
                        }
                        far = f32::max(far, l.pos.distance(body));
                    }
                }
            }
            // Only a body felled deep under a corner may leave one there.
            assert!(hidden * 12 < all, "{w}x{h}: {hidden} of {all}");
            assert!(far < 5.5, "{w}x{h}: {far}");
        }
    }

    #[test]
    fn an_item_under_a_control_is_pointed_at_from_clear_ground() {
        for (w, h) in SIZES {
            let ui = Layout::new(w, h);
            let (hero, _) = ui.field(Pad::ZOOM);
            for slot in ui.wheel {
                let p = pointer(&ui, true, hero, slot + vec2(3., 5.)).unwrap();
                assert!(ui.wheel.iter().all(|s| s.distance(p) > 40.));
                assert!(p.distance(hero) > 60., "{w}x{h}: over the mage");
            }
            assert!(pointer(&ui, true, hero, hero - vec2(60., 0.)).is_none());
        }
    }

    #[test]
    fn the_boss_arrow_slides_past_an_enemy_or_fades_over_it() {
        for (w, h) in SIZES {
            let ui = Layout::new(w, h);
            let (hero, ppm) = ui.field(Pad::ZOOM);
            let mut g = Game::new(7);
            g.enemies.truncate(1);
            (g.enemies[0].kind, g.enemies[0].hp) = (1, 40.);
            let up = -Vec2::Y;
            let at = hero + up * 151.;
            let mut last = None::<(Vec2, f32)>;
            for i in 0..400 {
                // It walks right across the arrow's place.
                g.enemies[0].pos = g.pos + vec2(-4. + i as f32 * 0.02, 2.35);
                let (p, a) = past_enemies(&g, &ui, true, ppm, hero, at, up);
                assert!(p.x == at.x && p.y > 19.);
                if let Some((q, b)) = last {
                    assert!(p.distance(q) < 9. && f32::abs(a - b) < 0.2, "{w}x{h}: it snapped");
                }
                last = Some((p, a));
                let feet = hero + crate::project(g.enemies[0].pos - g.pos) * ppm;
                let over = (p.x - feet.x).abs() < 0.4 * ppm
                    && p.y < feet.y
                    && p.y > feet.y - 1.4 * ppm;
                assert!(!over || a < 0.35, "{w}x{h}: drawn on its head");
            }

            g.enemies.clear();
            assert_eq!(past_enemies(&g, &ui, true, ppm, hero, at, up), (at, 1.));
        }
    }
}

#[cfg(test)]
#[path = "covered_tests.rs"]
mod sight;
