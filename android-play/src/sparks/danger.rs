//! Where a blow is about to land. The struck ground, right to its edge and
//! no further, chars under fine soot and glows red from inside, all of it
//! built from small grains of light and soot. The edge is where the field
//! stops, never a drawn line. Each guardian blow heats its ground in its own
//! way, and all of them peak on the tick it lands. Where ice then runs out
//! from the foot, the ground glows until the ice has passed: it still hurts.
//! Lesser enemies keep their own fine motes, in crowd.rs.
//!
//! It is drawn on the ground, before any body, with its own meshes. Light
//! adds to the ground and soot darkens it, both in one pass.
use super::*;
use crate::battle::bosses::{STOMP_WARN, SURGE};

#[path = "danger_cracks.rs"]
mod cracks;

const BLOOD: Vec3 = Vec3::new(0.62, 0.015, 0.03);
const HOT: Vec3 = Vec3::new(0.95, 0.055, 0.035);
const CORE: Vec3 = Vec3::new(1., 0.14, 0.05);
const PEAK: Vec3 = Vec3::new(1., 0.18, 0.05);
// The whole field is there this soon after the warning begins.
const APPEAR: f32 = 0.06;
// Everything flares in the last moment before the blow.
const FLARE: f32 = 0.16;
// The glow dies over this many metres once the ice has reached it.
const PASS: f32 = 0.35;
// One mesh stays below macroquad's 5000-index default.
const GROUP: usize = 800;
pub(super) const MOST: usize = GROUP * 40;

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// From cold to hot: blood red, hot red, then orange, never the gold of her ward.
fn glowing(heat: f32) -> Vec3 {
    let h = heat.clamp(0., 1.3);
    if h < 0.5 {
        BLOOD.lerp(HOT, h * 2.) * (0.35 + 1.3 * h)
    } else {
        HOT.lerp(CORE, h * 2. - 1.)
    }
}

/// Whether a guardian is behind this warning. Lesser enemies only slam, and
/// none of them strikes ground as wide as a guardian does.
pub(super) fn guardian(f: &Fx) -> bool {
    Attack::of(f) != Attack::Slam || f.radius > 2.
}

/// Whether ice still runs out over this mark from the foot that fell.
fn icy(f: &Fx) -> bool {
    f.kind == 16 && f.palm.y > 0. && f.radius > 0. && Attack::of(f) != Attack::Volley
}

// How far the ice has come, in metres from the foot.
fn front(f: &Fx) -> f32 {
    f.age * SURGE
}

// Whether the ice has yet to pass some of this mark.
fn awaits(f: &Fx) -> bool {
    icy(f) && front(f) < f.from.distance(f.to) + f.radius + PASS
}

fn area(f: &Fx) -> f32 {
    f.radius * f.radius * TAU * 0.5
}

/// One grain that keeps its place in the ground for the whole warning.
struct Grain {
    spot: Vec2,
    /// How far out it lies, from 0 in the middle to 1 on the edge.
    out: f32,
    angle: f32,
    dice: Vec2,
}

impl Grain {
    fn at(spot: Vec2, f: &Fx, key: u32) -> Self {
        Self {
            spot,
            out: spot.length() / f.radius,
            angle: spot.y.atan2(spot.x),
            dice: vec2(noise(key + 12), noise(key + 13)),
        }
    }
}

/// The struck ground of one warning, laid once and lit anew every frame.
#[derive(Default)]
struct Ground {
    id: u32,
    at: Vec2,
    soot: Vec<Grain>,
    bed: Vec<Grain>,
    cracks: Vec<Grain>,
}

// An even scatter of `count` spots over a disc of this reach, not in rows.
fn scatter(count: u32, reach: f32, seed: u32) -> impl Iterator<Item = (Vec2, u32)> {
    let gap = reach * (TAU * 0.5 / count.max(1) as f32).sqrt();
    let turn = noise(seed) * TAU;
    (0..count).map(move |i| {
        let key = seed.wrapping_add(4019 + i * 31);
        let far = ((i as f32 + noise(key)) / count as f32).sqrt() * reach;
        let loose = polar(noise(key + 3) * TAU) * (gap * 0.8 * noise(key + 4));
        let spot = polar(i as f32 * 2.399_963_1 + turn) * far + loose;
        (spot.clamp_length_max(reach), key)
    })
}

