//! Lightweight spell particles. Positions below are projected metres relative
//! to the mage's boots. The simulation owns every path endpoint and contact.
use crate::battle::{bosses::Attack, Fx, Game};
use crate::unpack::{Job, Queue};
use macroquad::prelude::*;
use std::cell::RefCell;
use std::f32::consts::TAU;

#[path = "sparks/crowd.rs"]
mod crowd;
#[path = "sparks/danger.rs"]
mod danger;
#[path = "sparks/embers.rs"]
mod embers;
#[path = "sparks/foe_magic.rs"]
mod foe_magic;
#[path = "sparks/lit.rs"]
mod lit;
#[path = "sparks/quake.rs"]
mod quake;
#[path = "sparks/seen.rs"]
mod seen;
#[path = "sparks/shatter.rs"]
mod shatter;
#[path = "sparks/stormcrawl.rs"]
mod stormcrawl;
use seen::Seen;

const SKY: Color = Color::new(0.19, 0.55, 1., 1.);
const ICE: Color = Color::new(0.35, 0.94, 1., 1.);
const VIOLET: Color = Color::new(0.69, 0.36, 1., 1.);
const SUN: Color = Color::new(1., 0.68, 0.14, 1.);
const FIRE: Color = Color::new(1., 0.15, 0.035, 1.);
const UP: Vec2 = Vec2::NEG_Y;
// A height above the ground is drawn this much shorter at the camera's pitch.
const PITCH: f32 = 0.61566;

fn polar(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}
fn noise(n: u32) -> f32 {
    let k = n.wrapping_mul(0x9e3779b9);
    ((k ^ (k >> 16)).wrapping_mul(0x85ebca6b) >> 8) as f32 / 16_777_216.
}

// Aureate Aegis in the desktop spell library. Camera pitch is 52 degrees.
// Local coordinates are right, along the trail and height above the ground.
const WARD_RADIUS: f32 = 1.121;
const WARD_CENTER: Vec2 = Vec2::new(0., -1.151 * 0.61566);
const AMBER: Color = Color::new(1., 0.48, 0.055, 1.);
const PEARL: Color = Color::new(1., 0.975, 0.825, 1.);

fn gold(heat: f32) -> Color {
    let h = heat.clamp(0., 1.);
    Color::new(1., 0.68 + 0.295 * h, 0.14 + 0.685 * h * h, 1.)
}

fn ward_projection(normal: Vec3) -> Vec3 {
    vec3(
        normal.x,
        -0.78801 * normal.y - 0.61566 * normal.z,
        -0.61566 * normal.y + 0.78801 * normal.z,
    )
}

// The two streams travel from pole to pole. The last few motes fade out
// before wrapping, and the two new tips climb from the opposite pole.
fn weave(u: f32, spin: f32, lane: u32, seed: u32) -> Vec3 {
    let (z, ring) = ((u - 0.5) * TAU * 0.5).sin_cos();
    let curl = (u * TAU * 3. + spin).sin() * 0.13;
    let twist = (u * 1.46 + lane as f32 * 0.5) * TAU + spin + curl;
    let angle = twist + (noise(seed + 3) - 0.5) * 0.086;
    (polar(angle) * ring).extend(z)
}

fn ward_contact(g: &Game, f: &Fx) -> bool {
    f.kind == 8
        && g.shield > 0.
        && g.hp > 0.
        && f.age <= g.t - g.released_at[0] + 1. / 60.
        && f.to.distance_squared(g.pos) <= f.radius * f.radius
}

// Each blow that lands on the ward keeps its own contact point and ripple.
// Several blows in one frame spread and overlap independently.
const RIPPLES: usize = 5;
// Radians of shell crossed per second, and the ripple's half width.
const RIPPLE_SPEED: f32 = 4.6;
const RIPPLE_WIDTH: f32 = 0.2;

#[derive(Clone, Copy)]
struct Ripple {
    normal: Vec3,
    age: f32,
    secs: f32,
}

impl Ripple {
    fn from_hit(g: &Game, f: &Fx) -> Self {
        let incoming = (f.from - g.pos).try_normalize().unwrap_or(Vec2::Y);
        // The side patches of a row strike the side of the shell.
        let offset = (f.to - g.pos) / f.radius.max(0.1);
        let flat = (incoming + offset * 1.5).try_normalize().unwrap_or(incoming);
        // Heavy blows land from above.
        let lift = 0.12 + 0.34 * ((f.radius - 1.3) / 1.3).clamp(0., 1.);
        Self {
            normal: flat.extend(lift).normalize(),
            age: (f.age / f.life).clamp(0., 1.),
            secs: f.age.max(0.),
        }
    }

    fn front(self) -> f32 {
        self.secs * RIPPLE_SPEED
    }

    fn strength(self, normal: Vec3) -> f32 {
        // Angle across the true surface, including the far side.
        let theta = normal.dot(self.normal).clamp(-1., 1.).acos();
        let ring = (-((theta - self.front()) / RIPPLE_WIDTH).powi(2)).exp();
        let hot = (-(theta / 0.3).powi(2)).exp() * (1. - self.age).powi(2);
        let s = (ring * 0.8 * (1. - self.age).powf(1.5) + hot).min(1.);
        if s < 0.002 {
            0.
        } else {
            s
        }
    }

