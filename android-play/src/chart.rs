//! The two map views share one discovery texture. Only walking updates its
//! contents. A defeated guardian can reveal a marker without exposing land.
use crate::battle::{half, Enemy, Game};
use macroquad::prelude::*;

// One map texel covers four samples of the six-per-metre trail mask.
const DENSITY: usize = 3;
const W: usize = 168 * DENSITY;
const H: usize = 280 * DENSITY;
const R: i32 = 15 * DENSITY as i32;
const SIDE: usize = (2 * R + 1) as usize;
const INK: Color = Color::new(0.083, 0.043, 0.033, 1.);
const AMBER: Color = Color::new(1., 0.76, 0.29, 1.);
const RUBY: Color = Color::new(0.91, 0.105, 0.055, 1.);
const GUIDE: Color = Color::new(1., 0.83, 0.19, 1.);

// Roster indices change as corpses leave the field. Keep the identity of
// the incumbent, never its position or a borrowed reference between frames.
fn choose(g: &Game, previous: Option<usize>) -> Option<&Enemy> {
    if g.result != 0 || g.hp <= 0. {
        return None;
    }
    let distance = |e: &Enemy| e.pos.distance(g.pos);
    let engaged = |e: &Enemy| e.awake && distance(e) <= 11.;
    let best = g
        .enemies
        .iter()
        .filter(|e| e.kind == 3 && e.hp > 0.)
        .min_by(|a, b| {
            engaged(b)
                .cmp(&engaged(a))
                .then_with(|| distance(a).total_cmp(&distance(b)))
                .then_with(|| a.id.cmp(&b.id))
        });
    let Some(next) = best else {
        return g.enemies.iter().find(|e| e.kind == 4 && e.hp > 0.);
    };
    let current = g
        .enemies
        .iter()
        .find(|e| Some(e.id) == previous && e.kind == 3 && e.hp > 0.);
    if let Some(held) = current {
        // A nearby fight takes precedence. A slight separation on the way
        // out prevents alternating targets near the 11 m alert boundary.
        let fighting = held.awake && distance(held) <= 13.;
        if fighting && !engaged(next) {
            return Some(held);
        }
        if fighting == engaged(next) && distance(held) <= distance(next) + 2.5 {
            return Some(held);
        }
    }
    Some(next)
}

fn pixel(p: Vec2) -> Vec2 {
    vec2(84. + p.x, 230. - p.y) * DENSITY as f32
}
fn world(x: i32, y: i32) -> Vec2 {
    vec2(x as f32, -y as f32) / DENSITY as f32 + vec2(-84., 230.)
}
fn revealed(g: &Game) -> bool {
    !g.enemies.iter().any(|e| e.kind == 4 && e.hp > 0.)
}
fn tint(p: Vec2, depth: u8) -> [u8; 4] {
    let edge = (half(p.y) - p.x.abs()).min(p.y + 28.).min(210. - p.y);
    if depth == 0 || edge < -1.25 {
        return [0; 4];
    }
    let (mut rgba, gain) = if edge < -0.45 {
        ([20, 18, 14, 238], 4.)
    } else if edge <= 0.5 {
        ([255, 220, 146, 255], 4.)
    } else {
        // Coverage keeps narrow forks legible at the larger phone scale.
        let mut coverage = 0;
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                coverage += crate::land::path(p + vec2(x, y) / 10.) as u8;
            }
        }
        (
            [
                13 + 53 * coverage,
                26 + 33 * coverage,
                23 + 13 * coverage,
                184 + 12 * coverage,
            ],
            1.,
        )
    };
    let t = (depth as f32 * gain / 145.).min(1.);
    rgba[3] = (rgba[3] as f32 * t * t * (3. - 2. * t)) as u8;
    rgba
}

