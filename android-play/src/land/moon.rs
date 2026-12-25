//! The three habitats share one map and the existing collision and trail bakes.
//! Positions, light shafts and plant identities are fixed in world space.
use super::{brook, canopy, contact, path, shade, smooth, Plant, Subject, View};
use macroquad::prelude::*;

fn channel(p: Vec2) -> (f32, f32) {
    let (y, width) = brook::bank(p.x, usize::from(p.y > 67.5));
    ((p.y - y).abs(), width)
}

pub(super) fn submerged(p: Vec2) -> bool {
    let (d, w) = channel(p);
    d < w
}

// Distance to the two streams, with irregular borders where the woodland
// meets the open hillside. Interpolate lighting even across a tile boundary.
#[derive(Clone, Copy)]
struct Light {
    silver: f32,
    amber: f32,
}

fn light(p: Vec2) -> Light {
    let bank = (p.y - 0.21 * p.x)
        .abs()
        .min((p.y - 135. + 0.21 * p.x).abs());
    let edge = bank + 0.85 * (p.x * 0.41 + p.y * 0.25).sin();
    let rise = edge + 6. * (p.x * 0.1).sin() + 2. * (p.y * 0.33).cos();
    Light {
        silver: smooth((9. - edge) / 6.5),
        amber: smooth((rise - 26.) / 14.),
    }
}

impl Light {
    fn blend(self, fern: Vec3, water: Vec3, orchard: Vec3) -> Vec3 {
        fern.lerp(water, self.silver).lerp(orchard, self.amber)
    }
}

pub(super) fn sunbeam(p: Vec2, t: f32) -> f32 {
    let d = p.x - 1.29 * p.y + (p.x * 0.84 + t * 0.23).sin() * 0.39;
    let shaft = (d * 1.51 + 0.6 * (p.y * 0.84).cos()).cos() + 0.37 * (d * 5.9 + p.x * 0.43).sin();
    let gap = 0.57 + 0.25 * (p.x * 0.73 + p.y * 1.24).cos() + 0.18 * (p.y * 4.4 + d * 3.2).cos();
    let leaves = 0.56
        + 0.24 * (p.x * 3.1 - p.y * 4.6 + 0.31 * t).sin()
        + 0.2 * (p.x * 7.9 + p.y * 6.2).cos();
    smooth((shaft + 0.15) * 1.06) * gap * (0.49 + 0.8 * leaves)
}

pub(super) fn plant_tint(p: Vec2, t: f32, seed: f32) -> Vec3 {
    let ambient = light(p).blend(
        vec3(0.46, 0.76, 0.94),
        vec3(0.66, 0.77, 0.98),
        vec3(1., 0.82, 0.55),
    );
    (ambient * (shade(p, t) * (0.88 + seed * 0.19)) + vec3(0.48, 0.39, 0.2) * sunbeam(p, t))
        .min(Vec3::ONE)
}

/// The part of a ground colour that never changes: base, wetness, how much of
/// the sun it takes, and cover. The moving part is in turf.rs.
pub(super) fn still_ground(p: Vec2, dirt: bool, a: u8) -> (Vec3, Vec3, f32, u8) {
    let env = light(p);
    let base = if dirt {
        env.blend(
            vec3(0.56, 0.78, 1.),
            vec3(0.63, 0.79, 1.),
            vec3(0.81, 0.69, 0.6),
        )
    } else {
        env.blend(
            vec3(0.32, 0.73, 0.88),
            vec3(0.56, 0.79, 0.88),
            vec3(0.96, 0.83, 0.36),
        )
    };
    let mut dry = Vec3::ONE;
    if env.silver > 0. {
        let (d, w) = channel(p);
        let wet = smooth((w + 0.67 - d) * 1.4);
        dry = Vec3::ONE - wet * vec3(0.38, 0.29, 0.21);
    }
    let mut opacity = a;
    if dirt && a > 0 && a < 255 {
        let u = a as f32 / 255.;
        let grit = (15.2 * p.x + 7.4 * p.y).sin() * (p.y * 10.3 - p.x * 3.4).cos()
            + 0.51 * (4.1 * p.x - 8.1 * p.y).sin();
        opacity = (255. * smooth(u + 0.94 * grit * u * (1. - u))) as u8;
    }
    (base, dry, 0.62 + 0.36 * env.amber, opacity)
}

// The whole colour in one step, as it was: turf.rs is checked against it.
#[cfg(test)]
pub(super) fn ground_color(p: Vec2, t: f32, dirt: bool, value: f32, a: u8) -> [u8; 4] {
    let env = light(p);
    let base = if dirt {
        env.blend(
            vec3(0.56, 0.78, 1.),
            vec3(0.63, 0.79, 1.),
            vec3(0.81, 0.69, 0.6),
        )
    } else {
        env.blend(
            vec3(0.32, 0.73, 0.88),
            vec3(0.56, 0.79, 0.88),
            vec3(0.96, 0.83, 0.36),
        )
    };
    let sun = sunbeam(p, t) * (0.62 + 0.36 * env.amber);
    let mut v = base * (value * if dirt { 1.09 } else { 0.95 }) + vec3(1., 0.74, 0.41) * sun;
    if env.silver > 0. {
        let (d, w) = channel(p);
        let wet = smooth((w + 0.67 - d) * 1.4);
        v *= Vec3::ONE - wet * vec3(0.38, 0.29, 0.21);
    }
    let mut opacity = a;
    if dirt && a > 0 && a < 255 {
        let u = a as f32 / 255.;
        let grit = (15.2 * p.x + 7.4 * p.y).sin() * (p.y * 10.3 - p.x * 3.4).cos()
            + 0.51 * (4.1 * p.x - 8.1 * p.y).sin();
        opacity = (255. * smooth(u + 0.94 * grit * u * (1. - u))) as u8;
    }
    [
        (v.x * 255.) as u8,
        (v.y * 255.) as u8,
        (v.z * 255.) as u8,
        opacity,
    ]
}