    // A point on the shell at angle theta from the contact, around it by phi.
    fn around(self, theta: f32, phi: f32) -> Vec3 {
        let c = self.normal;
        let t1 = c.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
        let t2 = c.cross(t1);
        c * theta.cos() + (t1 * phi.cos() + t2 * phi.sin()) * theta.sin()
    }
}

fn ward_hits(g: &Game) -> ([Ripple; RIPPLES], usize) {
    let mut hits = [Ripple {
        normal: Vec3::Z,
        age: 1.,
        secs: 0.,
    }; RIPPLES];
    let mut n = 0;
    for f in g.fx.iter().rev().filter(|f| ward_contact(g, f)) {
        if n == RIPPLES {
            break;
        }
        hits[n] = Ripple::from_hit(g, f);
        n += 1;
    }
    (hits, n)
}

// One atlas for feathered motes, electric filaments and faceted ice fragments.
fn atlas() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(96 * 32 * 4);
    for y in 0..32 {
        for x in 0..96 {
            let u = ((x % 32) as f32 - 15.5) / 15.;
            let v = (y as f32 - 15.5) / 15.;
            let (tone, a) = match x / 32 {
                0 => (255, (1. - u * u - v * v).max(0.).powi(3)),
                1 => (
                    255,
                    (1. - v.abs()).max(0.).powi(2) * ((1. - u.abs()) * 6.).clamp(0., 1.),
                ),
                _ => {
                    let edge = (1. - 0.8 * (u + 0.23).abs() - v.abs()) * 7.;
                    (if v > 0. { 158 } else { 255 }, edge.clamp(0., 1.))
                }
            };
            pixels.extend_from_slice(&[tone, tone, 255, (255. * a) as u8]);
        }
    }
    pixels
}

// How many motes a ground warning of this radius asks for. A stomp warns the
// whole ground around a guardian and may have more.
fn motes(radius: f32) -> u32 {
    let most = if radius > 3. { 2400 } else { 1400 };
    ((radius * radius * 420.).round() as u32).clamp(300, most)
}

// A group stays below macroquad's 5000-index default. The three layers each
// own a budget and are written one after another into the same groups, so a
// crowd of warnings or a ward under fire can never push the spell that is
// landing out of the frame. A quiet frame still fills one or two groups.
const GROUP: usize = 750;
const WARNINGS: usize = GROUP * 40;
const WARD: usize = GROUP * 4;
const SPELLS: usize = GROUP * 4;
const GROUPS: usize = (WARNINGS + WARD + SPELLS) / GROUP;
// The effects that belong to the mage's own spells and their hits.
const SPELL: [usize; 13] = [1, 2, 3, 4, 5, 6, 10, 11, 12, 13, 14, 15, 19];

struct Batch {
    groups: [Mesh; GROUPS],
    used: usize,
    // Where the layer being written must stop.
    limit: usize,
    // Share of each warning's motes kept when a crowd asks for too many.
    thin: f32,
    // Serial of the spell effect being written.
    tag: u32,
    part: crowd::Part,
    centre: Vec2,
    ppm: f32,
    bounds: Vec2,
    seen: Option<Vec<Seen>>,
    lit: lit::Lit,
}

impl Batch {
    fn new(texture: Option<Texture2D>) -> Self {
        Self {
            groups: std::array::from_fn(|i| {
                // A calm frame fits the first groups. The rest grow on first use.
                let room = if i < 4 { GROUP } else { 0 };
                Mesh {
                    vertices: Vec::with_capacity(room * 4),
                    indices: Vec::with_capacity(room * 6),
                    texture: texture.clone(),
                }
            }),
            used: 0,
            limit: GROUP * GROUPS,
            thin: 1.,
            tag: 0,
            part: crowd::Part::ALL,
            centre: Vec2::ZERO,
            ppm: 1.,
            bounds: Vec2::ZERO,
            seen: None,
            lit: lit::Lit::default(),
        }
    }

    fn piece(
        &mut self,
        tile: usize,
        at: Vec2,
        axis: Vec2,
        width: f32,
        mut tint: Color,
        alpha: f32,
    ) {
        let alpha = self.part.light(at, alpha);
        if self.used >= self.limit || alpha < 0.012 {
            return;
        }
        let p = self.centre + at * self.ppm;
        let r = self.ppm * (axis.length() + width);
        if p.x < -r || p.y < -r || p.x > self.bounds.x + r || p.y > self.bounds.y + r {
            return;
        }
        let x = axis * self.ppm;
        let y = vec2(-axis.y, axis.x).normalize_or_zero() * (width * self.ppm).max(1.);
        let mesh = &mut self.groups[self.used / GROUP];
        let i = mesh.vertices.len() as u16;
        tint.a = alpha.clamp(0., 1.);
        let (u, v) = ((tile as f32 + 0.016) / 3., (tile as f32 + 0.984) / 3.);
        for (q, s, t) in [
            (p - x - y, u, 0.),
            (p + x - y, v, 0.),
            (p + x + y, v, 1.),
            (p - x + y, u, 1.),
        ] {
            mesh.vertices.push(Vertex::new(q.x, q.y, 0., s, t, tint));
        }
        mesh.indices
            .extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
        self.used += 1;
        if let Some(seen) = &mut self.seen {
            seen.push(Seen {
                at,
                reach: axis.length().max(width),
                alpha: tint.a,
                tag: self.tag,
            });
        }
    }

