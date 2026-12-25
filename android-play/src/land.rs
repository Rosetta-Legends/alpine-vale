//! Alpine Vale at a fixed 52-degree pitch. The offline Rust bake reads the desktop
//! meshes, their placements, collision circles and the same branching trail network.
use macroquad::prelude::*;
use std::cell::Cell;
#[path = "land/moon.rs"]
mod moon;
#[path = "land/brook.rs"]
mod brook;
#[path = "land/wakes.rs"]
mod wakes;
#[path = "land/canopy.rs"]
mod canopy;
#[path = "land/turf.rs"]
mod turf;

const FORESHORTEN: f32 = 0.788;
/// How see-through a tree gets at most while it covers her (1 = solid).
pub const TREE_FLOOR: f32 = 0.50;
/// Enemies and drops this close to her may thin the tree that hides them.
pub const TREE_WATCH: f32 = 6.;
const PATHS: &[u8] = include_bytes!("../assets/land/paths.bin");
const SOLIDS: &[u8] = include_bytes!("../assets/land/solids.bin");
const FRAMES: &[u8] = include_bytes!("../assets/land/frames.bin");
const PROPS: &[u8] = include_bytes!("../assets/land/props.bin");

fn records<const N: usize>(data: &[u8]) -> impl Iterator<Item = [f32; N]> + '_ {
    data.chunks_exact(N * 4).map(|row| {
        std::array::from_fn(|i| f32::from_le_bytes(row[i * 4..i * 4 + 4].try_into().unwrap()))
    })
}

/// Coordinates are metres right, then forward. The high bit records the
/// tread separately from the softer wash of soil on either side of it.
fn soil(x: i32, y: i32) -> (u8, u8) {
    if !(-360..=360).contains(&x) || !(-240..=1344).contains(&y) {
        return (0, 0);
    }
    let i = 2 * ((y + 240) * 721 + x + 360) as usize;
    (PATHS[i], PATHS[i + 1])
}

pub fn path(p: Vec2) -> bool {
    soil((p.x * 6.).round() as i32, (p.y * 6.).round() as i32).0 & 128 != 0
}

// A 4 m square spans 24 steps in the baked dirt mask. Include its far
// edge in both neighbours to avoid clipping faint shoulders at tile joins.
struct TrailTiles([u32; 66]);
impl TrailTiles {
    fn new() -> Self {
        Self(std::array::from_fn(|row| {
            let y = (row as i32 - 10) * 24;
            let mut bits = 0;
            for column in 0..30 {
                let x = (column - 15) * 24;
                if (y..=y + 24).any(|j| (x..=x + 24).any(|i| soil(i, j).0 != 0)) {
                    bits |= 1 << column;
                }
            }
            bits
        }))
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        (-15..15).contains(&x)
            && (-10..56).contains(&y)
            && self.0[(y + 10) as usize] & (1 << (x + 15)) != 0
    }
}

#[derive(Clone, Copy)]
struct Obstacle {
    center: Vec2,
    radii: Vec2,
}

impl Obstacle {
    fn rock(base: Vec2, size: Vec2) -> Self {
        // Rock art is anchored 63% down the sprite. Keep room for boots
        // beyond the top as well as the visible sides of the boulder.
        let depth = size.y / FORESHORTEN;
        Self {
            center: base + Vec2::Y * (depth * 0.13),
            radii: size * vec2(0.48, 0.5 / FORESHORTEN) + Vec2::splat(0.23),
        }
    }
}

// Share the same small trunk footprint for running, rolling, knockback and AI.
// The extra clearance around rock art stays exclusive to the player.
fn bases() -> &'static [[f32; 3]] {
    static BASES: std::sync::OnceLock<Vec<[f32; 3]>> = std::sync::OnceLock::new();
    BASES.get_or_init(|| records::<3>(SOLIDS).chain(moon::trunks()).collect())
}

