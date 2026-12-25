//! Enemy blows as they land: earth thrown up by a guardian's foot, grit out of
//! a struck patch, thrown stones, and a ward bursting under a blow it cannot
//! hold. The ice a guardian's foot lets loose is in rush.rs.
use super::lit::{Lie, HARD, SMOKE};
use super::*;
use crate::battle::bosses::{Attack, VOLLEY_FLIGHT};

const GRIT: Color = Color::new(0.82, 0.6, 0.38, 1.);
const DUST: Color = Color::new(0.9, 0.85, 0.74, 1.);
const STONE: Color = Color::new(0.5, 0.43, 0.35, 1.);
const SLATE: Color = Color::new(0.12, 0.1, 0.09, 1.);
const SOIL: Color = Color::new(0.5, 0.34, 0.2, 1.);
// How many grains make one thrown stone, and its rubble when it breaks.
const GRAINS: u32 = 170;
// How fast thrown grit and rubble come back down, metres a second squared.
const FALL: f32 = 6.5;
// A colour part of the way from `a` to `b`.
fn blend(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1.)
}

impl Batch {
    /// What a warning turns into on the tick it lands. `foot` is where the
    /// enemy stood, `p` the middle of the struck ground.
    pub(super) fn eruption(&mut self, foot: Vec2, p: Vec2, f: &Fx, seed: u32) {
        // A guardian's foot: dust and rock at the foot itself.
        if f.palm.y > 0. && Attack::of(f) != Attack::Volley {
            if f.radius > 0. {
                self.dust(foot, f, seed, false);
            }
            return;
        }
        match Attack::of(f) {
            Attack::Volley => {
                self.rubble(p, f, seed);
                self.grit(p, f, seed, 70);
            }
            _ => self.grit(p, f, seed, (f.radius * f.radius * 90.) as u32),
        }
    }

    /// The part of every foot's burst that rises behind the guardian's body,
    /// drawn before the bodies.
    pub(super) fn dust_behind(&mut self, g: &Game) {
        for f in g.fx.iter().filter(|f| f.kind == 16) {
            if f.palm.y > 0. && f.radius > 0. && Attack::of(f) != Attack::Volley {
                let foot = crate::project(f.from - g.pos);
                self.dust(foot, f, f.id.wrapping_mul(7919), true);
            }
        }
    }

    // Earth thrown up where the foot came down. It leaves the foot fast,
    // climbs, spreads and thins in the air: nothing of it lies on the ground.
    // `behind` picks the half that belongs under the bodies.
    fn dust(&mut self, foot: Vec2, f: &Fx, seed: u32, behind: bool) {
        let t = f.age + 0.02;
        // A guardian that faces away has its foot on the far side of its body.
        let away = f.palm.y > 0. && (f.palm.y - 1.).sin() > 0.15;
        let under = |out: Vec2| away || out.y > 0.1;
        let square = |c: Color| [c.r * c.r, c.g * c.g, c.b * c.b];
        // Thrown out fast along the ground, held back by the air.
        let run = |speed: f32, drag: f32| speed * (1. - (-drag * t).exp()) / drag;
        // Earth dust in low rolling puffs, wide of the foot at once.
        for i in 0..46u32 {
            let key = seed + 7 + i * 13;
            let life = 0.42 + 0.4 * noise(key + 1);
            let u = t / life;
            if u >= 1. {
                continue;
            }
            let out = polar(i as f32 * 2.399_963 + noise(key));
            if under(out) != behind {
                continue;
            }
            let reach = 0.15 + run(3.5 + 9.5 * noise(key + 2), 4.2);
            let height = 0.1 + (0.1 + 0.5 * noise(key + 3)) * u;
            let half = (0.2 + 0.26 * noise(key + 4)) * (0.55 + 1.1 * u);
            let at = foot + crate::project(out * reach) + UP * (height * PITCH);
            // The mage is never lost in it.
            let clear = if at.x.abs() < 0.6 && at.y > -1.4 && at.y < 0.2 { 0.2 } else { 1. };
            let a = 0.5 * clear * if u < 0.08 { u * 12.5 } else { (1. - u) / 0.92 };
            let tint = blend(SOIL, DUST, 0.1 + 0.35 * noise(key + 5));
            self.light(behind, SMOKE, Lie::square(at, half, noise(key + 6) * TAU + u), square(tint), a * 0.7, a);
        }
        // Earth and stones knocked out from under it: thrown, then falling.
        for i in 0..210u32 {
            let key = seed + 5003 + i * 17;
            let out = polar(noise(key) * TAU);
            if under(out) != behind {
                continue;
            }
            let clod = i % 7 == 0;
            let up = 2. + 4.2 * noise(key + 2);
            let height = 0.05 + up * t - 2. * FALL * t * t;
            if height < 0. {
                continue;
            }
            let reach = 0.35 * noise(key + 4) + (1.6 + 5.2 * noise(key + 1)) * t;
            let at = foot + crate::project(out * reach) + UP * (height * PITCH);
            if clod {
                // A lump of soil: dark below, lit on top, never a round dot.
                let r = 0.03 + 0.035 * noise(key + 3);
                let spin = noise(key + 5) * TAU + 9. * t;
                for (k, tint) in [blend(SLATE, SOIL, 0.55), SOIL, blend(SOIL, GRIT, 0.6)].into_iter().enumerate() {
                    let off = polar(spin + k as f32 * 2.1) * (r * 0.5) - Vec2::Y * (r * 0.3 * k as f32);
                    let size = r * [1., 0.8, 0.42][k];
                    self.light(behind, HARD, Lie::square(at + off, size, spin), square(tint), 0.9, 1.);
                }
            } else {
                let tint = if i % 3 == 0 { GRIT } else { SOIL };
                self.light(behind, HARD, Lie::square(at, 0.013 + 0.02 * noise(key + 3), 0.), square(tint), 0.95, 0.95);
            }
        }
    }

