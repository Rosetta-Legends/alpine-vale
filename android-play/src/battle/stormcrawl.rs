//! Stormcrawl, ported from the owner's approved spell in the VFX Studio
//! Library (`Stormcrawl.effect.txt`, engine section `[crawlers]`). The hand
//! slams the ground and sparks crawl out over it: jagged paths with sharp
//! turns and small hops. Every enemy in range has a spark of its own that
//! steers to it, and is hurt on the tick that spark reaches its body.
//! The steering, seeds and numbers are the engine's own, step for step.
use super::*;

/// Sparks sent all round, as approved. When more enemies than this are in
/// range, more go: every one of them gets a spark of its own.
pub const SPARKS: usize = 8;
const MOST: usize = 48;
/// Metres a second along the ground.
pub const SPEED: f32 = 5.;
/// Seconds a spark that finds nobody lives.
const LIFE: f32 = 1.4;
const HOP: f32 = 0.06;
const SEEK: f32 = 0.15;
const JITTER: f32 = 0.3;
/// Sharp turns a second, and the angle of each.
const KINKS: f32 = 5.;
const KINK_ANGLE: f32 = 40. * TAU / 360.;
/// The engine runs a spark this many times a second.
pub const STEPS: f32 = 120.;
/// The marks on the ground have cooled this long after a spark ends.
const COOL: f32 = 1.8;
/// Seconds the shock jolts through a body.
pub const JOLT: f32 = 0.6;

// The engine's random numbers (`projectiles::hash` and `sim::hash`).
fn hash2(a: u64, b: u64) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ 0x2545_F491_4F6C_DD1D;
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / 16_777_216.
}

fn hash3(a: u64, b: u64, c: u64) -> f32 {
    let seed =
        a.wrapping_mul(1_000_003) ^ b.wrapping_mul(7919) ^ c.wrapping_mul(104_729);
    let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    for _ in 0..2 {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
    }
    (r >> 40) as f32 / 16_777_216.
}

// Seconds to the next sharp turn, never under two frames.
fn kink_gap(key: u64, n: u64) -> f32 {
    ((1. + 0.6 * (hash3(key, n, 25) - 0.5)) / KINKS).max(1. / 15.)
}

// The engine turns about the up axis: along the trail toward the right.
fn turn(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    vec2(v.x * c + v.y * s, v.y * c - v.x * s)
}

fn heading(i: usize, cast: u64) -> f32 {
    i as f32 / SPARKS as f32 * TAU
        + (hash2(i as u64 + cast * 977, 31) * 2. - 1.) * JITTER * 50f32.to_radians()
}

/// One spark on the ground.
pub struct Spark {
    /// Serial of its effect: the hit it deals names it.
    pub id: u32,
    pub seed: u32,
    pub born: f32,
    wave: u32,
    centre: Vec2,
    /// Where it was after every engine step, start first.
    pub path: Vec<Vec2>,
    /// When it reached a body or died out.
    pub ended: Option<f32>,
    /// Whether it ended on a body.
    pub struck: bool,
    /// How full its long trails are: many sparks lay as much as eight do.
    pub share: f32,
    dir: Vec2,
    aim: Option<usize>,
    key: u64,
    kinks: u64,
    next_kink: f32,
}

impl Spark {
    pub fn head(&self) -> Vec2 {
        self.path[self.path.len() - 1]
    }

    /// Where it was this many metres along its way, and its height there.
    pub fn at(&self, metres: f32) -> (Vec2, f32) {
        let x = (metres / SPEED * STEPS).clamp(0., (self.path.len() - 1) as f32);
        let i = (x as usize).min(self.path.len().saturating_sub(2));
        let next = self.path[(i + 1).min(self.path.len() - 1)];
        let hop = HOP * (metres / 0.7 * TAU * 0.5).sin().abs();
        (self.path[i].lerp(next, x - i as f32), 0.02 + hop)
    }

    /// How far it has crawled, in metres.
    pub fn crawled(&self) -> f32 {
        (self.path.len() - 1) as f32 * SPEED / STEPS
    }