// Read the plant silhouettes with a coverage threshold. The light studio
// matte between fine fronds would otherwise produce a white fringe at night.
fn cutouts(data: &[u8], trees: bool) -> Image {
    let mut img = Image::from_file_with_format(data, None).unwrap();
    let width = img.width as usize;
    for (i, px) in img.bytes.chunks_exact_mut(4).enumerate() {
        let min = px[0].min(px[1]).min(px[2]) as f32;
        let coverage = px[3] as f32 / 255.;
        let column = (i % width) * 3 / width;
        let edge = if trees {
            if column == 0 {
                172.
            } else {
                149.
            }
        } else if column == 2 {
            209.
        } else {
            192.
        };
        let mask = smooth((edge + 26. - min) / 50.);
        let solid = smooth((coverage - 0.54) * 2.8);
        px[3] = (255. * solid * mask.max(smooth((coverage - 0.985) * 68.) * 0.66)) as u8;
        if !trees {
            let row = (i / width) * 3 / img.height as usize;
            match (column, row) {
                (0, 0) => {
                    // The living part of a frond is the thin veil of lit leaflets.
                    let g = px[1] as f32;
                    px[2] = (g * 1.07) as u8;
                    px[1] = (g * 1.23) as u8;
                }
                (0, 1) | (1, 1) | (1, 0) if px[2] > px[1] => {
                    px[0] = (px[0] as f32 * 1.29) as u8;
                    px[1] = (px[1] as f32 * 1.43) as u8;
                    px[2] = (px[2] as f32 * 1.28) as u8;
                }
                (1, 2) => {
                    // Follow the gap between the two flowers in the atlas, keeping the shared leaves.
                    let x = (i % width) as f32 * 1254. / width as f32;
                    let y = (i / width) as f32 * 1254. / img.height as f32;
                    let edge = if y < 941. { 675. } else { (611. + (y - 962.).max(0.) * 1.9).min(642.) };
                    if x > edge && y < 1085. && (y < 1038. || px[1] > px[2]) {
                        px[3] = 0;
                    }
                    if px[1] > 115 {
                        px[2] = px[2].saturating_add(px[1] / 2);
                        px[1] = px[1].saturating_add(44);
                    }
                }
                _ => {}
            }
        }
        let h = if trees { 2 } else { 3 };
        let v = (i / width * h) as f32 / img.height as f32;
        anchor(px, i % width, v.fract(), if trees { 0.32 } else { 0.61 });
    }
    img
}

// At the soil line mix the lowest leaf litter into the living ground.
// Keep the pattern locked to each atlas rather than dithering per frame.
fn anchor(px: &mut [u8], x: usize, v: f32, strength: f32) {
    if px[3] == 0 || v < 0.45 {
        return;
    }
    let x = x as f32;
    let fleck = 0.047 * (x * 0.13).sin() + 0.023 * (x * 0.71).sin();
    let foot = smooth((v + fleck - 0.51) * 2.45);
    for c in &mut px[..3] {
        *c = (*c as f32 * (1. - foot * strength)) as u8;
    }
    px[3] = (px[3] as f32 * (1. - smooth((v + fleck - 0.74) * 4.1) * 0.89)) as u8;
}

fn understory(data: &[u8], rock: bool) -> Image {
    let mut img = Image::from_file_with_format(data, None).unwrap();
    let w = img.width as usize;
    for (i, px) in img.bytes.chunks_exact_mut(4).enumerate() {
        let u = (i % w * 2) as f32 / w as f32;
        let v = (i / w * 2) as f32 / img.height as f32;
        let edge = u
            .fract()
            .min(1. - u.fract())
            .min(v.fract().min(1. - v.fract()));
        px[3] = (px[3] as f32 * smooth(edge * 15.)) as u8;
        if !rock && u > 1. && v < 1. {
            let leaf = px[1] as f32;
            px[1] = (leaf * 1.27) as u8;
            px[2] = (leaf * 1.12) as u8;
        }
        anchor(px, i % w, v.fract(), if rock { 0.41 } else { 0.54 });
    }
    img
}

// A cool ambient channel for the grass. The same green blades can catch
// blue skylight by the water and gold light high on the slope.
pub(super) fn meadow() -> Texture2D {
    let mut img =
        Image::from_file_with_format(include_bytes!("../../assets/vale/sward.jpg"), None).unwrap();
    // Crossfade offset copies through a narrow overlap. A mirrored four-way
    // join in the clover reads like a conspicuous repeating rosette.
    let w = img.width as usize;
    let h = img.height as usize;
    let (sx, sy) = (w / 9, h / 9);
    for j in 0..h {
        for i in 0..sx {
            let t = smooth(i as f32 / sx as f32);
            for k in 0..3 {
                let a = (j * w + i) * 4 + k;
                let b = a + (w - sx) * 4;
                img.bytes[a] = (img.bytes[b] as f32 * (1. - t) + img.bytes[a] as f32 * t) as u8;
            }
        }
    }
    for j in 0..sy {
        let t = smooth(j as f32 / sy as f32);
        for i in 0..w * 4 {
            let a = j * w * 4 + i;
            let b = a + (h - sy) * w * 4;
            img.bytes[a] = (img.bytes[b] as f32 * (1. - t) + img.bytes[a] as f32 * t) as u8;
        }
    }
    // Average 3x3 texels at load time. Sample across the join so the
    // repeating grass stays stable when the camera moves at phone scale.
    let (tw, th) = ((w - sx) / 3, (h - sy) / 3);
    let mut turf = Vec::with_capacity((tw + 1) * (th + 1) * 4);
    for y in 0..=th {
        for x in 0..=tw {
            let mut rgb = [0_u16; 3];
            for j in 0..3 {
                let start = ((y % th * 3 + j) * w + x % tw * 3) * 4;
                for px in img.bytes[start..start + 12].chunks_exact(4) {
                    for i in 0..3 {
                        rgb[i] += px[i] as u16;
                    }
                }
            }
            let [r, g, b] = rgb.map(|c| c as f32 / 9.);
            turf.extend_from_slice(&[
                (1.24 * r) as u8,
                (1.08 * g) as u8,
                (0.54 * b + 0.78 * g) as u8,
                255,
            ]);
        }
    }
    let tex = Texture2D::from_rgba8((tw + 1) as u16, (th + 1) as u16, &turf);
    tex.set_filter(FilterMode::Linear);
    tex
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Fern,
    Bells,
    Grass,
    Lily,
    Iris,
    Plume,
    Bud,
    Star,
    Heather,
    Willow,
    Fir,
    Rowan,
    Root,
    Boulder,
    Pebbles,
    Wisps,
    Spires,
    Fronds,
    Violets,
    Crag,
    WetStone,
    Ledge,
    Gravel,
    Ivy,
    Lace,
    Meadow,
    Flag,
    Apple,
    Birch,
    Spruce,
    Alder,
}
use Kind::*;