    fn glow(&mut self, p: Vec2, r: f32, c: Color, a: f32) {
        self.piece(0, p, Vec2::X * r, r, c, a)
    }

    fn thread(&mut self, p: Vec2, q: Vec2, w: f32, c: Color, a: f32) {
        self.piece(1, (p + q) * 0.5, (q - p) * 0.64, w * 3.8, c, a * 0.55);
        self.piece(1, (p + q) * 0.5, (q - p) * 0.59, w, WHITE, a);
    }

    fn arc(&mut self, start: Vec2, end: Vec2, c: Color, alpha: f32, width: f32, seed: u32) {
        let delta = end - start;
        let side = vec2(-delta.y, delta.x).normalize_or_zero();
        let len = delta.length();
        let steps = ((len * 4.) as u32).clamp(4, 42);
        let mut last = start;
        for i in 1..=steps {
            let u = i as f32 / steps as f32;
            let jitter =
                (noise(seed + i) - 0.5) * (len * 0.17).min(0.64) * (4. * u * (1. - u)).sqrt();
            let p = start + delta * u + side * jitter;
            self.thread(last, p, width, c, alpha);
            if i % 6 == 2 && len > 2. {
                let fork = p + side * (noise(seed + i * 5) - 0.5) * 1.35 + delta * 0.044;
                self.thread(p, fork, width * 0.55, c, alpha * 0.6);
                self.glow(fork, 0.084, c, alpha);
            }
            last = p;
        }
    }

    fn warning(&mut self, p: Vec2, r: f32, u: f32, time: f32, taken: impl Fn(Vec2) -> bool) {
        // A warning is a field of small motes only: no filled ground decal,
        // traced perimeter, or ring.  The contact radius remains r, while
        // the centre and the last moments before impact carry the light.
        let count = ((motes(r) as f32 * self.thin) as u32).max(1);
        for i in 0..count {
            let key = 4019 + i * 31;
            // The square root makes the distribution even across the full
            // contact area instead of accumulating points into a rim.
            let distance = r * ((i as f32 + noise(key)) / count as f32).sqrt() * 0.992;
            let angle = i as f32 * 2.399_963_1 + time * (0.22 + noise(key + 1) * 0.16);
            let spot = polar(angle) * distance;
            if taken(spot) {
                continue;
            }
            let point = p + crate::project(spot);
            let centre = (1. - distance / r.max(0.001)).powi(2);
            let flicker = 0.78 + 0.22 * (time * 8. + noise(key + 2) * TAU).sin();
            let heat = crowd::heat(centre, u) * flicker;
            let colour = Color::new(1., 0.16 + 0.64 * centre, 0.035, 1.);
            self.glow(point, 0.0325 + 0.02 * noise(key + 3), colour, heat);
        }
    }

