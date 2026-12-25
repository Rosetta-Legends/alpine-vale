//! What the lesser enemies cast. Each kind throws one spell of the owner's
//! Library (sheets in `assets/foe-spells`, drawn by sparks/foe_magic.rs): a
//! wind-up in its hand, a flight she can walk or roll out of, and one contact,
//! on her ward's shell or on her body. Nothing here marks the ground.
use super::*;
use roster::{BODIES, FOES};

/// Effect kinds: a wind-up, a spell in flight, and its end.
pub const CHARGE: usize = 20;
pub const FLIGHT: usize = 21;
pub const IMPACT: usize = 22;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Magic {
    /// No spell: the blow bosses.rs lays, for guardians and the plain grunt.
    Blow,
    Gloamfang,
    VioletWake,
    SolsticeKnot,
    StarlingBrood,
    Coalflower,
    Sunspindle,
    GaleShear,
    CopperSquall,
    SilkTempest,
}

use Magic::*;
/// Every spell, in the order of the sheets.
pub const SPELLS: [Magic; 9] = [
    Gloamfang, VioletWake, SolsticeKnot, StarlingBrood, Coalflower, Sunspindle, GaleShear,
    CopperSquall, SilkTempest,
];
/// Where a spell meets her: the ward's shell, or her body.
const SHELL: f32 = 1.12;
const SKIN: f32 = 0.30;
/// How many of the lesser enemies may wind up a spell at one time.
pub(super) const AT_ONCE: usize = 2;
/// How long an impact is drawn.
pub const BURST: f32 = 0.85;

impl Magic {
    /// The spell an effect of kinds 20 to 22 belongs to: its sheet's number.
    pub fn sheet(f: &Fx) -> usize {
        (f.circled as usize).min(SPELLS.len() - 1)
    }

    fn of(f: &Fx) -> Magic {
        SPELLS[Self::sheet(f)]
    }

    fn index(self) -> usize {
        SPELLS.iter().position(|&m| m == self).unwrap_or(0)
    }

