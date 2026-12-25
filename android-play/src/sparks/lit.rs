//! Light that adds up, for the owner's original spells: white-hot cores,
//! coloured halos and light on the ground, drawn with the Library's own
//! images. One texture and one premultiplied material: a quad with no cover
//! only adds its light, one with cover also hides what is behind it.
use super::*;
use crate::unpack::{Job, Picture, Queue};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};

const IMAGES: &[u8] = include_bytes!("../../assets/effects/lit.png");
const SIDE: f32 = 1024.;
// Most quads a layer holds: the storm and a crowd of shattering bodies.
const FULL: usize = 12_000;

/// A picture in the atlas: left, top, width, height in pixels.
pub(super) type Tile = [f32; 4];
pub(super) const SOFT: Tile = [384., 0., 128., 128.];
pub(super) const HARD: Tile = [512., 0., 64., 64.];
pub(super) const STREAK: Tile = [384., 128., 128., 32.];
pub(super) const BOLT: Tile = [384., 160., 128., 32.];
pub(super) const SMOKE: Tile = [384., 192., 128., 128.];

/// One of sixteen frames of forked arcs.
pub(super) fn arcs(n: u32) -> Tile {
    [(n % 4) as f32 * 96., (n / 4 % 4) as f32 * 96., 96., 96.]
}

/// Linear light, written as the square root on the way to the screen.
pub(super) type Light = [f32; 3];

pub(super) const fn hex(rgb: u32) -> Light {
    const fn part(v: u32) -> f32 {
        let v = (v & 255) as f32 / 255.;
        v * v
    }
    [part(rgb >> 16), part(rgb >> 8), part(rgb)]
}

/// The colour at `u` along steps of (place, colour), as an effect file's.
pub(super) fn ramp(steps: &[(f32, Light)], u: f32) -> Light {
    let i = steps.partition_point(|s| s.0 < u);
    if i == 0 {
        return steps[0].1;
    }
    if i == steps.len() {
        return steps[i - 1].1;
    }
    let ((a, p), (b, q)) = (steps[i - 1], steps[i]);
    let k = (u - a) / (b - a).max(1e-6);
    std::array::from_fn(|n| p[n] + (q[n] - p[n]) * k)
}

/// The value at `u` along steps of (place, value).
pub(super) fn curve(steps: &[(f32, f32)], u: f32) -> f32 {
    let i = steps.partition_point(|s| s.0 < u);
    if i == 0 {
        return steps[0].1;
    }
    if i == steps.len() {
        return steps[i - 1].1;
    }
    let ((a, p), (b, q)) = (steps[i - 1], steps[i]);
    p + (q - p) * (u - a) / (b - a).max(1e-6)
}

// Light past full turns white, as the film curve of the Library does.
fn shown(c: Light, power: f32, cover: f32) -> [u8; 4] {
    let peak = c[0].max(c[1]).max(c[2]) * power;
    let white = if peak > 1. { 1. - 1. / peak } else { 0. };
    let part = |v: f32| {
        let v = v * power;
        let v = v / peak.max(1.);
        ((v + (1. - v) * white * 0.9).max(0.).sqrt() * 255.) as u8
    };
    [part(c[0]), part(c[1]), part(c[2]), (cover.clamp(0., 1.) * 255.) as u8]
}

#[derive(Default)]
pub(super) struct Layer {
    meshes: Vec<Mesh>,
    pub(super) used: usize,
}

impl Layer {
    pub(super) fn clear(&mut self) {
        self.used = 0;
        for m in &mut self.meshes {
            m.vertices.clear();
            m.indices.clear();
        }
    }
}

/// How a quad lies: its centre in projected metres and its two half axes.
#[derive(Clone, Copy)]
pub(super) struct Lie {
    pub(super) at: Vec2,
    pub(super) x: Vec2,
    pub(super) y: Vec2,
}

impl Lie {
    /// Facing the camera, `along` its long half axis, `half` its half width.
    pub(super) fn up(at: Vec2, along: Vec2, half: f32) -> Self {
        let y = vec2(-along.y, along.x).normalize_or_zero() * half;
        Self { at, x: along, y }
    }
    /// A square facing the camera, turned by `angle`.
    pub(super) fn square(at: Vec2, half: f32, angle: f32) -> Self {
        Self::up(at, polar(angle) * half, half)
    }
    /// A square lying flat on the ground.
    pub(super) fn flat(at: Vec2, half: f32, angle: f32) -> Self {
        let a = polar(angle) * half;
        Self {
            at,
            x: crate::project(a),
            y: crate::project(vec2(-a.y, a.x)),
        }
    }
}

#[derive(Default)]
pub(super) struct Lit {
    pub(super) floor: Layer,
    pub(super) air: Layer,
    texture: Option<Texture2D>,
}

impl Lit {
    pub(super) fn picture() -> Job {
        Box::new(|| Picture::png(IMAGES))
    }

    pub(super) fn load(queue: &mut Queue) -> Self {
        Self {
            texture: Some(queue.texture()),
            ..Default::default()
        }
    }
}

