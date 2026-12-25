//! Surface displacement at the two fords. Old waves travel with the water.
use super::{brook, smooth, View};
use macroquad::prelude::*;
use std::cell::RefCell;

fn depth(p: Vec2) -> f32 {
    let (mid, half) = brook::bank(p.x, usize::from(p.y > 67.5));
    half - (p.y - mid).abs()
}

fn flow(p: Vec2) -> Vec2 {
    vec2(if p.y > 67.5 { -0.73 } else { 0.73 }, 0.18)
}

#[derive(Clone, Copy, Default)]
struct Step {
    boot: Vec2,
    heading: Vec2,
    time: f32,
}

#[derive(Default)]
struct Motion {
    last: Option<(Vec2, f32)>,
    steps: [Step; 6],
    count: usize,
    distance: f32,
    velocity: Vec2,
}

impl Motion {
    fn advance(&mut self, p: Vec2, time: f32) {
        let Some((old, then)) = self.last.replace((p, time)) else {
            return;
        };
        let dt = time - then;
        let d = p - old;
        if !(0.0..=0.30).contains(&dt) || d.length_squared() > 4. {
            *self = Self {
                last: Some((p, time)),
                ..Self::default()
            };
            return;
        }
        if dt == 0. {
            return;
        }
        let immersed = smooth(depth(p) * 3.5);
        self.velocity = self
            .velocity
            .lerp(d * (immersed / dt), 1. - (-14. * dt).exp());
        if immersed == 0. {
            self.distance = 0.;
            return;
        }
        self.distance += d.length();
        if self.distance >= 0.85 || (self.distance > 0.08 && depth(old) <= 0.) {
            self.distance %= 0.85;
            let heading = d.normalize_or_zero();
            let side = if self.count % 2 == 0 { -0.13 } else { 0.13 };
            let boot = p + heading.perp() * side;
            if depth(boot) > 0.06 {
                let slot = self.count % self.steps.len();
                self.steps[slot] = Step {
                    boot,
                    heading,
                    time,
                };
                self.count += 1;
            }
        }
    }
}

// A dark trough and a narrow sky-facing slope. Both feather to zero.
// Breaks in the reflection move independently of the wave envelope.
fn crest(
    mesh: &mut Mesh,
    view: View,
    n: u16,
    phase: f32,
    energy: f32,
    path: impl Fn(f32) -> (Vec2, Vec2),
) {
    mesh.vertices.clear();
    mesh.indices.clear();
    for i in 0..=n {
        let u = i as f32 / n as f32;
        let (p, normal) = path(u);
        let a = u * 21. + phase;
        let b = (a * 1.83 + p.y * 8.7).sin();
        let tilt = a.sin() * 0.65 + b * 0.35;
        let p = p + normal * (0.022 * tilt);
        let wet = smooth((depth(p) - 0.15) * 3.9);
        let taper = smooth(u * 10.) * smooth((1. - u) * 3.3);
        let strength = wet * energy * taper * smooth(0.57 + tilt * 1.1);
        let width = 0.047 + 0.013 * b;
        let sky = Color::new(0.77, 0.91, 0.98, strength);
        let shade = Color::new(0.04, 0.12, 0.17, strength * 0.77);
        for (offset, tint) in [
            (-1.5, Color { a: 0., ..shade }),
            (-0.49, shade),
            (0.18, sky),
            (1., Color { a: 0., ..sky }),
        ] {
            let q = view.project(p + normal * (width * offset));
            mesh.vertices
                .push(Vertex::new2(q.extend(0.), Vec2::ZERO, tint));
        }
        if i > 0 {
            for j in 0..3 {
                let k = (i - 1) * 4 + j;
                mesh.indices
                    .extend_from_slice(&[k, k + 1, k + 4, k + 4, k + 1, k + 5]);
            }
        }
    }
    draw_mesh(mesh);
}

pub(super) struct Wakes {
    motion: RefCell<Motion>,
    strip: RefCell<Mesh>,
}

