//! Enemy blows as they land, built only from small motes: grit thrown out of
//! a struck patch, crystal spikes around a stomping foot, thrown stones, and
//! a ward bursting under a blow it cannot hold. No disc, ring, line, lit
//! ground or ball of light: every form is many tiny points with dark between.
use super::*;
use crate::battle::bosses::{Attack, VOLLEY_FLIGHT};

const GRIT: Color = Color::new(0.82, 0.6, 0.38, 1.);
const DUST: Color = Color::new(0.9, 0.85, 0.74, 1.);
// The two faces of a crystal: the far, lit ice face and the blue face toward the mage.
const FROST: Color = Color::new(0.66, 0.9, 1., 1.);
const GLASS: Color = Color::new(0.24, 0.54, 0.96, 1.);
// The glint on the lit ridge near a crystal's point.
// The light face of a crystal: ice blue, not white, so it holds on grass.
const ICE_FACE: Color = Color::new(0.5, 0.78, 0.98, 1.);
const PALE_ICE: Color = Color::new(0.86, 0.97, 1., 1.);
// How far apart the motes that fill a crystal face sit, in metres on screen.
pub(super) const WEAVE_STEP: f32 = 0.032;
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

// One crystal of an eruption: where its foot stands, its drawn length from
// foot to point, half its width, its height in metres, how long after the
// blow it starts up, and its own noise key.
struct Spire {
    base: Vec2,
    axis: Vec2,
    half: f32,
    tall: f32,
    wait: f32,
    key: u32,
}

impl Spire {
    fn new(base: Vec2, out: Vec2, tall: f32, wait: f32, key: u32) -> Self {
        let lean = 0.1 + 0.2 * noise(key + 2);
        let axis = crate::project(out * (tall * lean.sin())) + UP * (tall * lean.cos() * PITCH);
        Self { base, axis, half: tall * (0.11 + 0.025 * noise(key + 3)), tall, wait, key }
    }

    // Steps sideways until no part of it is drawn over a body standing at
    // `who`, `wide` to each side and `high` up the screen.
    fn clear_of(&mut self, who: Vec2, wide: f32, high: f32) {
        self.base.x += self.shift(who, wide, high);
    }

    // How far it must step sideways to stand clear of that body (0: clear).
    fn shift(&self, who: Vec2, wide: f32, high: f32) -> f32 {
        let up = -self.axis.y;
        let low = ((self.base.y - who.y - 0.1) / up).clamp(0., 1.);
        let top = ((self.base.y - who.y + high) / up).clamp(0., 1.);
        if top <= low {
            return 0.;
        }
        let a = self.base.x + self.axis.x * low - who.x;
        let b = self.base.x + self.axis.x * top - who.x;
        let room = wide + self.half;
        if a.min(b) < room && a.max(b) > -room {
            if a + b >= 0. { room - a.min(b) } else { -room - a.max(b) }
        } else {
            0.
        }
    }
}

impl Batch {
    /// What a warning turns into on the tick it lands. `foot` is where the
    /// enemy stood, `p` the middle of the struck ground.
    pub(super) fn eruption(&mut self, foot: Vec2, p: Vec2, f: &Fx, seed: u32) {
        match Attack::of(f) {
            // One great crystal straight under whoever the stomp wounds.
            Attack::Stomp if f.radius <= 0. => {
                self.crystal(&Spire::new(p, Vec2::ZERO, 3.6, 0., seed), f);
            }
            Attack::Stomp => {
                self.dust(foot, f.age, seed);
                // A crown of crystals stands up out of the whole struck
                // ground, tallest behind the guardian (three mages high and
                // more) and lowest toward the camera, so it never hides the
                // fight. The far ones are drawn first, so the near ones
                // stand in front of them.
                const CROWN: usize = 14;
                let mut crown: [Spire; CROWN] = std::array::from_fn(|s| {
                    let key = seed + 101 * (s as u32 + 1);
                    let out = polar(s as f32 * 2.399_963 + noise(key) * 0.5);
                    // Spread evenly over the ground, clear of the feet.
                    let spread = ((s as f32 + 0.5) / CROWN as f32).sqrt();
                    let reach = 1.5 + (f.radius * 0.93 - 1.5) * spread;
                    let great = if s % 2 == 0 { 1. } else { 0.6 };
                    let tall = (2.2 + 1.9 * (1. + out.y) + 0.8 * noise(key + 1)) * great;
                    // The burst runs outward from the foot within a blink.
                    let wait = 0.06 * reach / f.radius;
                    let mut spire = Spire::new(p + crate::project(out * reach), out, tall, wait, key);
                    // None is drawn over the mage or over the guardian; the
                    // mage goes last, so she always wins.
                    spire.clear_of(foot, 1.1, 2.6);
                    spire.clear_of(Vec2::ZERO, 0.65, 1.7);
                    spire
                });
                crown.sort_by(|a, b| a.base.y.total_cmp(&b.base.y));
                // One that cannot stand clear of both is not raised at all.
                for spire in crown.iter().filter(|s| s.shift(foot, 1.1, 2.6) == 0.) {
                    self.crystal(spire, f);
                }
            }
            Attack::Volley => {
                self.rubble(p, f, seed);
                self.grit(p, f, seed, 70);
            }
            _ => self.grit(p, f, seed, (f.radius * f.radius * 90.) as u32),
        }
    }

