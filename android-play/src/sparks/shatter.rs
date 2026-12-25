//! What flies when a body shatters: the owner's favourited "shards v3 star"
//! and the ice dust round the break. The shards are `fx_engine::death_shards`
//! brought over number for number (path, blade, spin, trail, landing); the
//! dust and mist are the layers of the approved Frost bolt. The solid pieces
//! of the body itself are pictures of its own model: see `ice.rs`.
use super::lit::{Lie, HARD, SMOKE, SOFT};
use super::*;
use crate::battle::shatter::{BREAK, LAND, SHARD};

// death_shards::style_of("frost").
const LEN: f32 = 0.92;
const WIDE: f32 = 0.12;
const POINTS: u32 = 560;
const SPIN: f32 = 9.;
const TRAIL: u32 = 40;
const RISE: f32 = -1.;
const LAUNCH_OUT: f32 = 0.45;
const LAND_POINTS: u32 = 44;
/// Most shard points in a frame, and most points of dust and mist.
const SHARD_ROOM: usize = 3000;
const DUST_ROOM: usize = 1500;
// A shard flies from chest to chest, and a body is about this thick.
const CHEST: f32 = 0.95;
const GIRTH: f32 = 0.42;

// The approved look: its edge, its dust, and the deep ice between them.
const TIP: Color = Color::new(0.473, 0.714, 0.871, 1.);
const BLADE: Color = Color::new(0.663, 0.824, 0.925, 1.);
const SOLID: Color = Color::new(0.372, 0.598, 0.803, 1.);
const DUST: [Color; 3] = [
    Color::new(0.94, 0.97, 1., 1.),
    Color::new(0.72, 0.82, 0.95, 1.),
    Color::new(0.38, 0.47, 0.70, 1.),
];
const MIST: Color = Color::new(0.74, 0.80, 0.87, 1.);

fn h01(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ 0x27d4_eb2f;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1.)
}

// Metres right, up and along the trail, as seen from the mage.
fn seen(p: Vec3) -> Vec2 {
    crate::project(vec2(p.x, p.z)) + UP * (p.y * PITCH)
}

struct Flight {
    start: Vec3,
    end: Vec3,
    out: Vec3,
    seed: u32,
}

impl Flight {
    fn new(f: &Fx, origin: Vec2) -> Self {
        let ground = |p: Vec2, h: f32| vec3(p.x - origin.x, h, p.y - origin.y);
        let out = vec3(f.ice.out.x, 0., f.ice.out.y);
        let start = ground(f.from, CHEST + 0.05) + out * (GIRTH * 1.05 + LAUNCH_OUT);
        let way = (ground(f.to, 0.) - ground(f.from, 0.)).normalize_or(out);
        let end = if f.ice.seeking {
            ground(f.to, CHEST) - way * (GIRTH * 0.5)
        } else {
            ground(f.to, 0.02)
        };
        Self { start, end, out, seed: f.ice.seed.wrapping_mul(7919) }
    }

    // It leaves along its place in the star, then bends to where it lands.
    fn at(&self, x: f32) -> (Vec3, Vec3) {
        let x = x.clamp(0., 1.);
        let dist = self.start.distance(self.end);
        let lean = (h01(self.seed, 3) - 0.5) * 0.3;
        let side = Vec3::Y.cross(self.out).normalize_or_zero() * lean * dist;
        let mid = self.start + self.out * (dist * 0.55) + side + Vec3::Y * (0.25 + 0.1 * dist);
        let (a, b) = (self.start.lerp(mid, x), mid.lerp(self.end, x));
        (a.lerp(b, x), (b - a).normalize_or(self.out))
    }
}