// Pull a spot onto the nearest crack: the border between the two nearest of
// a loose net of points.
fn onto_crack(q: Vec2, piece: f32, seed: u32) -> Vec2 {
    let cell = (q / piece).floor();
    let (mut a, mut b) = ((f32::MAX, Vec2::ZERO), (f32::MAX, Vec2::ZERO));
    for y in -1..=1 {
        for x in -1..=1 {
            let c = cell + vec2(x as f32, y as f32);
            let key = seed
                .wrapping_add((c.x as i32 as u32).wrapping_mul(7_919))
                .wrapping_add((c.y as i32 as u32).wrapping_mul(104_729));
            let at = (c + vec2(noise(key), noise(key ^ 0x5bd1))) * piece;
            let d = at.distance_squared(q);
            if d < a.0 {
                b = a;
                a = (d, at);
            } else if d < b.0 {
                b = (d, at);
            }
        }
    }
    let way = (b.1 - a.1).normalize_or_zero();
    // Broken rock is crooked: the crack wanders off the straight border.
    let bend = 0.07 * ((q.x * 9.).sin() + (q.y * 11. + q.x * 4.).sin()) * piece;
    q + way * (((a.1 + b.1) * 0.5 - q).dot(way) + bend)
}

// The lane a row strikes along, and its middle: from its three marks.
fn lane(f: &Fx, g: &Game) -> (Vec2, Vec2) {
    let mut marks = g.fx.iter().filter(|m| {
        m.kind == f.kind && m.from == f.from && m.age == f.age && Attack::of(m) == Attack::Row
    });
    let first = marks.next().map_or(f.to, |m| m.to);
    let last = marks.last().map_or(first, |m| m.to);
    ((last - first).try_normalize().unwrap_or(Vec2::X), (first + last) * 0.5)
}

// How strongly the blow's own pattern lights this grain.
fn lit(e: &Grain, f: &Fx, u: f32, (axis, middle): (Vec2, Vec2)) -> f32 {
    let turn = noise(f.id.wrapping_mul(7919)) * TAU;
    match Attack::of(f) {
        // The heat closes in from the edge and meets in the middle.
        Attack::Slam | Attack::Volley => {
            let tooth = 0.07 * (e.angle * 5. + turn).sin() + 0.05 * (e.angle * 11.).sin();
            ease(-0.15, 0.15, e.out - (1. - u) + tooth + 0.1 * (e.dice.y - 0.5))
        }
        // Arrow bands run along the lane, faster as the blow nears.
        Attack::Row => {
            let q = f.to + e.spot - middle;
            let along = q.dot(axis) + 0.9 * q.perp_dot(axis).abs() + 0.16 * e.dice.y;
            let band = (along / 1.5 - 1.1 * f.age - 0.9 * f.age * f.age).rem_euclid(1.);
            ease(0.3, 0.75, band) * (1. - ease(0.88, 1., band))
        }
        // The heat breaks outward from the foot to the edge.
        Attack::Stomp => {
            let tooth = 0.06 * (e.angle * 7. + turn).sin() + 0.04 * (e.angle * 15.).sin();
            ease(-0.12, 0.12, u - e.out + tooth + 0.08 * (e.dice.y - 0.5))
        }
    }
}

// A grain of light: a small bright core in a wide faint halo; and of soot.
fn atlas() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(64 * 32 * 4);
    for y in 0..32 {
        for x in 0..64 {
            let (u, v) = (((x % 32) as f32 - 15.5) / 15., (y as f32 - 15.5) / 15.);
            let d = u * u + v * v;
            let ends = (1. - d).max(0.);
            let (light, cover) = if x < 32 {
                let core = (-d * 22.).exp();
                ((core + 0.20 * ends.powi(3)).min(1.), core)
            } else {
                (ends * ends, ends * ends)
            };
            let l = (light * 255.) as u8;
            pixels.extend_from_slice(&[l, l, l, (cover * 255.) as u8]);
        }
    }
    pixels
}

/// All the warned ground of a frame.
pub(super) struct Floor {
    meshes: Vec<Mesh>,
    pub(super) used: usize,
    texture: Option<Texture2D>,
    material: Option<Material>,
    laid: Vec<Ground>,
    centre: Vec2,
    ppm: f32,
    bounds: Vec2,
}