    // Earth thrown up out of a struck patch. Every grain starts somewhere on
    // the patch, most of them near the middle where the blow fell, leaves hot
    // and fast and cools to soil as it climbs: a standing plume as tall as
    // the mage and more, not a ring and not a lit floor.
    fn grit(&mut self, p: Vec2, f: &Fx, seed: u32, count: u32) {
        // Off the ground on the very tick of the blow.
        let t = f.age + 0.05;
        let u = (f.age / f.life).clamp(0., 1.);
        let fade = (1. - u).powf(0.7);
        let cool = (u * 3.).min(1.);
        for i in 0..count {
            let key = seed + 11 + i * 23;
            let out = polar(noise(key) * TAU);
            let start = out * (f.radius * 0.8 * noise(key + 1));
            let speed = 3.5 + 6. * noise(key + 2);
            let height = (speed * t - FALL * t * t).max(0.);
            // A grain that is about to come down again goes out.
            let down = ((speed / FALL - t) / 0.12).clamp(0., 1.);
            let drift = out * ((0.3 + 1.4 * noise(key + 3)) * t);
            let at = p + crate::project(start + drift) + UP * (height * PITCH);
            let hot = [SUN, AMBER, SUN, PEARL][(i % 4) as usize];
            let cold = [SOIL, GRIT, GRIT, DUST][(i % 4) as usize];
            let tint = blend(hot, cold, cool);
            self.glow(at, 0.03 + 0.03 * noise(key + 4), tint, fade * down * 0.95);
        }
    }

    // One rock of fine grains at `at`: an even, close disc of them with a
    // lumpy edge that turns as it tumbles, lit from above on one side and
    // dark beneath, so it reads as a solid stone. `burst` throws the grains
    // apart (0: whole).
    fn rock(&mut self, at: Vec2, spin: f32, seed: u32, burst: f32, alpha: f32) {
        const SIZE: f32 = 0.4;
        for i in 0..GRAINS {
            let key = seed + 5 + i * 37;
            let turn = i as f32 * 2.399_963;
            let lump = 1. + 0.2 * (3. * turn + (seed % 7) as f32).sin();
            let reach = ((i as f32 + 0.5) / GRAINS as f32).sqrt() * lump;
            let way = polar(turn + spin);
            // The light comes from the upper left, wherever the rock has turned.
            let lit = (0.5 - 0.5 * reach * way.dot(vec2(0.5, 0.86))).clamp(0., 1.);
            let tint = blend(SLATE, STONE, lit * lit * (0.85 + 0.3 * noise(key + 2)));
            let flung = way * (burst * (0.6 + 2.4 * noise(key + 1)));
            let grain = (way * (reach * SIZE) + flung) * vec2(1., 0.85);
            self.glow(at + grain, 0.058 + 0.012 * noise(key + 3), tint, alpha);
        }
    }

