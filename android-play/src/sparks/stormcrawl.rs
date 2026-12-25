//! Stormcrawl as the owner approved it, layer by layer from the Library's
//! `Stormcrawl.effect.txt`: sizes, colours, lives and brightness are that
//! file's own. The simulation supplies every path and every contact.
use super::lit::*;
use super::*;
use crate::battle::stormcrawl::{Jolt, Slam, Spark, JOLT, SPEED};

const HALO: Light = hex(0x4c54ff);
const LAMP: Light = hex(0x7080ff);
const STAR: Light = hex(0xf4f8ff);

const TAIL: [(f32, Light); 3] = [(0., hex(0xc8c0ff)), (0.4, hex(0x8a78ff)), (1., hex(0x3020c0))];
const THREAD: [(f32, Light); 3] = [(0., hex(0xffffff)), (0.3, hex(0xc8c0ff)), (1., hex(0x5040d0))];
const FERN: [(f32, Light); 4] =
    [(0., hex(0xe0e6ff)), (0.08, hex(0x868cff)), (0.35, hex(0x444cd0)), (1., hex(0x201c58))];
// The film curve of the Library shows these violets bluer than written.
const SCRIBBLE: [(f32, Light); 4] =
    [(0., hex(0x8088ff)), (0.3, hex(0x464cd8)), (0.7, hex(0x2c2890)), (1., hex(0x181048))];
const RACING: [(f32, Light); 3] = [(0., hex(0xffffff)), (0.4, hex(0xb8c8ff)), (1., hex(0x5a50e0))];
const COOLING: [(f32, Light); 4] =
    [(0., hex(0xf0f4ff)), (0.25, hex(0xa8c0ff)), (0.55, hex(0xffb070)), (1., hex(0xb04010))];

fn lift(p: Vec2, h: f32) -> Vec2 {
    p + UP * (h * PITCH)
}

impl Batch {
    fn arc_burst(&mut self, on_floor: bool, at: Vec2, size: f32, key: u32, tint: Light, power: f32) {
        let turn = noise(key + 5) * TAU;
        let lie = if on_floor {
            Lie::flat(at, size * 0.5, turn)
        } else {
            Lie::square(at, size * 0.5, turn)
        };
        self.light(on_floor, arcs((noise(key + 9) * 16.) as u32), lie, tint, power, 0.);
    }

    // A jagged arc between two points, with one short fork.
    fn leap(&mut self, a: Vec2, b: Vec2, width: f32, jag: f32, key: u32, power: f32) {
        let side = (b - a).perp().normalize_or_zero();
        let mut last = a;
        for i in 1..=8u32 {
            let u = i as f32 / 8.;
            let off = (noise(key + i * 3) - 0.5) * 2. * jag * (u * TAU * 0.5).sin();
            let p = a.lerp(b, u) + side * off;
            let (mid, half) = ((last + p) * 0.5, (p - last) * 0.54);
            self.light(false, SOFT, Lie::up(mid, half * 1.6, width * 4.), HALO, power * 0.012, 0.);
            self.light(false, BOLT, Lie::up(mid, half, width), STAR, power, 0.);
            if i == 4 {
                let to = p + (b - a) * 0.16 + side * (0.16 * if off > 0. { 1. } else { -1. });
                let fork = Lie::up((p + to) * 0.5, (to - p) * 0.5, width * 0.7);
                self.light(false, BOLT, fork, STAR, power * 0.6, 0.);
            }
            last = p;
        }
    }

    /// What Stormcrawl leaves and lights on the ground, under every body.
    pub(super) fn storm_floor(&mut self, g: &Game) {
        for s in &g.storm.sparks {
            self.tag = 0;
            self.marks(g, s);
        }
        for w in &g.storm.slams {
            let t = g.t - w.t;
            if t < 0.3 {
                let at = crate::project(w.at - g.pos);
                let glow = curve(&[(0., 3.), (0.15, 1.2), (0.3, 1.8), (1., 0.)], t / 0.25);
                self.light(true, SOFT, Lie::flat(at, 2.8, 0.), LAMP, glow * 0.05, 0.);
            }
        }
        for j in &g.storm.jolts {
            let u = (g.t - j.t) / JOLT;
            if u < 1. {
                let at = crate::project(j.feet - g.pos);
                let power = g.storm.grip(j.on, g.t) * (1. - u) * 0.06;
                self.light(true, SOFT, Lie::flat(at, 1.1 + j.girth, 0.), hex(0x6070ff), power, 0.);
            }
        }
    }