const VERTEX: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}";
const FRAGMENT: &str = "#version 100
varying lowp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    gl_FragColor = color * texture2D(Texture, uv);
}";

impl Floor {
    pub(super) fn load() -> Self {
        use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
        let texture = Texture2D::from_rgba8(64, 32, &atlas());
        texture.set_filter(FilterMode::Linear);
        // Light adds, soot covers: colours arrive multiplied by their cover.
        let blend = BlendState::new(
            Equation::Add,
            BlendFactor::One,
            BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
        );
        let material = load_material(
            ShaderSource::Glsl { vertex: VERTEX, fragment: FRAGMENT },
            MaterialParams {
                pipeline_params: PipelineParams { color_blend: Some(blend), ..Default::default() },
                ..Default::default()
            },
        );
        Self { texture: Some(texture), material: material.ok(), ..Self::bare() }
    }

    pub(super) fn bare() -> Self {
        Self {
            meshes: Vec::new(),
            used: 0,
            texture: None,
            material: None,
            laid: Vec::new(),
            centre: Vec2::ZERO,
            ppm: 1.,
            bounds: Vec2::ZERO,
        }
    }

    pub(super) fn draw(&mut self, g: &Game, centre: Vec2, ppm: f32, bounds: Vec2) {
        self.compose(g, centre, ppm, bounds);
        let Some(material) = &self.material else { return };
        if self.used == 0 {
            return;
        }
        gl_use_material(material);
        for mesh in self.meshes.iter().take_while(|m| !m.indices.is_empty()) {
            draw_mesh(mesh);
        }
        gl_use_default_material();
    }

    // One grain: tile 0 is light, tile 1 soot, which may glow. `cover` hides the ground.
    fn grain(&mut self, tile: usize, at: Vec2, half: Vec2, light: Vec3, cover: f32) {
        let p = self.centre + at * self.ppm;
        let r = half * self.ppm;
        let out = p.x < -r.x || p.y < -r.y || p.x > self.bounds.x + r.x || p.y > self.bounds.y + r.y;
        if out || self.used >= MOST {
            return;
        }
        let n = self.used / GROUP;
        if n == self.meshes.len() {
            self.meshes.push(Mesh {
                vertices: Vec::with_capacity(GROUP * 4),
                indices: Vec::with_capacity(GROUP * 6),
                texture: self.texture.clone(),
            });
        }
        let mesh = &mut self.meshes[n];
        let i = mesh.vertices.len() as u16;
        let c = light.clamp(Vec3::ZERO, Vec3::ONE);
        let tint = Color::new(c.x, c.y, c.z, cover.clamp(0., 1.));
        let (a, b) = (tile as f32 * 0.5 + 0.008, tile as f32 * 0.5 + 0.492);
        for (x, y, s, t) in [(-1., -1., a, 0.), (1., -1., b, 0.), (1., 1., b, 1.), (-1., 1., a, 1.)] {
            mesh.vertices.push(Vertex::new(p.x + r.x * x, p.y + r.y * y, 0., s, t, tint));
        }
        mesh.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
        self.used += 1;
    }

    pub(super) fn compose(&mut self, g: &Game, centre: Vec2, ppm: f32, bounds: Vec2) {
        (self.centre, self.ppm, self.bounds, self.used) = (centre, ppm, bounds, 0);
        for mesh in &mut self.meshes {
            mesh.vertices.clear();
            mesh.indices.clear();
        }
        let mut laid = std::mem::take(&mut self.laid);
        // A landed blow keeps the ground its warning laid.
        let owns = |l: &Ground, f: &Fx| if icy(f) { l.at == f.to } else { l.id == f.id };
        let marks = || g.fx.iter().filter(|f| (f.kind == 7 && guardian(f)) || awaits(f));
        laid.retain(|l| marks().any(|f| owns(l, f)));
        for f in marks() {
            let n = laid.iter().position(|l| owns(l, f)).unwrap_or_else(|| {
                laid.push(cracks::lay(f));
                laid.len() - 1
            });
            self.warn(&laid[n], f, g);
        }
        self.laid = laid;
    }
}

#[cfg(test)]
#[path = "danger_tests.rs"]
mod tests;