    // Idle stays below one mesh (168 shell motes + two 180-mote spirals and
    // one bloom per pair). Each landed blow adds about 410 surface motes.
    // No line or disc geometry.
    fn shield(&mut self, g: &Game) {
        let power = (g.shield * 2.8).min(1.);
        let clock = g.t * (TAU / 6.);
        let spin = clock * 2.;
        let (hits, count) = ward_hits(g);
        let hits = &hits[..count];
        // A slow band of light sweeps round the shell. It is the only idle
        // brightening, so nothing reads as a blow when none has landed.
        let sheen_axis = vec3(clock.cos(), clock.sin(), 0.3).normalize();
        let warning =
            g.fx.iter()
                .any(|f| f.kind == 7 && f.to.distance_squared(g.pos) <= (f.radius + 1.6).powi(2));
        let launch = (1. - (g.t - g.released_at[0]) / 0.55).clamp(0., 1.);
        let pose = |n: Vec3| {
            let p = ward_projection(n);
            let wave = hits.iter().map(|h| h.strength(n)).sum::<f32>().min(1.3);
            let xy = WARD_CENTER + p.truncate() * (WARD_RADIUS + 0.09 * wave);
            // Rim light is strongest where the view grazes the sphere. Let
            // the mage show through the front, and preserve red ground cues.
            let rim = (1. - p.z * p.z).max(0.);
            let front = (0.5 + p.z * 1.8).clamp(0., 1.);
            let edge = 0.06 + 0.15 * front + 0.85 * rim * rim;
            let clear = if warning {
                0.58 + 0.42 * (-xy.y * 1.9).clamp(0., 1.)
            } else {
                1.
            };
            (
                xy,
                power * clear * (edge * (1. + 0.54 * launch) + wave),
                wave,
            )
        };
        // A gently counter-rotating distribution across the entire shell.
        for i in 0..168 {
            let z = (i as f32 + 0.5) / 84. - 1.;
            let theta = i as f32 * 2.3999631 - clock;
            let n = (polar(theta) * (1. - z * z).sqrt()).extend(z);
            let (p, light, wave) = pose(n);
            // A slow breath per mote (four seconds), never a sudden spark.
            let pulse = 0.5 + 0.5 * (clock * 1.5 + i as f32 * 3.81).sin();
            let sheen = (1. - n.dot(sheen_axis).abs() / 0.32).max(0.).powi(2);
            let r = 0.028 + 0.036 * noise(i + 3200) + 0.012 * pulse + 0.016 * wave;
            self.glow(
                p,
                r,
                gold(0.35 * pulse + 0.5 * sheen + wave),
                light * (0.4 + 0.34 * pulse + 0.42 * sheen + wave),
            );
        }
        for lane in 0..2 {
            for i in 0..180 {
                let seed = 3394 + 97 * (i + lane * 180);
                let u = ((i as f32 + noise(seed) * 0.7) / 180. + g.t / 6.).fract();
                let n = weave(u, spin, lane, seed);
                let (p, light, wave) = pose(n);
                let ends = (u.min(1. - u) * 15.).min(1.);
                let pulse = 0.5 + 0.5 * (u * TAU * 3. - clock * 2. + lane as f32).cos();
                let heat = 0.6 * pulse + 0.4 * noise(seed + 1);
                let strength = light * ends;
                if i % 2 == 0 {
                    self.glow(
                        p,
                        0.12 + 0.05 * heat,
                        AMBER,
                        strength * (0.29 + 0.38 * pulse + wave),
                    );
                }
                let tint = gold(heat + wave);
                self.glow(
                    p,
                    0.038 + 0.036 * heat + 0.02 * wave,
                    tint,
                    strength * (0.64 + heat * 0.65),
                );
            }
        }
        // Each blow: a tight knot of hot motes at its own contact point, then
        // two rings of fine motes travelling across the shell from it.
        for (k, hit) in hits.iter().enumerate() {
            let fade = (1. - hit.age).max(0.);
            let seed = 7300 + 211 * k as u32 + (hit.normal.x * 977.) as u32;
            // `back` is how much a mote on the far side of the shell keeps.
            let on = |batch: &mut Self, n: Vec3, r: f32, c: Color, a: f32, back: f32| {
                let p = ward_projection(n);
                let face = back + (1. - back) * (p.z * 4. + 0.5).clamp(0., 1.);
                let xy = WARD_CENTER + p.truncate() * (WARD_RADIUS + 0.03);
                batch.glow(xy, r, c, power * a * face);
            };
            // The contact knot stays bright wherever it lands, rim and far
            // side included.
            for i in 0..36u32 {
                let theta = 0.38 * noise(seed + i).sqrt() * (0.5 + hit.age);
                let phi = noise(seed + 40 + i) * TAU + hit.secs * 3.;
                let n = hit.around(theta, phi);
                let flick = 0.65 + 0.35 * (hit.secs * 31. + i as f32 * 2.1).sin();
                let heat = fade.powf(1.6) * flick;
                let r = 0.04 + 0.03 * noise(seed + 80 + i);
                on(self, n, r, gold(1.), heat, 1.);
                on(self, n, r * 0.42, PEARL, heat, 1.);
                if i % 4 == 0 {
                    on(self, n, 0.13, AMBER, heat * 0.5, 1.);
                }
            }
            for (ring, (scale, count, alpha)) in [(1., 84u32, 1.), (0.6, 48, 0.7)]
                .into_iter()
                .enumerate()
            {
                let front = hit.front() * scale;
                if front > 3.05 {
                    continue;
                }
                let a = alpha * fade.powf(1.1);
                for i in 0..count {
                    let key = seed + 400 * (ring as u32 + 1) + i;
                    let phi = (i as f32 + noise(key) * 0.6) / count as f32 * TAU;
                    let theta = front + (noise(key + 7) - 0.5) * 0.12;
                    let n = hit.around(theta, phi);
                    let r = 0.04 + 0.03 * noise(key + 11);
                    if ring == 0 {
                        // A pale core on the main ring reads against the
                        // amber spirals.
                        on(self, n, 0.1, AMBER, a * 0.5, 0.6);
                        on(self, n, r * 0.45, PEARL, a, 0.6);
                    }
                    on(self, n, r, gold(0.8 + 0.2 * fade), a, 0.6);
                }
            }
        }
    }

    // `power` fades a spent bolt out on the body it struck.
    fn volley(&mut self, a: Vec2, b: Vec2, u: f32, shard: bool, seed: u32, power: f32) {
        let axis = b - a;
        // A shallower parabola for the shot and its split bolts. Both
        // endpoints and the projectile's arrival tick stay fixed.
        let rise = 0.75 * if shard {
            (0.6 + axis.length() * 0.14).min(1.75)
        } else {
            0.14
        };
        let point = |s: f32| a + axis * s + UP * (4. * s * (1. - s) * rise);
        let head = point(u);
        let scale = if shard { 0.64 } else { 1. };
        for i in 0..21 {
            let k = i as f32 / 21.;
            let s = u - k * 0.3;
            if s < 0. {
                break;
            }
            let tail = point(s);
            let scatter = polar(noise(seed + i) * TAU) * k * 0.23;
            self.glow(tail, 0.32 * scale, SKY, 0.49 * (1. - k) * power);
            self.glow(tail + scatter, 0.095 * scale, ICE, (1. - k) * power);
        }
        let v = (head - point(u - 0.02)).normalize_or_zero();
        self.glow(head, 0.51 * scale, ICE, 0.5 * power);
        self.piece(2, head, v * 0.38 * scale, 0.105 * scale, ICE, power);
        self.piece(2, head, v * 0.32 * scale, 0.05 * scale, WHITE, power);
    }

