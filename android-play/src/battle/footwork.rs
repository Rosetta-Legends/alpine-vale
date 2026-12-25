//! How the lesser fighters move round her: they wait at uneven distances,
//! take a few steps aside, walk in by turns, strike with planted feet and walk
//! back out.
use super::{gait::EASE, mob::pick, roster::BODIES};
use super::*;

/// How many fighters may be stepping in or striking at once, and how many in
/// a horde.
const STRIKERS: usize = 2;
const HORDE_STRIKERS: usize = 4;
/// How many of those that shoot may be winding up at once, whatever the crowd.
pub(super) const SHOOTERS: usize = 3;
/// One that cannot reach her within this time gives its turn to another.
const TURN: f32 = 2.6;

/// Whether another stands close in front of one at `at` facing `dir`.
fn behind(id: usize, at: Vec2, dir: Vec2, crowd: &mob::Crowd) -> bool {
    crowd.iter().any(|&(other, p, _)| {
        let v = p - at;
        other != id && v.length() < 1.75 && v.dot(dir) > 0.75 * v.length()
    })
}

impl Enemy {
    /// A lesser enemy that fights at arm's length.
    pub(super) fn fighter(&self) -> bool {
        self.kind < 3 && FOES[self.role].reach < 4.
    }

    /// One of the pack that throws or casts from afar.
    pub(super) fn shooter(&self) -> bool {
        self.kind < 3 && !self.fighter()
    }

    // How near it comes for its blow: at arm's length by hand, and well
    // short of that with a spell. A caster may also strike from where it waits,
    // past another's shoulder, so none is shut out of the fight.
    fn strikes_from(&self) -> f32 {
        let f = FOES[self.role];
        if self.casts() { f.reach - 0.2 } else { f.hold + 0.05 }
    }

    /// Whether it may plant its feet and strike now: near enough, in its
    /// turn, clear of the others and not under a guardian (`legs`).
    pub(super) fn may_strike(
        &self,
        dist: f32,
        crowd: &mob::Crowd,
        legs: &[(Vec2, f32)],
    ) -> bool {
        let f = FOES[self.role];
        if !self.fighter() {
            return dist <= f.reach && (self.seen || self.kind >= 3);
        }
        self.seen
            && self.turn > 0.
            && dist <= if self.casts() { f.reach + 1.5 } else { self.strikes_from() + 0.17 }
            && legs.iter().all(|l| l.0.distance(self.pos) >= l.1 - 0.1)
            && crowd.iter().all(|c| c.0 == self.id || c.1.distance(self.pos) >= 1.25)
    }

    // Where it waits: its own distance, another one after every blow. In a
    // horde those further back stand in wider rings instead of pushing in.
    fn berth(&self, dist: f32, hero: Vec2, crowd: &mob::Crowd) -> f32 {
        let mut place = crowd.iter().filter(|c| c.1.distance(hero) < dist - 0.01).count() as f32;
        let mut ring = 0.;
        loop {
            let room = TAU * (FOES[self.role].reach + 0.7 + ring) / 1.9;
            if place < room {
                break;
            }
            place -= room;
            ring += 1.7;
        }
        FOES[self.role].reach + 0.3 + 1.2 * pick(self.id, self.attacks) + ring
    }

    /// One step along `dir`, round the edge of whatever stands in the way.
    pub(super) fn stride(&mut self, dir: Vec2, length: f32) -> f32 {
        let step = dir * length;
        let proposed = self.pos + step;
        let mut next = ground(proposed);
        // Keep moving around trunk edges when straight pursuit stalls.
        if next.distance_squared(self.pos) < step.length_squared() * 0.60 {
            let normal = (next - proposed).normalize_or_zero();
            let tangent = vec2(-normal.y, normal.x);
            let sign = if tangent.dot(dir) >= 0. { 1. } else { -1. };
            next = ground(self.pos + tangent * step.length() * sign);
        }
        let moved = next.distance(self.pos);
        self.pos = next;
        moved
    }

