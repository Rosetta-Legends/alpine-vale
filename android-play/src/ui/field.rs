//! Markers live in logical screen units, anchored to the same ground as combat.
use super::*;
use crate::battle::Enemy;

const RADIUS: f32 = 21.;
const GAP: f32 = 49.;
const GOLDEN: Color = Color::new(1., 0.77, 0.25, 1.);
const ITEMS: [&str; 4] = ["Gems", "Resource chest", "Random teleport", "Speed up"];

struct Pile {
    base: Vec2,
    find: bool,
    items: [u32; 4],
}

fn piles(g: &Game, origin: Vec2, ppm: f32, size: Vec2) -> Vec<Pile> {
    let mut result: Vec<Pile> = Vec::new();
    for loot in g.loot.iter().filter(|l| l.shown(g.t)) {
        let p = origin + crate::project(loot.pos - g.pos) * ppm;
        if p.min_element() < -6. || (size - p).min_element() < -6. {
            continue;
        }
        // Merge visually overlapping drops, leaving their actual pickup
        // locations and amounts independent in the simulation.
        if let Some(pile) = result.iter_mut().find(|q| {
            let width = GAP * (1. + q.items.iter().filter(|&&n| n > 0).count() as f32) / 2.;
            (q.base.y - p.y).abs() < 57. && (q.base.x - p.x).abs() < width
        }) {
            pile.items[loot.kind] += loot.count;
            pile.find |= loot.is_find();
        } else {
            let mut items = [0; 4];
            items[loot.kind] = loot.count;
            result.push(Pile {
                base: p,
                find: loot.is_find(),
                items,
            });
        }
    }
    result
}

// How far the boss arrow may stray from the mage, and where a marker may sit
// on a boss that is in view.
struct Glance {
    upright: bool,
    side: f32,
    up: f32,
    down: f32,
    // A marker above a boss stays below the ceiling, above `floor` and within
    // `column` of the mage, clear of the interface.
    ceiling: [f32; 2],
    floor: f32,
    column: f32,
}
impl Glance {
    // Upright, the map block hangs lower on the left than the gear and its
    // badges do on the right.
    fn ceiling(&self, x: f32) -> f32 {
        self.ceiling[usize::from(x >= 206.)]
    }
}

// `mage` is her height on the screen at the present zoom.
fn glance(hero: Vec2, size: Vec2, mage: f32) -> Glance {
    // Zoomed right in, the arrow still rides above her head.
    let over = (mage + 18.).max(151.);
    if size.y > size.x {
        // Upright, the map block fills the top left, the gear and the notices
        // the top right, and both thumbs the bottom. The sides are free.
        return Glance {
            upright: true,
            side: (hero.x - 34.).min(202.),
            up: (hero.y - 213.).min(over),
            down: (size.y - 318. - hero.y).clamp(52., 127.),
            ceiling: [197., 112.],
            floor: size.y - 301.,
            column: hero.x - 34.,
        };
    }
    Glance {
        upright: false,
        side: (hero.x - 194.).min(202.),
        up: over,
        down: 127.,
        ceiling: [49.; 2],
        floor: f32::INFINITY,
        column: hero.x - 183.,
    }
}

// Project first so diagonal bearings match the perspective of the field.
// A distant arrow stays within a comfortable glance of the mage. Once the
// target comes into view the pointer follows the actual boss.
fn bearing(hero: Vec2, feet: Vec2, size: Vec2, height: f32, mage: f32) -> (Vec2, Vec2) {
    let look = glance(hero, size, mage);
    let top = feet - Vec2::Y * (height * 0.89 + 29.);
    let on_screen = feet.x > 25. && feet.x < size.x - 25. && feet.y > 10. && feet.y < size.y - 12.;
    if on_screen
        && top.y > look.ceiling(top.x)
        && top.y < look.floor
        && top.distance(hero) > 50.
        && (feet.x - hero.x).abs() < look.column
    {
        return (top, Vec2::Y);
    }
    let heading = (feet - hero).try_normalize().unwrap_or(-Vec2::Y);
    let extent = vec2(look.side, if heading.y > 0. { look.down } else { look.up });
    let distance = 1. / (heading.abs() / extent).length();
    if on_screen && feet.distance(hero) < distance + 29. {
        // When the space above the boss is tight, mark it from the side.
        let side = if feet.x < hero.x { Vec2::X } else { -Vec2::X };
        let beside = feet + side * (height * 0.42 + 22.) - Vec2::Y * (height * 0.26);
        // Upright, a marker that would land on the interface gives way to the arrow.
        if !look.upright || (beside.y > look.ceiling(beside.x) && beside.y < look.floor) {
            return (beside, -side);
        }
    }
    (hero + heading * distance, heading)
}