    fn burst(&mut self, p: Vec2, f: &Fx, seed: u32) {
        let u = f.age / f.life;
        let (c, n) = match f.kind {
            0 => (SUN, 48),
            8 => (FIRE, 46),
            9 => (SUN, 25),
            10 => (ICE, 17),
            _ => (VIOLET, 15),
        };
        let radius = f.radius.max(0.6);
        self.glow(
            p + UP * 0.32,
            radius * (0.85 + u * 0.6),
            c,
            (1. - u).powi(2) * 0.8,
        );
        for i in 0..n {
            let key = seed + i * 29;
            let v = polar(noise(key) * TAU) * (0.35 + noise(key + 1) * 0.8);
            let travel = crate::project(v) * radius * (2. * u - u * u);
            let launch = 0.08 + noise(key + 3) * 0.78;
            let height = (4. * u * (1. - u) * launch + 0.5 * (1. - u)).max(0.);
            let at = p + travel + UP * height;
            let alpha = (1. - u * u).min(1.);
                let dir = (travel + UP * (1. - 2. * u)).normalize_or_zero();
                self.piece(0, at, dir * (0.06 + noise(key + 4) * 0.17), 0.058, c, alpha);
                self.glow(at, 0.054, WHITE, alpha * 0.95);
        }
    }

    // The main flash and its return strokes share one crooked channel.
    // Keep its bottom vertex planted on the selected enemy during camera motion.
    fn lightning_strike(&mut self, target: Vec2, u: f32, seed: u32) {
        let h = (self.centre.y / self.ppm + target.y + 1.).max(6.);
        let steps = ((h * 2.8) as u32).clamp(12, 30);
        let fade = (1. - u).clamp(0., 1.);
        let pulse = 0.32 + 0.68 * (u * 10.6).cos().powi(6);
        let power = fade * pulse;
        let blue = Color::new(0.14, 0.42, 1., 1.);
        let mut last = target;
        for i in 1..=steps {
            let v = i as f32 / steps as f32;
            let key = seed + i * 71;
            let kink = (noise(key) - 0.5) * 0.83;
            let bend = (v * 10. + noise(seed) * TAU).sin() * 0.71;
            let crackle = (noise(key + 4) * TAU + u * 29.).sin() * 0.087;
            let p = target + vec2((kink + bend + crackle) * v.sqrt(), -h * v);
            let mid = (last + p) * 0.5;
            let axis = (p - last) * 0.72;
            self.piece(1, mid, axis, 0.53, blue, power * 0.63);
            self.piece(1, mid, axis, 0.145, ICE, power);
            self.piece(1, mid, axis, 0.039 + 0.03 * pulse, WHITE, power * 1.54);
            if i % 6 == 4 {
                let side = if noise(key + 1) > 0.5 { 1. } else { -1. };
                let tip = p + vec2(side * (0.57 + noise(key + 2)), 0.72 + noise(key + 3));
                self.arc(p, tip, SKY, power * 0.92, 0.029, key);
                let split = tip + vec2(0.42 * side, 0.43);
                self.arc(tip, split, SKY, power * 0.56, 0.014, key + 13);
            }
            last = p;
        }
        self.glow(target, 1.74, blue, 0.96 * power);
        self.glow(target, 0.79, ICE, power);
        self.glow(target, 0.41, WHITE, 1.45 * power);
        for i in 0..17 {
            let key = seed + 191 * i;
            let kick = vec2((noise(key) - 0.5) * 2.7, -0.4 - noise(key + 1) * 1.9);
            let p = target + kick * u + Vec2::Y * (1.6 * u * u);
            let dir = (kick + Vec2::Y * (3.2 * u)).normalize_or_zero();
            self.piece(0, p, dir * (0.09 + 0.16 * fade), 0.052, SKY, fade);
            self.glow(p, 0.074, if i % 4 == 0 { SUN } else { WHITE }, fade);
        }
    }