    // The thrown stone breaks where it lands: its grains leap apart, up into
    // the air, and go out before they come down.
    fn rubble(&mut self, p: Vec2, f: &Fx, seed: u32) {
        let t = f.age + 0.03;
        let fade = (1. - f.age / f.life).clamp(0., 1.);
        let height = (0.25 + 2.6 * t - FALL * t * t).max(0.);
        let down = ((0.47 - t) / 0.2).clamp(0., 1.);
        self.rock(p + UP * (height * PITCH), t * 9., seed, t * 1.3, fade * down * 0.9);
    }

    /// A volley's stone in the air: it leaves the hand when the throw lets go
    /// and comes down on its mark exactly as the warning runs out.
    pub(super) fn stone(&mut self, feet: Vec2, mark: Vec2, f: &Fx, seed: u32) {
        let release = f.palm.y;
        if Attack::of(f) != Attack::Volley || release <= 0. || f.age < release {
            return;
        }
        let flight = (f.life - release).max(0.01);
        let hand = feet + UP * (f.radius * 1.75 * PITCH);
        // The stones that land later are lobbed higher.
        let lob = (0.5 + 2.2 * (flight - VOLLEY_FLIGHT).max(0.)) * PITCH;
        let path = |u: f32| hand.lerp(mark, u) + UP * (4. * u * (1. - u) * lob);
        let u = ((f.age - release) / flight).clamp(0., 1.);
        self.rock(path(u), (seed % 628) as f32 * 0.01 + f.age * 9., seed, 0., 0.95);
        // A thin tail of dust shed behind it.
        for k in 1..=10u32 {
            let key = seed + 900 + k * 7;
            let wobble = (vec2(noise(key), noise(key + 1)) - 0.5) * 0.16;
            let behind = path((u - 0.03 * k as f32).max(0.));
            self.glow(behind + wobble, 0.024, DUST, 0.55 * (1. - k as f32 / 11.));
        }
    }

    /// The ward gives way: its shell breaks into nine plates of motes that
    /// fly apart, come undone and fall. `feet` is where the mage stood.
    pub(super) fn ward_burst(&mut self, feet: Vec2, f: &Fx, seed: u32) {
        const MOTES: u32 = 216;
        let t = f.age;
        let heat = 1. - (t / f.life).clamp(0., 1.);
        let fade = heat.powf(1.5);
        // The cap, five plates around the middle and three low ones.
        let plates: [Vec3; 9] = std::array::from_fn(|k| match k {
            0 => Vec3::Z,
            1..=5 => (polar(k as f32 * TAU / 5. + 0.35) * 0.98).extend(0.2),
            _ => (polar(k as f32 * TAU / 3. + 0.9) * 0.83).extend(-0.55),
        });
        for i in 0..MOTES {
            // An even spread of points over the whole shell.
            let z = 1. - 2. * (i as f32 + 0.5) / MOTES as f32;
            let normal = (polar(i as f32 * 2.399_963) * (1. - z * z).sqrt()).extend(z);
            let nearest = |a: &(usize, &Vec3), b: &(usize, &Vec3)| {
                a.1.dot(normal).total_cmp(&b.1.dot(normal))
            };
            let (k, plate) = plates.iter().enumerate().max_by(nearest).unwrap();
            // Each plate flies its own way, and its motes come loose from it.
            let speed = 1.5 + 2.2 * noise(seed + 19 * (k as u32 + 1));
            let loose = (normal - *plate) * ((0.5 + 1.3 * noise(seed + 7 * i)) * t);
            let flung = ward_projection(normal + *plate * (speed * t) + loose);
            let at = feet + WARD_CENTER + flung.truncate() * WARD_RADIUS + Vec2::Y * (2.6 * t * t);
            let size = 0.03 + 0.014 * noise(seed + 3 * i);
            self.glow(at, size, gold(heat), fade * (0.55 + 0.45 * heat));
            if i % 3 == 0 {
                self.glow(at, 0.016, PEARL, fade);
            }
        }
    }
}

#[cfg(test)]
#[path = "quake_tests.rs"]
mod tests;