fn guide(g: &Game, enemy: &Enemy, size: Vec2, hero: Vec2, ppm: f32) {
    let feet = hero + crate::project(enemy.pos - g.pos) * ppm;
    let height = if enemy.kind == 4 { 3.65 } else { 2.65 } * ppm;
    let mage = crate::battle::gesture::HEIGHT * ppm;
    let (anchor, dir) = bearing(hero, feet, size, height, mage);
    let p = anchor + dir * (g.t * 4.5).sin() * 2.;
    // Faceted, dark-outlined double chevron. Keep the scene and warnings
    // visible behind it. The brighter half stays readable on grass and dirt.
    for (back, span) in [(12., 0.73), (0., 1.)] {
        let c = p - dir * back;
        for (s, left, right) in [(1.23, DARK, DARK), (1., IVORY, GOLDEN)] {
            let tip = c + dir * 12. * s * span;
            let cut = c + dir * (if s > 1. { -1.5 } else { 0. }) * span;
            for (side, tint) in [(-1., left), (1., right)] {
                let corner = c + (dir.perp() * side * 12. - dir * 8.) * s * span;
                draw_triangle(tip, corner, cut, tint);
            }
        }
    }
}

// Upright, callouts stay below the whole top block: the map and its badge on
// the left, the gear and the notices on the right.
fn upright_ceiling(ui: &Layout) -> f32 {
    ui.map_badge().y + 39.
}

// A find can enter the camera behind the gear or either thumb. Keep its
// callout in the play area, but keep the pin on the actual world position.
fn find_label(ui: &Layout, mut p: Vec2, half: f32, ward: bool) -> Vec2 {
    let gap = half + RADIUS + 6.;
    if ui.portrait {
        // Upright, the map, the gear and the notices fill the top, and a thumb
        // rests on each side of the bottom. The two thumb blocks nearly meet,
        // so a callout only ever moves up out of them, never sideways.
        p.y = p.y.max(upright_ceiling(ui));
        for (covered, top) in [
            (p.x - gap < ui.stick.x + 62., ui.stick.y - 92.),
            (
                p.x + gap > ui.wheel[1].x - 30.,
                ui.wheel[0].y.min(ui.wheel[2].y) - 56.,
            ),
        ] {
            if covered {
                p.y = p.y.min(top);
            }
        }
        return p;
    }
    // The objective hint and pickup summary share the top centre.
    p.y = p.y.max(81.);
    if p.x + gap > ui.settings.x - 108. {
        p.y = p.y.max(if ward { 127. } else { 91. });
    }
    if p.y < ui.map_badge().y + 39. && p.x - gap < ui.map.x + Layout::MAP_SIZE.x / 2. {
        let right = ui.map.x + Layout::MAP_SIZE.x / 2. + gap;
        let below = ui.map_badge().y + 39.;
        if right - p.x < below - p.y {
            p.x = right;
        } else {
            p.y = below;
        }
    }
    for (edge, top, side) in [
        (ui.stick.x + 62. + gap, ui.stick.y - 92., 1.),
        (ui.wheel[1].x - 30. - gap, ui.wheel[2].y - 56., -1.),
    ] {
        let dx = (edge - p.x) * side;
        if p.y > top && dx > 0. {
            if dx < p.y - top {
                p.x = edge;
            } else {
                p.y = top;
            }
        }
    }
    p
}