impl Kind {
    // Authored cell extents exclude the neighbouring petals at fractional zoom.
    fn region(self, width: f32, height: f32) -> Rect {
        let (w, h) = if self as usize >= Crag as usize {
            (2., 2.)
        } else if self as usize >= Wisps as usize {
            (584., 584.)
        } else if self as usize >= Willow as usize {
            (838., 559.)
        } else {
            (800., 800.)
        };
        let [x, y, r, b] = match self {
            Fern => [3., 5., 265., 258.],
            Bells => [273., 4., 524., 259.],
            Grass => [532., 2., 799., 257.],
            Lily => [0., 270., 267., 522.],
            Iris => [270., 269., 524., 525.],
            Plume => [525., 260., 799., 529.],
            Bud => [5., 535., 264., 799.],
            Star => [272., 533., 525., 799.],
            Heather => [532., 531., 799., 799.],
            Willow => [6., 1., 276., 278.],
            Fir => [298., 1., 540., 278.],
            Rowan => [557., 1., 837., 278.],
            Root => [2., 332., 278., 508.],
            Boulder => [283., 290., 549., 549.],
            Pebbles => [561., 331., 835., 509.],
            Wisps => [13., 25., 286., 270.],
            Spires => [299., 24., 583., 268.],
            Fronds => [15., 306., 289., 566.],
            Violets => [295., 330., 583., 540.],
            Crag | Ivy | Apple => [0., 0., 1., 1.],
            WetStone | Lace | Birch => [1., 0., 2., 1.],
            Ledge | Meadow | Spruce => [0., 1., 1., 2.],
            Gravel | Flag | Alder => [1., 1., 2., 2.],
        };
        let (sx, sy) = (width / w, height / h);
        Rect::new(x * sx, y * sy, (r - x) * sx, (b - y) * sy)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Stand {
    pub(super) pos: Vec2,
    kind: Kind,
    width: f32,
    seed: f32,
}

impl Stand {
    // Leaves catch light around the approaching mage before the character
    // physically brushes them. Tall blooms extend farther above the root.
    fn response(self, hero: Vec2, contact: f32) -> f32 {
        let (spread, reach) = match self.kind {
            Fern | Lace | Fronds => (0.58, 0.32),
            Lily | Bud | Star => (0.46, 0.31),
            Iris | Bells | Flag | Heather | Spires | Violets => (0.37, 0.53),
            _ => return contact,
        };
        let mut delta = hero - self.pos;
        delta.y -= delta.y.clamp(0., self.width * reach);
        let radius = (0.92 + self.width * spread).min(2.45);
        let near = smooth((radius - delta.length()) / (0.83 * radius));
        0.72 * near + (1. - 0.72 * near) * contact
    }

    fn glow(self, touch: f32) -> Option<(Vec3, f32)> {
        let (colour, intensity) = match self.kind {
            Star => (vec3(1., 0.62, 0.095), 0.42),
            Bud => (vec3(1., 0.34, 0.07), 0.35),
            Iris | Lily | Flag => (vec3(0.69, 0.43, 1.), 0.37),
            Bells => (vec3(0.27, 0.55, 1.), 0.3),
            Fern | Lace => (vec3(0.03, 1., 0.82), 0.28),
            Fronds => (vec3(0.02, 0.78, 0.72), 0.13),
            Spires | Heather => (vec3(1., 0.72, 0.27), 0.15),
            Violets => (vec3(0.59, 0.51, 1.), 0.2),
            _ => return None,
        };
        let base = intensity * (0.76 + 0.24 * self.seed);
        Some((colour, base + (0.73 - base) * touch))
    }

    fn crown(self) -> Option<canopy::Crown> {
        let aspect = match self.kind {
            Willow | Rowan | Apple => 0.95,
            Birch => 1.16,
            Fir => 1.29,
            _ => return None,
        };
        Some(canopy::Crown { foot: self.pos, size: vec2(1., aspect) * self.width })
    }

    fn lighting(self, time: f32) -> (f32, Vec3) {
        let lit = (shade(self.pos, time) + sunbeam(self.pos, time) * 0.41)
            * (0.84 + self.seed * 0.2);
        let tint = light(self.pos).blend(
            vec3(0.43, 0.78, 0.98),
            vec3(0.72, 0.83, 1.),
            vec3(1., 0.82, 0.53),
        );
        (lit, tint * lit)
    }

    // World dimensions are decided at planting. Neither combat clearance
    // nor brushing past a plant can resize its silhouette.
    fn settle(&mut self) {
        if self.kind == Bud && self.seed > 0.48 {
            self.kind = Star;
        }
        self.width = match self.kind {
            Grass | Wisps => (self.width * 0.50).min(0.68),
            Meadow => (self.width * 0.55).min(0.87),
            Plume => (self.width * 0.55).min(1.04),
            Bud | Star => (self.width * 0.69).min(1.04),
            Spires | Bells | Heather | Violets | Flag => self.width * 0.78,
            Iris | Lily => self.width * 0.83,
            _ => self.width,
        };
    }

    fn turn(&self, push: f32) -> f32 {
        let tilt = (self.seed * 41.6).sin();
        match self.kind {
            Willow | Rowan | Fir | Apple | Birch => 0.,
            Gravel => 0.52 * tilt,
            Fern | Lace | Fronds | Wisps | Grass | Plume => 0.11 * tilt + 0.12 * push,
            Root | Boulder | Pebbles | Ledge | WetStone | Crag | Ivy => 0.16 * tilt,
            _ => 0.065 * tilt,
        }
    }
}

fn planting() -> Vec<Stand> {
    let mut beds = Vec::new();
    // A private seed keeps visual detail independent of the game's loot RNG.
    let mut state = 0x78621fe3u32;
    let mut rand = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as f32 / u32::MAX as f32
    };
    let mut add = |pos: Vec2, kind, width, seed| {
        beds.push(Stand {
            pos,
            kind,
            width,
            seed,
        });
    };
    for j in -25..=145 {
        for i in -60..=60 {
            let pos = vec2(i as f32 + rand(), j as f32 + rand()) * 1.65;
            let (d, w) = channel(pos);
            let soil =
                super::soil((pos.x * 6.).round() as i32, (pos.y * 6.).round() as i32).0 & 127;
            if soil > 8 && soil < 118 && d > w - 0.12 {
                let grain = (pos.x * 5.13 + pos.y * 6.07).cos() * 0.5 + 0.5;
                let kind = if soil < 63 && grain > 0.53 {
                    Meadow
                } else {
                    Gravel
                };
                add(pos, kind, 0.48 + grain * 0.65, grain);
            }
            if d < w + 0.57 || path(pos) {
                continue;
            }
            let env = light(pos);
            let verge = [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y]
                .iter()
                .any(|v| path(pos + *v * 1.85));
            let field = (pos.x * 0.44 + pos.y * 0.24).cos() + (pos.y * 0.82 - pos.x * 0.16).sin();
            let roll = rand();
            let size = 0.77 + 0.54 * rand();
            let (kind, width) = if roll < if verge { 0.16 } else { 0.046 } {
                if env.amber > rand() {
                    (Bud, 1.48)
                } else if env.silver > rand() {
                    (Plume, 1.41)
                } else {
                    (Fern, 1.99)
                }
            } else if roll < 0.32 && field > -0.45 {
                if env.amber > rand() {
                    (Spires, 0.88)
                } else {
                    (Bells, 0.8)
                }
            } else if roll > 0.967 {
                (Root, 1.9)
            } else if roll > 0.88 {
                (Violets, 0.85)
            } else if roll > 0.75 && field > 0.3 {
                (Fronds, 1.09)
            } else {
                (Wisps, 1.1)
            };
            add(pos, kind, width * size, rand());
            if field > 0.27 || verge {
                for _ in 0..2 {
                    let p = pos + Vec2::from_angle(rand() * 6.28) * (rand() * 0.67 + 0.26);
                    if !path(p) && !submerged(p) {
                        let small = match kind {
                            Fern if rand() < 0.62 => Bells,
                            Bud if rand() < 0.42 => Heather,
                            _ => {
                                if field < 0.55 {
                                    Grass
                                } else {
                                    Wisps
                                }
                            }
                        };
                        add(p, small, 0.4 + 0.44 * rand(), rand());
                    }
                }
            }
        }
    }
    // Accumulate pebbles, then reeds in irregular groups along the two banks.
    for reach in 0..2 {
        for side in [-1., 1.] {
            let mut x = -96.;
            while x < 96. {
                let (y, w) = brook::bank(x, reach);
                let p = vec2(x, y + side * (w - 0.07 + rand() * 0.21));
                if !path(p) {
                    let size = 0.39 + 0.94 * rand();
                    let seed = rand();
                    let kind = match seed {
                        v if v < 0.17 => WetStone,
                        v if v < 0.32 => Ledge,
                        v if v < 0.43 => Pebbles,
                        v if v < 0.61 => Meadow,
                        _ => Gravel,
                    };
                    add(p, kind, size, (seed * 9.23).fract());
                    let top = p + vec2(0., side * (0.24 + rand() * 0.58));
                    let k = rand();
                    let (species, width) = if k < 0.14 {
                        (Root, 1.9)
                    } else if k < 0.27 {
                        (Iris, 1.)
                    } else if k < 0.43 && side < 0. {
                        (Lily, 1.44)
                    } else if k < 0.59 {
                        (Wisps, 1.31)
                    } else {
                        (Violets, 0.89)
                    };
                    let size = width * (0.61 + rand() * 0.57);
                    let seed = rand();
                    let species =
                        if reach == 0 && x.abs() < 7. && matches!(species, Lily | Iris | Root) {
                            if seed > 0.7 {
                                Flag
                            } else {
                                Meadow
                            }
                        } else {
                            species
                        };
                    add(top, species, size, seed);
                }
                x += 0.39 + rand() * 0.89;
            }
        }
    }
    // Open banks at the first fork, with the arch of the willow framing the ford.
    drop(add);
    let natural = beds.len();
    for (x, y, kind, width) in [
        (-8.2, 2.4, Willow, 6.1),
        (9.5, 5.1, Willow, 7.2),
        (-4.9, 1.2, Root, 2.6),
        (-3.7, 1.7, Plume, 1.92),
        (-3.5, -2.54, Lily, 2.25),
        (3.25, -1.66, Flag, 1.52),
        (2.6, 2.62, Iris, 1.64),
        (4.6, 3.3, WetStone, 1.94),
        (6.1, 3.7, Ledge, 1.56),
        (-1.38, -0.58, Pebbles, 0.62),
        (1.56, 0.76, Pebbles, 0.53),
        (-4.3, 9., Lace, 2.61),
        (3., 9.7, Fern, 2.21),
        (-6.5, 6.6, Fern, 2.57),
        (-8., 6.52, Fronds, 2.4),
        (-4.2, 9.85, Root, 2.8),
        (2.7, 11.9, Root, 2.9),
        (1.93, 12.7, Bells, 1.04),
        (-7., 11.2, Fir, 4.86),
        (6.8, 11.7, Fir, 4.32),
        (-3.5, 40., Bud, 1.52),
        (8.4, 42., Rowan, 5.3),
        (-11., 46., Apple, 5.6),
        (-14., 44.6, Star, 1.65),
        (-12.9, 44.5, Heather, 0.98),
        (-12.5, 46., Root, 2.11),
        (-21., 43., Birch, 4.9),
        (-20., 44., Boulder, 1.75),
    ] {
        beds.push(Stand {
            pos: vec2(x, y),
            kind,
            width,
            seed: rand(),
        });
    }
    // Reserve the landmark clumps first. Nearby repeats give way to a lower
    // layer of companion species, with a smaller skirt on the shaded side.
    let mut stands = Vec::with_capacity(beds.len() * 2);
    let mut anchors = std::collections::HashMap::<IVec2, Vec<Vec2>>::new();
    for (index, mut s) in beds.into_iter().enumerate().rev() {
        let key = (s.pos / 4.).floor().as_ivec2();
        let seed = s.seed;
        if matches!(
            s.kind,
            Fern | Lace | Lily | Iris | Bud | Star | Root | Plume
        ) {
            let crowded = (-1..=1).any(|x| {
                (-1..=1).any(|y| {
                    anchors.get(&(key + ivec2(x, y))).is_some_and(|v| {
                        v.iter()
                            .any(|q| q.distance_squared(s.pos) < (1.64 * s.width).min(4.).powi(2))
                    })
                })
            });
            if crowded && index < natural {
                s.kind = if seed < 0.25 {
                    Fronds
                } else if seed < 0.5 {
                    Meadow
                } else {
                    Wisps
                };
                s.width *= 0.66;
            } else {
                anchors.entry(key).or_default().push(s.pos);
                if s.kind == Fern && index < natural && seed < 0.66 {
                    s.kind = Lace;
                }
                if s.kind == Root && seed > 0.5 {
                    s.kind = Crag;
                }
            }
        }
        if matches!(
            s.kind,
            Fern | Lace
                | Root
                | Willow
                | Rowan
                | Fir
                | Apple
                | Birch
                | Crag
                | WetStone
                | Ledge
                | Bud
                | Star
                | Iris
                | Lily
                | Plume
                | Boulder
        ) {
            let tree = matches!(s.kind, Willow | Fir | Rowan | Apple | Birch);
            let span = s.width.min(3.4);
            for n in 0..if tree { 5 } else { 3 } {
                let sign = if n % 2 == 0 { -1. } else { 1. };
                let offset = vec2(sign * (0.19 + 0.34 * rand()), 0.18 - rand() * 0.43);
                let pos = s.pos + offset * span;
                if submerged(pos) {
                    continue;
                }
                let kind = if path(pos) {
                    Gravel
                } else if tree && n == 0 {
                    Ivy
                } else if n == 1 && !tree {
                    Wisps
                } else if rand() < 0.35 {
                    Fronds
                } else {
                    Meadow
                };
                let width = if kind == Ivy {
                    2.3
                } else {
                    (0.32 + 0.34 * rand()) * span
                };
                stands.push(Stand {
                    pos,
                    width,
                    seed: rand(),
                    kind,
                });
            }
        }
        stands.push(s);
    }
    // Replant scattered dry-land wisps with native flowers. Reuse the
    // spaced beds and the stored seeds so the paths, banks and loot never
    // shift when a flower is added. Leave gaps between the bright clumps.
    for s in &mut stands {
        if s.kind != Wisps || s.width < 0.84 || s.seed < 0.70 || path(s.pos) {
            continue;
        }
        let (d, w) = channel(s.pos);
        if d < w + 4. { continue; }
        let key = (s.pos / 4.).floor().as_ivec2();
        if (-1..=1).any(|x| (-1..=1).any(|y| {
            anchors.get(&(key + ivec2(x, y))).is_some_and(|points|
                points.iter().any(|p| p.distance_squared(s.pos) < 2.25_f32.powi(2)))
        })) { continue; }
        anchors.entry(key).or_default().push(s.pos);
        s.kind = if light(s.pos).amber > 0.5 {
            if s.seed < 0.8 { Bud } else { Star }
        } else if s.seed > 0.91 { Fern } else { Iris };
        s.width = 1.35 + (s.width - 0.84).min(0.55);
    }
    let mut beds = stands;
    let mut blooms = Vec::<Vec2>::new();
    for s in &mut beds {
        s.settle();
        if matches!(s.kind, Star) {
            if blooms.iter().any(|p| p.distance_squared(s.pos) < 64.) {
                s.kind = Meadow;
                s.width = s.width.min(0.78);
            } else {
                blooms.push(s.pos);
            }
        }
    }
    beds.sort_unstable_by(|a, b| b.pos.y.total_cmp(&a.pos.y));
    beds
}

// Use the same planted landmarks for drawing and for blocking movement.
fn stands() -> &'static [Stand] {
    static BEDS: std::sync::OnceLock<Vec<Stand>> = std::sync::OnceLock::new();
    BEDS.get_or_init(planting)
}