    // Fern marks and glowing scribbles cooling along one spark's way.
    fn marks(&mut self, g: &Game, s: &Spark) {
        let age = g.t - s.born;
        let far = s.crawled();
        let place = |v: f32| crate::project(s.at(v).0 - g.pos);
        // The marks laid between then and now, oldest first.
        let range = |per: f32, life: f32| {
            let first = ((age - life) * SPEED * per).ceil().max(0.) as u32;
            first..(far * per).floor() as u32 + 1
        };
        for k in range(3.5, 1.8) {
            let key = s.seed.wrapping_add(k * 53);
            let metres = k as f32 / 3.5;
            let u = (age - metres / SPEED) / (1. + 0.8 * noise(key));
            if (0. ..1.).contains(&u) {
                let size = 0.22 + 0.16 * noise(key + 1);
                let fade = curve(&[(0., 0.9), (0.35, 0.7), (0.7, 0.45), (1., 0.)], u);
                self.arc_burst(true, place(metres), size, key, ramp(&FERN, u), 6. * fade);
            }
        }
        let per = 45. * s.share;
        for k in range(per, 1.1) {
            let key = s.seed.wrapping_add(90_000 + k * 31);
            let metres = k as f32 / per;
            let u = (age - metres / SPEED) / (0.6 + 0.5 * noise(key));
            if (0. ..1.).contains(&u) {
                let off = polar(noise(key + 1) * TAU) * (0.07 * noise(key + 2).sqrt());
                let half = 0.04 + 0.02 * noise(key + 3);
                let lie = Lie::flat(place(metres) + crate::project(off), half, 0.);
                let fade = curve(&[(0., 0.9), (0.5, 0.6), (1., 0.)], u);
                self.light(true, SOFT, lie, ramp(&SCRIBBLE, u), 2.6 * fade, 0.);
            }
        }
        if s.ended.is_none() && age < 5. {
            // The light each spark throws on the ground round it.
            self.light(true, SOFT, Lie::flat(place(far), 0.95, 0.), LAMP, 0.035, 0.);
        }
    }

    /// The sparks themselves, the slam and the shocked bodies.
    pub(super) fn storm_air(&mut self, g: &Game) {
        if g.casting_slot() == Some(1) {
            self.gathering(g);
        }
        for j in &g.storm.jolts {
            self.tag = j.mark;
            self.electrocute(g, j);
        }
        for w in &g.storm.slams {
            self.tag = 0;
            self.slam(g, w);
        }
        for s in &g.storm.sparks {
            self.tag = s.id;
            self.crawler(g, s);
        }
        self.tag = 0;
    }

    fn crawler(&mut self, g: &Game, s: &Spark) {
        let age = g.t - s.born;
        let far = s.crawled();
        let place = |v: f32| {
            let (p, h) = s.at(v.max(0.));
            lift(crate::project(p - g.pos), h)
        };
        let gone = s.ended.map_or(0., |t| g.t - t);
        // The trail: 0.45 s of its way, fraying from the tail once it ended.
        if gone < 0.1 {
            let back = (0.45 - gone).max(0.) * SPEED * (1. - gone / 0.1);
            let long = back.min(far);
            let pieces = ((long * 8.) as u32).clamp(2, 18);
            let mut last = place(far);
            for i in 1..=pieces {
                let v = i as f32 / pieces as f32;
                let p = place(far - long * v);
                let (mid, half) = ((last + p) * 0.5, (p - last) * 0.5);
                last = p;
                let fade = curve(&[(0., 1.), (0.7, 0.8), (1., 0.)], v);
                let wide = curve(&[(0., 1.), (0.5, 0.8), (1., 0.3)], v);
                let step = half.normalize_or_zero();
                let bloom = Lie::up(mid, half + step * 0.13, 0.16);
                self.light(false, SOFT, bloom, HALO, 0.022 * fade, 0.);
                let thread = Lie::up(mid, half + step * 0.012, 0.036 * wide);
                self.light(false, BOLT, thread, ramp(&THREAD, v), 1.5 * fade, 0.);
            }
        }
        // Violet motes shed just behind the head.
        let per = 75. * s.share;
        let first = ((age - 0.16) * SPEED * per).ceil().max(0.) as u32;
        for k in first..(far * per) as u32 + 1 {
            let key = s.seed.wrapping_add(40_000 + k * 37);
            let metres = k as f32 / per;
            let t = age - metres / SPEED;
            let u = t / (0.08 + 0.08 * noise(key));
            if (0. ..1.).contains(&u) {
                let drift = polar(noise(key + 1) * TAU) * (0.05 + (0.3 + 0.6 * noise(key + 2)) * t);
                let half = (0.0125 + 0.01 * noise(key + 3)) * (1. - 0.6 * u) * 1.5;
                let lie = Lie::square(place(metres) + drift, half, 0.);
                self.light(false, HARD, lie, ramp(&TAIL, u), 3. * (1. - u), 0.);
            }
        }
        if let Some(end) = s.ended {
            self.pop(s, place(far), g.t - end);
        }
        if s.ended.is_none_or(|t| g.t <= t) {
            self.head(s, place(far), (place(far) - place(far - 0.12)).normalize_or(Vec2::X), age);
        }
    }

