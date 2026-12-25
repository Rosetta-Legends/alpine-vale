//! Room between bodies. Enemies keep clear of her and of her ward, spread
//! round her instead of stacking, and give way when she walks into them. Every
//! correction is a short glide at a bounded speed, never a jump.
use super::*;

/// How fast a lesser enemy gives way. Faster than her sprint, so she can
/// never be held in a ring.
const GIVE: f32 = 7.;
/// A guardian holds its ground: she slides off it, and it steps back a little.
const HOLD: f32 = 6.5;
/// One on its way into a stomp comes on as she runs at it: both speeds together.
const BEAR: f32 = 11.;
const BACK: f32 = 2.;
/// How fast two crowded enemies part.
const SHOVE: f32 = 8.;
/// How often per tick the crowd is looked over.
const PASSES: usize = 3;
/// How fast one gets out from under a guardian.
const BRISK: f32 = 5.;
/// Within this distance an enemy leans round another in its way.
const ROOM: f32 = 2.4;
/// One that stands and waits only follows once she is this much too far.
const SLACK: f32 = 0.3;

impl Enemy {
    /// The nearest its middle ever stays to hers, in metres.
    pub fn stand_off(&self) -> f32 {
        let hold = FOES[self.role].hold;
        // Where the picture is narrow a caster up close comes in a little.
        if self.fighter() { hold.min(2.4) } else { hold }
    }

    /// Half the width it keeps free among its own kind.
    fn girth(&self) -> f32 {
        match self.kind {
            4 => 1.25,
            3 => 0.95,
            _ => 0.75_f32.max(self.footprint() + 0.25),
        }
    }

    /// Whether it walks on: toward her while awake, or home.
    pub(super) fn follows(&self, dist: f32, dir: Vec2, hero: Vec2) -> bool {
        if self.awake {
            let near = FOES[self.role].reach;
            let set_off = self.act == 1 || self.recovery <= 0.;
            return dist > if set_off { near } else { near + SLACK };
        }
        // On the way home it waits rather than walk through her.
        let v = hero - self.pos;
        dist > 0.001 && (v.length() > self.stand_off() + 0.1 || v.dot(dir) <= 0.)
    }
}

/// `dir`, leaned round whichever of the crowd is in the way.
pub(super) fn round(id: usize, at: Vec2, dir: Vec2, crowd: &mob::Crowd) -> Vec2 {
    let across = dir.perp();
    let mut lean = 0.;
    for &(other, p, _) in crowd.iter().filter(|c| c.0 != id) {
        let v = p - at;
        let d = v.length();
        if d < ROOM && v.dot(dir) > -0.3 {
            let beside = v.dot(across);
            let side = if beside.abs() > 0.05 {
                -beside.signum()
            } else if id < other {
                1.
            } else {
                -1.
            };
            lean += side * (1. - d / ROOM) * 2.;
        }
    }
    (dir + across * lean.clamp(-1.6, 1.6)).normalize_or(dir)
}

// Two on one spot part in a direction of their own.
fn away(v: Vec2, id: usize) -> Vec2 {
    v.try_normalize()
        .unwrap_or_else(|| Vec2::from_angle(id as f32 * 2.399_963))
}

// Move aside, round her and never toward her, once it is in the fight.
fn nudge(e: &mut Enemy, shift: Vec2, hero: Vec2) {
    let mut next = e.pos + shift;
    let floor = e.pos.distance(hero).min(e.stand_off().max(FOES[e.role].reach.min(3.)));
    if next.distance(hero) < floor {
        next = hero + away(next - hero, e.id) * floor;
    }
    e.pos = ground(next);
}

impl Game {
    pub(super) fn make_room(&mut self, dt: f32) {
        self.part_the_crowd(dt);
        self.clear_the_legs(dt);
        self.keep_off_guardians(dt);
        self.give_way(dt);
    }

    // A body between two others needs a few looks to find its place. However
    // many push it, it moves no faster than one push would.
    fn part_the_crowd(&mut self, dt: f32) {
        let old: Vec<_> = self.enemies.iter().map(|e| e.pos).collect();
        for _ in 0..PASSES {
            self.part_once(dt);
        }
        for (e, old) in self.enemies.iter_mut().zip(old) {
            let moved = e.pos - old;
            if moved.length() > SHOVE * dt {
                e.pos = ground(old + moved.clamp_length_max(SHOVE * dt));
            }
        }
    }

