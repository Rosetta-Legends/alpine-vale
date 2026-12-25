//! Drops: where they are laid, and the touch that takes them. An item is
//! taken only when she can see it and walks into it, never from a distance.
use super::*;

/// Her body meets an item at this distance, as drawn at the default zoom.
pub const TOUCH: f32 = 0.9;
/// An item lies in view at least this long before it can be taken.
pub const REVEAL: f32 = 0.4;
/// A body is down, and what it left is drawn, this long after the kill.
const FALL: f32 = 0.52;
/// Drops lie at least this far apart, so each has its own icon and touch.
pub const APART: f32 = 1.5;

/// One item picked up during the last step, for films and tests.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(any(test, feature = "film")), allow(dead_code))]
pub struct Taken {
    pub uid: u32,
    pub kind: usize,
    pub count: u32,
    pub at: Vec2,
    /// How near she came to it on this step: what the touch was judged by.
    pub gap: f32,
}

/// Shortest distance from `p` to the path walked from `a` to `b`.
fn gap(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let way = b - a;
    let u = ((p - a).dot(way) / way.length_squared().max(1e-8)).clamp(0., 1.);
    p.distance(a + way * u)
}

/// Whether one can walk straight from `a` to `b`.
fn open(a: Vec2, b: Vec2) -> bool {
    let n = (a.distance(b) / 0.25).ceil().max(1.) as usize;
    (1..=n).all(|i| {
        let p = a.lerp(b, i as f32 / n as f32);
        ground(p).distance_squared(p) < 1e-4
    })
}

// Flood the static map once, at half-metre spacing. Marking bounding
// rectangles around solids keeps the route between adjacent cells clear.
const COLS: usize = 257;
const ROWS: usize = 477;
fn cell(x: i32, y: i32) -> usize {
    (y + 56) as usize * COLS + (x + 128) as usize
}

fn routes() -> &'static [bool] {
    static REACHED: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    REACHED.get_or_init(|| {
        let mut open = vec![false; COLS * ROWS];
        for y in -56..=420 {
            let limit = (half(y as f32 * 0.5) * 2.).floor() as i32;
            open[cell(-limit, y)..=cell(limit, y)].fill(true);
        }
        for (p, r) in crate::land::blocking_bounds() {
            let lo = ((p - r) * 2.).floor().as_ivec2();
            let hi = ((p + r) * 2.).ceil().as_ivec2();
            for y in lo.y.max(-56)..=hi.y.min(420) {
                for x in lo.x.max(-128)..=hi.x.min(128) {
                    open[cell(x, y)] = false;
                }
            }
        }
        let mut visited = vec![false; open.len()];
        let mut queue = std::collections::VecDeque::from([(0, 0)]);
        visited[cell(0, 0)] = true;
        while let Some((x, y)) = queue.pop_front() {
            for (i, j) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if !(-128..=128).contains(&i) || !(-56..=420).contains(&j) { continue; }
                let k = cell(i, j);
                if open[k] && !visited[k] {
                    visited[k] = true;
                    queue.push_back((i, j));
                }
            }
        }
        visited
    })
}

// The icon sits above its anchor. Keep the icon and boots clear, and
// require an approach from spawn within the actual pickup distance.
fn reachable(p: Vec2) -> bool {
    let clear = |q| ground(q) == q && crate::land::clear_rocks(q) == q;
    if !clear(p) || !clear(p + Vec2::Y * 0.43) { return false; }
    let base = (p * 2.).round().as_ivec2();
    let visited = routes();
    (-1..=1).any(|dx| (-1..=1).any(|dy| {
        let (x, y) = (base.x + dx, base.y + dy);
        if !(-128..=128).contains(&x) || !(-56..=420).contains(&y) || !visited[cell(x, y)] {
            return false;
        }
        let q = vec2(x as f32, y as f32) * 0.5;
        q.distance_squared(p) < TOUCH * TOUCH && (1..4).all(|i| clear(q.lerp(p, i as f32 * 0.25)))
    }))
}

pub(super) fn safe_site(wish: Vec2) -> Vec2 {
    if reachable(wish) { return wish; }
    let start = ground(wish);
    (0..512).map(|n| start + Vec2::from_angle(n as f32 * 2.399_963) * 0.35 * (n as f32).sqrt())
        .find(|&p| reachable(p))
        .unwrap_or_else(|| {
            // For an isolated pocket, search outward to the nearest routed
            // cell. Keep the fallback on this side of the map if possible.
            routes().iter().enumerate().filter(|(_, ok)| **ok)
                .map(|(k, _)| vec2((k % COLS) as f32 - 128., (k / COLS) as f32 - 56.) * 0.5)
                .filter(|&p| reachable(p))
                .min_by(|a, b| a.distance_squared(start).total_cmp(&b.distance_squared(start)))
                .expect("the valley spawn must be reachable")
        })
}

