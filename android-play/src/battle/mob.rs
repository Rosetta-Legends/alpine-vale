//! What makes a horde a mob and not a parade: it stands in clumps of a few,
//! shoulder to shoulder, with open ground between them. Every few seconds, each
//! in its own time, a clump picks another place and walks there: it presses in,
//! falls back, circles her or comes round into view. Small camps are too few
//! for this and stay as they are.
use super::{gait::EASE, roster::BODIES};
use super::*;

/// The living and awake: number, place and clump (0 for none).
pub(super) type Crowd = [(usize, Vec2, u16)];

/// A camp of more than this many is a mob.
const MANY: usize = 9;
/// Open ground between two clumps, in metres.
const OPEN: f32 = 1.95;
/// Room round one that strikes or is about to, and between two clumps.
const FIGHTS: f32 = 1.3;
const APART: f32 = 1.25;
/// A member sets off once its place is this far away.
const LOOSE: f32 = 0.6;
/// Seconds one stands before it takes a step aside.
const REST_MIN: f32 = 1.2;
const REST_MAX: f32 = 2.4;
/// The same for a fighter of a small camp.
const ALONE: f32 = 2.4;
/// Seconds a clump keeps its place at least.
const CLUMP_REST: f32 = 2.5;
/// Seconds without coming nearer until one settles where it is.
const STUCK: f32 = 1.2;

/// A few that stand together. Places are seen from her.
pub(super) struct Clump {
    at: Vec2,
    /// How far the outermost stands from the middle, and which way round.
    wide: f32,
    turned: f32,
    /// How many of it live.
    count: usize,
    /// When it moves next, and how often it has.
    next: f32,
    moves: u32,
}

/// A steady random number for `who` and its `n`th choice.
pub(super) fn pick(who: usize, n: u32) -> f32 {
    Rng(((who as u64) << 32) ^ u64::from(n) ^ 0x5354_4550).unit()
}

/// How far apart the middles of two lesser enemies stay, in metres. In a mob it
/// is never more than the room one needs to step or to strike, or every step
/// would shove the others and set them walking too.
pub(super) fn gap(a: &Enemy, b: &Enemy) -> f32 {
    if a.clump == 0 && b.clump == 0 {
        1.5
    } else if a.turn > 0. || b.turn > 0. || a.striking() || b.striking() {
        FIGHTS
    } else if a.clump != b.clump {
        APART
    } else {
        1.16
    }
}

/// Place `i` of `n` in a clump, uneven on purpose: from shoulder to shoulder
/// to a good step apart.
fn place(clump: usize, i: usize, n: usize, turned: f32) -> Vec2 {
    let far = match n {
        1 => return Vec2::ZERO,
        2 => 0.63,
        3 => 0.74,
        4 => 0.9,
        _ => 1.1,
    };
    let own = pick(clump * 16 + i, 20);
    Vec2::from_angle(turned + TAU * (i as f32 + 0.16 * own) / n as f32) * (far * (1. + 0.2 * pick(clump, 21)) + 0.35 * own * own)
}

impl Enemy {
    /// The pace of its walk, never above the speed of its kind.
    pub(super) fn stroll(&self) -> f32 {
        BODIES[self.body].pace.min(FOES[self.role].speed)
    }

    /// Its own walking speed, beside that of its kind.
    pub(super) fn brisk(&self) -> f32 {
        if self.clump == 0 { 1. } else { 0.84 + 0.3 * pick(self.id, 5) }
    }

    /// How long it has stood on one spot, blows and all. Being pushed a little
    /// is not a step.
    pub(super) fn count_standing(&mut self, dt: f32) {
        if self.pace < 0.2 {
            self.stood_at = self.pos;
        } else if self.pos.distance(self.stood_at) > 0.3 {
            self.idle = 0.;
        }
        self.idle += dt;
    }