fn obstacles() -> &'static [Obstacle] {
    static SHAPES: std::sync::OnceLock<Vec<Obstacle>> = std::sync::OnceLock::new();
    SHAPES.get_or_init(|| {
        let mut shapes = Vec::new();
        let rocks: Vec<_> = records::<9>(PROPS).filter(|row| row[1] <= 6.).map(Plant::new).collect();
        for &[x, y, r] in bases() {
            let center = vec2(x, y);
            let shape = match rocks.iter().find(|p| p.foot == center) {
                Some(rock) => Obstacle::rock(center, rock.rock_size()),
                None => Obstacle { center, radii: Vec2::splat(r + 0.24) },
            };
            shapes.push(shape);
        }
        shapes.extend(moon::outcrops().map(|(p, size)| Obstacle::rock(p, size)));
        shapes
    })
}

// Conservative footprints for routing to loot. Include both sets of
// collision bounds, since the final position resolves against both.
pub(crate) fn blocking_bounds() -> impl Iterator<Item = (Vec2, Vec2)> {
    let physical = bases().iter().map(|&[x, y, r]| (vec2(x, y), Vec2::splat(r + 0.24)));
    physical.chain(obstacles().iter().map(|o| (o.center, o.radii)))
}

pub fn resolve(mut pos: Vec2) -> Vec2 {
    for _ in 0..4 {
        let mut moved = false;
        for &[x, y, r] in bases() {
            let away = pos - vec2(x, y);
            let radius = r + 0.24;
            if away.length_squared() < radius * radius {
                let normal = if away.length_squared() > 1e-8 {
                    away.normalize()
                } else {
                    Vec2::X
                };
                pos = vec2(x, y) + normal * (radius + 0.001);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    pos
}

/// The hero needs extra clearance on the camera's far side of a boulder.
/// Keep this out of the navigation and loot tests that use the physical base.
pub fn clear_rocks(mut pos: Vec2) -> Vec2 {
    for _ in 0..8 {
        let mut moved = false;
        for &Obstacle { center, radii } in obstacles() {
            let away = pos - center;
            if away.x.abs() >= radii.x || away.y.abs() >= radii.y {
                continue;
            }
            let local = away / radii;
            if local.length_squared() < 1. {
                pos = center + radii * local.normalize_or(Vec2::X) * 1.001;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    pos
}

#[derive(Clone, Copy)]
struct View {
    hero: Vec2,
    origin: Vec2,
    ppm: f32,
    time: f32,
    min: Vec2,
    max: Vec2,
}

/// Physical contact is always measured at the world-space feet. Items can
/// be seen through leaves but never push a shrub or activate a flower.
#[derive(Clone, Copy)]
pub(crate) struct Subject {
    foot: Vec2,
    height: f32,
}

impl Subject {
    pub(crate) fn actor(foot: Vec2, height: f32) -> Self {
        Self { foot, height }
    }
    pub(crate) fn item(foot: Vec2) -> Self {
        Self { foot, height: 0. }
    }
}

#[derive(Default, Clone, Copy)]
struct Contact {
    strength: f32,
    push: f32,
}

fn contact(root: Vec2, width: f32, subjects: &[Subject]) -> Contact {
    // Only the central, rooted part of a clump is solid. Its outermost
    // leaves and the transparent padding on the atlas are not collision.
    let spread = vec2(0.34, 0.19) * width;
    let mut best = Contact::default();
    for body in subjects {
        if body.height == 0. {
            continue;
        }
        let delta = root - body.foot;
        let reach = spread + Vec2::splat((body.height * 0.095).min(0.35));
        if delta.x.abs() >= reach.x || delta.y.abs() >= reach.y {
            continue;
        }
        let q = delta / reach;
        let d2 = q.length_squared();
        if d2 < 1. {
            let strength = smooth(1. - d2);
            if strength > best.strength {
                best = Contact { strength, push: strength * (q.x * 3.2).clamp(-1., 1.) };
            }
        }
    }
    best
}

impl View {
    fn new(hero: Vec2, origin: Vec2, ppm: f32, time: f32, screen: Vec2) -> Self {
        let lo = hero - vec2(origin.x, (screen.y - origin.y) / FORESHORTEN) / ppm;
        let hi = hero + vec2(screen.x - origin.x, origin.y / FORESHORTEN) / ppm;
        Self {
            hero,
            origin,
            ppm,
            time,
            min: lo,
            max: hi,
        }
    }
    fn project(self, p: Vec2) -> Vec2 {
        self.origin + (p - self.hero) * vec2(1., -FORESHORTEN) * self.ppm
    }
}

fn smooth(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn shade(p: Vec2, t: f32) -> f32 {
    // Slow bands of moving cloud shade in world space.
    let cover = (p.x * 0.39 + p.y * 0.32 + t * 0.41).sin()
        + (p.x * 0.66 - p.y * 0.35 + t * 0.33).sin() * 0.56
        + (p.y * 0.82 + p.x * 0.21 - t * 0.26).cos() * 0.29;
    0.98 - 0.27 * smooth(0.48 + cover * 0.36)
}

struct Frame {
    source: Rect,
    pivot: Vec2,
    ppm: f32,
}
#[derive(Clone, Copy, Default)]
struct Spring {
    lean: f32,
    velocity: f32,
    last: f32,
}
impl Spring {
    fn step(&mut self, target: f32, time: f32) -> f32 {
        let dt = time - self.last;
        self.last = time;
        if !(0. ..=0.25).contains(&dt) {
            self.lean = 0.;
            self.velocity = 0.;
        }
        if target == 0. && self.lean.abs() < 0.001 && self.velocity.abs() < 0.01 {
            self.lean = 0.;
            self.velocity = 0.;
            return 0.;
        }
        let (k, damping) = if target != 0. { (32., 0.88) } else { (21., 0.93) };
        let delta_t = dt.clamp(0., 0.1);
        let n = (delta_t * 120.).ceil().max(1.) as usize;
        let h = delta_t / n as f32;
        for _ in 0..n {
            let force = (target - self.lean) * (k * k) - self.velocity * (2. * damping * k);
            self.velocity += force * h;
            self.lean = (self.lean + self.velocity * h).clamp(-1., 1.);
        }
        self.lean
    }
}

struct Plant {
    frame: usize,
    kind: u8,
    foot: Vec2,
    size: Vec2,
    height: f32,
    radius: f32,
    seed: f32,
    spring: Cell<Spring>,
}
impl Plant {
    fn new([frame, kind, x, y, w, h, height, radius, seed]: [f32; 9]) -> Self {
        Self {
            frame: frame as usize,
            kind: kind as u8,
            foot: vec2(x, y),
            size: vec2(w, h),
            height,
            radius,
            seed,
            spring: Cell::default(),
        }
    }
    fn tree(&self) -> bool {
        (7..=10).contains(&self.kind)
    }
    fn crown_size(&self) -> Vec2 {
        vec2(self.radius * 2.04, self.height * 0.66 + self.radius * 0.60)
    }
    fn rock_size(&self) -> Vec2 {
        vec2(2.13 * self.radius, (1.02 * self.radius + self.height * 0.68).max(0.5))
    }
    fn brush(&self) -> bool {
        matches!(self.kind, 11 | 12 | 23..)
    }
}

pub struct Land {
    habitat: moon::Habitat,
    brook: brook::Brook,
    wakes: wakes::Wakes,
    meadow: Texture2D,
    trail: Texture2D,
    turf: turf::Turf,
    tiles: TrailTiles,
    grove: Texture2D,
    frames: Vec<Frame>,
    plants: Vec<Plant>,
}

impl Land {
    pub fn load() -> Self {
        let texture = |bytes: &[u8]| {
            let texture = Texture2D::from_file_with_format(bytes, None);
            texture.set_filter(FilterMode::Linear);
            texture
        };
        Self {
            habitat: moon::Habitat::new(),
            brook: brook::Brook::new(),
            wakes: wakes::Wakes::new(),
            meadow: moon::meadow(),
            trail: texture(include_bytes!("../assets/vale/pathbed.jpg")),
            turf: turf::Turf::default(),
            tiles: TrailTiles::new(),
            grove: texture(include_bytes!("../assets/land/grove.png")),
            frames: records::<7>(FRAMES)
                .map(|[x, y, w, h, ox, oy, ppm]| Frame {
                    source: Rect::new(x, y, w, h),
                    pivot: vec2(ox, oy),
                    ppm,
                })
                .collect(),
            plants: records::<9>(PROPS).map(Plant::new).collect(),
        }
    }

    /// A single small mesh is reused per visible tile. Omit empty soil
    /// triangles so looking across the meadows costs little overdraw.
    fn floor(&self, view: View, dirt: bool, quiet: f32) {
        let (tex, span, n) = if dirt {
            (&self.trail, 4, 24)
        } else {
            // Halve blade size, preserving the lighting sample density per metre.
            (&self.meadow, 4, 10)
        };
        let mut tile = Mesh {
            vertices: Vec::with_capacity(625),
            indices: Vec::with_capacity(3456),
            texture: Some(tex.clone()),
        };
        let from = (view.min / span as f32).floor().as_ivec2();
        let to = (view.max / span as f32).floor().as_ivec2();
        let stride = n + 1;
        for ty in from.y..=to.y {
            for tx in from.x..=to.x {
                if dirt && !self.tiles.contains(tx, ty) {
                    continue;
                }
                tile.vertices.clear();
                tile.indices.clear();
                let corner = vec2((tx * span) as f32, (ty * span) as f32);
                let spots = self.turf.tile(dirt, tx, ty, span, n);
                for j in 0..=n {
                    for i in 0..=n {
                        let mut uv = vec2(i as f32, j as f32) / n as f32;
                        let p = corner + uv * span as f32;
                        let at = view.project(p);
                        let mut color = spots[(j * stride + i) as usize].colour(view.time);
                        // Relax the contrast of the whole clearing during encounters.
                        // There is no light source following individual footsteps.
                        if quiet > 0. {
                            let mix = quiet * 0.26;
                            for (c, mid) in color[..3].iter_mut().zip([224.,230.,233.]) {
                                *c = (*c as f32 * (1. - mix) + mid * mix) as u8;
                            }
                        }
                        if dirt && tx & 1 != 0 { uv.x = 1. - uv.x; }
                        if dirt && ty & 1 != 0 { uv.y = 1. - uv.y; }
                        let mut v = Vertex::new2(at.extend(0.), vec2(uv.x, 1. - uv.y), WHITE);
                        v.color = color;
                        tile.vertices.push(v);
                        if i == 0 || j == 0 {
                            continue;
                        }
                        let d = (j * stride + i) as u16;
                        let c = d - 1;
                        let a = c - stride as u16;
                        let b = a + 1;
                        if dirt
                            && [a, b, c, d]
                                .iter()
                                .all(|q| tile.vertices[*q as usize].color[3] == 0)
                        {
                            continue;
                        }
                        tile.indices.extend_from_slice(&[a, c, b, b, c, d]);
                    }
                }
                if !tile.indices.is_empty() {
                    draw_mesh(&tile);
                }
            }
        }
    }

    fn draw(&self, view: View, shadow: bool, front: bool, subjects: &[Subject]) {
        // The exporter sorts by descending distance up the field. Restrict
        // the slice to the viewport plus the tallest crowns and their shadows.
        let begin = self.plants.partition_point(|p| p.foot.y > view.max.y + 7.);
        let end = self.plants.partition_point(|p| p.foot.y > view.min.y - 14.);
        // Merge both sets of crowns in root depth order. Shadows always
        // stay under the actors, even when a crown crosses in front.
        let mut landmarks = self.habitat.landmarks(view, front, shadow).peekable();
        for plant in &self.plants[begin..end] {
            while landmarks.peek().is_some_and(|s| s.pos.y > plant.foot.y) {
                self.habitat.landmark(landmarks.next().unwrap(), view, subjects);
            }
            // Only trees have an overhead canopy. Keep low brush and solid
            // stone under the actor pass, even at the edge of a dodge.
            if !shadow && (plant.tree() && plant.foot.y < view.hero.y) != front {
                continue;
            }
            let reach = if plant.tree() {
                (plant.crown_size().y / FORESHORTEN).max(plant.height * 0.9 + 2.)
            } else {
                plant.radius * 2.8 + 0.7
            };
            if plant.foot.x < view.min.x - reach
                || plant.foot.x > view.max.x + reach
                || plant.foot.y < view.min.y - reach
                || plant.foot.y > view.max.y + reach
            {
                continue;
            }
            if plant.kind > 10 && moon::submerged(plant.foot) {
                continue;
            }
            if !shadow && plant.kind <= 10 {
                self.habitat.solid(plant, view, if front { subjects } else { &[] });
                continue;
            }
            let frame = &self.frames[plant.frame + usize::from(shadow)];
            let root = view.project(plant.foot);
            let scale = plant.size * (view.ppm / frame.ppm)
                * if plant.kind > 10 { 0.76 } else { 1. };
            let mut angle = 0.;
            let mut color = WHITE;
            if !shadow {
                let lit = moon::plant_tint(plant.foot, view.time, plant.seed);
                color = Color::new(lit.x, lit.y, lit.z, 1.);
                if plant.brush() {
                    let width = frame.source.w * plant.size.x * 0.76 / frame.ppm;
                    let near = smooth(1. - plant.foot.distance(view.hero) / (1. + width * 0.55).min(2.4));
                    let light = lit.lerp(Vec3::ONE, 0.52 * near);
                    color = Color::new(light.x, light.y, light.z, 1.);
                    let push = contact(plant.foot, width, subjects).push;
                    let mut spring = plant.spring.get();
                    angle = spring.step(push, view.time) * 0.145;
                    plant.spring.set(spring);
                }
            } else if plant.kind > 10 {
                color.a = 0.4;
            }
            gl_use_default_material();
            let at = root - frame.pivot * scale;
            let size = vec2(frame.source.w, frame.source.h) * scale;
            draw_texture_ex(
                &self.grove,
                at.x,
                at.y,
                color,
                DrawTextureParams {
                    source: Some(frame.source),
                    dest_size: Some(size),
                    pivot: Some(root),
                    rotation: angle,
                    ..Default::default()
                },
            );
        }
        for tree in landmarks {
            self.habitat.landmark(tree, view, subjects);
        }
        gl_use_default_material();
    }

    pub fn ground(&self, hero: Vec2, centre: Vec2, ppm: f32, time: f32, screen: Vec2, subjects: &[Subject]) {
        let view = View::new(hero, centre, ppm, time, screen);
        let quiet = subjects.iter().skip(1).filter(|s| s.height > 0.)
            .map(|s| smooth((TREE_WATCH - s.foot.distance(hero)) / 2.))
            .fold(0_f32, f32::max);
        self.floor(view, false, quiet);
        self.floor(view, true, quiet);
        self.brook.draw(view, &self.habitat);
        self.wakes.draw(view);
        self.draw(view, true, false, subjects);
        self.habitat.undergrowth(view, subjects);
        self.draw(view, false, false, subjects);
        self.habitat.sunlight(view);
        gl_use_default_material();
    }

    pub fn foreground(&self, hero: Vec2, centre: Vec2, ppm: f32, time: f32, screen: Vec2, subjects: &[Subject]) {
        let view = View::new(hero, centre, ppm, time, screen);
        self.wakes.waterline(view);
        self.brook.spray(view);
        self.draw(view, false, true, subjects);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fork_and_camps_share_the_tread() {
        for (y, x) in [
            (0., 0.),
            (4., 0.65),
            (7., -2.9),
            (9., 4.4),
            (10., -34.),
            (14., 36.),
            (24., 0.),
            (65., 0.),
            (106., 0.),
            (147., 0.),
            (53., -37.),
            (94., -32.),
            (138., -41.),
            (173., -33.),
            (49., 32.),
            (89., 41.),
            (132., 33.),
            (169., 37.),
            (189., 0.),
            (200., 0.),
        ] {
            let p = vec2(x, y);
            assert!(path(p), "{p:?}");
            assert_eq!(resolve(p), p);
        }
        assert!(!path(vec2(0., 8.)));
    }

    #[test]
    fn scenery_keeps_baked_order_and_collisions() {
        let count = records::<7>(FRAMES).count();
        let mut last = f32::INFINITY;
        for plant in records::<9>(PROPS).map(Plant::new) {
            assert!(plant.foot.y <= last);
            last = plant.foot.y;
            assert!(plant.frame + 1 < count);
        }
        for [x, y, r] in records::<3>(SOLIDS) {
            let base = vec2(x, y);
            assert!(resolve(base).distance(base) > r);
        }
    }

    #[test]
    fn landmark_trunks_block_feet_but_let_the_mage_walk_behind_them() {
        assert_eq!(moon::trunks().count(), 7);
        for [x, y, radius] in moon::trunks() {
            let center = vec2(x, y);
            for dir in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                let p = center + dir * 0.12;
                assert!(resolve(p).distance(center) >= radius + 0.24);
                assert!(clear_rocks(p).distance(center) >= radius + 0.24);
            }
        }
        let behind = vec2(-7., 14.2);
        assert_eq!(resolve(clear_rocks(behind)), behind);
    }

    #[test]
    fn mage_clears_the_visible_back_and_sides_of_boulders() {
        let mut checked = 0;
        for p in records::<9>(PROPS).filter(|r| r[1] <= 6.).map(Plant::new) {
            if !records::<3>(SOLIDS).any(|[x, y, _]| p.foot == vec2(x, y)) {
                continue;
            }
            let size = p.rock_size();
            let obstacle = Obstacle::rock(p.foot, size);
            let top = p.foot.y + 0.63 * size.y / FORESHORTEN;
            let behind = resolve(clear_rocks(vec2(p.foot.x, top)));
            assert!(((behind - obstacle.center) / obstacle.radii).length() >= 0.999,
                    "overlap near {:?}", p.foot);
            assert!(behind.y > top + 0.18 || (behind.x - p.foot.x).abs() > size.x * 0.32);
            checked += 1;
        }
        assert!(checked > 40);
        let ford = vec2(-4.9, 1.2);
        assert!(clear_rocks(ford).distance(ford) > 0.6);
    }

    #[test]
    fn brush_restores_after_contact() {
        let root = vec2(4.2, 2.1);
        let boot = Subject::actor(root - Vec2::X * 0.17, 1.88);
        let item = Subject::item(root);
        let other = Subject::actor(root + vec2(0.3, 0.5), 1.62);
        let rest = contact(root, 1., &[item, other]);
        let touch = contact(root, 1., &[item, boot, other]);
        assert_eq!(rest.strength, 0.);
        assert_eq!(touch.push, contact(root, 1., &[boot]).push);
        for hz in [30, 60, 120] {
            let mut s = Spring::default();
            for f in 0..hz {
                assert_eq!(s.step(rest.push, f as f32 / hz as f32), 0.);
            }
            for f in hz..2 * hz {
                s.step(touch.push, f as f32 / hz as f32);
            }
            assert!(s.lean > 0.7);
            for f in 2 * hz..3 * hz {
                s.step(rest.push, f as f32 / hz as f32);
            }
            assert_eq!(s.lean, 0.);
        }
    }

    #[test]
    fn dirt_centers_remain_walkable() {
        let tiles = TrailTiles::new();
        for y in -168..=1260 {
            for x in -360..=360 {
                if soil(x, y).0 > 0 {
                    assert!(tiles.contains(x.div_euclid(24), y.div_euclid(24)));
                    assert!(tiles.contains((x - 1).div_euclid(24), (y - 1).div_euclid(24)));
                }
                if soil(x, y).0 < 250 {
                    continue;
                }
                let p = vec2(x as f32, y as f32) / 6.;
                assert_eq!(resolve(p), p, "collision {p:?}");
                assert_eq!(clear_rocks(p), p, "rock across trail {p:?}");
            }
        }
    }
}