    /// A fighter between blows. `dir` points at her, `dist` metres away.
    pub(super) fn footwork(
        &mut self,
        dist: f32,
        dir: Vec2,
        dt: f32,
        crowd: &mob::Crowd,
        view: &view::View,
    ) {
        let f = FOES[self.role];
        let mine = self.turn > 0.;
        let goal = if mine { self.strikes_from() } else { self.berth(dist, self.pos + dir * dist, crowd) };
        if self.room <= 0. {
            // Not to be seen anywhere on this side of her: it comes round.
            (self.advancing, self.backing, self.shift) = (true, false, 0.);
            let way = spacing::round(self.id, self.pos, self.way_in(dist, dir), crowd);
            self.go(way, f.speed, dt);
            return;
        }
        // No further out than the player can see it.
        let goal = goal.min(self.room);
        // One that has stood long walks a little further out, or in, and later back.
        let goal = if mine || self.moods % 2 == 0 {
            goal
        } else if goal + 0.8 <= self.room {
            goal + 0.8
        } else {
            (goal - 0.8).max(f.reach + 0.1)
        };
        let off = dist - goal;
        let stroll = self.stroll();
        self.rest = (self.rest - dt).max(0.);
        if off > if self.advancing || mine || !self.seen { 0.05 } else { 0.6 } {
            (self.advancing, self.backing, self.shift) = (true, false, 0.);
            let way = spacing::round(self.id, self.pos, dir, crowd);
            // Behind another it goes round at a stroll. It never pushes.
            if behind(self.id, self.pos, dir, crowd) {
                self.go((way - dir * way.dot(dir)).normalize_or(dir.perp()), stroll, dt);
            } else {
                self.go(way, f.speed.min(off / EASE), dt);
            }
            return;
        }
        self.advancing = false;
        if off < if self.backing { -0.05 } else { -0.5 } {
            (self.backing, self.shift) = (true, 0.);
            let way = spacing::round(self.id, self.pos, -dir, crowd);
            self.go(way, stroll.min(-off / EASE), dt);
            return;
        }
        if std::mem::take(&mut self.backing) {
            self.rest = self.rest.max(1. + pick(self.id, self.choices + 3000));
        }
        // Now and then it takes a few whole steps to one side.
        let shut = |w: Vec2, far: f32| {
            crowd.iter().any(|&(id, p, _)| {
                let v = p - self.pos;
                let on = v.dot(w);
                id != self.id && on > 0. && on < far + 1.55 && (v - w * on).length() < 1.55
            })
        };
        if self.shift == 0. && self.rest <= 0. {
            self.choices += 1;
            let far = BODIES[self.body].stride * if pick(self.id, self.choices) < 0.5 { 1. } else { 1.5 };
            // It mostly goes on the way it went, so it circles and does not pace.
            let keep = if self.last_shift < 0. { -1. } else { 1. };
            let first = if pick(self.id, self.choices + 1000) < 0.85 { keep } else { -keep };
            let side = [first, -first].into_iter().find(|s| {
                let way = dir.perp() * *s;
                !shut(way, far) && self.shown_at(view, way * far - dir * dist, 0.)
            });
            self.shift = side.map_or(0., |s| s * far);
            self.last_shift = side.unwrap_or(-keep);
            self.rest = if side.is_some() { 1.5 + 2. * pick(self.id, self.choices + 2000) } else { 0.6 };
        }
        let way = dir.perp() * self.shift.signum();
        if self.shift != 0. && !shut(way, 0.) {
            let old = self.rest;
            self.go(way, stroll.min(self.shift.abs() / EASE).max(0.2), dt);
            self.stood = 0.;
            // The rest begins when the steps are done.
            self.rest = old + dt;
            let left = self.shift.abs() - self.pace * dt;
            self.shift = if left > 0. { left * self.shift.signum() } else { 0. };
            return;
        }
        self.shift = 0.;
        self.stood += dt;
        if self.stood > 3.5 {
            (self.stood, self.moods) = (0., self.moods + 1);
        }
        self.halt(dt);
    }
}

impl Game {
    /// Hand out turns: those who have waited longest, then those nearest.
    pub(super) fn take_turns(&mut self, crowd: &mob::Crowd, dt: f32) {
        let (mut busy, mut awake) = (0, 0);
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0. && e.awake && e.fighter()) {
            awake += 1;
            if e.turn > 0. && !e.striking() {
                e.turn -= dt;
                if e.turn <= 0. || e.frozen > 0. {
                    e.turn = 0.;
                    e.recovery = e.recovery.max(0.6);
                }
            }
            busy += usize::from(e.turn > 0. || e.windup > 0.);
        }
        let now = self.t;
        let limit = if awake > 9 { HORDE_STRIKERS } else { STRIKERS };
        let hero = self.pos;
        while busy < limit {
            let next = self
                .enemies
                .iter_mut()
                .filter(|e| {
                    e.hp > 0. && e.awake && e.seen && e.fighter() && e.turn <= 0. && e.windup <= 0.
                        && e.recovery <= 0.
                        && e.frozen <= 0.
                        && e.pos.distance(hero) < FOES[e.role].reach + 2.5
                        // One who casts may do so past another's shoulder.
                        && (e.casts() && e.pos.distance(hero) <= FOES[e.role].reach + 1.5
                            || !behind(e.id, e.pos, (hero - e.pos).normalize_or_zero(), crowd)
                            // One that has waited long pushes round to the front.
                            || (now - e.last_blow > 6. && e.pos.distance(hero) < FOES[e.role].reach + 1.))
                })
                .min_by(|a, b| {
                    let d = |e: &Enemy| e.pos.distance_squared(hero);
                    a.last_blow.total_cmp(&b.last_blow).then(d(a).total_cmp(&d(b)))
                });
            let Some(e) = next else {
                break;
            };
            e.turn = TURN;
            busy += 1;
        }
    }
}

#[cfg(test)]
#[path = "footwork_tests.rs"]
mod tests;