impl Game {
    /// Both arrows follow the same remaining drop counted by "Loot left".
    /// Exploration finds are optional and do not delay victory.
    pub fn next_drop(&self) -> Option<&Loot> {
        if !self.cleared() || self.hp <= 0. {
            return None;
        }
        self.loot.iter()
            .filter(|p| !p.is_find() && p.shown(self.t))
            .min_by(|a, b| {
                a.pos.distance_squared(self.pos).total_cmp(&b.pos.distance_squared(self.pos))
                    .then(a.uid.cmp(&b.uid))
            })
    }

    pub(super) fn put(&mut self, kind: usize, count: u32, pos: Vec2, ready: f32, source: Source) {
        self.laid += 1;
        self.loot.push(Loot {
            uid: self.laid,
            pos: safe_site(pos),
            kind,
            count,
            ready,
            source,
        });
    }

    /// The free place nearest to `wish` that she can see, clear of the
    /// controls, and walk to from `body`.
    fn place(&self, body: Vec2, wish: Vec2) -> Vec2 {
        let clear = |p: Vec2| {
            let at = p - self.pos;
            !self.hidden_ground.hidden.iter().any(|&(a, b)| at.cmpgt(a).all() && at.cmplt(b).all())
        };
        let find = |tries: usize, seen: bool| {
            (0..tries)
                .map(|n| wish + Vec2::from_angle(n as f32 * 2.399_963) * 0.4 * (n as f32).sqrt())
                .find(|&p| {
                    (!seen || clear(p))
                        && self.loot.iter().all(|l| l.is_find() || l.pos.distance(p) >= APART)
                        && open(body, p)
                        && reachable(p)
                })
        };
        find(120, true).or_else(|| find(120, false)).unwrap_or_else(|| safe_site(body))
    }

    fn lay(&mut self, kind: usize, count: u32, body: Vec2, offset: Vec2, source: Source) {
        let pos = self.place(body, body + offset);
        self.put(kind, count, pos, self.t + FALL, source);
    }

    pub(super) fn drop_loot(&mut self, kind: usize, pos: Vec2, horde: bool) {
        let pos = ground(pos);
        if kind == 4 {
            // One in the middle and six around it, a stride apart.
            self.lay(0, 25, pos, Vec2::ZERO, Source::Guardian);
            for (i, k) in [1, 2, 3, 1, 2, 3].into_iter().enumerate() {
                let out = Vec2::from_angle(i as f32 * TAU / 6.) * 1.7;
                self.lay(k, 1, pos, out, Source::Guardian);
            }
        } else if kind == 3 {
            let mut extras = [2, 3, 0];
            extras.swap(0, (self.rng.next() % 3) as usize);
            extras.swap(1, 1 + (self.rng.next() % 2) as usize);
            self.lay(1, 1, pos, vec2(0., -0.95), Source::Guardian);
            for (x, k) in [-1.05, 1.05].into_iter().zip(extras) {
                let count = if k == 0 { 5 } else { 1 };
                self.lay(k, count, pos, vec2(x, 0.65), Source::Guardian);
            }
        } else {
            let roll = self.rng.unit();
            if roll < 0.07 {
                // Gems falling on a gem pile join it. A pile never moves.
                let pile = self.loot.iter_mut().find(|p| {
                    p.source == Source::Monster && p.kind == 0 && p.pos.distance(pos) < APART
                });
                if let Some(p) = pile {
                    p.count += 5;
                } else {
                    self.lay(0, 5, pos, Vec2::ZERO, Source::Monster);
                }
            } else if roll < 0.13 && !horde {
                // The rare three come from the camps: in the hordes there would be
                // so many of them that they were nothing special.
                let k = 1 + (self.rng.next() % 3) as usize;
                self.lay(k, 1, pos, Vec2::ZERO, Source::Monster);
            }
            return;
        }
        // The last guardian's drops lie on the ground like any others: the
        // run stays open so the player can walk over and pick them up.
        self.bosses -= 1;
    }

    /// Take what she touched on this step, along the whole way she moved.
    pub(super) fn collect(&mut self) {
        let (from, to, now) = (self.trod, self.pos, self.t);
        self.loot.retain(|p| {
            let gap = gap(from, to, p.pos);
            if now < p.ready + REVEAL || gap > TOUCH {
                return true;
            }
            self.bag[p.kind] += p.count;
            if now - self.pickup_at > 1.6 {
                self.pickup = [0; 4];
            }
            self.pickup_at = now;
            self.pickup[p.kind] += p.count;
            self.fx.push(Fx::new(9, p.pos, p.pos, 0.48, 0.85));
            self.taken.push(Taken {
                uid: p.uid,
                kind: p.kind,
                count: p.count,
                at: p.pos,
                gap,
            });
            false
        });
        // A cleared run ends by itself once the last drop has been picked up
        // and its pickup has been seen. No clock ever ends it before that.
        if self.cleared() && self.drops_left() == 0 && self.t - self.pickup_at >= FAREWELL {
            self.result = 1;
        }
    }
}

#[cfg(test)]
#[path = "pickup_tests.rs"]
mod tests;
