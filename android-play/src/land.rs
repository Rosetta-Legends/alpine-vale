//! Alpine Vale at a fixed 52-degree pitch. The offline Rust bake reads the desktop
//! meshes, their placements, collision circles and the same branching trail network.
use macroquad::prelude::*;
use std::cell::Cell;

const FORESHORTEN: f32 = 0.788;
/// How see-through a tree gets at most while it covers her (1 = solid).
pub const TREE_FLOOR: f32 = 0.55;
/// Seconds for a tree to go all the way between solid and TREE_FLOOR.
pub const TREE_EASE: f32 = 0.45;
// A tree thins only where it really covers a body on screen.
const TREE_PAD: f32 = 0.15;
const TREE_BAND: f32 = 0.6;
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

pub fn resolve(mut pos: Vec2) -> Vec2 {
    for _ in 0..4 {
        let mut moved = false;
        for [x, y, r] in records::<3>(SOLIDS) {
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

#[derive(Clone, Copy)]
struct View {
    hero: Vec2,
    origin: Vec2,
    ppm: f32,
    time: f32,
    min: Vec2,
    max: Vec2,
}

/// The drawn opacity of one tree, eased toward its target over game time.
#[derive(Clone, Copy)]
struct Fade {
    value: f32,
    last: f32,
}
impl Default for Fade {
    fn default() -> Self {
        Self { value: 1., last: 0. }
    }
}
impl Fade {
    fn step(&mut self, target: f32, time: f32) -> f32 {
        let dt = time - self.last;
        self.last = time;
        if dt < 0. {
            // A new run: start solid, never pop.
            self.value = 1.;
        } else if dt > 0.25 {
            // Off screen for a while: it shows up as it should be.
            self.value = target;
        } else {
            let rate = (1. - TREE_FLOOR) / TREE_EASE;
            self.value += (target - self.value).clamp(-rate * dt, rate * dt);
        }
        self.value
    }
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
    lean: Vec2,
    velocity: Vec2,
    last: f32,
}
impl Spring {
    fn step(&mut self, delta: Vec2, radius: f32, time: f32) -> Vec2 {
        let dt = time - self.last;
        self.last = time;
        if dt > 0.25 || dt < 0. {
            self.lean = Vec2::ZERO;
            self.velocity = Vec2::ZERO;
        }
        let depth = radius - delta.length();
        let (target, k, damping) = if depth > 0. {
            let axis = if delta.length_squared() > 0.001 {
                delta.normalize()
            } else {
                Vec2::X
            };
            (axis * (0.90 * smooth(depth / (radius * 0.66))), 32., 0.82)
        } else {
            (Vec2::ZERO, 15., 0.46)
        };
        let delta_t = dt.clamp(0., 0.1);
        let n = (delta_t * 120.).ceil().max(1.) as usize;
        let h = delta_t / n as f32;
        for _ in 0..n {
            let force = (target - self.lean) * (k * k) - self.velocity * (2. * damping * k);
            self.velocity += force * h;
            self.lean = (self.lean + self.velocity * h).clamp_length_max(0.96);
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
    fade: Cell<Fade>,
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
            fade: Cell::default(),
        }
    }
    fn tree(&self) -> bool {
        (7..=10).contains(&self.kind)
    }
    fn brush(&self) -> bool {
        matches!(self.kind, 11 | 12 | 23..)
    }
    /// How see-through this tree should be for a body standing at `body`.
    fn opacity(&self, body: Vec2) -> f32 {
        if !self.tree() {
            return 1.;
        }
        let delta = body - self.foot;
        if delta.y < 0. {
            // She stands in front of it: the tree never hides her.
            return 1.;
        }
        // Test the trunk and two levels of crown against the camera ray.
        // The whole tree is depth-resolved once in the bake, so every
        // overlapping branch together still shows a covered body.
        let mut gap = f32::MAX;
        for (level, width, depth) in [(0.23, 0.17, 0.27), (0.59, 1., 0.39), (0.83, 0.67, 0.22)] {
            let r = width * self.radius + TREE_PAD;
            // The baked crown reaches well below its foot on screen (seen in
            // film stills), so its height stays as the bake measured it.
            let y = depth * self.height + 0.80;
            let delta_y = delta.y * FORESHORTEN + 0.52 - level * self.height * 0.616;
            gap = gap.min(vec2(delta.x, delta_y * r / y).length() - r);
        }
        // The fade runs over the first TREE_BAND of real overlap, never before it.
        TREE_FLOOR + (1. - TREE_FLOOR) * smooth(1. + gap / TREE_BAND)
    }

    /// The target for this frame: her, or an enemy or drop near her that it hides.
    fn target(&self, hero: Vec2, near: &[Vec2]) -> f32 {
        near.iter().fold(self.opacity(hero), |o, &p| o.min(self.opacity(p)))
    }
}

pub struct Land {
    meadow: Texture2D,
    trail: Texture2D,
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
            meadow: texture(include_bytes!("../assets/land/meadow.jpg")),
            trail: texture(include_bytes!("../assets/land/trail.jpg")),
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
    fn floor(&self, view: View, dirt: bool) {
        let (tex, span, n) = if dirt {
            (&self.trail, 4, 24)
        } else {
            (&self.meadow, 12, 18)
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
                for j in 0..=n {
                    for i in 0..=n {
                        let mut uv = vec2(i as f32, j as f32) / n as f32;
                        let p = corner + uv * span as f32;
                        let at = view.project(p);
                        let color = if dirt {
                            let (cover, value) = soil(tx * n + i, ty * n + j);
                            let a = cover & 127;
                            let light = if a == 0 {
                                0.74
                            } else {
                                (value as f32 / 255.) * shade(p, view.time)
                            };
                            [
                                (light * 255.) as u8,
                                (light * 253.) as u8,
                                (light * 249.) as u8,
                                (a as f32 * 2.06) as u8,
                            ]
                        } else {
                            let sun = shade(p, view.time);
                            let gust = (p.x * 1.5 + p.y * 1.1 + view.time * 2.1).sin();
                            // Anchor the tile boundaries to keep wind seamless.
                            let free = uv * (Vec2::ONE - uv);
                            uv += vec2(0.004, 0.002) * free * gust;
                            let dry =
                                (p.x * 0.97 - p.y * 0.65).sin() * (p.x * 0.21 + p.y * 0.55).sin();
                            [
                                (sun * (237. + 17. * dry)) as u8,
                                (sun * (234. + 5. * dry)) as u8,
                                (sun * 250.) as u8,
                                255,
                            ]
                        };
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

    fn draw(&self, view: View, shadow: bool, front: bool, near: &[Vec2]) {
        // The exporter sorts by descending distance up the field. Restrict
        // the slice to the viewport plus the tallest crowns and their shadows.
        let begin = self.plants.partition_point(|p| p.foot.y > view.max.y + 7.);
        let end = self.plants.partition_point(|p| p.foot.y > view.min.y - 14.);
        for plant in &self.plants[begin..end] {
            if !shadow && (plant.foot.y < view.hero.y) != front {
                continue;
            }
            let reach = if plant.tree() {
                plant.height * 0.9 + 2.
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
            let frame = &self.frames[plant.frame + usize::from(shadow)];
            let root = view.project(plant.foot);
            let mut scale = plant.size * (view.ppm / frame.ppm);
            let mut angle = 0.;
            let mut color = WHITE;
            if !shadow {
                let lit = (shade(plant.foot, view.time) * 1.05 + plant.seed * 0.1).min(1.);
                let mut fade = plant.fade.get();
                let alpha = fade.step(plant.target(view.hero, near), view.time);
                plant.fade.set(fade);
                color = Color::new(lit, lit, lit, alpha);
                let phase = view.time * 1.33 + plant.seed * 39. + plant.foot.x * 0.22;
                if plant.tree() {
                    angle = 0.006 * phase.sin() + 0.002 * (phase * 2.23).sin();
                } else if plant.brush() {
                    let mut spring = plant.spring.get();
                    let lean = spring.step(plant.foot - view.hero, plant.radius + 0.28, view.time);
                    plant.spring.set(spring);
                    angle = lean.x * 0.48 + 0.029 * phase.sin();
                    scale.y *= 1. + 0.24 * lean.y - 0.20 * lean.length_squared();
                }
            }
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
    }

    /// `near`: living enemies and drops within TREE_WATCH of her; a tree hiding
    /// one of them thins as it would for her.
    pub fn ground(&self, hero: Vec2, centre: Vec2, ppm: f32, time: f32, screen: Vec2, near: &[Vec2]) {
        let view = View::new(hero, centre, ppm, time, screen);
        self.floor(view, false);
        self.floor(view, true);
        self.draw(view, true, false, near);
        self.draw(view, false, false, near);
    }

    pub fn foreground(&self, hero: Vec2, centre: Vec2, ppm: f32, time: f32, screen: Vec2, near: &[Vec2]) {
        self.draw(View::new(hero, centre, ppm, time, screen), false, true, near);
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
    fn trees_fade_as_one_and_rocks_stay_intact() {
        let count = records::<7>(FRAMES).count();
        let mut last = f32::INFINITY;
        for plant in records::<9>(PROPS).map(Plant::new) {
            assert!(plant.foot.y <= last);
            last = plant.foot.y;
            assert!(plant.frame + 1 < count);
            // Straight behind it, somewhere she is fully covered.
            let deepest = (1..=1200)
                .map(|i| plant.opacity(plant.foot + Vec2::Y * (plant.height * i as f32 / 1200.)))
                .fold(1f32, f32::min);
            // A crown narrower than the fade band only ever covers her in part.
            if !plant.tree() {
                assert_eq!(deepest, 1.);
            } else if plant.radius + TREE_PAD >= TREE_BAND + 0.05 {
                assert!((deepest - TREE_FLOOR).abs() < 0.002, "{deepest}");
            } else {
                assert!(deepest < 1. && deepest >= TREE_FLOOR);
            }
            assert_eq!(plant.opacity(plant.foot - Vec2::Y * 2.), 1.);
            assert_eq!(plant.opacity(plant.foot + vec2(12., 2.)), 1.);
        }
        for [x, y, r] in records::<3>(SOLIDS) {
            let base = vec2(x, y);
            assert!(resolve(base).distance(base) > r);
        }
    }

    #[test]
    fn trees_stay_solid_unless_they_really_cover_her() {
        let mut trees = 0;
        for plant in records::<9>(PROPS).map(Plant::new).filter(Plant::tree) {
            trees += 1;
            // Walking past on either side, 1 m clear of where the crown is
            // on screen, and in front of it: the tree stays solid.
            let clear = plant.radius + TREE_PAD + 1.;
            for side in [-1., 1.] {
                for ahead in [0.05, 0.3, 0.6] {
                    let p = plant.foot + vec2(side * clear, ahead);
                    assert_eq!(plant.opacity(p), 1., "beside {:?} at {p:?}", plant.foot);
                }
            }
            assert_eq!(plant.opacity(plant.foot - Vec2::Y * 0.3), 1.);
            // An enemy hidden by it thins it; one far to the side does not.
            let hidden = (1..=60)
                .map(|i| plant.foot + Vec2::Y * (plant.height * i as f32 / 60.))
                .min_by(|a, b| plant.opacity(*a).total_cmp(&plant.opacity(*b)))
                .unwrap();
            assert!(plant.target(plant.foot - Vec2::Y, &[hidden]) < 1.);
            assert_eq!(plant.target(plant.foot - Vec2::Y, &[hidden]), plant.opacity(hidden));
            assert_eq!(plant.target(plant.foot - Vec2::Y, &[plant.foot + vec2(12., 2.)]), 1.);
        }
        assert!(trees > 10);
    }

    #[test]
    #[ignore = "report: how a tree looks with her 1 m beside its trunk"]
    fn report_beside_the_trunk() {
        let (mut solid, mut thin, mut lowest) = (0, 0, 1f32);
        for plant in records::<9>(PROPS).map(Plant::new).filter(Plant::tree) {
            let clear = plant.radius * 0.17 + 1.;
            let o = [-1f32, 1.]
                .iter()
                .flat_map(|&side| [0.05f32, 0.3, 0.6].map(|a| plant.opacity(plant.foot + vec2(side * clear, a))))
                .fold(1f32, f32::min);
            if o >= 1. { solid += 1 } else { thin += 1 }
            lowest = lowest.min(o);
        }
        println!("1 m beside the trunk: {solid} trees solid, {thin} thin, lowest {lowest:.2}");
    }

    #[test]
    fn trees_ease_in_and_out_at_any_frame_rate() {
        for hz in [30, 60, 120] {
            let dt = 1. / hz as f32;
            let mut fade = Fade::default();
            let mut t = 0.;
            let mut last = fade.step(1., t);
            assert_eq!(last, 1.);
            let limit = (1. - TREE_FLOOR) * dt / TREE_EASE + 1e-5;
            for f in 1..=(hz as usize) {
                t = f as f32 * dt;
                let target = if t <= 0.5 { TREE_FLOOR } else { 1. };
                let now = fade.step(target, t);
                assert!((now - last).abs() <= limit, "{hz} Hz step {f}: {last} to {now}");
                if (t - 0.5).abs() < dt * 0.5 {
                    assert!((now - TREE_FLOOR).abs() < 1e-4, "{hz} Hz: floor after 0.5 s covered");
                }
                last = now;
            }
            assert!((last - 1.).abs() < 1e-4, "{hz} Hz: solid after 0.5 s clear");
            // A new run starts solid.
            assert_eq!(fade.step(TREE_FLOOR, 0.), 1.);
        }
    }

    #[test]
    fn brush_restores_after_contact() {
        for hz in [30, 60, 120] {
            let mut s = Spring::default();
            for f in 0..hz {
                s.step(Vec2::X * 0.1, 0.6, f as f32 / hz as f32);
            }
            assert!(s.lean.x > 0.7);
            for f in hz..2 * hz {
                s.step(Vec2::X * 3., 0.6, f as f32 / hz as f32);
            }
            assert!(s.lean.length() < 0.005);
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
            }
        }
    }
}
