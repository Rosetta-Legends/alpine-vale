//! What a guardian's foot lets loose: the owner's favourited Glacier Rush.
//! Every cluster is the effect's own, photographed from its unchanged file at
//! this camera (horde-game's `glacier_bake.rs`), and stands up where and when
//! that file says, counted from the foot instead of the caster.
use crate::battle::{
    bosses::{Attack, SURGE},
    Fx, Game,
};
use crate::unpack::{Job, Picture, Queue};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
use macroquad::prelude::*;

const DATA: &[u8] = include_bytes!("../assets/rush/Glacier.bin");
/// The last clusters stand round whoever the surge was sent at.
const ROUND: std::ops::Range<usize> = 10..13;
/// The spray that runs at the head of the surge, and the one thrown up at its end.
const HEAD: usize = 13;
const PLUME: usize = 14;
/// Surges that leave a stomp, one of them straight at the mage.
const ARMS: usize = 6;

const VERTEX: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying highp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    uv = texcoord;
}";
// A page holds the ice's brightness at full size and, under it, its two colour
// parts side by side at half size: 1.5 bytes a point instead of 4. The ice is
// light on black; it hides 1.7 times its own brightness, so that it stands
// solid against bright grass. Its colours stay as made.
const ICE: &str = "#version 100
precision highp float;
varying highp vec2 uv;
uniform sampler2D Texture;
void main() {
    // Half a point inside, so that no part of a page reads from the next one.
    float y = texture2D(Texture, vec2(uv.x, min(uv.y, 0.9992) * 0.666667)).a;
    vec2 at = clamp(uv, vec2(0.0006, 0.0017), vec2(0.9994, 0.9983));
    at = vec2(at.x * 0.5, 0.666667 + at.y * 0.333333);
    float b = texture2D(Texture, at).a - 0.501961;
    float r = texture2D(Texture, at + vec2(0.5, 0.0)).a - 0.501961;
    vec3 c = clamp(vec3(y + 1.402 * r, y - 0.344136 * b - 0.714136 * r, y + 1.772 * b), 0.0, 1.0);
    float a = clamp((max(c.r, max(c.g, c.b)) - 0.0235) * 1.7, 0.0, 1.0);
    gl_FragColor = vec4(min(c, vec3(a)), a);
}";

struct Cluster {
    /// Left of the surge's way and along it, in metres, and when it is born.
    at: Vec2,
    delay: f32,
}

struct Shot {
    page: usize,
    offset: Vec2,
    source: Rect,
}

struct Sheet {
    px: f32,
    /// The ways it was photographed for, in radians from the right of the screen.
    ways: Vec<f32>,
    times: Vec<f32>,
    clusters: Vec<Cluster>,
    /// Cluster, then way, then time.
    shots: Vec<Shot>,
}

/// One cluster to be drawn now.
#[derive(Clone, Copy, Debug)]
pub struct Spike {
    pub at: Vec2,
    shot: usize,
    mirrored: bool,
}

struct Reader(&'static [u8]);
impl Reader {
    fn take(&mut self, n: usize) -> &'static [u8] {
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        head
    }
    fn count(&mut self) -> usize {
        self.take(1)[0].into()
    }
    fn short(&mut self) -> f32 {
        i16::from_le_bytes(self.take(2).try_into().unwrap()).into()
    }
    fn float(&mut self) -> f32 {
        f32::from_le_bytes(self.take(4).try_into().unwrap())
    }
}

impl Sheet {
    fn read() -> (Self, Vec<&'static [u8]>) {
        let mut r = Reader(DATA);
        let px = r.float();
        let (clusters, ways, times, pages) = (r.count(), r.count(), r.count(), r.count());
        let ways: Vec<f32> = (0..ways).map(|_| r.float().to_radians()).collect();
        let times: Vec<f32> = (0..times).map(|_| r.float()).collect();
        let clusters: Vec<Cluster> =
            (0..clusters).map(|_| Cluster { at: vec2(r.float(), r.float()), delay: r.float() }).collect();
        let shots = (0..clusters.len() * ways.len() * times.len())
            .map(|_| Shot {
                page: r.short() as usize,
                offset: vec2(r.short(), r.short()),
                source: Rect::new(r.short(), r.short(), r.short(), r.short()),
            })
            .collect();
        let pages = (0..pages)
            .map(|_| {
                let n = u32::from_le_bytes(r.take(4).try_into().unwrap());
                r.take(n as usize)
            })
            .collect();
        (Self { px, ways, times, clusters, shots }, pages)
    }

