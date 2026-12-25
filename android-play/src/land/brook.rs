//! Silver willow shallows. Both the water and the bank planting use world metres.
use super::{smooth, View};
use macroquad::prelude::*;
use std::cell::RefCell;
use std::f32::consts::TAU;

/// Centreline and half-width measured along Y at this X.
pub(super) fn bank(x: f32, reach: usize) -> (f32, f32) {
    let (height, s) = if reach == 0 { (0., x) } else { (135., -x) };
    let y = height + s * 0.21 + 1.72 * (s * 0.078).sin() - 0.32 * (s * 0.31).sin()
        + 0.075 * (s * 1.63).sin()
        + 0.036 * (s * 4.2).sin();
    let w = 1.73
        + 0.28 * (s * 0.42).sin()
        + 0.13 * (s * 1.12 + 0.7).cos()
        + 0.064 * (s * 2.95).sin()
        + 0.049 * (s * 6.2).cos();
    (y, w)
}

// Bake a periodic light field once. Warped gaps between neighbouring foci
// form the thin caustics, with much brighter broken sky glints across them.
fn surface() -> Texture2D {
    const W: u16 = 512;
    const H: u16 = 384;
    let mut pixels = Vec::with_capacity(W as usize * H as usize * 4);
    let mut seed = 0x9bdc76a9_u32;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        0.12 + seed as f32 * (0.76 / u32::MAX as f32)
    };
    let foci: [Vec2; 16 * 12] = std::array::from_fn(|_| vec2(rnd(), rnd()));
    for j in 0..H {
        let y = j as f32 * TAU / H as f32;
        for i in 0..W {
            let x = i as f32 * TAU / W as f32;
            let crest = (x * 5. + y * 2.).sin() + (x * 9. - y * 11.).cos() * 0.56;
            let bend = (x * 4. - y * 6.).sin() + 0.44 * (x * 15. + y * 7.).sin();
            let p = vec2(
                x * (16. / TAU) + bend * 0.19,
                y * (12. / TAU) + crest * 0.26 + (x * 17. - y * 5.).cos() * 0.05,
            );
            let base = p.floor().as_ivec2();
            let (mut a, mut b) = (9_f32, 9_f32);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let c = base + ivec2(dx, dy);
                    let idx = c.y.rem_euclid(12) * 16 + c.x.rem_euclid(16);
                    let d = p.distance_squared(c.as_vec2() + foci[idx as usize]);
                    b = b.min(a.max(d));
                    a = a.min(d);
                }
            }
            let lens = smooth(1. - 9. * (b - a)) * smooth(0.52 + bend * 0.5);
            let wave = (y * 33. + 1.04 * crest + 0.74 * bend - x * 2.).sin();
            let chop = (x * 11. - y * 9. + 2.1 * bend).cos();
            let break_up = smooth(0.5 + 0.42 * (y * 4. - x * 2. + crest).sin() + 0.24 * bend);
            let shine = smooth(6. * (wave - 0.83)) * smooth(0.98 * chop + 0.26 * crest);
            let gleam = smooth(((y * 61. + 1.23 * bend - x * 16.).sin() - 0.86) * 7.)
                * smooth(0.68 * crest + 0.29 * chop + 0.14);
            let foam = (0.21 + 0.55 * lens + 0.8 * shine + 0.69 * gleam).min(1.);
            pixels.extend_from_slice(&[
                (97. + 158. * foam) as u8,
                (169. + 86. * foam) as u8,
                (197. + 58. * foam) as u8,
                (255.
                    * (lens * 0.49
                        + (shine + gleam) * (0.18 + 0.97 * break_up)
                        + 0.042 * (1. + wave))) as u8,
            ]);
        }
    }
    let tex = Texture2D::from_rgba8(W, H, &pixels);
    tex.set_filter(FilterMode::Linear);
    tex
}

const COLS: u16 = 34;
const ROWS: u16 = 24;
// Macroquad truncates meshes exceeding its 5,000 index batch on Android.
const _: () = assert!(COLS * ROWS * 6 < 5000);

pub(super) struct Brook {
    stones: Texture2D,
    water: Texture2D,
    strip: RefCell<Mesh>,
    splash: RefCell<Splash>,
}