    /// Metres a second in flight, and how far it carries.
    fn flight(self) -> (f32, f32) {
        match self {
            Gloamfang => (8., 12.),
            VioletWake => (6.2, 12.),
            SolsticeKnot => (7.5, 11.),
            StarlingBrood => (9.5, 12.),
            Coalflower => (7., 9.),
            Sunspindle => (8.5, 7.5),
            GaleShear => (9., 7.),
            CopperSquall => (7.5, 7.),
            _ => (9., 8.),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Spell {
    pub owner: usize,
    pub damage: f32,
}

const HANDS: &[u8] = include_bytes!("../../assets/actors/Foe Hands.bin");
const POSES: usize = 11;

/// Both hands of a body on the picture plane, in metres from its feet, at one
/// moment of its attack. A beast gives its jaws twice.
pub fn hands(body: usize, phase: f32, dir: Vec2) -> [Vec2; 2] {
    // The table leaves out the mage and the two guardians.
    let row = if body < 3 { body.max(1) - 1 } else { body.max(5) - 3 };
    let pose = (phase.clamp(0., 1.) * (POSES - 1) as f32).round() as usize;
    let at = ((row * POSES + pose) * 8 + gesture::facing(dir)) * 16;
    let Some(b) = HANDS.get(at..at + 16) else {
        return [Vec2::new(0., -0.8); 2];
    };
    let v = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    [vec2(v(0), v(4)), vec2(v(8), v(12))].map(|p| p * BODIES[body].tall)
}

impl Enemy {
    /// The sheet of the spell it is winding up, the share of the wind-up that
    /// has passed, and where the casting hand is.
    pub fn charging(&self) -> Option<(usize, f32, Vec2)> {
        (self.casts() && self.windup > 0. && self.awake && self.hp > 0. && self.frozen <= 0.)
            .then(|| (FOES[self.role].magic.index(), self.phase * 2., self.palm(self.phase)))
    }

    pub(super) fn casting_of(f: &Fx, id: usize) -> bool {
        matches!(f.contact, Contact::Foe(s) if f.kind == CHARGE && s.owner == id)
    }

    fn palm(&self, phase: f32) -> Vec2 {
        // The hand further along the throw is the one that casts.
        let ahead = crate::project(self.dir);
        let [l, r] = hands(self.body, phase, self.dir);
        let [a, b] = hands(self.body, 0.5, self.dir);
        if a.dot(ahead) > b.dot(ahead) { l } else { r }
    }

    /// Whether it casts one of these instead of laying a blow.
    pub(super) fn casts(&self) -> bool {
        FOES[self.role].magic != Blow
    }

    /// A caster she has come too near to walks backwards, facing her.
    pub(super) fn retreats(&self, dist: f32) -> bool {
        // It never backs out of the picture.
        self.awake && dist < FOES[self.role].keep.min(self.room - 0.2)
    }

    pub(super) fn winding(&self) -> bool {
        self.casts() && self.hp > 0. && self.awake && self.windup > 0. && self.frozen <= 0.
    }
}

/// Start the wind-up: its clip and its effect share one clock, like a
/// guardian's blow and its warning.
pub(super) fn begin(e: &mut Enemy, hero: Vec2, dt: f32, fx: &mut Vec<Fx>) {
    let f = FOES[e.role];
    e.dir = (hero - e.pos).try_normalize().unwrap_or(e.dir);
    e.act = 3;
    e.warn = f.warn;
    e.swing = dt;
    e.windup = (e.warn - dt).max(0.);
    e.phase = 0.5 - 0.5 * e.windup / e.warn;
    // Neighbours fall out of step, so a camp never fires as one.
    let turn = (e.id as f32 * 0.618_034 + e.attacks as f32 * 0.381_966).fract();
    e.recovery = f.warn + f.gap * (0.8 + 0.5 * turn);
    e.attacks += 1;
    let mut charge = Fx::new(CHARGE, e.pos, hero, f.warn, f.radius);
    charge.circled = f.magic.index() as f32;
    charge.contact = Contact::Foe(Spell { owner: e.id, damage: f.damage });
    fx.push(charge);
}

impl Game {
    /// Advance one enemy spell whose age has just moved on from `prev`.
    /// Returns whether it is still there.
    pub(super) fn foe_spell(&mut self, f: &mut Fx, prev: f32, spell: Spell) -> bool {
        if f.kind == CHARGE {
            // Ice, a kill or a camp that stands down ends the wind-up.
            if !self.target(Some(spell.owner)).is_some_and(|e| e.awake && e.frozen <= 0.) {
                return false;
            }
            if f.age >= f.life {
                self.let_go(f, spell);
                return false;
            }
            return true;
        }
        // The valley is won: nothing still in the air may hurt her.
        if self.bosses == 0 {
            return false;
        }
        let magic = Magic::of(f);
        if magic == Coalflower {
            // A lob: it lands where she stood and bursts there.
            if f.age < f.life {
                return true;
            }
            let near = self.pos.distance(f.to) <= f.radius;
            self.foe_ends(f, f.to, near, spell.damage);
            return false;
        }
        if magic == VioletWake {
            self.lean(f, prev);
        }
        let a = f.from.lerp(f.to, prev / f.life);
        let b = f.from.lerp(f.to, (f.age / f.life).min(1.));
        let step = b - a;
        let u = ((self.pos - a).dot(step) / step.length_squared().max(1e-8)).clamp(0., 1.);
        let body = if self.shield > 0. { SHELL } else { SKIN };
        // A roll passes through every spell.
        if self.pos.distance(a + step * u) <= f.radius + body && !self.rolling_clear() {
            let back = (a - self.pos).try_normalize().unwrap_or(-step.normalize_or_zero());
            self.foe_ends(f, self.pos + back * body, true, spell.damage);
            return false;
        }
        if f.age >= f.life {
            self.foe_ends(f, b, false, 0.);
            return false;
        }
        true
    }

    // The Hexer's spell leans after her, but too slowly to follow a side step.
    fn lean(&self, f: &mut Fx, prev: f32) {
        let gone = prev / f.life;
        let at = f.from.lerp(f.to, gone);
        let left = f.to - at;
        let want = (self.pos - at).normalize_or_zero();
        let now = left.normalize_or_zero();
        if now.dot(want) > 0.2 && gone < 0.95 {
            let turn = now.perp_dot(want).clamp(-1., 1.) * 0.55 * (f.age - prev);
            f.to = at + Vec2::from_angle(turn).rotate(left);
            // Keep the path straight through where it is now.
            f.from = (at - f.to * gone) / (1. - gone);
        }
    }

    fn rolling_clear(&self) -> bool {
        self.act == 4 && self.phase * ROLL_TIME <= 0.35
    }

    /// The wind-up is over: the spell leaves the hand.
    fn let_go(&mut self, charge: &Fx, spell: Spell) {
        let magic = Magic::of(charge);
        let Some(e) = self.target(Some(spell.owner)) else {
            return;
        };
        let (from, dir, palm) = (e.pos, e.dir, e.palm(0.5));
        let (speed, reach) = magic.flight();
        // From close by it goes where the body faced when the wind-up began, like
        // every other blow up close: whoever steps aside in time is not hit.
        let near = self.target(Some(spell.owner)).is_some_and(Enemy::fighter);
        let way = if near { dir } else { (self.pos - from).try_normalize().unwrap_or(dir) };
        let (to, life) = if magic == Coalflower {
            let d = self.pos.distance(from).min(reach);
            (from + way * d, (d / speed).max(0.6))
        } else {
            (from + way * reach, reach / speed)
        };
        let mut shot = Fx::new(FLIGHT, from, to, life, charge.radius);
        shot.circled = charge.circled;
        shot.palm = palm;
        shot.contact = Contact::Foe(spell);
        self.fx.push(shot);
    }

    /// One end for every spell: the burst, and the wound if it met her.
    fn foe_ends(&mut self, f: &Fx, at: Vec2, met: bool, damage: f32) {
        let mut burst = Fx::new(IMPACT, f.from, at, BURST, f.radius);
        burst.circled = f.circled;
        if met && !self.rolling_clear() && self.hp > 0. {
            if self.shield > 0. {
                // The ward ripples at the very point that was struck.
                let back = (f.from - self.pos).try_normalize().unwrap_or(Vec2::Y);
                burst.to = self.pos + back * SHELL;
                self.fx.push(Fx::new(8, f.from, self.pos + back * 0.4, 0.6, 1.2));
            } else {
                self.hp = (self.hp - damage).max(0.);
                self.hurt_at = self.t;
            }
        }
        self.fx.push(burst);
    }
}

#[cfg(test)]
#[path = "foe_magic_tests.rs"]
mod tests;