struct Fog {
    depths: Vec<u8>,
    last: Option<IVec2>,
    lo: Vec2,
    hi: Vec2,
}
impl Fog {
    fn new() -> Self {
        Self {
            depths: vec![0; W * H],
            last: None,
            lo: Vec2::splat(f32::INFINITY),
            hi: Vec2::splat(f32::NEG_INFINITY),
        }
    }
    fn visit(&mut self, hero: Vec2, bytes: &mut [u8]) -> Option<IVec2> {
        let centre = pixel(hero).round().as_ivec2();
        if Some(centre) == self.last {
            return None;
        }
        self.last = Some(centre);
        self.lo = self.lo.min(hero);
        self.hi = self.hi.max(hero);
        let start = centre - IVec2::splat(R);
        for (i, out) in bytes.chunks_exact_mut(4).enumerate() {
            let x = (i % SIDE) as i32;
            let y = (i / SIDE) as i32;
            let p = start + ivec2(x, y);
            let d2 = (x - R).pow(2) + (y - R).pow(2);
            let depth = &mut self.depths[p.y as usize * W + p.x as usize];
            *depth = (*depth).max((226. - d2 as f32 / (DENSITY * DENSITY) as f32) as u8);
            out.copy_from_slice(&tint(world(p.x, p.y), *depth));
        }
        Some(start)
    }
    fn seen(&self, p: Vec2) -> bool {
        let q = pixel(p).round().as_ivec2();
        (0..W as i32).contains(&q.x)
            && (0..H as i32).contains(&q.y)
            && self.depths[q.y as usize * W + q.x as usize] > 0
    }
    fn fit(&self, g: &Game, size: Vec2, full: bool) -> (Vec2, f32) {
        if !full {
            return (g.pos, (size.min_element() - 6.) / 42.);
        }
        let (mut lo, mut hi) = (self.lo.min(g.pos), self.hi.max(g.pos));
        if revealed(g) {
            for e in g.enemies.iter().filter(|e| e.hp > 0. && e.kind == 3) {
                lo = lo.min(e.pos);
                hi = hi.max(e.pos);
            }
        }
        let span = (hi - lo + Vec2::splat(34.)).max(Vec2::splat(48.));
        (
            (hi + lo) * 0.5,
            ((size - Vec2::splat(12.)) / span).min_element(),
        )
    }
}