impl Batch {
    /// Everything of this frame's breaks, below the warnings and the ward.
    pub(super) fn ice(&mut self, g: &Game) {
        let shards = || g.fx.iter().filter(|f| f.kind == SHARD);
        // death_shards::thinned: the trail goes first, then the blade.
        let flying = shards().filter(|f| f.landed().is_none()).count().max(1);
        let fixed = (POINTS + 5 + LAND_POINTS) as usize;
        let trail = ((SHARD_ROOM / flying).saturating_sub(fixed) as u32).clamp(8, TRAIL);
        let k = (SHARD_ROOM as f32 / (flying * (fixed + trail as usize)) as f32).min(1.);
        let points = ((POINTS as f32 * k) as u32).clamp(70, POINTS);
        // Many blades crossing would burn out to white: each gives less light.
        let dim = (14. / flying as f32).clamp(0.45, 1.).sqrt();
        // The kills of this moment share the dust.
        let breaks = || g.fx.iter().filter(|f| f.kind == BREAK && f.age < 1.4);
        let share = (DUST_ROOM as f32 / (breaks().filter(|f| f.age < 0.6).count().max(1) * 560) as f32).min(1.);
        for f in breaks() {
            self.tag = f.id;
            self.break_dust(f, g, share);
        }
        for f in shards() {
            self.tag = f.id;
            self.shard(f, g, points, trail, dim);
        }
        self.tag = 0;
    }

    // One mote of ice: `glow` is the light it gives beyond its own colour, and
    // what it hides is its alpha. The mage is never lost behind it.
    fn frost(&mut self, p: Vec2, r: f32, c: Color, a: f32, glow: f32) {
        let over = p.x.abs() < 0.4 && p.y > -1.15 && p.y < 0.05;
        let a = if over { a * 0.25 } else { a };
        let light = [c.r * c.r, c.g * c.g, c.b * c.b];
        self.light(false, HARD, Lie::square(p, r, 0.), light, a * glow, a.min(1.) * 0.9);
    }

