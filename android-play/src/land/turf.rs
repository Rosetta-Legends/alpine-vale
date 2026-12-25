//! The colour of the ground at one point, split into what never changes (kept
//! per tile) and what moves with the light. Both halves together give exactly
//! what `moon::ground_color` gives, to the last digit.
use super::{moon, smooth, soil};
use macroquad::prelude::*;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// Tiles kept before the store starts afresh. A wide picture shows about 24.
const KEPT: usize = 160;

#[derive(Clone, Copy)]
pub(super) struct Spot {
    p: Vec2,
    dirt: bool,
    pub(super) opacity: u8,
    /// Trail: nothing of this point is ever seen.
    unseen: bool,
    soil: bool,
    // The light of the cover itself: the baked trail, or drier and greener grass.
    cover: f32,
    base: Vec3,
    wet: Vec3,
    warm: f32,
    // Sums that `shade` and `moon::sunbeam` take sines of.
    shade: [f32; 3],
    line: f32,
    bend: f32,
    ripple: f32,
    gap: f32,
    grain: f32,
    leaf: f32,
    fleck: f32,
}

impl Spot {
    pub(super) fn new(p: Vec2, dirt: bool, a: u8, cover: f32) -> Self {
        let (base, wet, warm, opacity) = moon::still_ground(p, dirt, a);
        Self {
            p,
            dirt,
            opacity,
            unseen: false,
            soil: a > 0,
            cover,
            base,
            wet,
            warm,
            shade: [p.x * 0.39 + p.y * 0.32, p.x * 0.66 - p.y * 0.35, p.y * 0.82 + p.x * 0.21],
            line: p.x - 1.29 * p.y,
            bend: 0.6 * (p.y * 0.84).cos(),
            ripple: p.x * 0.43,
            gap: 0.57 + 0.25 * (p.x * 0.73 + p.y * 1.24).cos(),
            grain: p.y * 4.4,
            leaf: p.x * 3.1 - p.y * 4.6,
            fleck: 0.2 * (p.x * 7.9 + p.y * 6.2).cos(),
        }
    }

    // As `super::shade`.
    fn cloud(&self, t: f32) -> f32 {
        let [a, b, c] = self.shade;
        let cover = (a + t * 0.41).sin() + (b + t * 0.33).sin() * 0.56 + (c - t * 0.26).cos() * 0.29;
        0.98 - 0.27 * smooth(0.48 + cover * 0.36)
    }

    // As `moon::sunbeam`.
    fn beam(&self, t: f32) -> f32 {
        let d = self.line + (self.p.x * 0.84 + t * 0.23).sin() * 0.39;
        let shaft = (d * 1.51 + self.bend).cos() + 0.37 * (d * 5.9 + self.ripple).sin();
        let gap = self.gap + 0.18 * (self.grain + d * 3.2).cos();
        let leaves = 0.56 + 0.24 * (self.leaf + 0.31 * t).sin() + self.fleck;
        smooth((shaft + 0.15) * 1.06) * gap * (0.49 + 0.8 * leaves)
    }

    pub(super) fn colour(&self, t: f32) -> [u8; 4] {
        if self.unseen {
            return [0, 0, 0, 0];
        }
        let value = if self.dirt {
            if !self.soil { 0.74 } else { self.cover * self.cloud(t) }
        } else {
            self.cloud(t) * self.cover
        };
        let sun = self.beam(t) * self.warm;
        let v = (self.base * (value * if self.dirt { 1.09 } else { 0.95 }) + vec3(1., 0.74, 0.41) * sun) * self.wet;
        [(v.x * 255.) as u8, (v.y * 255.) as u8, (v.z * 255.) as u8, self.opacity]
    }
}

type Tiles = HashMap<(bool, i32, i32), Rc<[Spot]>>;
#[derive(Default)]
pub(super) struct Turf(RefCell<Tiles>);

impl Turf {
    /// The points of one tile, row by row, `n` steps a side over `span` metres.
    pub(super) fn tile(&self, dirt: bool, tx: i32, ty: i32, span: i32, n: i32) -> Rc<[Spot]> {
        let mut kept = self.0.borrow_mut();
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.entry((dirt, tx, ty)).or_insert_with(|| spots(dirt, tx, ty, span, n)).clone()
    }
}

pub(super) fn spots(dirt: bool, tx: i32, ty: i32, span: i32, n: i32) -> Rc<[Spot]> {
    let corner = vec2((tx * span) as f32, (ty * span) as f32);
    let mut all: Vec<Spot> = Vec::with_capacity(((n + 1) * (n + 1)) as usize);
    for j in 0..=n {
        for i in 0..=n {
            let uv = vec2(i as f32, j as f32) / n as f32;
            let p = corner + uv * span as f32;
            all.push(if dirt {
                let (cover, value) = soil(tx * n + i, ty * n + j);
                Spot::new(p, true, ((cover & 127) as f32 * 2.06) as u8, value as f32 / 255.)
            } else {
                let dry = (p.x * 0.97 - p.y * 0.65).sin() * (p.x * 0.21 + p.y * 0.55).sin();
                Spot::new(p, false, 255, 0.92 + 0.08 * dry)
            });
        }
    }
    if dirt {
        // A point whose neighbours are all bare as well is in no drawn square.
        let bare: Vec<bool> = all.iter().map(|s| s.opacity == 0).collect();
        for j in 0..=n {
            for i in 0..=n {
                all[(j * (n + 1) + i) as usize].unseen = (-1..=1).all(|y| {
                    (-1..=1).all(|x| {
                        let (x, y) = (i + x, j + y);
                        x < 0 || y < 0 || x > n || y > n || bare[(y * (n + 1) + x) as usize]
                    })
                });
            }
        }
    }
    all.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_tile_has_the_same_colours_as_before() {
        let mut seen = 0;
        for dirt in [false, true] {
            let n = if dirt { 24 } else { 10 };
            for (tx, ty) in (-9..9).flat_map(|x| (-6..52).map(move |y| (x, y))) {
                let tile = spots(dirt, tx, ty, 4, n);
                for t in [0., 3.37, 91.4] {
                    for (k, s) in tile.iter().enumerate() {
                        let old = if dirt {
                            let (cover, value) = soil(tx * n + k as i32 % (n + 1), ty * n + k as i32 / (n + 1));
                            let a = cover & 127;
                            let light = if a == 0 { 0.74 } else { (value as f32 / 255.) * super::super::shade(s.p, t) };
                            moon::ground_color(s.p, t, true, light, (a as f32 * 2.06) as u8)
                        } else {
                            let dry = (s.p.x * 0.97 - s.p.y * 0.65).sin() * (s.p.x * 0.21 + s.p.y * 0.55).sin();
                            moon::ground_color(s.p, t, false, super::super::shade(s.p, t) * (0.92 + 0.08 * dry), 255)
                        };
                        if s.unseen {
                            assert_eq!(old[3], 0);
                            continue;
                        }
                        assert_eq!(s.colour(t), old, "{dirt} {:?} at {t}", s.p);
                        seen += 1;
                    }
                }
            }
        }
        assert!(seen > 100_000);
    }
}