fn trees() -> &'static [Stand] {
    static TREES: std::sync::OnceLock<Vec<Stand>> = std::sync::OnceLock::new();
    TREES.get_or_init(|| stands().iter().copied().filter(|s| s.crown().is_some()).collect())
}

pub(super) fn trunks() -> impl Iterator<Item = [f32; 3]> {
    trees().iter().map(|s| [s.pos.x, s.pos.y, (0.07 * s.width).clamp(0.18, 0.52)])
}

pub(super) fn outcrops() -> impl Iterator<Item = (Vec2, Vec2)> {
    stands().iter().filter_map(|s| {
        let aspect = match s.kind {
            Boulder => 0.8,
            Crag if s.width >= 2.5 => 0.8,
            Root if s.width >= 2.5 => 0.56,
            _ => return None,
        };
        let h = aspect * (1. + (13.51 * s.seed).cos() * 0.21);
        Some((s.pos, vec2(1., h) * s.width))
    })
}

// Every plant picture and the soft glow on one page: neighbours in the wood
// then go to the graphics chip together instead of one by one.
struct Page {
    texture: Texture2D,
    /// Where each picture starts on the page, in the order they are laid.
    spots: [Vec2; 7],
    paint: Material,
}
const GLOW: usize = 3;
const GLOW_SIDE: f32 = 64.;