    // Ignore dormant camps. Resolve only the nearby crowd.
    fn part_once(&mut self, dt: f32) {
        let hero = self.pos;
        for i in 0..self.enemies.len() {
            let (prior, rest) = self.enemies.split_at_mut(i);
            let e = &mut rest[0];
            if !e.awake || e.hp <= 0. {
                continue;
            }
            for o in prior.iter_mut().filter(|o| o.awake && o.hp > 0.) {
                let v = e.pos - o.pos;
                if v.length_squared() > 6.3 {
                    continue;
                }
                let room = if e.kind < 3 && o.kind < 3 { mob::gap(e, o) + (e.girth() + o.girth() - 1.5) } else { e.girth() + o.girth() };
                let overlap = room - v.length();
                // Two that stand put up with a little; one that walks does not.
                let slack = if e.act == 1 || o.act == 1 { 0.01 } else { 0.03 };
                if overlap <= slack {
                    continue;
                }
                // Ice and one that strikes stand still, and a guardian does not
                // budge for its pack.
                let weight = |a: &Enemy, b: &Enemy| -> f32 {
                    if a.frozen > 0. || a.striking() || (a.kind >= 3 && b.kind < 3) {
                        0.
                    } else {
                        // The others make room for one that walks in to strike.
                        if a.turn > 0. { 0.2 } else { 1. }
                    }
                };
                let (a, b) = (weight(e, o), weight(o, e));
                let shift = away(v, e.id) * (overlap * dt / 0.035).min(SHOVE * dt) / (a + b).max(0.1);
                nudge(e, shift * a, hero);
                nudge(o, -shift * b, hero);
                // One that stands as near to her as it may cannot be pushed
                // nearer: the one further out makes room for both.
                let part = shift.normalize_or_zero();
                let rest = shift.length() * (a + b) - (e.pos - o.pos - v).dot(part);
                if rest > 0.001 {
                    let outer = e.pos.distance_squared(hero) > o.pos.distance_squared(hero);
                    if outer && a > 0. {
                        nudge(e, part * rest, hero);
                    } else if !outer && b > 0. {
                        nudge(o, -part * rest, hero);
                    }
                }
            }
        }
    }

    /// The guardians, and how far from each a lesser enemy keeps.
    pub(super) fn legs(&self) -> Vec<(Vec2, f32)> {
        self.enemies
            .iter()
            .filter(|e| e.hp > 0. && e.kind >= 3)
            .map(|e| (e.pos, if e.kind == 4 { 2.15 } else { 1.85 }))
            .collect()
    }

    // A stomping foot comes down over a metre from the body. No lesser enemy
    // stands under it: the guardian holds still, so they step aside.
    fn clear_the_legs(&mut self, dt: f32) {
        let hero = self.pos;
        let guardians = self.legs();
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0. && e.kind < 3) {
            for &(at, room) in &guardians {
                let v = e.pos - at;
                let lack = room - v.length();
                if lack > 0. {
                    nudge(e, away(v, e.id) * (lack * dt / 0.035).min(BRISK * dt), hero);
                }
            }
        }
    }

    fn keep_off_guardians(&mut self, dt: f32) {
        // A roll passes through. Whatever is left to clear is walked off after.
        if self.act == 4 {
            return;
        }
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0. && e.kind >= 3) {
            let v = e.pos - self.pos;
            let lack = e.stand_off() - v.length();
            if lack <= 0. {
                continue;
            }
            let out = away(v, e.id);
            let hold = if e.step.on() { BEAR } else { HOLD };
            self.pos = ground(self.pos - out * lack.min(hold * dt));
            let left = e.stand_off() - e.pos.distance(self.pos);
            if left > 0.001 && e.frozen <= 0. && !e.striking() {
                e.pos = ground(e.pos + out * left.min(BACK * dt));
            }
        }
    }

    fn give_way(&mut self, dt: f32) {
        let hero = self.pos;
        let travel = hero - self.trod;
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0. && e.kind < 3) {
            let v = e.pos - hero;
            let lack = e.stand_off() - v.length();
            if lack <= 0. {
                continue;
            }
            let out = away(v, e.id);
            // One in her path slides off to the side it is already on.
            let along = travel.dot(out).max(0.);
            let side = if travel.perp_dot(out) >= 0. { 1. } else { -1. };
            let from = e.pos + out.perp() * side * along * 0.8;
            let out = away(from - hero, e.id);
            let step = lack.min(GIVE * dt);
            // With a trunk behind it, it goes round.
            let mut best = (v.length() + 0.0005, e.pos);
            for turn in [0., 0.6, -0.6, 1.2, -1.2] {
                let next = ground(from + Vec2::from_angle(turn).rotate(out) * step);
                let d = next.distance(hero);
                if d > best.0 && next.distance(e.pos) < 2. * (step + along) {
                    best = (d, next);
                }
                if best.0 >= v.length() + step * 0.9 {
                    break;
                }
            }
            e.pos = best.1;
        }
    }
}

#[cfg(test)]
#[path = "spacing_tests.rs"]
mod tests;