    fn spell(&mut self, f: &Fx, g: &Game) {
        let a = crate::project(f.from - g.pos);
        let b = crate::project(f.to - g.pos);
        let u = f.age / f.life;
        let seed = ((f.to.x + 128.) * 327. + (f.to.y + 60.) * 17.) as u32;
        let flicker = seed + ((f.age * 24.) as u32) * 73;
        // A mark keeps its own pattern while the body it rides on moves.
        let own = f.id.wrapping_mul(7919);
        // A projectile that has struck fades out on its target.
        let spent = f.landed().unwrap_or(1.);
        match f.kind {
            // The activation rides with the mage, including its random seed.
            0 => self.burst(WARD_CENTER - UP * 0.32, f, 3200),
            8 if ward_contact(g, f) => {
                let hit = Ripple::from_hit(g, f);
                let contact = WARD_CENTER + ward_projection(hit.normal).truncate() * WARD_RADIUS;
                for i in 0..18 {
                    let key = seed + 31 * i;
                    let v = polar(noise(key) * TAU) * (0.3 + 0.5 * noise(key + 2));
                    let p = contact + u * v * 0.8 + UP * (u * (0.5 - u));
                    self.glow(p, 0.07, AMBER, (1. - u) * 0.6);
                    self.glow(p, 0.032, PEARL, 1. - u);
                }
            }
            // Drawn by its own layers, from the approved spell.
            1 => {}
            11 if g.storm.owns(f.id) => {}
            2 | 14 => self.fireball(g, f),
            // A hit rides on the body it struck, so its pattern is keyed by
            // the effect itself and not by where that body stands.
            15 => self.fire_hit(b, f, own),
            5 => self.lightning_strike(b, u, seed),
            // The strike already draws a contact flare. Keep the extra
            // violet shock burst for the other electric spells only.
            11 if g.fx.iter().any(|bolt| {
                bolt.kind == 5
                    && (bolt.age - f.age).abs() < 0.03
                    && bolt.to.distance_squared(f.to) < 1.
            }) => {}
            10 | 11 => self.burst(b, f, own),
            4 => {
                let c = VIOLET;
                let strength = (1. - u).powi(2);
                let h = (self.centre.y / self.ppm + b.y + 1.).max(6.);
                for i in 0..3 {
                    let offset = (i as f32 - 1.) * 2.1;
                    let start = b + vec2(offset, -h);
                    self.arc(start, b, c, strength, 0.068, flicker + 151 * i);
                }
                self.glow(b, 2.2, c, strength * 0.86);
                self.glow(b, 0.8, WHITE, strength);
                for i in 0..30 {
                    let v = crate::project(polar(noise(seed + i) * TAU));
                    let dist = f.radius * (0.12 + noise(seed + i * 11) * 0.88);
                    let p = b + v * dist * (1. - strength);
                    self.piece(0, p, v * 0.29, 0.087, c, 1. - u);
                    self.glow(p, 0.07, WHITE, 1. - u);
                }
            }
            3 | 13 => {
                let origin = if f.kind == 3 {
                    a + f.palm
                } else {
                    a + UP * 0.93
                };
                self.volley(origin, b + UP * 0.75, u, f.kind == 13, seed, spent);
            }
            12 => {
                let start = a + UP * 0.68;
                let end = b + UP * 0.68;
                let p = start.lerp(end, u) + UP * (1.2 * u * (1. - u));
                self.arc(start, p, ICE, 0.94 * spent, 0.065, flicker);
                self.glow(p, 0.19, WHITE, 0.88 * spent);
            }
            // The marks themselves lie on the ground: danger.rs and crowd.rs.
            7 => self.stone(a, b, f, own),
            // With the phone's two blows a landing bursts as it did in 0.7.
            8 if !g.four_blows() => self.burst(b, f, seed),
            // Otherwise a blow that misses the ward lights nothing: what
            // bursts from the ground is its own effect, drawn as points.
            8 => {}
            16 => self.eruption(a, b, f, own),
            17 => self.ward_burst(b, f, own),
            _ => self.burst(b, f, seed),
        }
    }

    fn clear(&mut self) {
        self.used = 0;
        for mesh in &mut self.groups {
            mesh.vertices.clear();
            mesh.indices.clear();
        }
    }

    fn show(&self) {
        for mesh in self.groups.iter().take_while(|m| !m.indices.is_empty()) {
            draw_mesh(mesh);
        }
    }

    // Returns where the warning, ward and spell layers ended.
    fn compose(&mut self, g: &Game, centre: Vec2, ppm: f32, bounds: Vec2) -> [usize; 3] {
        self.used = 0;
        self.tag = 0;
        self.centre = centre;
        self.ppm = ppm;
        self.bounds = bounds;
        if let Some(seen) = &mut self.seen {
            seen.clear();
        }
        self.clear();
        self.lit.air.clear();
        self.thin = 1.;
        self.limit = WARNINGS;
        for f in g.fx.iter().filter(|f| f.kind == 7) {
            self.spell(f, g);
        }
        // What a blow throws up shares their layer: a warning has ended by
        // the time its ground erupts.
        for f in g.fx.iter().filter(|f| f.kind == 16) {
            self.landing(f, g);
        }
        let warnings = self.used;
        self.limit = self.used + WARD;
        if g.shield > 0. && g.hp > 0. {
            self.shield(g);
        }
        // A ward that broke is drawn in the ward's own place.
        for f in g.fx.iter().filter(|f| f.kind == 17) {
            self.spell(f, g);
        }
        let ward = self.used;
        self.limit = self.used + SPELLS;
        if let Some(phase) = g.cast_phase.filter(|&p| p <= 0.55 && g.casting_slot() != Some(1) && g.t - g.released_at[1] > 0.2) {
            let hand = crate::battle::gesture::hand(g);
            let light = phase * 1.8;
            let fire = g.casting_slot() == Some(2)
                || (g.casting_slot().is_none() && g.t - g.released_at[2] < 0.042);
            self.glow(hand, 0.44, if fire { FIRE } else { SKY }, light * 0.82);
            if fire {
                self.glow(hand, 0.29, AMBER, light);
            }
            self.glow(hand, 0.16, WHITE, light);
            for i in 0..15 {
                let angle = i as f32 * 2.4 + g.t * 6.;
                let point = hand + polar(angle) * (0.1 + (1. - light) * noise(i) * 0.5);
                self.glow(point, 0.07, if fire { SUN } else { ICE }, light);
            }
        }
        // What is landing this instant is written first. If a huge fight ever
        // fills the layer, a hit keeps its mark and only trailing sparks go.
        for landing in [true, false] {
            for f in g.fx.iter().filter(|f| {
                let now = matches!(f.kind, 10 | 11 | 15) || f.landed().is_some();
                !matches!(f.kind, 6 | 7 | 16 | 17 | 19..=22) && now == landing
            }) {
                self.tag = if SPELL.contains(&f.kind) { f.id } else { 0 };
                self.landing(f, g);
            }
        }
        self.ice(g);
        self.storm_air(g);
        [warnings, ward, self.used]
    }
}