// A page this wide needs finer picture coordinates than the engine's own shader keeps.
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
const FRAGMENT: &str = "#version 100
precision highp float;
varying highp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    gl_FragColor = color * texture2D(Texture, uv);
}";

/// Lay pictures out in rows on a page, each with its own edge repeated round
/// it, so that no picture takes colour from its neighbour.
fn lay(images: &[&Image], widest: usize) -> (Image, Vec<Vec2>) {
    const RIM: usize = 2;
    let (mut x, mut y, mut row, mut across) = (0, 0, 0, 0);
    let mut spots = Vec::with_capacity(images.len());
    for img in images {
        let (w, h) = (img.width as usize + 2 * RIM, img.height as usize + 2 * RIM);
        if x + w > widest {
            (x, y, row) = (0, y + row, 0);
        }
        spots.push((x + RIM, y + RIM));
        x += w;
        (row, across) = (row.max(h), across.max(x));
    }
    let (width, height) = (across, y + row);
    let mut bytes = vec![0; width * height * 4];
    for (img, &(left, top)) in images.iter().zip(&spots) {
        let (w, h) = (img.width as usize, img.height as usize);
        for j in 0..h + 2 * RIM {
            let from = j.saturating_sub(RIM).min(h - 1) * w * 4;
            let to = ((top - RIM + j) * width + left) * 4;
            let line = &img.bytes[from..from + w * 4];
            bytes[to..to + w * 4].copy_from_slice(line);
            for k in 1..=RIM {
                bytes.copy_within(to..to + 4, to - k * 4);
                bytes.copy_within(to + (w - 1) * 4..to + w * 4, to + (w - 1 + k) * 4);
            }
        }
    }
    let spots = spots.iter().map(|&(x, y)| vec2(x as f32, y as f32)).collect();
    (Image { width: width as u16, height: height as u16, bytes }, spots)
}

/// Far enough to keep the whole square picture.
const WHOLE: f32 = 1.42;
/// The outline of a glow: twelve corners just outside its last visible ring.
/// Beyond that ring the light is under half of one step of colour.
fn ring(alpha: f32) -> f32 {
    let faint = (0.4 / (255. * alpha.max(1e-4))).min(1.);
    ((1. - faint.powf(0.25)).max(0.).sqrt() / (std::f32::consts::PI / 12.).cos()).min(WHOLE)
}

pub(super) struct Habitat {
    page: Page,
    glow: std::cell::RefCell<Mesh>,
    beds: &'static [Stand],
    veil: canopy::Veil,
    grove_leaves: canopy::Leaves,
    crown_leaves: canopy::Leaves,
}

impl Habitat {
    pub(super) fn new() -> Self {
        // Smooth plant contact shadows and a faint scatter of petal colour.
        let mut falloff = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64 {
            for x in 0..64 {
                let d = (vec2(x as f32, y as f32) - Vec2::splat(31.5)).length_squared() / 992.25;
                falloff.extend_from_slice(&[
                    255,
                    255,
                    255,
                    (255. * (1. - d).max(0.).powi(4)) as u8,
                ]);
            }
        }
        let grove = cutouts(include_bytes!("../../assets/vale/grove.png"), true);
        let crowns = understory(include_bytes!("../../assets/vale/crowns.png"), true);
        let (page, spots) = {
            let flora = cutouts(include_bytes!("../../assets/vale/flora.png"), false);
            let border = Image::from_file_with_format(include_bytes!("../../assets/vale/border.png"), None).unwrap();
            let bank = understory(include_bytes!("../../assets/vale/bank.png"), true);
            let copse = understory(include_bytes!("../../assets/vale/copse.png"), false);
            let glow = Image { width: 64, height: 64, bytes: falloff };
            lay(&[&flora, &border, &bank, &glow, &copse, &crowns, &grove], 4096)
        };
        let over = miniquad::BlendState::new(
            miniquad::Equation::Add,
            miniquad::BlendFactor::Value(miniquad::BlendValue::SourceAlpha),
            miniquad::BlendFactor::OneMinusValue(miniquad::BlendValue::SourceAlpha),
        );
        let params = MaterialParams {
            pipeline_params: PipelineParams { color_blend: Some(over), ..Default::default() },
            ..Default::default()
        };
        let page = Page {
            texture: Texture2D::from_image(&page),
            spots: spots.try_into().unwrap(),
            paint: load_material(ShaderSource::Glsl { vertex: VERTEX, fragment: FRAGMENT }, params).unwrap(),
        };
        page.texture.set_filter(FilterMode::Linear);
        Self {
            grove_leaves: canopy::Leaves::from_image(&grove),
            crown_leaves: canopy::Leaves::from_image(&crowns),
            glow: std::cell::RefCell::new(Mesh {
                vertices: Vec::with_capacity(12),
                indices: (1..11).flat_map(|i| [0, i, i + 1]).collect(),
                texture: Some(page.texture.clone()),
            }),
            page,
            beds: stands(),
            veil: canopy::Veil::new(),
        }
    }