    // A crystal: a foot, a long prism and a pointed cap, seen as two faces
    // split by a thin dark seam: a deep blue face toward the mage and a
    // lighter ice face on the far side. Each face is a dense, scattered fill
    // of very fine motes that overlap, so it reads as a solid face and is
    // still nothing but points; a few motes glitter. Each face is brightest on
    // its outer edge, darker at the foot, and the cap is bright and crisp. It
    // comes up point first on the tick it is born, stands, then comes apart
    // from the cap down, and what comes loose goes out in the air.
    fn crystal(&mut self, s: &Spire, f: &Fx) {
        // How far apart the motes of the fill sit, in metres on the screen.
        const WEAVE: f32 = WEAVE_STEP;
        let (key, tall) = (s.key, s.tall);
        let grown = ((f.age - s.wait) / 0.1).clamp(0., 1.);
        let rise = 0.32 + 0.68 * (1. - (1. - grown).powi(3));
        let crumble = ((f.age / f.life - 0.5) / 0.5).clamp(0., 1.);
        let across = vec2(-s.axis.y, s.axis.x).normalize_or_zero();
        let length = s.axis.normalize_or_zero();
        // The mage stands at the origin: the blue face is the side toward her.
        let toward = if (-s.base).dot(across) >= 0. { 1. } else { -1. };
        let faces = [(-1., -0.05), (0.05, 1.)];
        let rows = (s.axis.length() / WEAVE).ceil().max(2.) as u32;
        for row in 0..rows {
            let along = (row as f32 + 0.5) / rows as f32;
            // A straight prism, a short flare at the foot, a pointed cap.
            let girth = if along < 0.06 {
                0.85 + 2.5 * along
            } else if along < 0.74 {
                1.
            } else {
                (1. - along) / 0.26
            };
            let wide = s.half * girth;
            let cap = along >= 0.74;
            // The cap goes first, and the whole row with it.
            let go = (crumble * 1.8 - (1. - along) * 0.8).clamp(0., 1.);
            // It comes up out of the ground point first: the rows still
            // below ground are not there yet.
            let shown = along - (1. - rise);
            if shown < 0. {
                continue;
            }
            let high = (-s.axis.y * shown).max(0.05);
            let fall = (tall * PITCH * 0.5 * go * go).min(high * 0.9);
            let fade = (1. - go).powf(0.7) * (1. - fall / high);
            let spine = s.base + s.axis * shown + Vec2::Y * fall;
            for (n, (left, right)) in faces.into_iter().enumerate() {
                let near = (left + right) * toward > 0.;
                let tone = if near { GLASS } else { ICE_FACE };
                let count = ((right - left) * wide / WEAVE).round() as u32;
                if count == 0 && wide * 2. < WEAVE * 0.3 {
                    continue;
                }
                // Each row starts at its own random offset: no grid.
                let phase = noise(key + 7919 * (row + 1) + 17 * n as u32);
                for col in 0..count.max(1) {
                    let mk = key + 7919 * (row + 1) + 131 * (n as u32 * 40 + col);
                    // The first and last mote of a row sit on the face's edge.
                    let interior = col > 0 && col + 1 < count;
                    let shift = if interior { phase - 0.5 } else { 0. };
                    let step = ((col as f32 + 0.5 + shift) / count.max(1) as f32).clamp(0., 1.);
                    let c = left + (right - left) * step;
                    // Scattered freely along the crystal, but held in across
                    // near the outline, so every edge stays crisp.
                    let inside = (step.min(1. - step) * count as f32 * 2.).min(1.);
                    let jitter = length * ((noise(mk) - 0.5) * WEAVE * 1.1)
                        + across * ((noise(mk + 1) - 0.5) * WEAVE * 0.9 * inside);
                    // Brightest on the face's outer edge, darker in its body.
                    let outer = c.abs();
                    let shade = 0.78 + 0.4 * outer.powi(3);
                    // Dark at the foot, lighter toward the point; the cap shines.
                    let height = if cap { 1.35 } else { 0.8 + 0.3 * along };
                    let glitter = if noise(mk + 6) < 0.07 { 1.6 } else { 1. };
                    let lit = shade * height * glitter * (0.88 + 0.24 * noise(mk + 5));
                    let tint = Color::new(
                        (tone.r * lit).min(1.),
                        (tone.g * lit).min(1.),
                        (tone.b * lit).min(1.),
                        1.,
                    );
                    let loose = vec2((c * 0.5 + noise(mk + 2) - 0.5) * 0.7, 0.3 * noise(mk + 3)) * go;
                    let at = spine + across * (c * wide) + jitter + loose;
                    let size = WEAVE * (0.7 + 0.2 * inside + 0.2 * noise(mk + 4));
                    self.glow(at, size, tint, fade * 0.95);
                }
            }
        }
    }