impl Brook {
    pub(super) fn new() -> Self {
        let stones = Texture2D::from_file_with_format(
            include_bytes!("../../assets/vale/shallows.jpg"),
            None,
        );
        stones.set_filter(FilterMode::Linear);
        let mut indices = Vec::with_capacity((COLS * ROWS * 6) as usize);
        for i in 0..COLS {
            for j in 0..ROWS {
                let a = i * (ROWS + 1) + j;
                let b = a + ROWS + 1;
                indices.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
            }
        }
        Self {
            stones,
            water: surface(),
            strip: RefCell::new(Mesh {
                vertices: Vec::with_capacity(((COLS + 1) * (ROWS + 1)) as usize),
                indices,
                texture: None,
            }),
            splash: RefCell::new(Splash::default()),
        }
    }

    pub(super) fn draw(&self, view: View, habitat: &super::moon::Habitat) {
        let mut mesh = self.strip.borrow_mut();
        for reach in 0..2 {
            // Bound the channel by its straight grade plus bends and wet shoulders.
            let grade = |x| {
                if reach == 0 {
                    0.21 * x
                } else {
                    135. - 0.21 * x
                }
            };
            let (a, b) = (grade(view.min.x), grade(view.max.x));
            if a.min(b) > view.max.y + 5. || a.max(b) < view.min.y - 5. {
                continue;
            }
            let direction = if reach == 0 { 1. } else { -1. };
            let t = view.time;
            let blooms = habitat.bank_blooms(view, reach);
            for (layer, speed) in [0., 0.19, 0.73].into_iter().enumerate() {
                // Slow water shears past the reeds. The main current sweeps
                // through it, with both moving in the direction of the wakes.
                let current = layer > 0;
                let span = if current { 5.8 } else { 3.7 };
                let slide = direction * ((t * speed) % span);
                mesh.texture = Some(if current {
                    self.water.clone()
                } else {
                    self.stones.clone()
                });
                let start = ((view.min.x - slide) / span).floor() as i32;
                let end = ((view.max.x - slide) / span).floor() as i32;
                for tile in start..=end {
                    let left = tile as f32 * span + slide;
                    let mid = grade(left + span * 0.5);
                    if mid < view.min.y - 6. || mid > view.max.y + 6. {
                        continue;
                    }
                    mesh.vertices.clear();
                    for i in 0..=COLS {
                        let u = i as f32 / COLS as f32;
                        let x = left + u * span;
                        let (centre, half) = bank(x, reach);
                        let sun = super::moon::sunbeam(vec2(x, centre), t);
                        let sky = (0.47
                            + 0.24 * (x * 0.78 + 0.65).cos()
                            + 0.16 * (x * 2.12).sin()
                            + sun * 0.5)
                            .clamp(0., 1.);
                        let mut reflection = [0_f32; 2];
                        for &(b, width, side) in &blooms {
                            let d = (x - b + 0.088 * (t * 2.7 + x * 8.).sin()).abs();
                            reflection[side] = reflection[side].max(smooth(1. - d / width));
                        }
                        for j in 0..=ROWS {
                            let v = j as f32 / ROWS as f32;
                            let s = (v - 0.5) * 2.32;
                            let p = vec2(x, centre + s * half);
                            let edge = s.abs();
                            let ripple = (x * 3.5 + p.y * 7.3 - direction * t * 2.8).sin();
                            let swirl = (x * 2.8 - p.y * 3.6 - direction * t * 1.9).cos();
                            let cross = (x * 6.3 + p.y * 2.8 + t * 1.82).sin();
                            let purple = reflection[usize::from(s > 0.)]
                                * smooth(1. - (edge - 0.63).abs() * 1.65);
                            let free = vec2(u * (1. - u), v * (1. - v));
                            let mut uv = vec2(u, 1. - v);
                            let color = if current {
                                uv += free * vec2(0.048 * swirl + 0.014 * cross, 0.046 * ripple);
                                // Unwind the micro bends of the river bank from
                                // the highlights so they flow past the rocks.
                                uv.y -= 0.79
                                    * ((centre - grade(x)) / 5.5 + s * (half - 1.73) / 4.15)
                                    * free.y;
                                let margin = smooth((edge - 0.12 + 0.09 * swirl) * 1.42);
                                let mix = if layer == 1 {
                                    uv.x = 1. - uv.x;
                                    0.19 + 0.81 * margin
                                } else {
                                    1. - 0.91 * margin
                                };
                                let light = 0.38
                                    + 0.7 * sky
                                    + 0.26 * ripple
                                    + 0.19 * swirl
                                    + 0.13 * cross
                                    + purple * 0.59;
                                Color::new(
                                    0.81 + 0.17 * purple,
                                    0.98 - 0.63 * purple,
                                    1.,
                                    light.clamp(0., 1.) * smooth((1.04 - edge) * 4.) * mix,
                                )
                            } else {
                                // Keep the pebbles legible under a little moving refraction.
                                uv.x += (0.012 * ripple + 0.008 * cross) * free.x;
                                // Separate the refracted bed from the bank's fine
                                // irregularities so the stones do not bend into waves.
                                uv.y += (0.016 * swirl + 0.006 * ripple) * free.y
                                    - 0.68
                                        * ((centre - grade(x)) / 5.5 + s * (half - 1.73) / 4.15)
                                        * v
                                        * (1. - v);
                                if tile & 1 != 0 {
                                    uv.x = 1. - uv.x;
                                }
                                let bank = smooth((edge - 0.52) * 2.15);
                                let l = 0.31 + 0.39 * sky - 0.16 * bank
                                    + 0.019 * ripple * cross
                                    + 0.03 * swirl;
                                let flash = purple * (0.56 + 0.31 * ripple + 0.13 * cross);
                                let ford = smooth((2.4 - x.abs()) / 1.6);
                                Color::new(
                                    l * (0.58 + ford * 0.46) + flash * 0.48,
                                    l * 0.85 - flash * 0.08,
                                    l + 0.08 - ford * 0.16 + flash * 0.33,
                                    smooth((1.16 - edge) * 4.6),
                                )
                            };
                            mesh.vertices
                                .push(Vertex::new2(view.project(p).extend(0.), uv, color));
                        }
                    }
                    draw_mesh(&mesh);
                }
            }
        }
    }