    // The nearest photographed way, and whether its mirror image is meant.
    fn way(&self, heading: f32) -> (usize, bool) {
        let off = |a: f32, b: f32| (a - b).sin().atan2((a - b).cos()).abs();
        let mut best = (f32::MAX, 0, false);
        for (i, &w) in self.ways.iter().enumerate() {
            for (seen, mirrored) in [(w, false), (std::f32::consts::PI - w, true)] {
                let d = off(seen, heading);
                if d < best.0 - 1e-4 {
                    best = (d, i, mirrored);
                }
            }
        }
        (best.1, best.2)
    }

    fn cluster(&self, k: usize, at: Vec2, heading: f32, age: f32, out: &mut Vec<Spike>) {
        if age < 0. || age >= self.times[self.times.len() - 1] + 0.1 {
            return;
        }
        // The picture nearest to this moment.
        let t = (0..self.times.len()).min_by(|&a, &b| (self.times[a] - age).abs().total_cmp(&(self.times[b] - age).abs()));
        let (way, mirrored) = self.way(heading);
        let shot = (k * self.ways.len() + way) * self.times.len() + t.unwrap_or(0);
        out.push(Spike { at, shot, mirrored });
    }

    // One Glacier Rush from `foot` along `heading` (from the right of the
    // screen toward its top), at something `far` metres off. Ice stands up
    // only on the marked ground: `mark` is its middle and its radius.
    fn surge(&self, foot: Vec2, heading: f32, far: f32, mark: (Vec2, f32), age: f32, out: &mut Vec<Spike>) {
        let way = Vec2::from_angle(heading);
        let left = if self.way(heading).1 { -way.perp() } else { way.perp() };
        let own = self.clusters[PLUME].at.y;
        for (k, c) in self.clusters.iter().enumerate() {
            let mut along = c.at.y;
            let mut born = c.delay;
            if k == HEAD {
                if age < far / SURGE {
                    self.cluster(k, foot + way * (age * SURGE), heading, age, out);
                }
                continue;
            }
            if ROUND.contains(&k) || k == PLUME {
                along += far - own;
                born += (far - own) / SURGE;
            } else if along > far {
                continue;
            }
            let spot = foot + way * along + left * c.at.x;
            if spot.distance(mark.0) <= mark.1 {
                self.cluster(k, spot, heading, age - born, out);
            }
        }
    }

    /// All the ice that stands or flies because of this landing.
    fn ice(&self, f: &Fx, out: &mut Vec<Spike>) {
        if f.kind != 16 || f.palm.y <= 0. || Attack::of(f) == Attack::Volley {
            return;
        }
        if Attack::of(f) == Attack::Stomp {
            for arm in 0..ARMS {
                let heading = f.palm.y - 1. + arm as f32 * std::f32::consts::TAU / ARMS as f32;
                self.surge(f.from, heading, self.clusters[PLUME].at.y, (f.to, f.radius), f.age, out);
            }
        } else {
            let to = f.to - f.from;
            self.surge(f.from, to.to_angle(), to.length(), (f.to, f.radius), f.age, out);
        }
    }
}

pub struct Rush {
    sheet: Sheet,
    pages: Vec<Texture2D>,
    ice: Material,
}

// Brightness over the two half-size colour parts, one byte a point.
fn page(jpg: &[u8]) -> Picture {
    let img = ::image::load_from_memory_with_format(jpg, ::image::ImageFormat::Jpeg).unwrap().into_rgb8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let (px, _) = img.as_raw().as_chunks::<3>();
    let mut data = vec![128u8; w * h * 3 / 2];
    for (to, [r, g, b]) in data.iter_mut().zip(px) {
        *to = (0.299 * f32::from(*r) + 0.587 * f32::from(*g) + 0.114 * f32::from(*b)).round() as u8;
    }
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            let mut sum = [0f32; 3];
            for i in [0, 1, w, w + 1] {
                let p = px[(y * w + x) * 2 + i];
                (0..3).for_each(|c| sum[c] += f32::from(p[c]) * 0.25);
            }
            let [r, g, b] = sum;
            let at = w * h + y * w + x;
            data[at] = (128. - 0.168736 * r - 0.331264 * g + 0.5 * b).round() as u8;
            data[at + w / 2] = (128. + 0.5 * r - 0.418688 * g - 0.081312 * b).round() as u8;
        }
    }
    Picture { width: w, height: h * 3 / 2, bytes: data }
}

impl Rush {
    pub fn pictures() -> Vec<Job> {
        Sheet::read().1.into_iter().map(|jpg| Box::new(move || page(jpg)) as Job).collect()
    }