    // White-hot: streaks crossing in a small star, in a violet halo.
    fn head(&mut self, s: &Spark, at: Vec2, along: Vec2, age: f32) {
        self.light(false, SOFT, Lie::square(at, 0.5, 0.), HALO, 0.075, 0.);
        self.light(false, SOFT, Lie::square(at, 0.14, 0.), HALO, 0.4, 0.);
        let beat = (age * 30.) as u32;
        for i in 0..5 {
            let key = s.seed.wrapping_add(70_000 + (beat + i) * 41);
            let lean = Vec2::from_angle((noise(key) - 0.5) * 2.5);
            let back = at - along * (0.07 * i as f32);
            let long = 0.2 + 0.1 * noise(key + 1);
            let power = 6. * (1. - 0.08 * i as f32);
            let lie = Lie::up(back, along.rotate(lean) * long, 0.032);
            self.light(false, STREAK, lie, STAR, power, 0.);
        }
        self.light(false, SOFT, Lie::square(at, 0.06, 0.), STAR, 2.2, 0.);
    }

    // The small flash and five thrown sparks where a spark ends.
    fn pop(&mut self, s: &Spark, at: Vec2, t: f32) {
        if t < 0.07 {
            self.light(false, SOFT, Lie::square(at, 0.17, 0.), STAR, 2.6 * (1. - t / 0.07), 0.);
            self.light(false, SOFT, Lie::square(at, 0.4, 0.), HALO, 0.07, 0.);
        }
        for i in 0..5 {
            let key = s.seed.wrapping_add(80_000 + i * 43);
            let kick = vec2((noise(key) - 0.5) * 2.6, -0.7 - 1.3 * noise(key + 1)) * 1.3;
            self.cinder(at, kick, 8., t / (0.12 + 0.13 * noise(key + 2)), t, 3.);
        }
    }

    // A thrown spark: white, then blue, then cooling to orange.
    fn cinder(&mut self, from: Vec2, kick: Vec2, weight: f32, u: f32, t: f32, power: f32) {
        if !(0. ..1.).contains(&u) {
            return;
        }
        let pull = Vec2::Y * (weight * PITCH);
        let v = kick + pull * t;
        let lie = Lie::up(from + kick * t + pull * (0.5 * t * t), v * 0.016 + v.normalize_or_zero() * 0.02, 0.013);
        self.light(false, STREAK, lie, ramp(&COOLING, u), power * (1. - u * u), 0.);
    }