pub use lit::Held;

pub struct Sparks {
    batch: RefCell<Batch>,
    foes: foe_magic::FoeMagic,
    floor: RefCell<danger::Floor>,
    paint: lit::Paint,
}

impl Sparks {
    pub fn pictures() -> Vec<Job> {
        let mut jobs = foe_magic::FoeMagic::pictures();
        jobs.insert(0, lit::Lit::picture());
        jobs
    }

    pub fn load(queue: &mut Queue) -> Self {
        let tex = Texture2D::from_rgba8(96, 32, &atlas());
        tex.set_filter(FilterMode::Linear);
        let mut batch = Batch::new(Some(tex));
        batch.lit = lit::Lit::load(queue);
        Self {
            batch: RefCell::new(batch),
            floor: RefCell::new(danger::Floor::load()),
            paint: lit::Paint::load(),
            foes: foe_magic::FoeMagic::load(queue),
        }
    }

    pub fn draw(&self, g: &Game, centre: Vec2, ppm: f32, bounds: Vec2) {
        let mut batch = self.batch.borrow_mut();
        batch.compose(g, centre, ppm, bounds);
        // Under her own spells, over everybody.
        self.foes.draw(g, centre, ppm);
        batch.show();
        self.paint.draw(&batch.lit.air);
    }

    /// What lies on the ground, drawn after the land and before any shadow or
    /// body: spell marks first, then the ground a guardian is about to strike.
    pub fn ground(&self, g: &Game, centre: Vec2, ppm: f32, bounds: Vec2) {
        let mut batch = self.batch.borrow_mut();
        (batch.centre, batch.ppm, batch.bounds) = (centre, ppm, bounds);
        batch.lit.floor.clear();
        batch.storm_floor(g);
        batch.dust_behind(g);
        self.paint.draw(&batch.lit.floor);
        batch.under(g);
        batch.show();
        self.floor.borrow_mut().draw(g, centre, ppm, bounds);
    }

