//! What lies on the ground: one icon for one item, resting on the very spot
//! where it is picked up, so what she walks into is what she sees.
use super::*;
use crate::battle::Loot;

/// An icon's middle rides this far over its spot: its rim is on the ground.
pub(super) const LIFT: f32 = 17.;

struct Icon<'a> {
    item: &'a Loot,
    base: Vec2,
}

fn icons(g: &Game, origin: Vec2, ppm: f32, size: Vec2) -> impl Iterator<Item = Icon<'_>> {
    let open = g.result == 0;
    g.loot
        .iter()
        .filter(move |l| open && l.shown(g.t))
        .filter_map(move |item| {
            let base = origin + crate::project(item.pos - g.pos) * ppm;
            // Its rim may still show when its spot has left the view.
            (base.min_element() >= -22. && (size + vec2(0., 18.) - base).min_element() >= -22.)
                .then_some(Icon { item, base })
        })
}

/// The items whose own icon is drawn in this view, by serial.
#[cfg(any(test, feature = "film"))]
pub fn drawn(ui: &Layout, zoom: f32, g: &Game) -> Vec<u32> {
    let (origin, ppm) = ui.field(zoom);
    let size = vec2(ui.width, ui.height);
    icons(g, origin, ppm, size).map(|i| i.item.uid).collect()
}

fn spot(icon: &Icon) -> Vec2 {
    icon.base - Vec2::Y * LIFT
}

impl Ui {
    /// Draws every item. True when the notice at the top would cover one.
    pub(super) fn items(&self, ui: &Layout, pad: &Pad, g: &Game, origin: Vec2, ppm: f32) -> bool {
        let mut all: Vec<_> = icons(g, origin, ppm, vec2(ui.width, ui.height)).collect();
        all.sort_by(|a, b| a.base.y.total_cmp(&b.base.y));
        let spots: Vec<_> = all.iter().map(spot).collect();
        for icon in all {
            let (base, at) = (icon.base, spot(&icon));
            let (kind, count, find) = (icon.item.kind, icon.item.count, icon.item.is_find());
            let mark = if find { Color::from_hex(0x80ffeb) } else { BRASS };
            draw_ellipse(base.x, base.y, 17., 5., 0., alpha(BLACK, 0.58));
            let bob = if kind == 0 { (g.t * 3.).sin() } else { 0. };
            let pos = at + Vec2::Y * bob;
            self.icon(7 + kind, pos, RADIUS, false);
            if find {
                draw_poly(pos.x, pos.y - RADIUS - 5., 4, 6., 0., DARK);
                draw_poly(pos.x, pos.y - RADIUS - 5., 4, 4., 0., mark);
            }
            let note = pos + vec2(7., 18.);
            if find && kind == 3 && count == 1 && !super::super::wordless() {
                pill(note, 33., 17., DARK);
                self.txt("1m", note, small(ui), mark);
            } else if count > 1 {
                pill(note, 31., 17., DARK);
                self.txt(&count.to_string(), note, small(ui), IVORY);
            }
            // Under a button: a small copy beside the button points at it.
            if let Some(p) = covered::pointer(ui, pad.wheel, origin, at) {
                let way = (at - p).normalize_or(Vec2::Y);
                for (r, tint) in [(7., DARK), (5., mark)] {
                    let tip = p + way * (15. + r);
                    draw_triangle(tip, p + way * 12. + way.perp() * r, p + way * 12. - way.perp() * r, tint);
                }
                self.icon(7 + kind, p, 12., false);
            }
        }
        covered::under_notice(ui, &spots)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(f32, f32); 4] = [(1920., 1080.), (1080., 1920.), (2388., 1080.), (768., 1024.)];

    #[test]
    fn every_item_has_its_own_icon_on_its_own_spot() {
        for (w, h) in SIZES {
            let ui = Layout::new(w, h);
            let (origin, ppm) = ui.field(Pad::ZOOM);
            let size = vec2(ui.width, ui.height);
            let mut g = Game::new(7);
            // One more item right under her feet, and a fallen guardian's.
            let id = g.enemies.iter().position(|e| e.kind == 4).unwrap();
            g.pos = g.enemies[id].pos;
            g.fell_for_test(id);
            assert!(!g.loot.iter().any(|l| !l.is_find() && l.shown(g.t)));
            g.t += 1.;
            let near: Vec<_> = icons(&g, origin, ppm, size).filter(|i| !i.item.is_find()).collect();
            assert_eq!(near.len(), 7, "{w}x{h}");
            for (n, a) in near.iter().enumerate() {
                let p = spot(a);
                for b in &near[..n] {
                    assert!(p.distance(spot(b)) > 1.6 * RADIUS, "{w}x{h}");
                }
            }
            assert_eq!(
                drawn(&ui, Pad::ZOOM, &g).len(),
                icons(&g, origin, ppm, size).count()
            );
        }
    }
}