    pub(super) fn bank_blooms(&self, view: View, reach: usize) -> Vec<(f32, f32, usize)> {
        let from = self.beds.partition_point(|s| s.pos.y > view.max.y + 4.);
        let to = self.beds.partition_point(|s| s.pos.y > view.min.y - 4.);
        self.beds[from..to]
            .iter()
            .filter_map(|s| {
                if !matches!(s.kind, Iris | Lily | Flag)
                    || s.pos.x < view.min.x - 2.
                    || s.pos.x > view.max.x + 2.
                {
                    return None;
                }
                let (y, width) = brook::bank(s.pos.x, reach);
                ((s.pos.y - y).abs() < width + 0.98).then_some((
                    s.pos.x,
                    s.width * 0.61,
                    usize::from(s.pos.y > y),
                ))
            })
            .collect()
    }

    fn soft(&self, p: Vec2, size: Vec2, color: Color) {
        self.scatter(p, size, color, 0., ring(color.a));
    }

    fn scatter(&self, p: Vec2, size: Vec2, color: Color, rotation: f32, reach: f32) {
        let mut mesh = self.glow.borrow_mut();
        let half = reach * 0.5;
        let turn = Vec2::from_angle(rotation);
        let page = vec2(self.page.texture.width(), self.page.texture.height());
        let middle = self.page.spots[GLOW] + GLOW_SIDE * 0.5;
        mesh.vertices.clear();
        for i in 0..12 {
            // On the square picture its own corners are cut, never exceeded.
            let q = (Vec2::from_angle((i as f32 + 0.5) * std::f32::consts::PI / 6.) * half)
                .clamp(Vec2::splat(-0.5), Vec2::splat(0.5));
            let at = p + turn.rotate(q * size);
            let uv = (middle + q * GLOW_SIDE) / page;
            mesh.vertices.push(Vertex::new(at.x, at.y, 0., uv.x, uv.y, color));
        }
        gl_use_material(&self.page.paint);
        draw_mesh(&mesh);
    }

    // Broken shafts in gaps in the canopy. Anchors remain fixed when the
    // camera moves. This pass sits below all actors, particles and controls.
    pub(super) fn sunlight(&self, view: View) {
        let lo = ((view.min - Vec2::splat(8.)) / 6.).floor().as_ivec2();
        let hi = ((view.max + Vec2::splat(8.)) / 6.).ceil().as_ivec2();
        for j in lo.y..=hi.y {
            for i in lo.x..=hi.x {
                let seed = (i * 41 + j * 57) as f32;
                let mid = vec2(i as f32, j as f32) * 6.
                    + vec2(1.82 * seed.sin(), 1.65 * (seed * 2.37).cos());
                let env = light(mid);
                if env.amber < 0.02 {
                    continue;
                }
                let intensity = (0.75 + 0.24 * (seed * 5.2 + view.time * 0.4).sin()) * env.amber;
                let center = view.project(mid);
                let patch = |offset: Vec2, width: f32, len: f32, a: f32| {
                    self.scatter(
                        center + offset * view.ppm,
                        vec2(len, width) * view.ppm,
                        Color::new(1., 0.61, 0.16, a * intensity),
                        -0.66,
                        WHOLE,
                    );
                };
                patch(Vec2::ZERO, 4.6, 13., 0.16);
                for k in 0..5 {
                    let t = seed * 0.37 + k as f32 * 1.17;
                    let offset = vec2(1.68 * t.sin(), 1.28 * (t * 1.36).cos());
                    patch(
                        offset,
                        1.17 + 0.51 * (t * 8.).sin(),
                        6.2 + 2.6 * t.sin(),
                        0.15,
                    );
                }
            }
        }
    }

    /// Where a plant's picture starts on the page, and the picture's own size.
    fn picture(&self, k: Kind) -> (Vec2, Vec2) {
        let (i, size) = if k as usize >= Apple as usize {
            (5, vec2(1254., 1254.))
        } else if k as usize >= Ivy as usize {
            (4, vec2(1254., 1254.))
        } else if k as usize >= Crag as usize {
            (2, vec2(1254., 1254.))
        } else if k as usize >= Wisps as usize {
            (1, vec2(1254., 1254.))
        } else if k as usize >= Willow as usize {
            (6, vec2(1536., 1024.))
        } else {
            (0, vec2(1254., 1254.))
        };
        (self.page.spots[i], size)
    }

    fn sprite(&self, k: Kind, p: Vec2, size: Vec2, turn: f32, flip: bool, rgb: Vec3, alpha: f32) {
        let (start, whole) = self.picture(k);
        let region = k.region(whole.x, whole.y);
        let pivot = match k {
            Root | Boulder | Pebbles | Ledge | Crag | WetStone | Ivy | Meadow => 0.63,
            Gravel => 0.5,
            Lily => 0.78,
            Willow | Fir | Rowan | Apple | Birch | Alder | Spruce => 0.93,
            _ => 0.88,
        };
        let corner = p - size * vec2(0.5, pivot);
        let c = rgb.clamp(Vec3::ZERO, Vec3::ONE);
        gl_use_material(&self.page.paint);
        draw_texture_ex(
            &self.page.texture,
            corner.x,
            corner.y,
            Color::new(c.x, c.y, c.z, alpha),
            DrawTextureParams {
                dest_size: Some(size),
                source: Some(region.offset(start)),
                rotation: turn,
                flip_x: flip,
                pivot: Some(p),
                ..Default::default()
            },
        );
    }