    // One engine step: turn sharply now and then, then steer. `goal` is the
    // enemy it belongs to, or one that a stray spark passes close by.
    fn step(&mut self, goal: Option<Vec2>) {
        let h = 1. / STEPS;
        let age = self.path.len() as f32 * h;
        let at = self.head();
        while age >= self.next_kink {
            self.kinks += 1;
            let left = hash3(self.key, self.kinks, 24) < 0.5;
            self.dir = turn(self.dir, if left { KINK_ANGLE } else { -KINK_ANGLE });
            self.next_kink += kink_gap(self.key, self.kinks);
        }
        if let Some(goal) = goal {
            let pull = if self.aim.is_some() {
                (0.35 + 2.5 * age * age).min(5.)
            } else {
                SEEK
            };
            let want = (goal - at).normalize_or_zero();
            self.dir = (self.dir + want * (pull * h * 6.)).normalize_or(want);
        }
        self.path.push(at + self.dir * SPEED * h);
    }
}

/// The hand struck the ground here.
pub struct Slam {
    pub at: Vec2,
    pub t: f32,
    pub seed: u32,
}

/// The shock running through a struck body.
pub struct Jolt {
    pub on: usize,
    pub t: f32,
    /// Serial of the impact this stands for.
    pub mark: u32,
    /// The body's feet, and where the spark leapt up beside them.
    pub feet: Vec2,
    pub touch: Vec2,
    pub height: f32,
    pub girth: f32,
}

#[derive(Default)]
pub struct Storm {
    pub sparks: Vec<Spark>,
    pub slams: Vec<Slam>,
    pub jolts: Vec<Jolt>,
    // Whom each cast has shocked: one shock an enemy and cast.
    shocked: Vec<(u32, usize)>,
    cast: u64,
}

impl Storm {
    /// Whether this impact is drawn as a body shocked by Stormcrawl.
    pub fn owns(&self, mark: u32) -> bool {
        self.jolts.iter().any(|j| j.mark == mark)
    }

    /// How hard the shock grips this enemy now: the approved jolts, about
    /// four in 0.6 s, with its own colours showing between them.
    pub fn grip(&self, on: usize, t: f32) -> f32 {
        let jolt = |j: &Jolt| {
            let u = (t - j.t) / JOLT;
            match u {
                u if !(0. ..0.8).contains(&u) => 0.,
                u if u < 0.165 => 1.,
                u if u < 0.275 => 0.16,
                u if u < 0.405 => 0.82,
                u if u < 0.515 => 0.12,
                u if u < 0.625 => 0.6,
                u if u < 0.725 => 0.,
                _ => 0.36,
            }
        };
        self.jolts.iter().filter(|j| j.on == on).map(jolt).fold(0., f32::max)
    }
}