    /// Nobody waits like a statue: one that has stood a while takes a whole
    /// step to a free spot beside it. True while it does.
    pub(super) fn restless(&mut self, hero: Vec2, taken: [&Crowd; 2], view: &view::View, tick: usize, dt: f32) -> bool {
        let stroll = self.stroll() * self.brisk();
        if self.aside > 0. {
            self.aside -= dt;
            let left = self.spot - self.pos;
            if left.length() > 0.05 && self.aside > 0. {
                self.go(self.aside_way, stroll.min(left.length() / EASE).max(0.25), dt);
                return true;
            }
            self.aside = 0.;
        }
        // The fighters of a small camp already step aside by themselves (footwork.rs).
        let rest = if self.clump == 0 && self.fighter() {
            ALONE
        } else {
            REST_MIN + (REST_MAX - REST_MIN) * pick(self.id, self.steps)
        };
        if self.idle < rest || !self.shown_at(view, self.pos - hero, -0.1) {
            return false;
        }
        // Two never choose the same free spot at the same moment.
        if tick % 6 != self.id % 6 {
            return false;
        }
        let first = (8. * pick(self.id, self.steps + 500)) as usize;
        let near = self.pos.distance(hero).min(FOES[self.role].reach.min(3.) + 0.05);
        // A whole step if there is room, else a short one.
        for (far, room) in [(0.8, 1.3), (0.65, 1.16), (0.5, 1.1), (0.35, 1.)] {
            if far < 0.4 && self.idle < REST_MAX + 0.3 {
                break;
            }
            for k in 0..8 {
                let way = Vec2::from_angle(((first + k * 3) % 8) as f32 * TAU / 8.);
                let spot = self.pos + way * far;
                // Not straight back where it came from, or it would pace to and fro.
                if way.dot(self.aside_way) < -0.5 && self.steps > 0 && self.idle < REST_MAX + 0.4 {
                    continue;
                }
                let free = taken.iter().flat_map(|t| t.iter()).all(|c| c.0 == self.id || c.1.distance(spot) >= room);
                if free
                    && spot.distance(hero) >= near
                    && ground(spot).distance(spot) < 0.01
                    // In a corner beside the controls it may leave the picture for a moment.
                    && (self.idle > REST_MAX + 0.5 || self.shown_at(view, spot - hero, 0.))
                {
                    (self.spot, self.aside_way) = (spot, way);
                    self.aside = far / stroll + 0.5;
                    self.steps += 1;
                    (self.stay, self.going) = (true, false);
                    return true;
                }
            }
        }
        false
    }

    /// Walk to its place in the clump, `to` metres off, or wait there.
    pub(super) fn keep_with_clump(&mut self, to: Vec2, her: Vec2, crowd: &Crowd, now: f32, dt: f32) {
        let off = to.length();
        (self.advancing, self.shift) = (false, 0.);
        self.backing = to.dot(her) < -0.8 * off * her.length();
        // Nobody sets off on the same moment as the one beside it.
        if off > LOOSE && !(self.stay && self.seen) && !self.going && (!self.seen || now >= self.woke + 1.2 * pick(self.id, self.moods)) {
            (self.going, self.moods) = (true, self.moods + 1);
            (self.closest, self.closer) = (off, now);
        }
        if off < self.closest - 0.2 {
            (self.closest, self.closer) = (off, now);
        }
        // There, or as near as those in the way let it come: it settles.
        if self.going && (off < 0.06 || (self.seen && now > self.closer + STUCK)) {
            self.going = false;
            // One that could not get there stays until its clump moves on.
            self.stay = off > LOOSE;
        }
        if off <= LOOSE && !self.going {
            // The next start counts from here.
            self.woke = self.woke.max(now);
        }
        if !self.going {
            self.halt(dt);
            return;
        }
        let mut way = to / off;
        // She stands in the way: it goes round her, not up to her shield.
        let (ahead, beside) = (her.dot(way), her.dot(way.perp()));
        if ahead > 0. && ahead < off && beside.abs() < 2.9 && her.length() < 5. {
            let round = her.normalize_or(way).perp() * -beside.signum();
            let out = ((3.1 - her.length()) * 0.8).clamp(-0.8, 0.8);
            way = (round - her.normalize_or(way) * out).normalize_or(round);
        }
        let way = spacing::round(self.id, self.pos, way, crowd);
        let pace = if off > 2.2 { FOES[self.role].speed } else { (self.stroll() * 1.15).min(FOES[self.role].speed) };
        self.go(way, (pace * self.brisk()).min(off / EASE), dt);
    }
}