    /// Draw a body in the grip of a shock.
    pub fn held(&self, how: Held, alpha: f32, draw: impl FnOnce(Color)) {
        self.paint.body(how, alpha, draw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aegis_covers_the_mage_and_keeps_moving_for_thirty_seconds() {
        let mut g = Game::new(7);
        g.step(1. / 60., Vec2::ZERO, false, Some(0), None, false);
        let mut impact = *g.fx.iter().find(|f| f.kind == 0).unwrap();
        impact.kind = 8;
        impact.age = 0.;
        impact.from = g.pos + Vec2::X;
        impact.to = g.pos;
        assert!(ward_contact(&g, &impact));
        let ripple = Ripple::from_hit(&g, &impact);
        assert!(ripple.strength(ripple.normal) > 0.99);
        assert_eq!(ripple.strength(-ripple.normal), 0.);
        impact.to += Vec2::X * (impact.radius + 0.01);
        assert!(!ward_contact(&g, &impact));

        let mut batch = Batch::new(None);
        let mut previous = Vec2::ZERO;
        g.fx.clear();
        let centre = vec2(720., 340.);
        for tick in [1, 2, 60, 180, 240, 720, 1320, 1740, 1790] {
            g.t = tick as f32 / 60.;
            g.shield = 30. - g.t;
            batch.compose(&g, centre, 60., centre * 2.);
            assert!(batch.used > 400 && batch.used <= GROUP);
            let mut sectors = [false; 12];
            let vertices = &batch.groups[0].vertices;
            for quad in vertices.chunks_exact(4) {
                let mid = (quad[0].position + quad[2].position).truncate() * 0.5;
                let rel = (mid - centre) / 60. - WARD_CENTER;
                assert!(rel.length() <= WARD_RADIUS + 0.001);
                if rel.length() > WARD_RADIUS * 0.94 {
                    let a = rel.y.atan2(rel.x).rem_euclid(TAU);
                    sectors[((a * 12. / TAU) as usize) % 12] = true;
                }
            }
            assert!(sectors.iter().all(|&covered| covered));
            let p = vertices[0].position.truncate();
            assert!(p.distance(previous) > 0.001);
            previous = p;
        }
        g.shield = 0.;
        batch.compose(&g, centre, 60., centre * 2.);
        assert_eq!(batch.used, 0);
    }

    #[test]
    fn simultaneous_blows_ripple_from_their_own_contacts() {
        let mut g = Game::new(7);
        g.step(1. / 60., Vec2::ZERO, false, Some(0), None, false);
        let template = *g.fx.iter().find(|f| f.kind == 0).unwrap();
        g.fx.clear();
        g.t = 3.;
        assert_eq!(ward_hits(&g).1, 0, "no blow, no ripple");
        let centre = vec2(720., 340.);
        let mut batch = Batch::new(None);
        batch.compose(&g, centre, 60., centre * 2.);
        let idle = batch.used;
        for side in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
            let mut f = template;
            f.kind = 8;
            f.age = 0.;
            f.life = 0.6;
            f.radius = 1.;
            f.from = g.pos + side * 5.;
            f.to = g.pos;
            g.fx.push(f);
        }
        let (hits, n) = ward_hits(&g);
        assert_eq!(n, 4);
        for (i, a) in hits[..n].iter().enumerate() {
            assert!(a.strength(a.normal) > 0.99);
            for (j, b) in hits[..n].iter().enumerate() {
                if i != j {
                    assert!(a.normal.distance(b.normal) > 1.);
                    assert_eq!(a.strength(b.normal), 0.);
                }
            }
        }
        // Each ring leaves its own contact and stays a narrow band.
        for f in &mut g.fx {
            f.age = 0.2;
        }
        let (hits, _) = ward_hits(&g);
        let h = hits[0];
        assert!(h.strength(h.around(h.front(), 1.)) > 0.3);
        assert!(h.strength(h.around(h.front() + 0.6, 1.)) < 0.01);
        batch.compose(&g, centre, 60., centre * 2.);
        assert!(batch.used >= idle + 4 * 100 && batch.used <= GROUP * 4);
        // The blows fade back to the calm loop.
        for _ in 0..25 {
            g.step(1. / 60., Vec2::ZERO, false, None, None, false);
        }
        assert_eq!(ward_hits(&g).1, 0);
        assert!(g.shield > 0.);
    }

    #[test]
    fn lightning_reaches_from_the_sky_to_each_struck_enemy() {
        let mut batch = Batch::new(None);
        let bounds = vec2(1440., 680.);
        let center = bounds * 0.5;
        let ppm = 64.;
        batch.compose(&Game::new(7), center, ppm, bounds);
        for (i, target) in [vec2(-3., 1.), vec2(2., -2.), vec2(4., 3.)]
            .into_iter()
            .enumerate()
        {
            let first = batch.groups[0].vertices.len();
            batch.lightning_strike(target, 0., 163 + i as u32 * 347);
            let points = &batch.groups[0].vertices[first..];
            assert!(points.iter().any(|v| v.position.y <= 0.));
            assert!(points.chunks_exact(4).any(|q| {
                let mid = (q[0].position + q[2].position).truncate() * 0.5;
                q[0].color == [255; 4] && mid.distance(center + target * ppm) < 0.01
            }));
        }
        assert!(batch.used < GROUP);
    }

    #[test]
    fn finite_phone_geometry_and_bounded_batches_in_crowds() {
        let mut batch = Batch::new(None);
        let mut observed = [false; 23];
        let bounds = vec2(1440., 680.);
        let centre = bounds * 0.5;
        assert_eq!(atlas().len(), 96 * 32 * 4);
        for slot in 0..6 {
            let mut g = Game::new(7);
            // Both ways a blow can land: as points, or the phone's burst.
            g.film_four_blows(slot % 2 == 0);
            g.pos = vec2(0., 17.);
            // One plain grunt beside her, for the blow struck by hand.
            g.grunt_for_test(vec2(1.6, 18.));
            for frame in 0..if slot == 2 { 240 } else { 110 } {
                g.step(
                    1. / 60.,
                    Vec2::ZERO,
                    false,
                    (frame == 0).then_some(slot),
                    None,
                    false,
                );
                for f in &g.fx {
                    observed[f.kind] = true;
                }
                batch.compose(&g, centre, 43., bounds);
                for mesh in &batch.groups {
                    assert!(mesh.indices.len() <= 4500);
                    assert_eq!(mesh.vertices.len() * 3, mesh.indices.len() * 2);
                    assert!(mesh
                        .indices
                        .iter()
                        .all(|&i| (i as usize) < mesh.vertices.len()));
                    assert!(mesh
                        .vertices
                        .iter()
                        .all(|v| v.position.is_finite() && v.uv.is_finite()));
                }
                if let Some(warning) = g.fx.iter().find(|f| f.kind == 7).copied() {
                    let mut crowd = Game::new(7);
                    crowd.pos = g.pos;
                    let mut burst = warning;
                    burst.kind = 15;
                    burst.age = 0.25 * burst.life;
                    crowd.fx = vec![burst; 160];
                    crowd.fx.push(warning);
                    let ends = batch.compose(&crowd, centre, 43., bounds);
                    // The crowd of bursts stops at the spell layer's budget,
                    // and the warning has a pass of its own under the bodies.
                    assert_eq!(batch.used, ends[1] + SPELLS);
                    assert!(batch.used <= GROUP * GROUPS);
                    batch.under(&crowd);
                    assert_eq!(batch.used, motes(warning.radius) as usize);
                    let first = batch.groups[0].vertices[0].color;
                    assert!(first[0] > first[2], "warning geometry was dropped");
                }
            }
        }
        for kind in [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 19] {
            assert!(observed[kind], "missing spell or hit {kind}");
        }
    }

    #[test]
    fn boss_warning_is_a_dense_particle_field_without_a_disc_or_rim() {
        let mut batch = Batch::new(None);
        batch.centre = vec2(720., 340.);
        batch.ppm = 60.;
        batch.bounds = vec2(1440., 680.);
        batch.warning(Vec2::ZERO, 2., 0.5, 1., |_| false);

        // One tiny glow per mote: a ground fill or an added perimeter would
        // add geometry beyond this fixed, area-based count.
        assert_eq!(batch.used, motes(2.) as usize);
        // Dense enough to read as a field, not as sparse specks.
        assert!(motes(2.) >= 1200 && motes(1.18) >= 500);
        assert!(batch.groups[0].vertices.chunks_exact(4).all(|quad| {
            let width = (quad[1].position - quad[0].position).truncate().length();
            width < 12.
        }));
    }
}