    fn slam(&mut self, g: &Game, w: &Slam) {
        let t = g.t - w.t;
        let at = crate::project(w.at - g.pos);
        if t < 0.17 {
            // Three jagged arcs from the hand into the ground.
            let n = (t / 0.067) as u32;
            if t - n as f32 * 0.067 < 0.034 {
                let hand = crate::battle::gesture::hand(g);
                self.leap(hand, at, 0.055, 0.12, w.seed + n * 97, 3.8);
            }
        }
        if t < 0.08 {
            let fade = 1. - t / 0.08;
            self.light(false, SOFT, Lie::flat(at, 0.36, 0.), STAR, 1.1 * fade, 0.);
            self.light(false, SOFT, Lie::flat(at, 1.0, 0.), HALO, 0.09 * fade, 0.);
        }
        if t < 0.33 {
            // Crackle and sparks racing outward over the ground.
            for i in 0..34 {
                let key = w.seed + 300 + i * 29;
                let u = t / (0.1 + 0.2 * noise(key));
                if u < 1. {
                    let run = (2.5 + 8.5 * noise(key + 1)) * (1. - (-3. * t).exp()) / 3.;
                    let out = polar(noise(key + 2) * TAU) * (0.45 * noise(key + 3) + run);
                    let beat = (t * 20.) as u32;
                    let size = 0.3 + 0.25 * noise(key + 4);
                    let flick = if (beat + i) % 3 == 1 { 0.35 } else { 1. };
                    let p = lift(at + crate::project(out), 0.04);
                    self.arc_burst(false, p, size, key + beat * 7, hex(0xd8e0ff), 1.6 * flick * (1. - u * u));
                }
            }
            for i in 0..46 {
                let key = w.seed + 2000 + i * 23;
                let u = t / (0.12 + 0.18 * noise(key));
                if u < 1. {
                    let speed = 3. + 9. * noise(key + 1);
                    let dir = polar(noise(key + 2) * TAU);
                    let run = speed * (1. - (-3.5 * t).exp()) / 3.5;
                    let p = at + crate::project(dir * (0.35 * noise(key + 3) + run));
                    let v = crate::project(dir) * (speed * (-3.5 * t).exp());
                    let lie = Lie::up(lift(p, 0.06), v * 0.018, 0.02);
                    self.light(false, STREAK, lie, ramp(&RACING, u), 4.5 * (1. - u), 0.);
                }
            }
        }
        if t < 0.8 {
            for i in 0..6 {
                let key = w.seed + 5000 + i * 19;
                let u = (t - 0.02) / (0.5 + 0.3 * noise(key));
                if (0. ..1.).contains(&u) {
                    let run = (0.8 + 0.8 * noise(key + 1)) * (1. - (-3. * t).exp()) / 3.;
                    let p = at + crate::project(polar(noise(key + 2) * TAU) * (0.4 * noise(key + 3) + run));
                    let half = (0.18 + 0.1 * noise(key + 4)) * (0.6 + u);
                    let cover = curve(&[(0., 0.), (0.1, 0.35), (1., 0.)], u);
                    let lie = Lie::square(lift(p, 0.05 + 0.3 * t), half, noise(key + 5) * TAU + t);
                    self.light(false, SMOKE, lie, hex(0x6a6660), cover, cover);
                }
            }
        }
    }

    // Static drawn into the raised hand before the slam.
    fn gathering(&mut self, g: &Game) {
        let hand = crate::battle::gesture::hand(g);
        let p = (g.cast_phase.unwrap_or(0.) * 2.).clamp(0., 1.);
        let t = p * 0.38;
        self.light(false, SOFT, Lie::square(hand, 0.5, 0.), HALO, 0.09 * p, 0.);
        self.light(false, SOFT, Lie::square(hand, 0.08, 0.), STAR, 1.2 * p * p, 0.);
        for i in 0..44 {
            let key = 3101 + i * 47;
            let born = noise(key) * 0.3 - 0.06;
            let u = (t - born) / (0.2 + 0.05 * noise(key + 1));
            if !(0. ..1.).contains(&u) {
                continue;
            }
            let start = polar(noise(key + 2) * TAU) * (1.15 * (0.75 + 0.25 * noise(key + 3)));
            let spot = |u: f32| start.rotate(polar(1.9 * u)) * vec2(1., 0.8) * (1. - 0.94 * u);
            let (a, b) = (spot(u), spot(u + 0.07));
            let blink = 0.35 + 0.65 * ((u * 9. + noise(key + 4) * 6.).sin() * 0.5 + 0.5);
            let lie = Lie::up(hand + (a + b) * 0.5, (b - a) * 0.9, 0.016);
            self.light(false, STREAK, lie, hex(0xdfe6ff), 3.6 * blink * (u * 8.).min(1.), 0.);
        }
        let beat = (t * 15.) as u32;
        for i in 0..2 {
            let key = 3127 + beat * 59 + i * 211;
            if noise(key) < 0.35 + 0.6 * p {
                let from = hand + polar(noise(key + 1) * TAU) * (0.55 + 0.35 * noise(key + 2));
                self.leap(from, hand, 0.03, 0.1, key, 3.);
            }
            self.arc_burst(false, hand, 0.3 + 0.2 * p, key + 71, hex(0xd8e4ff), 2.4 * p);
        }
    }