impl Game {
    /// A camp that has just woken sorts itself into clumps of neighbours.
    pub(super) fn form_clumps(&mut self) {
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            let camp = e.camp;
            let new = |e: &Enemy| e.camp == camp && e.hp > 0. && e.clump == 0 && e.fighter();
            if !self.alert[camp] || e.awake || !new(e) {
                continue;
            }
            if self.enemies.iter().filter(|o| o.camp == camp && o.hp > 0.).count() <= MANY {
                continue;
            }
            // One in five keeps to itself.
            let size = match pick(e.id, 12) {
                x if x < 0.2 => 1,
                x => 2 + ((x - 0.2) / 0.8 * 3.99) as usize,
            };
            let (at, id) = (e.pos, e.id);
            let name = self.clumps.len() as u16 + 1;
            for _ in 0..size {
                let next = self
                    .enemies
                    .iter_mut()
                    .filter(|o| new(o))
                    .min_by(|a, b| a.pos.distance_squared(at).total_cmp(&b.pos.distance_squared(at)));
                let Some(o) = next else { break };
                (o.clump, o.woke) = (name, self.t);
            }
            self.clumps.push(Clump {
                at: at - self.pos,
                wide: 0.,
                count: 1,
                turned: TAU * pick(id, 14),
                next: self.t,
                moves: 0,
            });
        }
    }

    /// Every clump whose time has come picks another place, and every member
    /// learns where its own place now is.
    pub(super) fn lead_clumps(&mut self) {
        for c in 0..self.clumps.len() {
            let name = c as u16 + 1;
            let hero = self.pos;
            let mine = |e: &&mut Enemy| e.clump == name && e.hp > 0. && e.awake;
            let n = self.enemies.iter_mut().filter(mine).count();
            if n < self.clumps[c].count && self.clumps[c].wide >= 0. {
                // Some fell and there is room: those behind come in, one clump after another.
                let t = self.t;
                for (o, x) in self.clumps.iter_mut().enumerate() {
                    x.next = x.next.min(t + 0.15 + 0.7 * pick(o * 4096 + x.moves as usize, 3));
                }
            }
            if n == 0 {
                self.clumps[c].wide = -1.;
                continue;
            }
            (self.clumps[c].wide, self.clumps[c].count) = (place(c, 0, n, 0.).length(), n);
            let moves = self.t >= self.clumps[c].next;
            if moves {
                self.move_clump(c);
            }
            let clump = &self.clumps[c];
            for (i, e) in self.enemies.iter_mut().filter(mine).enumerate() {
                if moves {
                    (e.stay, e.woke) = (false, self.t);
                }
                e.slot = Some(ground(hero + clump.at + place(c, i, n, clump.turned)) - e.pos);
            }
        }
    }

    fn move_clump(&mut self, c: usize) {
        let me = &self.clumps[c];
        let luck = |n: u32| pick(c * 4096 + me.moves as usize, n);
        // Where it would like to be: close in, further back, or in between.
        // A few start late, from further out.
        let late = me.moves < 2 && pick(c, 9) < 0.2;
        let near = FOES[0].reach + 0.25 + me.wide;
        // The fewer are left, the closer they come.
        let left = self.clumps.iter().filter(|x| x.wide >= 0.).count() as f32;
        let far = [0., 1.5, 0.6][me.moves as usize % 3] + 0.8 * luck(1);
        // The more there are, the closer the clumps must stand.
        let open = OPEN * if left < 9. { 1.4 } else { 1. };
        let want = near + if late && left > 5. { 3.2 } else { far * (left / 6.).min(1.) };
        let circles = if pick(c, 4) < 0.35 { if pick(c, 11) < 0.5 { 1. } else { -1. } } else { 0. };
        let mut best = (f32::NEG_INFINITY, me.at, false);
        for k in 0..40u32 {
            let swing = (luck(100 + k) - 0.5) * 2.;
            let out = me.at.normalize_or(Vec2::Y);
            // Most looks go round the near side, a few all the way about.
            let way = Vec2::from_angle(swing * if k < 28 { 0.9 } else { 1.7 }).rotate(out);
            let at = ground(self.pos + way * (near + 5.5 * luck(200 + k).powf(1.4))) - self.pos;
            let mut score = -0.8 * (at.length() - want).abs() - 0.3 * at.distance(me.at);
            for (o, other) in self.clumps.iter().enumerate().filter(|(o, x)| *o != c && x.wide >= 0.) {
                let lack = me.wide + other.wide + open * (0.7 + 0.6 * pick(o + c, 15)) - at.distance(other.at);
                score -= 3. * lack.max(0.);
            }
            // What counts is how many of them the player would see there.
            let shown = (0..me.count).filter(|&i| {
                let spot = at + place(c, i, me.count, me.turned);
                self.hidden_ground.shows(spot, 0.45, 1.6, 0.05)
            }).count();
            score -= 9. * (1. - shown as f32 / me.count as f32);
            score += circles * swing.signum() * 0.7;
            // It does move: standing on is no choice.
            if at.distance(me.at) < 1. {
                score -= 2.;
            }
            if score > best.0 {
                best = (score, at, shown * 2 > me.count);
            }
        }
        // Out of sight it does not wait long.
        let rest = if best.2 { CLUMP_REST + 3. * luck(2) } else { 0.5 + 0.8 * luck(2) };
        let me = &mut self.clumps[c];
        // A walk takes longer the further it is.
        me.next = self.t + rest + 0.4 * best.1.distance(me.at);
        me.at = best.1;
        me.moves += 1;
    }
}