    fn shard(&mut self, f: &Fx, g: &Game, points: u32, trail: u32, dim: f32) {
        let path = Flight::new(f, g.pos);
        let seed = path.seed;
        let down = f.ice.flown > 0.;
        let (life, after) = if down { (f.ice.flown, f.age) } else { (f.life, 0.) };
        let fly = if down { life } else { f.age.min(life) };
        let left = f.landed().unwrap_or(1.);
        if !down {
            let (head, dir0) = path.at(fly / life);
            let sway = (fly * 11. + h01(seed, 6) * TAU).sin() * 0.14;
            let dir = (Quat::from_rotation_y(sway) * dir0).normalize_or(dir0);
            let side0 = Vec3::Y.cross(dir).normalize_or(Vec3::X);
            let up0 = dir.cross(side0).normalize_or(Vec3::Y);
            let spin = fly * (SPIN + 6. * h01(seed, 4)) + h01(seed, 5) * TAU;
            let (sn, cs) = spin.sin_cos();
            let (side, up) = (side0 * cs + up0 * sn, up0 * cs - side0 * sn);
            // A faint cold glow round its core, so it reads first in a busy frame.
            for i in 0..5 {
                let along = 0.08 + 0.16 * i as f32;
                let r = WIDE * (2.2 - 0.25 * i as f32) * 0.5;
                let halo = Lie::square(seen(head - dir * (along * LEN)), r * 2.2, 0.);
                self.light(false, SOFT, halo, [0.12, 0.42, 0.72], 0.16 * left * dim, 0.);
            }
            // Fewer points are each a little larger: the blade stays packed.
            let grow = (POINTS as f32 / points as f32).sqrt().min(1.7);
            for i in 0..points {
                let along = h01(seed ^ 0xb1ade, i * 3).powf(0.8);
                let ang = h01(seed ^ 0xb1ade, i * 3 + 1) * TAU;
                let r = h01(seed ^ 0xb1ade, i * 3 + 2).powf(0.9);
                let girth = if along < 0.2 { (along / 0.2).sqrt() } else { 1. - 0.6 * (along - 0.2) / 0.8 };
                let half = WIDE * girth;
                let p = head - dir * (along * LEN)
                    + side * (ang.cos() * r * half)
                    + up * (ang.sin() * r * half * 0.9);
                let bright = ((1. - along).powf(1.3) * 0.6 + (1. - r) * 0.4 + 0.25).min(1.);
                let size = (0.045 + 0.03 * (1. - along) * (1. - 0.4 * r)) * 0.29 * grow;
                if i % 4 == 1 {
                    self.frost(seen(p), size * 1.15, SOLID, (0.25 + 0.75 * bright) * left, 1.);
                } else {
                    self.frost(seen(p), size, mix(BLADE, TIP, bright), (0.35 + 0.65 * bright) * left, (0.8 + 1.5 * bright * h01(seed ^ 0x5bab, i)) * dim);
                }
            }
        }
        // Grains shed along the way it came, drifting out and falling.
        let clock = fly + after;
        let still = ((0.25 - after) / 0.25).clamp(0., 1.);
        let span = clock.min(0.3);
        for i in 0..trail {
            let age = h01(seed ^ 0x7a11, i) * span;
            let born = clock - age;
            if born > life + 0.03 || still <= 0. {
                continue;
            }
            let (at, _) = path.at(born / life);
            let n = |k: u32| h01(seed ^ k, i) - 0.5;
            let p = at
                + vec3(n(0x7a12), n(0x7a13), n(0x7a14)) * (0.08 + 0.9 * age)
                + Vec3::Y * (RISE * age * age * 3.);
            let fade = (1. - age / 0.3).max(0.);
            let size = (0.014 + 0.008 * h01(seed ^ 0x7a15, i)) * 1.1;
            self.frost(seen(p), size, TIP, (0.35 + 0.6 * fade) * fade * still, 3.);
        }
        // Its landing: off an enemy a short burst thrown back that falls, on
        // the ground a small fall of grains that settles.
        if down {
            let k = after / LAND;
            let way = (path.end - path.start) * vec3(1., 0., 1.);
            let way = way.normalize_or(Vec3::Z);
            for j in 0..LAND_POINTS {
                let a = h01(seed ^ 0x1a4d, j * 3) * TAU;
                let up = h01(seed ^ 0x1a4d, j * 3 + 1);
                let speed = 0.6 + 1.6 * h01(seed ^ 0x1a4d, j * 3 + 2);
                let flat = vec3(a.cos(), 0., a.sin());
                let (p, b) = if f.ice.seeking {
                    let d = (flat * 0.7 - way * 0.8 + Vec3::Y * (up * 1.2 - 0.2)).normalize_or(-way);
                    (path.end + d * (speed * after * 1.4) - Vec3::Y * (4. * after * after), (1. - k).powf(0.7))
                } else {
                    let d = (flat + way * 0.8).normalize_or(flat);
                    let hop = (up * 0.5 * (after * 6.).sin()).max(0.) * (1. - k);
                    let out = d * (speed * 0.35 * (1. - (1. - k).powi(2)));
                    (path.end + out + Vec3::Y * (hop + 0.02), (1. - k) * 0.8)
                };
                self.frost(seen(p), 0.017 + 0.007 * up, TIP, b, 3.);
            }
        }
    }