impl Batch {
    /// One quad of light. `power` is its brightness in the effect file's own
    /// numbers, `cover` how much it hides.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn light(
        &mut self,
        on_floor: bool,
        tile: Tile,
        lie: Lie,
        colour: Light,
        power: f32,
        cover: f32,
    ) {
        let peak = colour[0].max(colour[1]).max(colour[2]) * power;
        if peak < 0.0015 && cover < 0.012 {
            return;
        }
        let ppm = self.ppm;
        let (p, x, y) = (self.centre + lie.at * ppm, lie.x * ppm, lie.y * ppm);
        let r = x.abs() + y.abs();
        if p.x < -r.x || p.y < -r.y || p.x > self.bounds.x + r.x || p.y > self.bounds.y + r.y {
            return;
        }
        let layer = if on_floor {
            &mut self.lit.floor
        } else {
            &mut self.lit.air
        };
        if layer.used >= FULL {
            return;
        }
        if layer.meshes.len() * GROUP <= layer.used {
            layer.meshes.push(Mesh {
                vertices: Vec::with_capacity(GROUP * 4),
                indices: Vec::with_capacity(GROUP * 6),
                texture: self.lit.texture.clone(),
            });
        }
        let mesh = &mut layer.meshes[layer.used / GROUP];
        layer.used += 1;
        let i = mesh.vertices.len() as u16;
        let color = shown(colour, power, cover);
        let [l, t, w, h] = tile.map(|v| v / SIDE);
        for (q, u, v) in [
            (p - x - y, l, t),
            (p + x - y, l + w, t),
            (p + x + y, l + w, t + h),
            (p - x + y, l, t + h),
        ] {
            mesh.vertices.push(Vertex {
                position: q.extend(0.),
                uv: vec2(u, v),
                color,
                normal: Vec4::ZERO,
            });
        }
        mesh.indices
            .extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
        if let Some(seen) = &mut self.seen {
            seen.push(Seen {
                at: lie.at,
                reach: lie.x.length().max(lie.y.length()) * 0.6,
                alpha: peak.min(1.).sqrt().max(cover),
                tag: self.tag,
            });
        }
    }
}

/// The two materials: added light, and a body gripped by a shock.
pub(super) struct Paint {
    light: Material,
    shock: Material,
}

/// What holds a body: a shock by its grip and the time.
#[derive(Clone, Copy)]
pub enum Held {
    Shock(f32, f32),
}

impl Held {
    pub fn of(g: &Game, e: &crate::battle::Enemy) -> Option<Self> {
        let grip = g.storm.grip(e.id, g.t);
        if grip > 0. {
            return Some(Self::Shock(grip, g.t));
        }
        None
    }
}

const VERTEX: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying highp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}";

const LIGHT: &str = "#version 100
precision highp float;
varying highp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    vec4 c = texture2D(Texture, uv) * color;
    // Bright light also covers, so many sparks together stay sharp.
    c.a = max(c.a, dot(c.rgb, vec3(0.3, 0.3, 0.25)));
    gl_FragColor = c;
}";

// Red carries the grip of the shock, green a seed that crawls over the rim.
// The body turns the approved saturated blue, brightest along its outline,
// and its own colours come back between the jolts.
const SHOCK: &str = "#version 100
precision highp float;
varying highp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
float n(vec2 p) { return fract(sin(dot(floor(p), vec2(12.9898, 78.233))) * 43758.547); }
void main() {
    vec4 c = texture2D(Texture, uv);
    float d = 0.0008;
    float inner = min(min(texture2D(Texture, uv + vec2(d, 0.0)).a, texture2D(Texture, uv - vec2(d, 0.0)).a),
                      min(texture2D(Texture, uv + vec2(0.0, d)).a, texture2D(Texture, uv - vec2(0.0, d)).a));
    float a = c.a * color.a;
    float grip = color.r;
    float lum = dot(c.rgb, vec3(0.35, 0.5, 0.15));
    float rim = c.a - min(inner, c.a);
    float crawl = 0.45 + 0.55 * n(uv * 150.0 + color.g * 97.0);
    vec3 body = mix(c.rgb, vec3(0.0, 0.03, 0.15) + vec3(0.25, 0.85, 2.3) * lum * lum * 2.2 + vec3(0.05, 0.22, 0.7) * lum, grip * 0.92);
    vec3 glow = vec3(0.24, 0.45, 1.0) * rim * crawl * grip * 1.3
              + vec3(0.55, 0.72, 1.0) * smoothstep(0.3, 0.6, lum) * grip * 0.5 * crawl;
    gl_FragColor = vec4((body + glow) * a, a);
}";

impl Paint {
    pub(super) fn load() -> Self {
        let make = |fragment| {
            let over = BlendState::new(
                Equation::Add,
                BlendFactor::One,
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            );
            let params = MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(over),
                    alpha_blend: Some(over),
                    ..Default::default()
                },
                ..Default::default()
            };
            let source = ShaderSource::Glsl { vertex: VERTEX, fragment };
            load_material(source, params).expect("the light material")
        };
        Self {
            light: make(LIGHT),
            shock: make(SHOCK),
        }
    }

    pub(super) fn draw(&self, layer: &Layer) {
        if layer.used == 0 {
            return;
        }
        gl_use_material(&self.light);
        for mesh in layer.meshes.iter().filter(|m| !m.indices.is_empty()) {
            draw_mesh(mesh);
        }
        gl_use_default_material();
    }

    /// Draw one body held by a shock or by ice.
    pub(super) fn body(&self, how: Held, alpha: f32, draw: impl FnOnce(Color)) {
        let (material, r, g, b) = match how {
            Held::Shock(grip, time) => (&self.shock, grip, ((time * 15.).floor() * 0.37).fract(), 0.),
        };
        gl_use_material(material);
        draw(Color::new(r, g, b, alpha));
        gl_use_default_material();
    }
}