impl Wakes {
    // A shallow veil over the very bottom of the boots, plus two small
    // bow ripples as the current splits around them, even at rest.
    pub(super) fn waterline(&self, view: View) {
        let wet = smooth(depth(view.hero) * 1.55);
        if wet <= 0. {
            return;
        }
        let mut mesh = self.strip.borrow_mut();
        let t = view.time;
        mesh.vertices.clear();
        mesh.indices.clear();
        for i in 0..=22u16 {
            let u = i as f32 / 22.;
            let x = (u - 0.5) * 0.86;
            let wave = (x * 24. - t * 5.).sin();
            let h = (0.127 + 0.014 * wave) * wet;
            let strength = wet * smooth(1.5 - (u - 0.5).abs() * 3.);
            for (y, a) in [(-h, 0.), (-h * 0.67, 0.45), (0.018, 0.77), (0.13, 0.)] {
                let p = view.project(view.hero) + vec2(x, y) * view.ppm;
                let tint = Color::new(0.12, 0.22 + wave * 0.024, 0.27, strength * a);
                mesh.vertices
                    .push(Vertex::new2(p.extend(0.), Vec2::ZERO, tint));
            }
            if i > 0 {
                for k in (i - 1) * 4..(i - 1) * 4 + 3 {
                    mesh.indices
                        .extend_from_slice(&[k, k + 1, k + 4, k + 4, k + 1, k + 5]);
                }
            }
        }
        draw_mesh(&mesh);
        let current = flow(view.hero).normalize();
        for side in [-1., 1.] {
            crest(&mut mesh, view, 21, side + t * 6., 0.74, |u| {
                let a = side * (0.11 + 2.29 * u);
                let dir = current.perp() * a.sin() - current * a.cos();
                (
                    view.hero + dir * (0.22 + u * 0.17 + 0.03 * (t * 5. + u).sin()),
                    dir,
                )
            });
        }
    }

    pub(super) fn new() -> Self {
        Self {
            motion: RefCell::default(),
            strip: RefCell::new(Mesh {
                vertices: Vec::with_capacity(116),
                indices: Vec::with_capacity(504),
                texture: None,
            }),
        }
    }

    pub(super) fn draw(&self, view: View) {
        let mut motion = self.motion.borrow_mut();
        motion.advance(view.hero, view.time);
        let mut mesh = self.strip.borrow_mut();
        let t = view.time;

        for rock in [vec2(-1.38, -0.58), vec2(1.56, 0.76)] {
            if rock.x < view.min.x - 2.
                || rock.x > view.max.x + 1.
                || rock.y < view.min.y - 1.
                || rock.y > view.max.y + 1.
            {
                continue;
            }
            let downstream = flow(rock).normalize();
            for side in [-1., 1.] {
                let normal = downstream.perp() * side;
                crest(
                    &mut mesh,
                    view,
                    24,
                    rock.x * 8. + side - t * 10.,
                    0.38,
                    |u| {
                        let roll = (u * 11. - t * 5.2 + side).sin();
                        let splay = 0.14 + u * (0.29 + roll * 0.052);
                        (rock + downstream * (u * 1.57) + normal * splay, normal)
                    },
                );
            }
        }

        // Water parts just ahead of the boots. Each shoulder peels away
        // with the current and loses its reflection as the runner stops.
        let speed = motion.velocity.length();
        if speed > 0.12 && depth(view.hero) > 0. {
            let forward = (motion.velocity - flow(view.hero)).normalize_or_zero();
            let force = smooth(speed / 4.);
            for side in [-1., 1.] {
                let normal = forward.perp() * side;
                crest(
                    &mut mesh,
                    view,
                    21,
                    side * 2. - t * 9.5,
                    0.53 * force,
                    |u| {
                        let run = 0.21 - u * u * (0.66 + 0.55 * force);
                        let spread = u * 0.65 + 0.047 * (u * 7. + side - t * 4.).sin();
                        (view.hero + forward * run + normal * spread, normal)
                    },
                );
            }
        }

        for i in motion.count.saturating_sub(motion.steps.len())..motion.count {
            let step = motion.steps[i % motion.steps.len()];
            let age = t - step.time;
            if !(0.0..0.89).contains(&age) {
                continue;
            }
            let force = smooth(age / 0.075) * smooth((0.89 - age) / 0.73);
            let origin = step.boot + flow(step.boot) * age;
            let radius = 0.11 + age * (1.36 - 0.43 * age);
            // Two overlapping fragments on the back and flank of the stride.
            for side in [-1., 1.] {
                let phase = i as f32 * 2.3 + side;
                crest(&mut mesh, view, 28, phase + age * 3., force * 0.41, |u| {
                    let a = side * (0.34 + 2.98 * u) + 0.37 * phase.cos();
                    let (s, c) = a.sin_cos();
                    let across = step.heading.perp() * s;
                    let along = step.heading * c;
                    let radius = radius * (1. + 0.077 * (a * 3. + phase).sin());
                    (
                        origin + (along * 1.12 + across * 0.79) * radius,
                        along + across,
                    )
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strides_stay_in_their_ford_and_do_not_follow_teleports() {
        let mut m = Motion::default();
        for y in [0., 135.] {
            let p = vec2(0., y);
            m.advance(p, 0.);
            m.advance(p, 0.1);
            assert_eq!(m.count, 0);
            m.advance(p + Vec2::X * 0.9, 0.3);
            let boot = m.steps[0].boot;
            assert_eq!(m.count, 1);
            assert!(depth(boot) > 0. && (flow(boot).x > 0.) == (y == 0.));
            m.advance(p + Vec2::Y * 5., 0.4);
            m.advance(p + Vec2::Y * 6., 0.6);
            assert_eq!(m.count, 0);
        }
    }
}