    // A struck body: the spark leaps up it and it is shocked in jolts.
    fn electrocute(&mut self, g: &Game, j: &Jolt) {
        let t = g.t - j.t;
        let feet = crate::project(j.feet - g.pos);
        let touch = crate::project(j.touch - g.pos);
        let tall = j.height * PITCH;
        let chest = feet + UP * (tall * 0.62);
        if t < 0.067 {
            let fade = 1. - 0.6 * t / 0.067;
            self.light(false, SOFT, Lie::square(touch, 0.2, 0.), STAR, 1.2 * fade, 0.);
            self.light(false, SOFT, Lie::square(touch, 0.6, 0.), HALO, 0.09 * fade, 0.);
        }
        if t % 0.2 < 0.067 && t < 0.3 {
            self.leap(touch, chest, 0.045, 0.12, j.mark * 7 + (t * 15.) as u32, 3.4);
        }
        for i in 0..16 {
            let key = j.mark.wrapping_mul(97) + i * 13;
            let u = t / (0.09 + 0.08 * noise(key));
            if u < 1. {
                let v = vec2((noise(key + 1) - 0.5) * 2.2, -(6. + 4. * noise(key + 2)) * PITCH);
                let side = (noise(key + 3) - 0.5) * 2. * j.girth;
                let lie = Lie::up(feet + Vec2::X * side + v * t, v * 0.02, 0.016);
                self.light(false, STREAK, lie, ramp(&RACING, u), 4. * (1. - u * 0.7), 0.);
            }
        }
        let grip = g.storm.grip(j.on, g.t);
        // Forked arcs over the body on every jolt, re-struck 15 times a second.
        let n = (6. + 7. * j.girth * j.height) as u32;
        let spot = |key: u32| {
            let h = noise(key + 1);
            let wide = j.girth * 0.9 * (1. - 0.45 * (h - 0.45).abs());
            feet + vec2((noise(key + 2) - 0.5) * 2. * wide, -tall * (0.08 + 0.88 * h))
        };
        if grip > 0.3 {
            let beat = (t * 15.) as u32;
            for i in 0..n.min(26) {
                let key = j.mark.wrapping_mul(389) + beat * 1013 + i * 17;
                let size = 0.25 + 0.17 * noise(key + 3);
                self.arc_burst(false, spot(key), size, key, hex(0xc8d8ff), 2.8 * grip);
            }
        }
        // Sparks thrown off it, cooling from blue-white to orange.
        for i in 0..n.min(24) + 8 {
            let key = j.mark.wrapping_mul(577) + 50_000 + i * 31;
            let slot = noise(key);
            let born = if slot < 0.6 { slot * 0.16 } else { 0.168 + (slot - 0.6) * 0.18 };
            let life = 0.25 + 0.25 * noise(key + 6);
            let from = spot(key);
            let out = (from - (feet + UP * tall * 0.5)).normalize_or(UP);
            let kick = out * (1.2 + 1.8 * noise(key + 4)) + UP * 0.4;
            self.cinder(from, kick, 5., (t - born) / life, t - born, 3.6);
        }
        // The last crackle hops over the ground to its feet.
        if (0.5..0.567).contains(&t) || (0.75..0.817).contains(&t) {
            let side = if j.mark % 2 == 0 { 1. } else { -1. };
            let from = feet + crate::project(vec2(1.1 * side, -0.7)) * 0.7;
            self.leap(from, feet, 0.035, 0.1, j.mark * 11 + (t * 15.) as u32, 2.8);
        }
    }
}

#[cfg(test)]
#[path = "stormcrawl_tests.rs"]
mod tests;
