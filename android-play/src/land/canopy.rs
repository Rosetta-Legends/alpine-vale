//! The whole crown fades over the player. Other actors and pickups only
//! thin the leaves immediately in front of them.
use super::{smooth, Subject, View, FORESHORTEN, TREE_FLOOR, TREE_WATCH};
use macroquad::prelude::*;
use std::cell::RefCell;

#[derive(Clone, Copy)]
pub(super) struct Crown {
    pub foot: Vec2,
    pub size: Vec2,
}

// Keep a small CPU copy of the actual leaf coverage. Transparent corners
// of a sprite must not trigger the fade when running alongside a tree.
pub(super) struct Leaves {
    width: usize,
    alpha: Box<[u8]>,
}

impl Leaves {
    pub(super) fn from_image(image: &Image) -> Self {
        let w = image.width as usize;
        let mut alpha = Vec::new();
        for y in (0..image.height as usize).step_by(4) {
            for x in (0..w).step_by(4) {
                let mut sum = 0;
                let mut n = 0;
                for j in y..(y + 4).min(image.height as usize) {
                    for i in x..(x + 4).min(w) {
                        sum += image.bytes[4 * (i + j * w) + 3] as usize;
                        n += 1;
                    }
                }
                alpha.push((sum / n) as u8);
            }
        }
        Self { width: w.div_ceil(4), alpha: alpha.into_boxed_slice() }
    }

    pub(super) fn opacity(&self, tree: Crown, hero: Subject, src: Rect, flip: bool) -> f32 {
        if hero.foot.y <= tree.foot.y {
            return 1.;
        }
        let feet = (hero.foot - tree.foot) * vec2(1., -FORESHORTEN);
        let scale = hero.height / 1.88;
        if feet.x.abs() > tree.size.x * 0.5 + 0.33 * scale || feet.y < -0.93 * tree.size.y {
            return 1.;
        }
        // Integrate across the torso and boots, in projected metres. Ease
        // the first few overlapping fronds instead of switching at one texel.
        let mut coverage = 0.;
        for row in 0..=12 {
            let half = if row >= 10 { 2 } else { 3 };
            for col in -half..=half {
                let p = feet + vec2(col as f32 * 0.105, -(row as f32) * 0.105) * scale;
                let uv = p / tree.size + vec2(0.5, 0.93);
                if !(0.0..1.).contains(&uv.x) || !(0.0..1.).contains(&uv.y) {
                    continue;
                }
                let u = if flip { 1. - uv.x } else { uv.x };
                let x = ((src.x + u * src.w) as usize / 4).min(self.width - 1);
                let y = ((src.y + uv.y * src.h) as usize / 4).min(self.alpha.len() / self.width - 1);
                coverage += self.alpha[y * self.width + x] as f32 / 255.;
            }
        }
        1. - (1. - TREE_FLOOR) * smooth(coverage / 16.)
    }
}

#[derive(Clone, Copy)]
struct Window {
    center: Vec2,
    radius: f32,
    spine: f32,
    feather: f32,
    strength: f32,
}

impl Window {
    fn over(tree: Crown, hero: Vec2, subject: Subject) -> Option<Self> {
        if tree.foot.y >= hero.y || tree.foot.y >= subject.foot.y {
            return None;
        }
        let delta = subject.foot - tree.foot;
        let foot = delta * vec2(1., -FORESHORTEN);
        let strength = smooth((TREE_WATCH - subject.foot.distance(hero)) / 0.8);
        // Distances from the projected foot, measured on the actor sheets.
        // Height is already the camera's nominal sprite scale.
        let (lift, radius, spine, feather) = if subject.height == 0. {
            (0.15, 0.17, 0.06, 0.19)
        } else {
            let scale = subject.height / 1.88;
            (0.52 * scale, 0.37 * scale, 0.46 * scale, 0.31)
        };
        let center = foot - Vec2::Y * lift;
        let size = tree.size;
        // No cutaway pass unless the body itself overlaps the sprite.
        if strength <= 0.
            || center.x.abs() > size.x * 0.5 + radius
            || center.y + spine + radius < -size.y * 0.93
        {
            return None;
        }
        Some(Self {
            center,
            radius,
            spine,
            feather,
            strength,
        })
    }

    fn coverage(self, point: Vec2) -> f32 {
        let d = (point - self.center).abs();
        let r = self.radius + self.feather;
        let d2 = vec2(d.x, (d.y - self.spine).max(0.)).length_squared();
        if d2 >= r * r {
            return 0.;
        }
        self.strength * smooth((r - d2.sqrt()) / self.feather)
    }
}

// Stay within Macroquad's 5,000-index draw buffer even for the largest crown.
const N: u16 = 28;
pub(super) struct Veil {
    mesh: RefCell<Mesh>,
    windows: RefCell<Vec<Window>>,
}