// Coordinates are fractions of the view width and height, centred on zero.
// Leave the inner 40% at full strength, then taper smoothly to a zero slope
// at the edge of the oval. The underlying discovery mask stays untouched.
fn compact_fade(offset: Vec2) -> f32 {
    let t = ((0.5 - offset.length()) / 0.30).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub struct Chart {
    fog: Fog,
    texture: Texture2D,
    patch: Image,
    time: f32,
    target: Option<usize>,
}
impl Chart {
    pub fn new() -> Self {
        let texture = Texture2D::from_rgba8(W as u16, H as u16, &vec![0; W * H * 4]);
        texture.set_filter(FilterMode::Linear);
        Self {
            fog: Fog::new(),
            texture,
            patch: Image::gen_image_color(SIDE as u16, SIDE as u16, BLANK),
            time: 0.,
            target: None,
        }
    }
    pub fn objective<'a>(&self, g: &'a Game) -> Option<&'a Enemy> {
        choose(g, if g.t < self.time { None } else { self.target })
    }
    pub fn update(&mut self, g: &Game) {
        self.target = self.objective(g).map(|e| e.id);
        if g.t < self.time {
            self.fog = Fog::new();
            self.texture
                .update_from_bytes(W as u32, H as u32, &vec![0; W * H * 4]);
        }
        self.time = g.t;
        if let Some(p) = self.fog.visit(g.pos, &mut self.patch.bytes) {
            self.texture
                .update_part(&self.patch, p.x, p.y, SIDE as i32, SIDE as i32);
        }
    }
    fn terrain(&self, origin: Vec2, scale: f32, center: Vec2, size: Vec2, full: bool) {
        // Only terrain uses this mesh. Markers are drawn at full opacity
        // afterward, and the expanded view keeps its rectangular margins.
        const COMPACT: [f32; 25] = {
            let mut steps = [0.; 25];
            let mut i = 0;
            while i < 25 {
                steps[i] = (i as f32 - 12.) / 24.;
                i += 1;
            }
            steps
        };
        let steps: &[f32] = if full {
            &[-0.5, -0.39, 0.39, 0.5]
        } else {
            &COMPACT
        };
        let stride = steps.len();
        let mut mesh = Mesh {
            texture: Some(self.texture.clone()),
            vertices: Vec::with_capacity(stride * stride),
            indices: Vec::with_capacity(6 * (stride - 1).pow(2)),
        };
        for (j, &y) in steps.iter().enumerate() {
            for (i, &x) in steps.iter().enumerate() {
                let offset = size * vec2(x, y);
                let p = (center + offset).extend(0.);
                let uv = (pixel(origin) + Vec2::splat(0.5) + offset * (DENSITY as f32 / scale))
                    / vec2(W as f32, H as f32);
                let a = if !full {
                    compact_fade(vec2(x, y))
                } else if i == 0 || i == 3 || j == 0 || j == 3 {
                    0.
                } else {
                    1.
                };
                mesh.vertices
                    .push(Vertex::new2(p, uv, Color::new(1., 1., 1., a)));
                if i != 0 && j != 0 {
                    let n = (j * stride + i) as u16;
                    let above = n - stride as u16;
                    mesh.indices
                        .extend_from_slice(&[above - 1, above, n, n, n - 1, above - 1]);
                }
            }
        }
        draw_mesh(&mesh);
    }

    pub fn draw(&self, g: &Game, center: Vec2, size: Vec2, full: bool) {
        let (origin, scale) = self.fog.fit(g, size, full);
        self.terrain(origin, scale, center, size, full);
        let show = |p: Vec2| center + (p - origin) * vec2(scale, -scale);
        let hero = show(g.pos);
        let known = revealed(g);
        let unit = if full { 1.3 } else { 1. };
        let extent = size * 0.5 - Vec2::splat(10. * unit);
        let inside = |at: Vec2| ((at - center).abs() / extent).max_element() <= 1.;
        // Reserve the player and current objective before fitting other
        // markers. Co-located chests never cover the target or the player.
        let mut used = [Vec2::ZERO; 16];
        used[0] = hero - center;
        let mut count = 1;
        let objective = self.objective(g);
        let target = objective.map(|e| e.id);
        let others = g
            .enemies
            .iter()
            .filter(|e| e.hp > 0. && e.kind >= 3 && Some(e.id) != target);
        for e in objective.into_iter().chain(others) {
            let guided = Some(e.id) == target;
            if !guided && !known && (g.pos.distance_squared(e.pos) > 121. || !self.fog.seen(e.pos))
            {
                continue;
            }
            let q = show(e.pos);
            let on_map = inside(q);
            let pos = if on_map {
                badge(q - center, extent, &used[..count], unit)
            } else {
                // In the expanded view the hero can be off centre. Trace the
                // ray from the hero, not from the middle of discovered land.
                let impact = rim(hero - center, q - center, extent);
                bearing(impact.normalize_or_zero(), extent, &used[..count], unit)
            };
            if count < used.len() {
                used[count] = pos;
                count += 1;
            }
            let tag = center + pos;
            if !on_map {
                let dir = (q - hero).normalize_or_zero();
                if guided {
                    pointer(tag, dir, 6.6 * unit, GUIDE);
                } else {
                    pointer(tag, dir, 4.6, Color::from_hex(0xff7255));
                }
                continue;
            }
            if q.distance_squared(tag) > 1. {
                draw_line(q.x, q.y, tag.x, tag.y, 2.2, INK);
                draw_line(q.x, q.y, tag.x, tag.y, 0.9, AMBER);
            }
            if guided {
                draw_circle(tag.x, tag.y, 9.5 * unit, INK);
                draw_circle_lines(tag.x, tag.y, 8.6 * unit, 1.8 * unit, GUIDE);
            }
            if e.kind == 4 {
                crown(tag, unit);
            } else {
                if known && !guided {
                    let a = 0.24 + 0.12 * (g.t * 3.6).sin();
                    diamond(tag, unit * 7.4, Color::new(1., 0.5, 0.05, a));
                }
                diamond(tag, unit * 5.4, INK);
                diamond(tag, unit * 4.4, if guided { GUIDE } else { AMBER });
                diamond(tag, unit * 3.3, RUBY);
                diamond(tag - Vec2::Y * unit, unit * 0.95, WHITE);
            }
        }
        let drop = g.next_drop();
        if let Some(item) = drop {
            let q = show(item.pos);
            let on_map = inside(q);
            let offset = if on_map {
                badge(q - center, extent, &used[..count], unit)
            } else {
                let impact = rim(hero - center, q - center, extent);
                bearing(impact.normalize_or_zero(), extent, &used[..count], unit)
            };
            let tag = center + offset;
            if on_map {
                diamond(tag, unit * 7., INK);
                diamond(tag, unit * 5.5, GUIDE);
                diamond(tag, unit * 2.5, WHITE);
            } else {
                pointer(tag, (q - hero).normalize_or_zero(), 6.6 * unit, GUIDE);
            }
            if count < used.len() {
                used[count] = offset;
                count += 1;
            }
        }
        for loot in g.loot.iter().filter(|l| (l.kind == 1 || l.is_find())
            && drop.is_none_or(|d| d.uid != l.uid)) {
            let q = show(loot.pos);
            if inside(q)
                && self.fog.seen(loot.pos)
                && used[..count]
                    .iter()
                    .all(|m| (center + *m).distance(q) > 14. * unit)
            {
                if loot.is_find() {
                    diamond(q, 4.9 * unit, INK);
                    diamond(q, 3.4 * unit, Color::from_hex(0x80ffeb));
                    continue;
                }
                draw_rectangle(q.x - 3.6, q.y - 3., 7.2, 6., INK);
                draw_rectangle(q.x - 2.7, q.y - 2., 5.4, 4., AMBER);
                draw_rectangle(q.x - 2.7, q.y - 0.6, 5.4, 0.8, INK);
                draw_rectangle(q.x - 0.55, q.y - 0.5, 1.1, 1.6, INK);
            }
        }
        let face = if g.dir.length_squared() > 0.001 {
            g.dir.normalize()
        } else {
            Vec2::Y
        };
        pointer(hero, face * vec2(1., -1.), 5.5 * unit, WHITE);
    }
}