impl Ui {
    // Upright, the pickup summary stacks in the notice slot beside the map: a
    // named row for each of one or two kinds, or a grid of counts for more.
    fn pickups_upright(&self, ui: &Layout, g: &Game) {
        let slot = upright::notice(ui);
        let kinds: Vec<(usize, u32)> = g
            .pickup
            .into_iter()
            .enumerate()
            .filter(|&(_, n)| n > 0)
            .collect();
        let named = kinds.len() <= 2 && !super::wordless();
        let (per_row, w) = if named { (1, 183.) } else { (2, 87.) };
        let rows = kinds.len().div_ceil(per_row);
        for (row, cells) in kinds.chunks(per_row).enumerate() {
            // Two rows fill the slot from top to bottom. One row sits in its middle.
            let y = slot.y + (row as f32 - (rows as f32 - 1.) * 0.5) * upright::NOTICE.y;
            let width = w * cells.len() as f32;
            pill(vec2(slot.x, y), width + 8., 36., alpha(DARK, 0.94));
            for (j, &(kind, n)) in cells.iter().enumerate() {
                let p = vec2(slot.x - width * 0.5 + w * j as f32 + 18., y);
                self.icon(7 + kind, p, 14., false);
                if named {
                    self.txt(ITEMS[kind], p + Vec2::X * 70., 14., IVORY);
                }
                self.txt(&format!("+{n}"), p + Vec2::X * (w - 39.), 15., GOLDEN);
            }
        }
    }