    // The spray crosses the boots, with no emission or light on the ground.
    pub(super) fn spray(&self, view: View) {
        self.splash.borrow_mut().draw(view);
    }
}

#[derive(Default)]
struct Splash {
    last: Option<(Vec2, f32)>,
    travel: f32,
    strike: usize,
    kicks: [(Vec2, Vec2, f32); 6],
}

impl Splash {
    fn advance(&mut self, hero: Vec2, time: f32) {
        let Some((old, then)) = self.last.replace((hero, time)) else {
            return;
        };
        let step = hero - old;
        let dt = time - then;
        if dt < 0. || dt > 0.3 || step.length() > 2.5 {
            self.strike = 0;
            self.travel = 0.;
            return;
        }
        let wet = (0..2).any(|i| {
            let (y, half) = bank(hero.x, i);
            (hero.y - y).abs() < half
        });
        if wet {
            self.travel += step.length();
            if self.travel >= 0.45 {
                self.travel %= 0.45;
                let forward = step.normalize_or_zero();
                let side = forward.perp() * if self.strike % 2 == 0 { 1. } else { -1. };
                self.kicks[self.strike % 6] = (hero + side * 0.13, side, time);
                self.strike += 1;
            }
        } else {
            self.travel = 0.;
        }
    }

    fn draw(&mut self, view: View) {
        self.advance(view.hero, view.time);
        for k in self.strike.saturating_sub(6)..self.strike {
            let (at, side, t) = self.kicks[k % 6];
            let age = view.time - t;
            if age > 0.43 {
                continue;
            }
            // Tiny unlit drops fall back under gravity, leaving no trail on land.
            for n in 0..19 {
                let seed = (k * 19 + n) as f32;
                let speed = 1.48 + 0.61 * (seed * 5.77).cos();
                let height = age * (speed - 4.905 * age);
                if height <= 0. {
                    continue;
                }
                let drift = side * (1.16 + 0.94 * (seed * 2.31).sin())
                    + side.perp() * (seed * 3.91).sin() * 1.21;
                let p = view.project(at + drift * age) - Vec2::Y * (view.ppm * height * 0.62);
                let size = (view.ppm * (0.017 + 0.008 * seed.cos())).max(0.65);
                let alpha = smooth(height * 32.) * 0.81;
                draw_poly(p.x, p.y, 6, size, 0., Color::new(0.76, 0.91, 0.99, alpha));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_fords_splash_only_on_real_motion_in_water() {
        for y in [0., 135.] {
            let ford = vec2(0., y);
            let mut spray = Splash::default();
            spray.advance(ford, 0.);
            spray.advance(ford, 0.1);
            assert_eq!(spray.strike, 0);
            spray.advance(ford + Vec2::Y * 0.5, 0.2);
            assert_eq!(spray.strike, 1);
            for i in 2..=8 {
                spray.advance(ford + Vec2::Y * (i as f32 * 0.5), 0.1 + i as f32 * 0.1);
            }
            let before = spray.strike;
            spray.advance(ford + Vec2::Y * 4.5, 1.);
            assert_eq!(spray.strike, before);
            spray.advance(ford, 0.);
            assert_eq!(spray.strike, 0);
        }
    }
}