    // The Frost bolt's own shatter layers: ice dust thrown on along the blow,
    // torn mist low round the body, and rime that only falls.
    fn break_dust(&mut self, f: &Fx, g: &Game, share: f32) {
        let feet = f.to - g.pos;
        let base = vec3(feet.x, 0., feet.y);
        let blow = (f.to - f.from).normalize_or(-f.ice.dir);
        let blow = vec3(blow.x, 0., blow.y);
        let side = Vec3::Y.cross(blow);
        let seed = f.id.wrapping_mul(104_729);
        let tall = 1.6;
        let t = f.age + 0.012;
        let body = |i: u32, salt: u32, low: f32| {
            let a = h01(seed ^ salt, i) * TAU;
            let r = GIRTH * h01(seed ^ salt, i + 5000).sqrt();
            let h = tall * (low + (1. - low) * h01(seed ^ salt, i + 9000));
            (vec3(a.cos() * r, h, a.sin() * r), vec3(a.cos(), 0., a.sin()))
        };
        // Drag slows it, gravity pulls: the way of a sprite layer in closed form.
        let fly = |v: Vec3, drag: f32, fall: f32, t: f32| {
            let e = (1. - (-drag * t).exp()) / drag;
            v * e - Vec3::Y * (fall / drag * (t - e))
        };
        for i in 0..(235. * share) as u32 {
            let life = 0.34 + 0.25 * h01(seed ^ 11, i);
            let u = t / life;
            if u >= 1. {
                continue;
            }
            let (p, out) = body(i, 0x51, 0.2);
            let aim = (blow + Vec3::Y * 0.67 - side * 0.45).normalize();
            let loose = vec3(h01(seed ^ 12, i), h01(seed ^ 13, i), h01(seed ^ 14, i)) - Vec3::splat(0.5);
            let way = (aim + loose * 1.9).normalize_or(aim);
            let v = way * (3.6 + 3.4 * h01(seed ^ 15, i)) + out * (0.2 + 0.6 * h01(seed ^ 16, i));
            let at = base + p + fly(v, 2.5, 12., t);
            let tint = if u < 0.3 { mix(DUST[0], DUST[1], u / 0.3) } else { mix(DUST[1], DUST[2], (u - 0.3) / 0.7) };
            let size = (0.024 + 0.031 * h01(seed ^ 17, i)) * 0.55;
            let a = if u < 0.75 { 1. - 0.27 * u } else { 0.8 * (1. - u) * 4. };
            self.frost(seen(at.max(vec3(f32::MIN, 0.01, f32::MIN))), size, tint, a, 1.);
        }
        for i in 0..(92. * share) as u32 {
            let life = 0.25 + 0.3 * h01(seed ^ 21, i);
            let u = t / life;
            if u >= 1. {
                continue;
            }
            let (p, out) = body(i, 0x61, 0.35);
            let v = out * (0.08 + 0.46 * h01(seed ^ 22, i)) - Vec3::Y * (0.21 + 0.89 * h01(seed ^ 23, i));
            let at = base + p + fly(v, 1.3, 8.4, t);
            let size = (0.014 + 0.024 * h01(seed ^ 24, i)) * 0.6;
            self.frost(seen(at.max(vec3(f32::MIN, 0.01, f32::MIN))), size, mix(DUST[0], DUST[2], u), 1. - u * u, 1.);
        }
        // The snow that hangs over the break and only falls.
        for i in 0..(70. * share.max(0.35)) as u32 {
            let life = 0.7 + 0.7 * h01(seed ^ 41, i);
            let u = f.age / life;
            if u >= 1. {
                continue;
            }
            let (p, out) = body(i, 0x81, 0.3);
            let v = out * (2.2 * h01(seed ^ 42, i)) + blow * (1.4 * h01(seed ^ 43, i)) + Vec3::Y * 1.1;
            let at = base + p + fly(v, 2.6, 3.4, f.age);
            let size = (0.022 + 0.02 * h01(seed ^ 44, i)) * 0.6;
            let a = (u * 12.).min(1.) * (1. - u).sqrt();
            self.frost(seen(at.max(vec3(f32::MIN, 0.012, f32::MIN))), size, DUST[0], a, 1.);
        }
        for i in 0..(16. * share.max(0.25)) as u32 {
            let life = 0.41 + 0.17 * h01(seed ^ 31, i);
            let u = t / life;
            if u >= 0.98 {
                continue;
            }
            let (p, out) = body(i, 0x71, 0.05);
            let way = (blow * 0.7 - side * 0.6 + out * 1.4 + Vec3::Y * 0.15).normalize_or(out);
            let v = way * (3.3 + 3.1 * h01(seed ^ 32, i));
            let at = base + p * vec3(1., 0.8, 1.) + fly(v, 4.5, 3.9, t);
            let half = (0.15 + 0.17 * h01(seed ^ 33, i)) * (0.6 + 0.4 * (u * 2.).min(1.));
            let a = 0.42 * if u < 0.1 { u * 10. } else { (1. - u) / 0.9 };
            let puff = Lie::square(seen(at.max(vec3(f32::MIN, 0.08, f32::MIN))), half, h01(seed ^ 34, i) * TAU + u);
            let grey = [MIST.r * MIST.r, MIST.g * MIST.g, MIST.b * MIST.b];
            self.light(false, SMOKE, puff, grey, a, a);
        }
    }
}