    pub(super) fn field_markers(&self, ui: &Layout, pad: &Pad, g: &Game, map: &Chart) {
        if g.result != 0 {
            return;
        }
        let (origin, ppm) = ui.field(pad.zoom);
        let size = vec2(ui.width, ui.height);
        for pile in piles(g, origin, ppm, size) {
            let n = pile.items.iter().filter(|&&count| count > 0).count();
            let half = (n - 1) as f32 * GAP * 0.5;
            let x = pile.base.x.clamp(half + 26., size.x - half - 26.);
            let mut y = pile.base.y - 35.;
            let across_hero = (x - origin.x).abs() < half + 42.
                && y > origin.y - 1.88 * ppm - 28.
                && y < origin.y + 29.;
            let ceiling = if ui.portrait {
                upright_ceiling(ui)
            } else {
                81.
            };
            if y < 26. || (pile.find && y < ceiling) || across_hero {
                y = (pile.base.y + 36.).max(if across_hero { origin.y + 40. } else { 0. });
            }
            let at = vec2(x, y.min(size.y - 39.));
            let at = if pile.find {
                find_label(ui, at, half, g.shield > 0.)
            } else {
                at
            };
            let base = pile.base;
            draw_ellipse(base.x, base.y, 15., 4.5, 0., alpha(BLACK, 0.58));
            draw_line(base.x, base.y, at.x, at.y, 4., alpha(DARK, 0.8));
            let mark = if pile.find {
                Color::from_hex(0x80ffeb)
            } else {
                BRASS
            };
            draw_line(base.x, base.y, at.x, at.y, 1.5, mark);
            draw_poly(base.x, base.y, 4, 3.4, 0., mark);
            if n > 1 {
                pill(at, half * 2. + 51., 51., alpha(DARK, 0.87));
            }
            for (j, (kind, count)) in pile
                .items
                .into_iter()
                .enumerate()
                .filter(|&(_, c)| c > 0)
                .enumerate()
            {
                let bob = if kind == 0 { 2. * (g.t * 3.).sin() } else { 0. };
                let pos = at + vec2(j as f32 * GAP - half, bob);
                self.icon(7 + kind, pos, RADIUS, false);
                if pile.find && kind == 3 && n == 1 && count == 1 && !super::wordless() {
                    let time = pos + vec2(7., 18.);
                    pill(time, 33., 17., DARK);
                    self.txt("1m", time, small(ui), mark);
                } else if count > 1 {
                    let label_at = pos + vec2(7., 18.);
                    pill(label_at, 31., 17., DARK);
                    self.txt(&count.to_string(), label_at, small(ui), IVORY);
                }
            }
        }
        if pad.guide {
            if let Some(enemy) = map.objective(g) {
                guide(g, enemy, size, origin, ppm);
            }
        }
        if g.t - g.pickup_at < 1.6 && ui.portrait {
            self.pickups_upright(ui, g);
        } else if g.t - g.pickup_at < 1.6 {
            let count = g.pickup.iter().filter(|&&n| n > 0).count();
            let w = if count <= 2 && !super::wordless() { 183. } else { 87. };
            let start = vec2((size.x - w * count as f32) * 0.5, 30.);
            pill(
                vec2(size.x * 0.5, start.y),
                w * count as f32 + 8.,
                40.,
                alpha(DARK, 0.94),
            );
            for (j, (kind, n)) in g
                .pickup
                .into_iter()
                .enumerate()
                .filter(|&(_, n)| n > 0)
                .enumerate()
            {
                let p = start + Vec2::X * (w * j as f32 + 18.);
                self.icon(7 + kind, p, 14., false);
                if count <= 2 {
                    self.txt(ITEMS[kind], p + Vec2::X * 70., 13., IVORY);
                }
                self.txt(&format!("+{n}"), p + Vec2::X * (w - 39.), 15., GOLDEN);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_fork_rewards_clear_the_gear_and_map() {
        for (w, h) in [
            (2388., 1080.),
            (2424., 1014.),
            (1920., 1080.),
            (1600., 1200.),
        ] {
            let ui = Layout::new(w, h);
            for ward in [true, false] {
                let center = find_label(&ui, vec2(ui.width * 0.5 + 118., 56.), 0., ward);
                assert!(center.y - RADIUS > 54., "find underneath the opening hint");
                let p = find_label(&ui, vec2(ui.width - 26., 56.), 0., ward);
                assert!(p.distance(ui.settings) > RADIUS + 21.);
                assert!(p.y >= if ward { 126. } else { 90. });
                let q = find_label(&ui, vec2(39., 72.), 0., ward);
                assert!(q.x > ui.map.x + 108. || q.y > ui.map_badge().y + 34.);
                let r = find_label(&ui, ui.wheel[3], 0., ward);
                assert!(ui.wheel.iter().all(|v| r.distance(*v) > RADIUS + 32.));
            }
        }
    }

    #[test]
    fn guidance_tracks_visible_bosses_and_points_into_every_quadrant() {
        let size = vec2(880., 400.);
        let hero = vec2(440., 230.);
        for i in 0..32 {
            let d = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 32.);
            let (p, v) = bearing(hero, hero + d * 1200., size, 70., 56.);
            assert!((p - hero).normalize().dot(d) > 0.999 && v.dot(d) > 0.999);
            assert!(p.x > 180. && p.x < size.x - 180. && p.y > 55. && p.y < size.y - 24.);
        }
        let feet = hero + vec2(118., 30.);
        let (p, v) = bearing(hero, feet, size, 65., 56.);
        assert!(p.x == feet.x && p.y < feet.y - 65. && v == Vec2::Y);
        // The arrow sits where it always sat until the mage, zoomed right in,
        // grows up to it. Then it rides just above her head, on the screen.
        for (zoom, y) in [(Pad::FAR, 79.), (Pad::ZOOM, 79.), (Pad::NEAR, 67.17)] {
            let mage = crate::battle::gesture::HEIGHT * 400. / 13.5 * zoom;
            let (p, _) = bearing(hero, hero - Vec2::Y * 1200., size, 70., mage);
            assert!((p.y - y).abs() < 0.01 && p.y + 12. < hero.y - mage, "{zoom}: {p}");
        }
    }

    const TALL: [(f32, f32); 5] = [
        (1080., 1920.),
        (1080., 2400.),
        (720., 1280.),
        (768., 1024.),
        (1200., 1920.),
    ];

    #[test]
    fn upright_guidance_stays_between_the_map_and_the_thumbs() {
        for (w, h) in TALL {
            let ui = Layout::new(w, h);
            let size = vec2(ui.width, ui.height);
            // The top block ends under the map badge. The ward tops the thumbs.
            let (top, bottom) = (ui.map_badge().y + 12., ui.wheel[0].y - 34.);
            for zoom in [Pad::FAR, Pad::ZOOM, Pad::NEAR] {
                let (hero, ppm) = ui.field(zoom);
                let mage = crate::battle::gesture::HEIGHT * ppm;
                // With the camera close her feet stand lower, and an arrow to
                // a boss behind her may dip beside the thumbs. A screen
                // shorter than 16 by 9, zoomed right in, has no room to spare.
                let roomy = ui.height - 318. - hero.y >= 52.;
                let cramped = ui.height < 711. && zoom > Pad::ZOOM;
                let clear = |p: Vec2| {
                    let ceiling = if p.x < 206. { top } else { 97.5 };
                    let spells = ui.wheel.iter().enumerate().all(|(i, slot)| {
                        p.distance(*slot) > if i == 3 { 54. } else { 46. }
                    });
                    p.x > 20.
                        && p.x < size.x - 20.
                        && p.y - 12. > ceiling
                        && (!roomy || p.y + 12. < bottom)
                        && (cramped || (spells && p.distance(ui.stick) > 67.))
                };
                let note = format!("{w}x{h} zoom {zoom}");
                for i in 0..64 {
                    // A boss far off the screen: the arrow rides around the mage.
                    let d = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 64.);
                    let (p, v) = bearing(hero, hero + d * 3000., size, 2.65 * ppm, mage);
                    assert!((p - hero).normalize().dot(d) > 0.999 && v.dot(d) > 0.999);
                    assert!(clear(p), "{note}: arrow {i} at {p}");
                    // Clear of her head and of the ground under her feet.
                    let beside = (p.x - hero.x).abs() >= 0.25 * ppm + 12.;
                    let over = p.y + 12. <= hero.y - mage - 2.;
                    let under = p.y - 12. >= hero.y + 0.3 * ppm;
                    assert!(
                        cramped || beside || over || under,
                        "{note}: arrow {i} at {p} covers the mage"
                    );
                    // And of the spell name above the wheel.
                    assert!(!roomy || p.y + 12. < ui.wheel[3].y - 151.5, "{note}");
                }
                // A boss anywhere in view: its marker never lands on the interface.
                for height in [2.65 * ppm, 3.65 * ppm] {
                    for x in 0..=24 {
                        for y in 0..=48 {
                            let feet = vec2(size.x * x as f32 / 24., size.y * y as f32 / 48.);
                            let (p, _) = bearing(hero, feet, size, height, mage);
                            assert!(clear(p), "{note}: boss at {feet} marked at {p}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn upright_find_callouts_clear_the_top_block_and_both_thumbs() {
        for (w, h) in TALL {
            let ui = Layout::new(w, h);
            for half in [0., GAP * 0.5, GAP] {
                for x in 0..=24 {
                    for y in 0..=48 {
                        let reach = half + 26.;
                        let at = vec2(
                            reach + (ui.width - 2. * reach) * x as f32 / 24.,
                            (ui.height * y as f32 / 48.).min(ui.height - 39.),
                        );
                        let p = find_label(&ui, at, half, true);
                        let note = format!("{w}x{h}: {at} moved to {p}");
                        // Its pin stays above the same ground: only the height changes.
                        assert_eq!(p.x, at.x, "{note}");
                        // Below the map, its badge, the gear and the notices.
                        assert!(p.y - RADIUS > ui.map_badge().y + 12., "{note}");
                        // Off the stick ring and every spell, with air between.
                        let wide = vec2(half + RADIUS, RADIUS);
                        let gap = |c: Vec2| ((p - c).abs() - wide).max(Vec2::ZERO).length();
                        assert!(gap(ui.stick) > 55. + 8., "{note}");
                        for (i, &slot) in ui.wheel.iter().enumerate() {
                            let r = if i == 3 { 42. } else { 25. };
                            assert!(gap(slot) > r + 8., "{note} slot {i}");
                        }
                    }
                }
            }
        }
    }
}