impl Game {
    pub(super) fn summon_storm(&mut self, aim: Vec2) {
        self.wave += 1;
        let cast = self.storm.cast;
        self.storm.cast += 1;
        let centre = self.pos + aim * 0.6;
        // Every enemy in range is given the free spark that heads nearest to
        // it, and one more is sent when none is left.
        let mut heads: Vec<(f32, Option<usize>)> =
            (0..SPARKS).map(|i| (heading(i, cast), None)).collect();
        let mut near: Vec<(f32, usize, Vec2)> = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0.)
            .map(|e| (e.pos.distance(centre) - e.footprint(), e.id, e.pos))
            .filter(|(gap, ..)| *gap <= RANGE[1])
            .collect();
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, id, pos) in near {
            let v = pos - centre;
            let want = -(aim.x * v.y - aim.y * v.x).atan2(aim.dot(v));
            let side = |a: f32| (a - want + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
            let gap = |a: f32| side(a).abs();
            let free = (0..heads.len())
                .filter(|&i| heads[i].1.is_none())
                .min_by(|&a, &b| gap(heads[a].0).total_cmp(&gap(heads[b].0)));
            match free {
                // It leaves roughly toward its enemy, so none has to turn back.
                Some(i) => heads[i] = (want + side(heads[i].0).clamp(-0.95, 0.95), Some(id)),
                None if heads.len() < MOST => heads.push((want, Some(id))),
                None => break,
            }
        }
        let share = (SPARKS as f32 / heads.len() as f32).min(1.);
        for (i, (a, aim_at)) in heads.into_iter().enumerate() {
            let salt = cast * 131 + i as u64;
            let key = u64::from(((salt % 1000) as f32 * 1.37).to_bits());
            let dir = turn(aim, a);
            let start = centre + dir * 0.15;
            let mut fx = Fx::new(1, centre, start, LIFE * 3. + 1., 0.42);
            fx.palm.x = i as f32;
            let mut path = Vec::with_capacity(172);
            path.push(start);
            self.storm.sparks.push(Spark {
                id: fx.id,
                seed: (salt as u32).wrapping_mul(7919),
                born: self.t,
                wave: self.wave,
                centre,
                path,
                ended: None,
                struck: false,
                share,
                dir,
                aim: aim_at,
                key,
                kinks: 0,
                next_kink: kink_gap(salt, 0),
            });
            self.fx.push(fx);
        }
        self.storm.slams.push(Slam {
            at: centre,
            t: self.t,
            seed: cast as u32 * 6151 + 17,
        });
    }

    /// Move every spark one tick, and hurt the bodies they reach on it.
    pub(super) fn advance_storm(&mut self, dt: f32) {
        let now = self.t;
        let steps = (dt * STEPS).round() as usize;
        let mut sparks = std::mem::take(&mut self.storm.sparks);
        // Enemies that a living spark already belongs to.
        let owned: Vec<(usize, f32)> = sparks
            .iter()
            .filter(|s| s.ended.is_none())
            .filter_map(|s| s.aim.map(|id| (id, s.born)))
            .collect();
        let mut shocked = std::mem::take(&mut self.storm.shocked);
        for s in sparks.iter_mut().filter(|s| s.ended.is_none()) {
            let (centre, wave) = (s.centre, s.wave);
            let own = s.born;
            // A spark whose enemy fell on the way wanders on like the rest.
            s.aim = s.aim.filter(|&id| self.target(Some(id)).is_some());
            let mut hit = None;
            for _ in 0..steps {
                let at = s.head();
                // A stray spark takes only enemies that have no spark of their
                // own on the way and were not shocked by this cast.
                let open = |e: &&Enemy| {
                    e.hp > 0.
                        && !shocked.contains(&(wave, e.id))
                        && !owned.iter().any(|&(id, born)| id == e.id && born == own)
                };
                let goal = match s.aim {
                    Some(id) => self.target(Some(id)).map(|e| e.pos),
                    None => self
                        .enemies
                        .iter()
                        .filter(open)
                        .filter(|e| e.pos.distance(centre) <= RANGE[1])
                        .map(|e| e.pos)
                        .filter(|p| p.distance(at) < 1.5 + 2.5 * SEEK)
                        .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))),
                };
                s.step(goal);
                let at = s.head();
                hit = match s.aim {
                    Some(id) => self
                        .target(Some(id))
                        .filter(|e| e.pos.distance(at) < e.footprint().max(0.45)),
                    None => self
                        .enemies
                        .iter()
                        .find(|e| open(e) && e.pos.distance(at) < e.footprint()),
                }
                .map(|e| e.id);
                if hit.is_some() {
                    break;
                }
            }
            let at = s.head();
            let age = (s.path.len() - 1) as f32 / STEPS;
            let spent = match s.aim {
                Some(_) => age > LIFE * 3.,
                None => age > LIFE || at.distance(centre) > RANGE[1],
            };
            if let Some(f) = self.fx.iter_mut().find(|f| f.id == s.id) {
                f.to = at;
                if hit.is_some() {
                    // It stays drawn on the body on the tick that hurts it.
                    (f.age, f.hold) = (f.life, LINGER);
                } else if spent {
                    f.life = 0.;
                }
            }
            if let Some(id) = hit {
                (s.ended, s.struck) = (Some(now), true);
                shocked.push((wave, id));
                self.shock(id, s.id, at);
            } else if spent {
                s.ended = Some(now);
            }
        }
        self.fx.retain(|f| f.kind != 1 || f.life > 0.);
        sparks.retain(|s| s.ended.is_none_or(|t| now - t < COOL));
        shocked.retain(|h| sparks.iter().any(|s| s.wave == h.0));
        self.storm.shocked = shocked;
        self.storm.sparks = sparks;
        self.storm.slams.retain(|w| now - w.t < 1.);
        self.storm.jolts.retain(|j| now - j.t < 1.);
        for j in &mut self.storm.jolts {
            if let Some(e) = self.enemies.iter().find(|e| e.id == j.on) {
                j.touch += e.pos - j.feet;
                j.feet = e.pos;
            }
        }
    }

    fn shock(&mut self, id: usize, by: u32, touch: Vec2) {
        self.strike(id, DAMAGE[1], Element::Shock, 1, by, Some(touch));
        if let Some(s) = self.struck.last().filter(|s| s.by == by) {
            self.storm.jolts.push(Jolt {
                on: id,
                t: self.t,
                mark: s.mark,
                feet: s.pos,
                touch,
                height: s.height,
                girth: s.girth,
            });
        }
    }
}

#[cfg(test)]
#[path = "stormcrawl_tests.rs"]
mod tests;