    pub(super) fn landmarks(&self, view: View, front: bool, shadow: bool) -> impl Iterator<Item = &'static Stand> {
        trees().iter().filter(move |s| {
            let m = s.width * 1.7;
            !shadow && (s.pos.y < view.hero.y) == front
                && s.pos.x >= view.min.x - m && s.pos.x <= view.max.x + m
                && s.pos.y >= view.min.y - m && s.pos.y <= view.max.y + m
        })
    }

    pub(super) fn landmark(&self, s: &Stand, view: View, subjects: &[Subject]) {
        self.tree(s.crown().unwrap(), s.kind, view, subjects, s.seed > 0.5, s.lighting(view.time).1);
    }

    fn tree(&self, tree: canopy::Crown, k: Kind, view: View, subjects: &[Subject], flip: bool, tint: Vec3) {
        let (start, whole) = self.picture(k);
        let rect = k.region(whole.x, whole.y);
        let leaves = if k as usize >= Apple as usize { &self.crown_leaves } else { &self.grove_leaves };
        // The first subject is the mage. Never stack a second, local
        // cutout on her whole-tree fade, even in a crowd.
        let (alpha, others) = match subjects.split_first() {
            Some((&mage, rest)) => (leaves.opacity(tree, mage, rect, flip), rest),
            None => (1., &[][..]),
        };
        gl_use_material(&self.page.paint);
        if !self.veil.draw(tree, view, others, &self.page.texture, rect.offset(start), flip, tint, alpha) {
            self.sprite(k, view.project(tree.foot), tree.size * view.ppm, 0., flip, tint, alpha);
        }
    }

    pub(super) fn solid(&self, plant: &Plant, view: View, subjects: &[Subject]) {
        let env = light(plant.foot);
        let t = plant.seed.fract().abs();
        let kind = if plant.tree() {
            let mix = (plant.foot.dot(vec2(0.73, 0.37)) + t * 17.).sin() * 0.5 + 0.5;
            if env.amber > 0.45 {
                if mix < 0.23 {
                    Rowan
                } else if mix < 0.56 {
                    Birch
                } else if mix < 0.94 {
                    Apple
                } else {
                    Alder
                }
            } else if env.silver > 0.4 {
                if mix > 0.39 {
                    Willow
                } else {
                    Alder
                }
            } else if mix < 0.42 {
                Spruce
            } else if mix < 0.64 {
                Alder
            } else {
                Fir
            }
        } else if t < 0.36 {
            Crag
        } else if t < 0.58 {
            Ledge
        } else if t < 0.76 {
            Root
        } else {
            Boulder
        };
        let size = if plant.tree() {
            plant.crown_size()
        } else {
            plant.rock_size()
        };
        let hue = env.blend(
            vec3(0.53, 0.82, 0.95),
            vec3(0.75, 0.8, 0.99),
            vec3(1., 0.86, 0.66),
        );
        let sun = shade(plant.foot, view.time) + 0.1 * t + 0.34 * sunbeam(plant.foot, view.time);
        let foot = view.project(plant.foot);
        let base = view.ppm * (size.x * 0.66).min(2.45);
        self.soft(
            foot,
            vec2(1.95, 0.84) * base,
            Color::new(0.02, 0.03, 0.03, 0.53),
        );
        if plant.tree() {
            self.sprite(
                Ivy,
                foot,
                vec2(1.17, 0.65) * base,
                0.,
                t < 0.5,
                hue * sun,
                0.9,
            );
        }
        if plant.tree() {
            let tree = canopy::Crown { foot: plant.foot, size };
            self.tree(tree, kind, view, subjects, t > 0.5, hue * sun);
        } else {
            self.sprite(kind, foot, size * view.ppm, 0., t > 0.5, hue * sun, 1.);
        }
        let sign = if t > 0.5 { 1. } else { -1. };
        self.sprite(
            if t < 0.3 { Fronds } else { Meadow },
            foot + vec2(sign * 0.29, 0.064) * base,
            vec2(0.54, 0.255) * base,
            0.22 * (t - 0.5),
            t > 0.5,
            hue * sun,
            0.81,
        );
    }

    pub(super) fn undergrowth(&self, view: View, subjects: &[Subject]) {
        // Leave room for the top of a fir to enter the bottom of the view
        // and for the long cast shadows of the river willows.
        let start = self.beds.partition_point(|s| s.pos.y > view.max.y + 13.);
        let end = self.beds.partition_point(|s| s.pos.y > view.min.y - 13.);
        let visible = || {
            self.beds[start..end].iter().filter(|s| {
                let m = s.width
                    * if matches!(s.kind, Willow | Rowan | Fir | Apple | Birch) {
                        1.7
                    } else {
                        0.85
                    };
                s.pos.x >= view.min.x - m
                    && s.pos.x <= view.max.x + m
                    && s.pos.y >= view.min.y - s.width * 1.7
                    && s.pos.y <= view.max.y + m
            })
        };
        for s in visible().filter(|s| matches!(s.kind, Willow | Rowan | Fir | Apple | Birch)) {
            self.sprite(
                s.kind,
                view.project(s.pos),
                vec2(0.87, 1.21) * s.width * view.ppm,
                -2.26,
                s.seed > 0.5,
                vec3(0.035, 0.042, 0.065),
                0.24,
            );
        }
        // Batch contact shadows before drawing the plant atlas.
        for s in visible() {
            if matches!(s.kind, Gravel | Wisps | Meadow | Grass | Violets | Fronds) {
                continue;
            }
            let p = view.project(s.pos);
            let scale = view.ppm * s.width;
            self.soft(
                p - vec2(0.055, 0.02) * scale,
                vec2(1.55, 0.75) * scale,
                Color::new(0.008, 0.018, 0.035, if s.width < 1. { 0.23 } else { 0.53 }),
            );
            let lamp = match s.kind {
                Fern | Lace => vec3(0.02, 0.93, 0.78),
                Bud | Star => vec3(1., 0.55, 0.08),
                Iris | Lily => vec3(0.72, 0.35, 1.),
                _ => continue,
            };
            let active = contact(s.pos, s.width, subjects).strength;
            if active > 0. {
                self.soft(
                    p - vec2(0., 0.32) * scale,
                    vec2(2.2, 1.57) * scale,
                    Color::new(lamp.x, lamp.y, lamp.z, active * 0.21),
                );
            }
        }
        for s in visible().filter(|s| s.crown().is_none()) {
            let at = view.project(s.pos);
            let k = s.kind;
            let phase = view.time * 1.8 + s.seed * 17. + s.pos.x * 0.9;
            let touch = contact(s.pos, s.width, subjects);
            let wake = s.response(view.hero, touch.strength);
            let (lit, shade) = s.lighting(view.time);
            let scale = view.ppm * s.width;
            let aspect = match k {
                Pebbles | Root | WetStone | Ivy => 0.56,
                Ledge | Gravel => 0.43,
                Crag | Boulder => 0.8,
                Lace => 0.68,
                Meadow => 0.51,
                Plume => 0.91,
                Iris => 1.03,
                Fern | Lily => 0.75,
                Grass => 0.52,
                Violets => 0.55,
                Wisps => 0.73,
                _ => 0.9,
            };
            let bend = s.turn(touch.push);
            let silhouette = match k {
                Root | Boulder | Crag | WetStone | Ledge | Pebbles | Gravel => {
                    1. + (13.51 * s.seed).cos() * 0.21
                }
                _ => 1.,
            };
            let size = vec2(1., aspect * silhouette) * scale;
            let flip = s.seed > 0.5;
            let tint = match k {
                Fern | Lace => vec3(0.24, 0.51, 0.61) * lit + vec3(0.04, 0.39, 0.44) * wake,
                Lily | Iris => vec3(0.79, 0.74, 1.) * (lit + 0.32 * wake),
                Flag => shade * vec3(0.94, 0.88, 1.22),
                Meadow | Ivy => shade * vec3(0.72, 0.81, 0.96),
                WetStone | Ledge => shade * vec3(0.88, 0.91, 1.),
                Bud => vec3(1., 0.84, 0.56) * (lit + 0.08 + 0.24 * wake),
                Star => vec3(1., 0.94, 0.79) * (lit + 0.36 * wake),
                Bells => vec3(0.71, 0.83, 1.) * (lit + 0.13),
                Grass => shade * 0.66,
                Wisps => shade * vec3(1.1, 1.13, 1.17),
                _ => shade,
            };
            let opacity = match k {
                Wisps => 0.62 + s.seed * 0.29,
                Grass => 0.64,
                Gravel => 0.42 + 0.27 * s.seed,
                Meadow => 0.8,
                _ => 1.,
            };
            let mut head = at + vec2(bend, -1.) * size.y * 0.56;
            if matches!(k, Star) {
                head += vec2(if flip { 0.16 } else { -0.16 }, -0.04) * size;
            }
            let tint = if let Some((colour, strength)) = s.glow(wake) {
                self.soft(head, size * vec2(2.3, 1.95), Color::new(colour.x, colour.y, colour.z, strength));
                tint.lerp(Vec3::ONE, (strength * 1.86).min(1.))
            } else { tint };
            self.sprite(k, at, size, bend, flip, tint, opacity);
            if wake <= 0. {
                continue;
            }
            match k {
                Bud | Star => {
                    // The flower stays rooted. Only its light and pollen respond.
                    let intensity = smooth((touch.strength - 0.14) / 0.72);
                    self.soft(
                        head,
                        Vec2::splat(1.9 * scale),
                        Color::new(1., 0.61, 0.09, intensity * 0.32),
                    );
                    for i in 0..5 {
                        let f = (view.time * 0.46 + s.seed + i as f32 / 5.).fract();
                        let drift = vec2(
                            0.35 * (phase * 0.65 + i as f32 * 1.6).sin() + 0.37 * f,
                            -0.96 * f,
                        );
                        let seed = head + drift * scale;
                        self.scatter(
                            seed,
                            vec2(0.19, 0.079) * view.ppm,
                            Color::new(
                                1.,
                                0.85,
                                0.48,
                                intensity * (f * std::f32::consts::PI).sin(),
                            ),
                            phase * 0.65 + i as f32 * 1.7,
                            ring(intensity),
                        );
                    }
                }
                Fern | Lace => {
                    // Local to the fronds, even as the hero crosses the trail.
                    self.soft(
                        head,
                        size * vec2(1.75, 1.29),
                        Color::new(0., 0.96, 0.83, wake * 0.24),
                    );
                    self.sprite(k, at, size, bend, flip, vec3(0.44, 1., 1.), 0.59 * wake);
                }
                Lily | Iris => {
                    self.soft(head, size * 1.3, Color::new(0.89, 0.65, 1., wake * 0.35));
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glowing_beds_reach_the_side_trails_and_far_end_of_the_valley() {
        let mut counts = [[0; 3]; 5];
        for s in stands() {
            let (d, w) = channel(s.pos);
            if s.pos.y < 0. || s.pos.y >= 200. || s.pos.x.abs() >= 42. || d < w + 4.
                || s.glow(0.).is_none() || path(s.pos) { continue; }
            counts[(s.pos.y / 40.) as usize][((s.pos.x + 42.) / 28.) as usize] += 1;
        }
        assert!(counts.iter().flatten().all(|n| *n >= 8), "{counts:?}");
    }

    #[test]
    fn a_still_mage_lights_the_near_leaves_without_bending_distant_roots() {
        for kind in [Fern, Lace, Fronds, Lily, Bud, Star, Iris, Bells, Flag, Heather, Spires, Violets] {
            let plant = Stand { kind, width: 1.6, pos: Vec2::ZERO, seed: 0.52 };
            let near = vec2(0., 1.);
            let physical = contact(plant.pos, plant.width, &[Subject::actor(near, 1.88)]);
            assert_eq!(physical.push, 0.);
            assert!(plant.response(near, physical.strength) > 0.3, "{kind:?}");
            assert_eq!(plant.response(Vec2::X * 3., 0.), 0.);
            assert_eq!(plant.response(Vec2::ZERO, 1.), 1.);
        }
    }

    #[test]
    fn magic_plants_stay_lit_and_brighten_on_contact() {
        for s in stands() {
            if let Some((_, idle)) = s.glow(0.) {
                let (_, brush) = s.glow(0.4).unwrap();
                let (_, touch) = s.glow(1.).unwrap();
                assert!(idle > 0. && brush > idle && touch > brush);
            }
        }
    }

    #[test]
    fn the_west_fir_and_every_other_landmark_fade_only_over_the_player() {
        let grove = cutouts(include_bytes!("../../assets/vale/grove.png"), true);
        let crowns = understory(include_bytes!("../../assets/vale/crowns.png"), true);
        let masks = [canopy::Leaves::from_image(&grove), canopy::Leaves::from_image(&crowns)];
        for s in trees() {
            let i = usize::from(s.kind as usize >= Apple as usize);
            let img = [&grove, &crowns][i];
            let rect = s.kind.region(img.width as f32, img.height as f32);
            let crown = s.crown().unwrap();
            let opacity = |foot| masks[i].opacity(crown, Subject::actor(foot, 1.88), rect, s.seed > 0.5);
            let behind = s.pos + Vec2::Y * 3.;
            assert_eq!(opacity(behind), 0.5, "{:?} {behind:?}", s.kind);
            assert_eq!(opacity(s.pos - Vec2::Y), 1.);
            assert_eq!(opacity(behind + Vec2::X * s.width), 1.);
            if s.pos == vec2(-7., 11.2) {
                assert_eq!(opacity(vec2(-7., 14.2)), 0.5);
                // Inside the rectangle, but in the sky beside the pointed tip.
                assert_eq!(opacity(s.pos + vec2(1.9, 6.6)), 1.);
            }
        }
    }

    #[test]
    fn grass_is_low_and_blossoms_do_not_tilt_on_contact() {
        for (kind, max_width) in [(Grass, 0.68), (Wisps, 0.68), (Meadow, 0.87), (Plume, 1.04)] {
            let mut patch = Stand {
                kind,
                pos: Vec2::ZERO,
                width: 2.5,
                seed: 0.1,
            };
            patch.settle();
            assert!(patch.width <= max_width);
        }
        for kind in [Bells, Violets, Iris, Flag, Lily, Bud, Star, Heather, Spires] {
            let mut s = Stand {
                kind,
                pos: Vec2::ZERO,
                width: 1.5,
                seed: 0.34,
            };
            s.settle();
            let still = s.turn(0.);
            for frame in -50..50 {
                let t = frame as f32 / 20.;
                assert_eq!(s.turn(t), still, "{kind:?}");
            }
        }
    }

    #[test]
    fn ferns_only_turn_at_a_real_footfall() {
        let s = Stand {
            kind: Fern,
            pos: vec2(-4.3, 9.),
            width: 2.61,
            seed: 0.61,
        };
        let actor = |x, y| Subject::actor(s.pos + vec2(x, y), 1.88);
        let turn = |bodies: &[Subject]| s.turn(contact(s.pos, s.width, bodies).push);
        let rest = turn(&[]);
        for body in [
            actor(1.2, 0.),
            actor(0., 0.8),
            actor(4., 0.),
            Subject::item(s.pos),
        ] {
            assert_eq!(turn(&[body]), rest);
        }
        assert!(turn(&[actor(-0.32, 0.)]) > rest);
        assert!(turn(&[actor(0.32, 0.)]) < rest);
    }

    #[test]
    fn ford_wood_orchard_are_distinct_and_stable() {
        assert!(light(Vec2::ZERO).silver > 0.99);
        let wood = light(vec2(0., 14.));
        assert_eq!((wood.silver, wood.amber), (0., 0.));
        assert!(light(vec2(0., 53.)).amber > 0.99);
        assert_eq!(
            contact(Vec2::ZERO, 1., &[Subject::item(Vec2::ZERO)]).strength,
            0.
        );
        let beds = planting();
        assert!(beds.windows(2).all(|pair| pair[0].pos.y >= pair[1].pos.y));
        for k in [Willow, Lily, Fern, Bells, Bud, Rowan] {
            assert!(beds.iter().any(|s| s.kind == k), "{k:?}");
        }
    }
}
