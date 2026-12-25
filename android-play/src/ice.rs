//! The pieces a shattered body breaks into: the owner's favourited death
//! shatter, cut from each enemy's own model by `fx_engine::shatter` and
//! photographed at this camera (horde-game's `shatter_bake.rs`). The flight,
//! the turning and the slow fade on the ground are that code's own numbers;
//! only the way the blow went is put in here.
use crate::battle::{gesture::facing, shatter, Fx};
use crate::unpack::{Job, Picture, Queue};
use macroquad::prelude::*;

// Every body of roster.rs that can break, in the order of its sheet there.
const SHEETS: [(usize, &[u8]); 10] = [
    (1, include_bytes!("../assets/ice/Grunt.bin")),
    (2, include_bytes!("../assets/ice/Slinger.bin")),
    (5, include_bytes!("../assets/ice/Shaman.bin")),
    (6, include_bytes!("../assets/ice/Hexer.bin")),
    (7, include_bytes!("../assets/ice/StaffGuard.bin")),
    (8, include_bytes!("../assets/ice/Spearguard.bin")),
    (9, include_bytes!("../assets/ice/Skirmisher.bin")),
    (10, include_bytes!("../assets/ice/Berserker.bin")),
    (11, include_bytes!("../assets/ice/Sapper.bin")),
    (12, include_bytes!("../assets/ice/Wolf Rider.bin")),
];
// The camera looks down at 52 degrees: height, and distance along the ground.
const UP: f32 = 0.61566;
const ALONG: f32 = 0.78801;

struct Piece {
    rest: f32,
    fade: f32,
    /// Its middle, in metres round the feet, front toward +z.
    keys: Vec<Vec3>,
}

struct Shot {
    offset: Vec2,
    source: Rect,
}

struct Sheet {
    body: usize,
    px: f32,
    fade_len: f32,
    key_hz: f32,
    turns: Vec<f32>,
    gone: Vec<f32>,
    pieces: Vec<Piece>,
    /// Piece, then facing, then turn; the dissolves follow the turns.
    shots: Vec<Shot>,
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (head, tail) = self.0.split_at(N);
        self.0 = tail;
        head.try_into().unwrap()
    }
    fn byte(&mut self) -> usize {
        self.take::<1>()[0].into()
    }
    fn short(&mut self) -> f32 {
        i16::from_le_bytes(self.take()).into()
    }
    fn count(&mut self) -> usize {
        u16::from_le_bytes(self.take()).into()
    }
    fn float(&mut self) -> f32 {
        f32::from_le_bytes(self.take())
    }
}

impl Sheet {
    /// The sheet, and what `picture` makes its picture of.
    fn read(body: usize, data: &[u8]) -> (Self, Vec<[u8; 4]>, &[u8]) {
        let mut r = Reader(data);
        let (px, fade_len, n) = (r.float(), r.float(), r.count());
        let (key_hz, turns, gone, _) = (r.byte() as f32, r.byte(), r.byte(), r.byte());
        let turns: Vec<f32> = (0..turns).map(|_| r.float()).collect();
        let gone: Vec<f32> = (0..gone).map(|_| r.float()).collect();
        let pieces = (0..n)
            .map(|_| {
                let (_release, rest, fade) = (r.float(), r.float(), r.float());
                let keys = r.count();
                let keys = (0..keys).map(|_| vec3(r.short(), r.short(), r.short()) / 1000.).collect();
                Piece { rest, fade, keys }
            })
            .collect();
        let shots = (0..n * 8 * (turns.len() + gone.len()))
            .map(|_| {
                let offset = vec2(r.short(), r.short());
                let (x, y) = (r.count() as f32, r.count() as f32);
                let (w, h) = (r.byte() as f32, r.byte() as f32);
                Shot { offset, source: Rect::new(x, y, w, h) }
            })
            .collect();
        let colours: Vec<[u8; 4]> = (0..r.byte()).map(|_| r.take()).collect();
        (Self { body, px, fade_len, key_hz, turns, gone, pieces, shots }, colours, r.0)
    }

    /// The picture is a PNG of numbers into a table of the few colours the
    /// sheet needs.
    fn picture(colours: &[[u8; 4]], png: &[u8]) -> Picture {
        let mut page = Picture::png(png);
        for dot in page.bytes.chunks_exact_mut(4) {
            dot.copy_from_slice(&colours[usize::from(dot[0])]);
        }
        page
    }