    // Fine dust thrown up where the foot came down. It leaves the foot fast,
    // climbs, spreads and thins in the air: nothing of it lies on the ground.
    fn dust(&mut self, foot: Vec2, age: f32, seed: u32) {
        const LIFE: f32 = 1.05;
        if age >= LIFE {
            return;
        }
        let t = age + 0.03;
        let slow = 1. - (-t * 4.).exp();
        let fade = (1. - age / LIFE).powi(2);
        for i in 0..230u32 {
            let key = seed + 7 + i * 13;
            let out = polar(noise(key) * TAU);
            let reach = (0.2 + 1.9 * noise(key + 1)) * slow;
            let height = 0.25 + (0.8 + 3.2 * noise(key + 2)) * slow;
            let at = foot + crate::project(out * reach) + UP * (height * PITCH);
            let tint = if i % 3 == 0 { GRIT } else { DUST };
            self.glow(at, 0.03 + 0.026 * noise(key + 3), tint, fade * 0.85);
        }
    }

    /// A stomp's warning: for the whole warning, dense fine points come up
    /// out of the ground all round the stomping foot and rise into the air,
    /// thickest near the foot, more and faster as the stomp nears: grit and
    /// crystal dust lifting before the crystals break out. They only rise;
    /// nothing is drawn in, spun or marked on the ground.
    pub(super) fn gather(&mut self, foot: Vec2, f: &Fx, time: f32) {
        let u = (f.age / f.life).clamp(0., 1.);
        let count = ((motes(f.radius) as f32 * self.thin) as u32).max(1);
        // Half of them from the first tick, all of them by the end.
        let shown = ((0.5 + 0.5 * u) * count as f32) as u32;
        let reach = (f.radius * 0.6).clamp(1.6, 2.6);
        for i in 0..shown {
            let key = 9001 + i * 31;
            // Close round the foot, thinning outward: no rim, no ring.
            let out = (0.25 + 0.75 * noise(key).powf(1.6)) * reach;
            let way = polar(noise(key + 1) * TAU);
            let speed = (0.5 + 0.5 * noise(key + 2)) * (0.8 + 0.9 * u);
            let climb = (time * speed + noise(key + 3)).fract();
            let height = 0.05 + (1.4 + 1.6 * noise(key + 6)) * climb;
            let sway = way.perp() * (0.06 * (time * 3. + noise(key + 4) * TAU).sin());
            let point = foot + crate::project(way * out + sway) + UP * (height * PITCH);
            // Each comes out of the ground and thins away overhead.
            let ends = (climb * 8.).min(1.) * ((1. - climb) * 3.).min(1.);
            let near = 1. - (out / reach) * 0.5;
            let colour = if i % 3 == 0 { FROST } else if i % 3 == 1 { PALE_ICE } else { DUST };
            let alpha = (0.6 + 0.35 * u) * near * ends;
            self.glow(point, 0.03 + 0.018 * noise(key + 5), colour, alpha);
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