impl Veil {
    pub(super) fn new() -> Self {
        let mut indices = Vec::with_capacity((N * N * 6) as usize);
        for j in 0..N {
            for i in 0..N {
                let a = i + j * (N + 1);
                let b = a + N + 1;
                indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
            }
        }
        Self {
            mesh: RefCell::new(Mesh {
                vertices: Vec::with_capacity((N + 1).pow(2) as usize),
                indices,
                texture: None,
            }),
            windows: RefCell::new(Vec::with_capacity(6)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &self,
        tree: Crown,
        view: View,
        subjects: &[Subject],
        tex: &Texture2D,
        source: Rect,
        flip: bool,
        rgb: Vec3,
        opacity: f32,
    ) -> bool {
        if subjects.is_empty() || opacity <= TREE_FLOOR {
            return false;
        }
        let mut windows = self.windows.borrow_mut();
        windows.clear();
        windows.extend(
            subjects
                .iter()
                .filter_map(|&s| Window::over(tree, view.hero, s)),
        );
        if windows.is_empty() {
            return false;
        }

        let mut mesh = self.mesh.borrow_mut();
        mesh.vertices.clear();
        mesh.texture = Some(tex.clone());
        let root = view.project(tree.foot);
        let size = tree.size;
        let c = rgb.clamp(Vec3::ZERO, Vec3::ONE);
        let texel = vec2(1. / tex.width(), 1. / tex.height());
        for y in 0..=N {
            for x in 0..=N {
                let f = vec2(x as f32, y as f32) / N as f32;
                let p = (f - vec2(0.5, 0.93)) * size;
                let at = root + p * view.ppm;
                let u = if flip { 1. - f.x } else { f.x };
                let uv = vec2(source.x + source.w * u, source.y + source.h * f.y) * texel;
                // Multiple characters never compound the transparency.
                let coverage = windows.iter().map(|w| w.coverage(p)).fold(0., f32::max);
                let alpha = opacity.min(1. - (1. - TREE_FLOOR) * coverage);
                mesh.vertices.push(Vertex::new2(
                    at.extend(0.),
                    uv,
                    Color::new(c.x, c.y, c.z, alpha),
                ));
            }
        }
        draw_mesh(&mesh);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Plant;

    fn crown(plant: &Plant) -> Crown {
        Crown { foot: plant.foot, size: plant.crown_size() }
    }

    #[test]
    fn projected_body_coverage_is_consistent_at_every_zoom() {
        let tree = Plant::new([0., 8., 0., 0., 1., 1., 5., 2.5, 0.]);
        let hero = Vec2::Y * (tree.crown_size().y * 0.81 / FORESHORTEN);
        let w = Window::over(crown(&tree), hero, Subject::actor(hero, 1.88)).unwrap();
        for ppm in [65., 136., 210.] {
            for origin in [vec2(1212., 756.), vec2(540., 1454.)] {
                let view = View::new(hero, origin, ppm, 0., origin * 2.);
                let foot = (origin - view.project(tree.foot)) / ppm;
                assert_eq!(w.coverage(foot), 1.);
                assert_eq!(w.coverage(foot - Vec2::Y * 1.2), 1.);
                assert_eq!(w.coverage(foot - Vec2::X * 0.8), 0.);
                assert_eq!(w.coverage(Vec2::ZERO), 0.);
            }
        }
    }

    #[test]
    fn no_mask_on_rocks_brush_or_beside_a_tree() {
        let mut trees = 0;
        for plant in super::super::records::<9>(super::super::PROPS).map(Plant::new) {
            let mask = |p| if plant.tree() {
                Window::over(crown(&plant), p, Subject::actor(p, 1.88))
            } else { None };
            assert!(mask(plant.foot - Vec2::Y * 0.3).is_none());
            let behind = plant.foot + Vec2::Y * plant.height * 0.4;
            assert_eq!(mask(behind).is_some(), plant.tree());
            if plant.tree() {
                trees += 1;
                let clear = Vec2::X * (plant.crown_size().x * 0.5 + 0.50);
                assert!(mask(behind + clear).is_none());
                assert!(mask(behind - clear).is_none());
                assert!(
                    mask(plant.foot + Vec2::Y * (plant.crown_size().y / FORESHORTEN + 1.))
                        .is_none()
                );
            }
        }
        assert!(trees > 10);
    }

    #[test]
    fn nearby_items_and_enemies_only_clear_their_own_silhouette() {
        let tree = Plant::new([0., 9., 0., 0., 1., 1., 6., 2., 0.]);
        let p = Vec2::Y * 3.;
        let hero = p + Vec2::X * 4.;
        for body in [Subject::item(p), Subject::actor(p, 1.62)] {
            let w = Window::over(crown(&tree), hero, body).unwrap();
            assert_eq!(w.coverage(w.center), 1.);
            assert_eq!(w.coverage(w.center + Vec2::X), 0.);
            assert!(Window::over(crown(&tree), hero + Vec2::X * 3., body).is_none());
        }
    }
}