fn badge(desired: Vec2, extent: Vec2, used: &[Vec2], unit: f32) -> Vec2 {
    let gap = 18. * unit;
    let free = |q: Vec2| {
        q.abs().cmple(extent).all() && used.iter().all(|p| p.distance_squared(q) >= gap * gap)
    };
    if free(desired) {
        return desired;
    }
    for ring in 1..=4 {
        for i in 0..16 {
            let dir = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_8);
            let p = desired + dir * (gap + 1.) * ring as f32;
            if free(p) {
                return p;
            }
        }
    }
    desired
}

fn rim(hero: Vec2, target: Vec2, extent: Vec2) -> Vec2 {
    let d = target - hero;
    let t = ((extent - hero * d.signum()) / d.abs().max(Vec2::splat(1e-6))).min_element();
    hero + d * t
}

fn bearing(dir: Vec2, extent: Vec2, used: &[Vec2], unit: f32) -> Vec2 {
    let mut point = Vec2::ZERO;
    for i in 0..=used.len() * 6 {
        let step = (i.div_ceil(2) as f32) * 8.5 * unit / extent.min_element();
        let ray = Vec2::from_angle(if i % 2 == 0 { -step } else { step }).rotate(dir);
        point = ray / (ray.abs() / extent).max_element();
        if used
            .iter()
            .enumerate()
            .all(|(index, u)| point.distance(*u) >= unit * if index < 2 { 18. } else { 13. })
        {
            break;
        }
    }
    point
}
fn pointer(p: Vec2, dir: Vec2, r: f32, c: Color) {
    for (s, color) in [(r + 1.7, INK), (r, c)] {
        let front = dir * s;
        for side in [-1., 1.] {
            draw_triangle(
                p + front,
                p - front * 0.83 + front.perp() * 0.70 * side,
                p - front * 0.42,
                color,
            );
        }
    }
}
fn diamond(p: Vec2, r: f32, c: Color) {
    let tip = Vec2::Y * r * 1.16;
    for side in [-1., 1.] {
        draw_triangle(p - tip, p + tip, p + Vec2::X * r * 0.89 * side, c);
    }
}
fn crown(p: Vec2, s: f32) {
    for (radius, c) in [(7.2, INK), (6.1, AMBER), (5., Color::from_hex(0x9d231d))] {
        draw_circle(p.x, p.y, radius * s, c);
    }
    let base = p + Vec2::Y * s * 1.3;
    for x in [-1., 0., 1.] {
        let peak = p + vec2(3.9 * x, if x == 0. { -4.3 } else { -2.1 }) * s;
        draw_triangle(
            peak,
            base - Vec2::X * s * 2.8,
            base + Vec2::X * s * 2.8,
            AMBER,
        );
    }
    draw_rectangle(p.x - 2.7 * s, p.y + 1.7 * s, 5.4 * s, 1.15 * s, AMBER);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_terrain_softens_even_on_fully_discovered_land() {
        assert_eq!(compact_fade(Vec2::ZERO), 1.);
        assert_eq!(compact_fade(vec2(0.16, -0.10)), 1.);
        assert_eq!(compact_fade(vec2(0.39, 0.39)), 0.);
        assert_eq!(compact_fade(vec2(0., -0.50)), 0.);
        assert!(compact_fade(vec2(0.48, 0.)) < 0.02);
        for i in 0..50 {
            let x = i as f32 * 0.01;
            let a = compact_fade(vec2(x, 0.));
            let b = compact_fade(vec2(x + 0.01, 0.));
            assert!(a >= b && a - b < 0.051);
            assert_eq!(a, compact_fade(vec2(0., -x)));
        }
    }

    #[test]
    fn target_holds_across_near_ties_and_prefers_an_active_fight() {
        let mut g = Game::new(7);
        g.enemies.retain(|e| e.kind == 3);
        g.enemies.truncate(2);
        let a = g.enemies[0].id;
        let b = g.enemies[1].id;
        let pick = |g: &Game, held| choose(g, held).unwrap().id;
        g.enemies[0].pos = vec2(-8., 0.);
        g.enemies[1].pos = vec2(9., 0.);
        assert_eq!(pick(&g, None), a);
        g.pos = Vec2::X;
        assert_eq!(pick(&g, Some(a)), a);
        g.pos = Vec2::X * 3.;
        assert_eq!(pick(&g, Some(a)), b);
        g.enemies[0].awake = true;
        assert_eq!(pick(&g, Some(b)), a);
        g.pos.x = 3.2;
        assert_eq!(pick(&g, Some(a)), a);
        g.enemies[0].hp = 0.;
        assert_eq!(pick(&g, Some(a)), b);
        g.enemies.remove(0);
        assert_eq!(pick(&g, Some(b)), b);
    }

    #[test]
    fn main_is_last_unless_already_dead() {
        let mut g = Game::new(7);
        g.pos = vec2(0., 189.);
        let first = choose(&g, None).unwrap();
        assert_eq!(first.kind, 3);
        let id = first.id;
        for e in &mut g.enemies {
            if e.kind == 3 {
                e.hp = 0.;
            }
        }
        let boss = choose(&g, Some(id)).unwrap();
        assert_eq!(boss.kind, 4);
        let final_id = boss.id;
        g.result = 1;
        assert!(choose(&g, Some(final_id)).is_none());
        g.result = 0;
        g.hp = 0.;
        assert!(choose(&g, None).is_none());
        let mut g = Game::new(7);
        g.enemies.iter_mut().find(|e| e.kind == 4).unwrap().hp = 0.;
        assert!(revealed(&g));
        assert_eq!(choose(&g, Some(final_id)).unwrap().kind, 3);
        g.enemies.retain(|e| e.kind != 3);
        assert!(choose(&g, None).is_none());
    }

    #[test]
    fn aiming_across_the_expanded_map_does_not_recenter_the_player() {
        let hero = vec2(27., -35.);
        let extent = vec2(180., 100.);
        for goal in [vec2(70., 210.), vec2(-300., -35.), vec2(27., -205.)] {
            let at = rim(hero, goal, extent);
            assert!(((at.abs() / extent).max_element() - 1.).abs() < 0.001);
            assert!((at - hero).normalize().distance((goal - hero).normalize()) < 0.001);
        }
        let q = hero + vec2(0., -1.);
        let tag = badge(q, extent, &[hero], 1.3);
        assert!(hero.distance(tag) >= 18. * 1.3);
        assert!(badge(q, extent, &[hero, tag], 1.3).distance(tag) >= 18. * 1.3);
    }

    #[test]
    fn guardian_markers_never_explore_other_ground() {
        let mut game = Game::new(7);
        let mut fog = Fog::new();
        let mut bytes = vec![0; SIDE * SIDE * 4];
        fog.visit(game.pos, &mut bytes);
        assert!(fog.seen(game.pos));
        let size = vec2(480., 300.);
        let before = fog.fit(&game, size, true);
        assert_eq!(before.0, Vec2::ZERO);
        let snapshot = fog.depths.clone();
        let guide = choose(&game, None).unwrap();
        assert!(!fog.seen(guide.pos));
        assert_eq!(fog.fit(&game, size, true), before);
        game.enemies.retain(|e| e.kind != 4);
        assert!(revealed(&game));
        let (centre, scale) = fog.fit(&game, size, true);
        for g in game.enemies.iter().filter(|e| e.kind == 3) {
            assert!(((g.pos - centre).abs() * scale).cmplt(size * 0.5).all());
            assert!(!fog.seen(g.pos));
        }
        assert_eq!(snapshot, fog.depths);
        for p in [
            vec2(0., 210.),
            vec2(0., -28.),
            vec2(-64., 132.),
            vec2(64., 132.),
        ] {
            fog.visit(p, &mut bytes);
            assert!(fog.seen(p));
        }
        assert!(!fog.seen(vec2(0., 89.)));
    }

    #[test]
    fn shared_heading_indicators_stay_apart() {
        let mut used = vec![];
        for _ in 0..8 {
            let pos = bearing(-Vec2::Y, vec2(50., 42.), &used, 1.);
            assert!(used.iter().all(|q| pos.distance_squared(*q) >= 81.));
            used.push(pos);
        }
    }
}