    pub fn load(queue: &mut Queue) -> Self {
        let (sheet, pages) = Sheet::read();
        let over = BlendState::new(
            Equation::Add,
            BlendFactor::One,
            BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
        );
        let params = MaterialParams {
            pipeline_params: PipelineParams { color_blend: Some(over), alpha_blend: Some(over), ..Default::default() },
            ..Default::default()
        };
        let source = ShaderSource::Glsl { vertex: VERTEX, fragment: ICE };
        let ice = load_material(source, params).expect("the ice material");
        Self { sheet, pages: pages.iter().map(|_| queue.texture()).collect(), ice }
    }

    /// The clusters standing now, nearest the camera first. One that would
    /// stand before the mage is moved behind her: she is never hidden.
    pub fn standing(&self, g: &Game) -> Vec<(f32, Spike)> {
        let mut out = Vec::new();
        g.fx.iter().for_each(|f| self.sheet.ice(f, &mut out));
        let mut out: Vec<(f32, Spike)> = out
            .into_iter()
            .map(|s| {
                let d = s.at - g.pos;
                let over = d.x.abs() < 1.3 && (-3.4..0.).contains(&d.y);
                (if over { g.pos.y + 0.01 } else { s.at.y }, s)
            })
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    pub fn draw(&self, s: &Spike, p: Vec2, ppm: f32) {
        let shot = &self.sheet.shots[s.shot];
        if shot.source.w <= 1. {
            return;
        }
        let k = ppm / self.sheet.px;
        let size = vec2(shot.source.w, shot.source.h) * k;
        let x = if s.mirrored { -shot.offset.x * k - size.x } else { shot.offset.x * k };
        let page = &self.pages[shot.page];
        // The picture's own height is two thirds of the page in memory.
        let edge = vec2(page.width(), page.height() / 1.5);
        let (a, b) = (shot.source.point() / edge, (shot.source.point() + shot.source.size()) / edge);
        let (l, r) = if s.mirrored { (b.x, a.x) } else { (a.x, b.x) };
        let at = p + vec2(x, shot.offset.y * k);
        let corner = |p: Vec2, u: f32, v: f32| Vertex::new(p.x, p.y, 0., u, v, WHITE);
        let mesh = Mesh {
            vertices: vec![
                corner(at, l, a.y),
                corner(at + vec2(size.x, 0.), r, a.y),
                corner(at + size, r, b.y),
                corner(at + vec2(0., size.y), l, b.y),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: Some(page.clone()),
        };
        gl_use_material(&self.ice);
        draw_mesh(&mesh);
        gl_use_default_material();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every tick of a guardian fighting a mage who stands beside it.
    fn fight(kind: usize, mut look: impl FnMut(&Game, &[Spike])) {
        let (sheet, _) = Sheet::read();
        let mut g = Game::new(7);
        let boss = g.enemies.iter().find(|e| e.kind == kind).unwrap();
        let (id, spot) = (boss.id, boss.pos - Vec2::Y * 3.5);
        g.enemies.retain(|e| e.id == id);
        g.pos = spot;
        for _ in 0..60 * 20 {
            g.step(1. / 60., Vec2::ZERO, false, None, None, false);
            g.hp = g.max;
            let mut ice = Vec::new();
            g.fx.iter().for_each(|f| sheet.ice(f, &mut ice));
            look(&g, &ice);
            g.cues.clear();
        }
    }

    #[test]
    fn ice_comes_only_from_a_foot_that_has_just_landed() {
        for kind in [3, 4] {
            let mut feet = 0;
            let mut last = -9.;
            fight(kind, |g, ice| {
                for f in g.fx.iter().filter(|f| f.kind == 16 && f.age == 0. && Attack::of(f) != Attack::Volley) {
                    let e = &g.enemies[0];
                    // The boss is on its stomp clip, on the picture of the blow.
                    assert!(crate::battle::bosses::on_the_blow(e));
                    assert!(f.from.distance(crate::battle::bosses::foot_down(e)) < 1e-3);
                    feet += 1;
                    last = g.t;
                }
                assert!(ice.is_empty() || g.t - last < 2.6, "ice {} s after a foot", g.t - last);
            });
            assert!(feet >= 6, "kind {kind}: {feet}");
        }
    }

    #[test]
    fn a_stomp_covers_its_mark_from_the_foot_outward_and_nothing_else() {
        let (sheet, _) = Sheet::read();
        let mut f = Fx::new(16, Vec2::ZERO, Vec2::ZERO, 1.9, crate::battle::bosses::STOMP_RADIUS);
        f.palm = vec2(2., 1.4);
        assert_eq!(Attack::of(&f), Attack::Stomp);
        let mut born: Vec<(f32, f32, f32)> = Vec::new();
        for tick in 0..150 {
            f.age = tick as f32 / 60.;
            let mut ice = Vec::new();
            sheet.ice(&f, &mut ice);
            // The spray at the head of each surge runs with it; the rest stands.
            let per = sheet.ways.len() * sheet.times.len();
            for s in ice.iter().filter(|s| s.shot / per < HEAD) {
                assert!(s.at.length() <= f.radius, "ice {} m from the foot", s.at.length());
                if !born.iter().any(|b| vec2(b.0, b.1).distance(s.at) < 1e-3) {
                    born.push((s.at.x, s.at.y, f.age));
                }
            }
        }
        // It starts beside the foot at once and has reached the rim within 0.9 s.
        let far = |b: &(f32, f32, f32)| vec2(b.0, b.1).length();
        let first = born.iter().min_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        assert!(far(first) < 1.6 && first.2 < 0.2, "{first:?}");
        assert!(born.iter().all(|b| b.2 < 0.9), "{born:?}");
        // Nearest first: the outer half of the ground breaks later than the inner.
        let mean = |outer: bool| {
            let t: Vec<f32> = born.iter().filter(|b| (far(b) > f.radius * 0.6) == outer).map(|b| b.2).collect();
            t.iter().sum::<f32>() / t.len() as f32
        };
        assert!(mean(true) > mean(false) + 0.15, "{} {}", mean(true), mean(false));
        // On every side of it.
        for n in 0..8 {
            let way = Vec2::from_angle(n as f32 * std::f32::consts::FRAC_PI_4);
            assert!(born.iter().any(|b| vec2(b.0, b.1).dot(way) > far(b) * 0.8 && far(b) > 2.), "side {n}");
        }
    }

    #[test]
    fn she_is_struck_when_the_ice_reaches_her_and_a_roll_or_a_run_saves_her() {
        for (roll, hurt) in [(false, true), (true, false)] {
            let mut g = Game::new(7);
            let boss = g.enemies.iter().find(|e| e.kind == 3).unwrap();
            let (id, spot) = (boss.id, boss.pos - Vec2::Y * 3.5);
            g.enemies.retain(|e| e.id == id);
            g.pos = spot;
            let (mut foot, mut done) = (None, false);
            for _ in 0..60 * 12 {
                let reaches = foot.map(|(at, t): (Vec2, f32)| g.pos.distance(at) / SURGE - (g.t - t));
                // Pressed just before the ice arrives.
                let dodge = roll && reaches.is_some_and(|s| (0.0..0.12).contains(&s));
                let before = g.hp;
                g.step(1. / 60., Vec2::ZERO, false, None, None, dodge);
                if let Some(c) = g.cues.iter().find(|c| c.name == "stomp_foot_down") {
                    foot = Some((c.at, g.t));
                    // Not yet: the foot is down, the ice is not there.
                    assert_eq!(g.hp, before);
                }
                if let (Some((at, t)), true) = (foot, g.hp < before) {
                    let due = g.pos.distance(at) / SURGE;
                    assert!((g.t - t - due).abs() < 0.12, "{} {due}", g.t - t);
                    done = true;
                }
                if foot.is_some_and(|(_, t)| g.t - t > 0.85) {
                    break;
                }
                if foot.is_none() {
                    g.hp = g.max;
                }
                g.cues.clear();
            }
            assert!(foot.is_some());
            assert_eq!(done, hurt, "roll {roll}");
        }
    }

    #[test]
    #[ignore = "a report: what the ice costs in a frame"]
    fn report_ice_cost() {
        for (name, w, h, kind) in [("wide", 1920f32, 1080f32, 4), ("upright", 1080., 1920., 4), ("wide", 1920., 1080., 3)] {
            let (sheet, _) = Sheet::read();
            let ppm = 136.;
            let centre = vec2(w * 0.5, h * if w > h { 0.7 } else { 0.48 });
            let (mut most, mut full, mut slow) = (0, 0f32, 0f64);
            fight(kind, |g, _| {
                let start = std::time::Instant::now();
                let mut ice = Vec::new();
                g.fx.iter().for_each(|f| sheet.ice(f, &mut ice));
                slow = slow.max(start.elapsed().as_secs_f64() * 1000.);
                let mut area = 0.;
                for s in &ice {
                    let shot = &sheet.shots[s.shot];
                    let k = ppm / sheet.px;
                    let a = centre + crate::project(s.at - g.pos) * ppm + shot.offset * k;
                    let b = a + vec2(shot.source.w, shot.source.h) * k;
                    let seen = (b.min(vec2(w, h)) - a.max(Vec2::ZERO)).max(Vec2::ZERO);
                    area += seen.x * seen.y;
                }
                most = most.max(ice.len());
                full = full.max(area / (w * h));
            });
            println!("LIFE ice {name} kind {kind}: at most {most} pictures, together {full:.2} screens of points, {slow:.3} ms to place on this PC");
        }
    }
}
