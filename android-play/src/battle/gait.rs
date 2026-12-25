//! Every enemy walks on its own feet. Movement decides where a body goes;
//! this decides, from how far it truly went, which picture it shows: a step
//! for every stretch of ground, and never a slide in a standing or a striking
//! pose.
use super::roster::BODIES;
use super::*;

/// Seconds to get up to speed, and to come to a halt.
pub(super) const EASE: f32 = 0.15;
/// A body may drift this far before it takes a step, in metres.
pub(super) const DRIFT: f32 = 0.03;
/// Cycles a second while the feet come together after the last step.
const GATHER: f32 = 2.;
/// It has stopped once it has hardly moved for this long.
const HALT: f32 = 0.05;

fn apart(a: f32, b: f32) -> f32 {
    (b - a + 0.5).rem_euclid(1.) - 0.5
}

/// The nearest of the eight headings its pictures are drawn for. Walking
/// between two of them would drag the feet sideways.
fn drawn(way: Vec2) -> Vec2 {
    let eighth = TAU / 8.;
    Vec2::from_angle((way.to_angle() / eighth).round() * eighth)
}

impl Enemy {
    /// Walk along `way`, easing toward `want` metres a second.
    pub(super) fn go(&mut self, way: Vec2, want: f32, dt: f32) {
        let ease = FOES[self.role].speed.max(want) / EASE * dt;
        self.pace += (want - self.pace).clamp(-ease, ease);
        let way = if self.detour > 0. && want > 0. {
            // Held up by others: it walks off to one hand for a moment.
            self.detour -= dt;
            Vec2::from_angle(self.veer * 1.9).rotate(way)
        } else {
            way
        };
        // It keeps to one heading until that is well off, then turns once.
        if self.pace <= 0.1 || way.dot(self.way) < 0.85 {
            self.way = drawn(way);
        }
        if self.pace > 0. {
            self.stride(self.way, self.pace * dt);
        }
    }

    /// Ease to a halt on the way it was going.
    pub(super) fn halt(&mut self, dt: f32) {
        self.go(self.way, 0., dt);
    }

    /// Show what the body did in this step. True when it was pushed so far
    /// that it had to give up the blow it was winding up.
    pub(super) fn show_gait(&mut self, hero: Vec2, dt: f32) -> bool {
        if self.step.on() {
            return false; // bosses.rs moves it and picks its pictures
        }
        let shift = self.pos - self.was;
        let moved = shift.length();
        if self.frozen > 0. {
            (self.pace, self.slid) = (0., 0.);
            return false;
        }
        let mut gave_up = false;
        if self.striking() && self.phase < 1. {
            self.pace = 0.;
            self.slid += moved;
            if self.slid <= DRIFT {
                return false;
            }
            gave_up = self.windup > 0.;
            if gave_up {
                self.recovery = self.recovery.min(0.6);
            }
            self.windup = 0.;
        }
        let look = if self.awake {
            (hero - self.pos).try_normalize().unwrap_or(self.dir)
        } else if moved > 0.002 {
            shift / moved
        } else if self.act == 1 {
            self.dir
        } else {
            -Vec2::Y
        };
        let turn = (dt * 12.).min(1.);
        let gait = &BODIES[self.body];
        if self.act != 1 {
            self.slid += moved;
            if self.slid <= DRIFT {
                self.slid = (self.slid - 0.01 * dt).max(0.);
                if self.act != 0 {
                    (self.act, self.phase) = (0, 0.);
                }
                self.dir = self.dir.lerp(look, turn).normalize_or(look);
                self.phase = (self.phase + dt / 2.5).fract();
                return gave_up;
            }
            // It sets off on either foot, from the pose nearest to standing.
            (self.act, self.phase) = (1, gait.stands[self.id % 2]);
        }
        self.slid = 0.;
        self.jam += dt;
        if self.pos.distance(self.mark) > 0.3 || self.pace < 0.8 {
            (self.mark, self.jam) = (self.pos, 0.);
        }
        if self.jam > 0.5 {
            (self.mark, self.jam) = (self.pos, 0.);
            if self.backing {
                // Walking back out into others: it stays where it is.
                self.moods += 1;
            } else {
                (self.detour, self.veer) = (0.8, -self.veer);
            }
        }
        if moved > 0.0015 {
            self.still = 0.;
            let way = shift / moved;
            // Only straight back does it step backwards, still facing her.
            let back = way.dot(look) < if self.back { -0.5 } else { -0.8 };
            self.back = back;
            let face = if back { -way } else { way };
            self.dir = self.dir.lerp(face, turn).normalize_or(face);
            let way = if back { -1. } else { 1. };
            self.phase = (self.phase + way * moved / gait.stride).rem_euclid(1.);
            return gave_up;
        }
        self.still += dt;
        self.dir = self.dir.lerp(look, turn).normalize_or(look);
        if self.still >= HALT {
            // The feet come together before it stands.
            let [a, b] = gait.stands.map(|s| apart(self.phase, s));
            let left = if a.abs() < b.abs() { a } else { b };
            let step = GATHER * dt;
            self.phase = (self.phase + left.clamp(-step, step)).rem_euclid(1.);
            if left.abs() <= step {
                (self.act, self.phase, self.still) = (0, 0., 0.);
            }
        }
        gave_up
    }
}

impl Game {
    /// After everything has moved: one picture for each body.
    pub(super) fn show_gaits(&mut self, dt: f32) {
        let hero = self.pos;
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0.) {
            if e.show_gait(hero, dt) {
                let id = e.id;
                // The blow never comes, so its warning goes too.
                self.fx.retain(
                    |f| {
                        !matches!(f.contact, Contact::Warning { owner, .. } if owner == id)
                            && !Enemy::casting_of(f, id)
                    },
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "gait_tests.rs"]
mod tests;