    /// Calls `out` for every piece to be drawn now: where its picture's corner
    /// goes (metres on the screen from the feet), the picture and its alpha.
    fn pieces(&self, f: &Fx, lying: bool, mut out: impl FnMut(Vec2, &Shot, f32)) {
        let face = facing(f.ice.dir);
        let turn = Quat::from_rotation_y(face as f32 * std::f32::consts::FRAC_PI_4);
        // The flight was worked out for a blow straight back; turn it to this one's way.
        let blow = (f.to - f.from).normalize_or(-f.ice.dir);
        let swing = Quat::from_rotation_y((-blow.x).atan2(blow.y));
        let poses = self.turns.len() + self.gone.len();
        let mut drawn: Vec<(f32, Vec2, usize, f32)> = Vec::with_capacity(self.pieces.len());
        for (i, p) in self.pieces.iter().enumerate() {
            if (f.age >= p.rest) != lying || f.age >= p.fade + self.fade_len {
                continue;
            }
            let k = (f.age * self.key_hz).min((p.keys.len() - 1) as f32);
            let next = p.keys[(k as usize + 1).min(p.keys.len() - 1)];
            let now = p.keys[k as usize].lerp(next, k.fract());
            let at = turn * p.keys[0] + swing * (now - p.keys[0]);
            let fade = ((f.age - p.fade) / self.fade_len).clamp(0., 1.);
            let pose = if fade > 0.22 {
                self.turns.len() + usize::from(fade > 0.56)
            } else if lying {
                self.turns.len() - 1
            } else {
                // Its turn at the nearest photographed moment.
                self.turns.iter().rposition(|&t| t <= f.age + 0.03).unwrap_or(0)
            };
            let alpha = ((1. - fade) * 4.).min(1.);
            let place = vec2(at.x, at.z * ALONG - at.y * UP);
            drawn.push((at.y * ALONG + at.z * UP, place, (i * 8 + face) * poses + pose, alpha));
        }
        drawn.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, place, shot, alpha) in drawn {
            let shot = &self.shots[shot];
            out(place + shot.offset / self.px, shot, alpha);
        }
    }
}

pub struct Ice(Vec<(Sheet, Texture2D)>);

impl Ice {
    pub fn pictures() -> Vec<Job> {
        let job = |(body, data): (usize, &'static [u8])| {
            Box::new(move || {
                let (_, colours, png) = Sheet::read(body, data);
                Sheet::picture(&colours, png)
            }) as Job
        };
        SHEETS.into_iter().map(job).collect()
    }

    pub fn load(queue: &mut Queue) -> Self {
        Self(SHEETS.iter().map(|&(body, data)| (Sheet::read(body, data).0, queue.texture())).collect())
    }

    /// The pieces of one break that lie on the ground, or those still flying.
    pub fn draw(&self, f: &Fx, feet: Vec2, ppm: f32, lying: bool) {
        if f.kind != shatter::BREAK {
            return;
        }
        let sheet = self.0.iter().find(|s| s.0.body == f.ice.kind).unwrap_or(&self.0[0]);
        let (sheet, page) = sheet;
        let size = vec2(page.width(), page.height());
        let mut mesh = Mesh {
            vertices: Vec::with_capacity(sheet.pieces.len() * 4),
            indices: Vec::with_capacity(sheet.pieces.len() * 6),
            texture: Some(page.clone()),
        };
        sheet.pieces(f, lying, |at, shot, alpha| {
            let (p, s) = (feet + at * ppm, shot.source);
            let d = vec2(s.w, s.h) * (ppm / sheet.px);
            let i = mesh.vertices.len() as u16;
            for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
                let uv = (vec2(s.x, s.y) + vec2(s.w * u, s.h * v)) / size;
                let tint = Color::new(1., 1., 1., alpha);
                mesh.vertices.push(Vertex::new(p.x + d.x * u, p.y + d.y * v, 0., uv.x, uv.y, tint));
            }
            mesh.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        });
        if !mesh.indices.is_empty() {
            draw_mesh(&mesh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_age(body: usize, dir: Vec2, age: f32) -> Fx {
        Fx::broken(body, dir, age)
    }

    #[test]
    fn the_pieces_start_as_the_body_scatter_and_leave_the_ground_clear() {
        for (body, data) in SHEETS {
            let (sheet, colours, png) = Sheet::read(body, data);
            let page = Sheet::picture(&colours, png);
            assert!(page.bytes.chunks_exact(4).any(|dot| dot[3] == 255));
            assert!(sheet.pieces.len() > 100);
            for k in 0..8 {
                let dir = Vec2::from_angle(k as f32 * 0.785);
                let span = |age: f32| {
                    let (mut lo, mut hi, mut n) = (Vec2::MAX, Vec2::MIN, 0);
                    for lying in [true, false] {
                        sheet.pieces(&at_age(body, dir, age), lying, |p, s, a| {
                            let end = p + vec2(s.source.w, s.source.h) / sheet.px;
                            assert!(p.is_finite() && (0. ..=1.).contains(&a));
                            (lo, hi, n) = (lo.min(p), hi.max(end), n + 1);
                        });
                    }
                    (lo, hi, n)
                };
                // Whole on the tick of the hit: feet on the ground, head on top.
                let (lo, hi, n) = span(0.);
                assert_eq!(n, sheet.pieces.len());
                assert!((-2.1..-0.8).contains(&lo.y) && hi.y < 0.75, "{body} {k}: {lo} {hi}");
                assert!((hi.x - lo.x) < 2.8);
                // Scattered well past where it stood, then gone.
                let (lo, hi, _) = span(0.7);
                assert!((hi - lo).max_element() > 2., "{body} {k}: {lo} {hi}");
                assert_eq!(span(1.55).2, 0);
            }
        }
    }
}
