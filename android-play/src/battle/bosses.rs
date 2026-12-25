//! Guardian attacks: which blow comes next, where its warnings fall, and what
//! happens on the tick it lands. Every blow is announced by ground warnings
//! (effect kind 7) that stay where they began, and a guardian plays a
//! different baked clip for each kind of blow.
use super::*;

/// The blows a guardian has. Lesser enemies only slam.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Attack {
    /// One mark on the mage.
    #[default]
    Slam,
    /// Three marks in a line across the mage.
    Row,
    /// The ground around the guardian itself: spikes erupt as its foot lands.
    Stomp,
    /// Five small marks thrown at and around the mage, landing in turn.
    Volley,
}

/// The order a guardian works through on its own.
const ORDER: [Attack; 4] = [Attack::Slam, Attack::Row, Attack::Stomp, Attack::Volley];
/// How far the stomp reaches around the guardian, and how long it warns.
pub const STOMP_RADIUS: f32 = 4.2;
pub const STOMP_WARN: f32 = 1.6;
/// A stomp lands with all of the guardian's damage, a mark with this share.
const MARK_SHARE: f32 = 0.7;
/// The marks of a volley are this much smaller and land this far apart.
const VOLLEY_SIZE: f32 = 0.55;
pub const VOLLEY_STEP: f32 = 0.16;
/// The stones leave the hand this long before the first of them lands.
pub const VOLLEY_FLIGHT: f32 = 0.42;
/// Whether guardians use all four blows, play a clip for each and their
/// landings burst as points. Until the stomp has been approved from stills
/// only film builds do: the phone game keeps the slam and row of 0.7 and
/// its landing burst.
pub const FOUR_BLOWS: bool = cfg!(feature = "film");

impl Attack {
    /// Every blow, in the order a guardian works through them on its own.
    #[cfg(any(test, feature = "film"))]
    pub const ALL: [Attack; 4] = ORDER;

    pub fn name(self) -> &'static str {
        match self {
            Attack::Slam => "slam",
            Attack::Row => "row",
            Attack::Stomp => "stomp",
            Attack::Volley => "volley",
        }
    }

    #[cfg(feature = "film")]
    pub fn named(name: &str) -> Option<Self> {
        ORDER.into_iter().find(|a| a.name() == name)
    }

    /// The blow a warning (kind 7) or its landing (kind 16) belongs to.
    pub fn of(f: &Fx) -> Self {
        ORDER[(f.palm.x as usize).min(ORDER.len() - 1)]
    }

    fn index(self) -> f32 {
        ORDER.iter().position(|&a| a == self).unwrap_or(0) as f32
    }

    // The baked clip a guardian plays: stomp, slam, throw or sweep.
    fn clip(self) -> usize {
        match self {
            Attack::Stomp => 2,
            Attack::Slam => 3,
            Attack::Volley => 4,
            Attack::Row => 6,
        }
    }
}

/// Something a film or a sound can key on, raised during the last step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// `boss_windup`, `warning_start`, `boss_impact`, `stomp_foot_down`,
    /// `eruption_start`, `ward_hit` or `ward_break`.
    pub name: &'static str,
    /// `slam`, `row`, `stomp` or `volley`.
    pub attack: &'static str,
    /// The enemy whose blow it is.
    pub id: usize,
    /// Middle of the blow or of one mark on the ground, and its radius.
    pub at: Vec2,
    pub radius: f32,
}

/// What a film has asked of the guardians. Always empty on a phone: only a
/// film build can fill it.
pub(super) struct Script {
    order: Vec<Attack>,
    forced: Option<(usize, Attack, Option<Vec2>)>,
    /// All four blows, or the slam and row of the phone game.
    four: bool,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            forced: None,
            four: FOUR_BLOWS,
        }
    }
}

impl Script {
    pub(super) fn four_blows(&self) -> bool {
        self.four
    }
}

impl Enemy {
    /// Whether it is in an attack clip, from the first warning to recovery.
    pub fn striking(&self) -> bool {
        self.hp > 0. && matches!(self.act, 2 | 3 | 4 | 6)
    }
}

/// What a guardian does next on its own clock. A film may give the order.
/// Left alone it stomps only when the mage stands inside the stomp's reach,
/// and slams instead when she does not.
pub(super) fn choose(e: &Enemy, script: &Script, dist: f32) -> Attack {
    if e.kind < 3 {
        return Attack::Slam;
    }
    if !script.order.is_empty() {
        return script.order[e.attacks as usize % script.order.len()];
    }
    if !script.four {
        // As in 0.7: a slam, then a row, and so on.
        return ORDER[e.attacks as usize % 2];
    }
    match ORDER[e.attacks as usize % ORDER.len()] {
        Attack::Stomp if dist > STOMP_RADIUS - 0.2 => Attack::Slam,
        attack => attack,
    }
}

/// Start `attack`: set the enemy's clip and clocks and lay its warnings.
/// `aim` moves a slam, row or volley off the mage, or a stomp off the guardian.
pub(super) fn begin(
    e: &mut Enemy,
    attack: Attack,
    aim: Option<Vec2>,
    clips: bool,
    hero: Vec2,
    dt: f32,
    fx: &mut Vec<Fx>,
    cues: &mut Vec<Cue>,
) {
    let f = FOES[e.role];
    let boss = e.kind >= 3;
    let (radius, warn, share) = match attack {
        Attack::Stomp => (STOMP_RADIUS, STOMP_WARN, 1.),
        Attack::Volley => (f.radius * VOLLEY_SIZE, f.warn, MARK_SHARE),
        _ => (f.radius, f.warn, MARK_SHARE),
    };
    let centre = aim.unwrap_or(if attack == Attack::Stomp { e.pos } else { hero });
    e.dir = (aim.unwrap_or(hero) - e.pos).try_normalize().unwrap_or(e.dir);
    e.act = if boss && clips { attack.clip() } else { 3 };
    // The clip's middle frame is the blow. A throw lets go that much earlier.
    let release = if attack == Attack::Volley { warn - VOLLEY_FLIGHT } else { 0. };
    e.warn = if release > 0. { release } else { warn };
    // The same clock as the warning, which advances once in contacts() on
    // this first tick: the middle frame and the blow then share one tick.
    e.swing = dt;
    e.windup = (e.warn - e.swing).max(0.);
    e.phase = 0.5 - 0.5 * e.windup / e.warn;
    e.recovery = warn + f.gap;
    e.attacks += 1;
    let across = vec2(-e.dir.y, e.dir.x);
    let count = match attack {
        Attack::Row => 3,
        Attack::Volley => 5,
        _ => 1,
    };
    for i in 0..count {
        // Each mark stays fixed once its warning begins.
        let (patch, wait) = match attack {
            Attack::Row => (centre + across * (i as f32 - 1.) * (2. * radius + 0.12), 0.),
            // The first lands on the mage, the rest spiral out around her.
            Attack::Volley if i > 0 => {
                let turn = i as f32 * 2.399_963 + e.attacks as f32;
                let out = radius * (0.5 + 1.55 * ((i as f32 + 0.5) / 5.).sqrt());
                (centre + vec2(turn.cos(), turn.sin()) * out, i as f32 * VOLLEY_STEP)
            }
            _ => (centre, 0.),
        };
        let mut warning = Fx::new(7, e.pos, patch, warn + wait, radius);
        // Which blow it is, and when its stone leaves the hand (0: none).
        warning.palm = vec2(attack.index(), release.max(0.));
        warning.contact = Contact::Warning {
            owner: e.id,
            damage: f.damage * share,
            attack,
        };
        fx.push(warning);
        if boss {
            cues.push(Cue {
                name: "warning_start",
                attack: attack.name(),
                id: e.id,
                at: patch,
                radius,
            });
        }
    }
    if boss {
        cues.push(Cue {
            name: "boss_windup",
            attack: attack.name(),
            id: e.id,
            at: centre,
            radius,
        });
    }
}

impl Game {
    /// Whether guardians use all four blows here, or the phone's slam and row.
    pub fn four_blows(&self) -> bool {
        self.script.four
    }

    /// Films and tests only: all four blows, or the phone's slam and row.
    #[cfg(any(test, feature = "film"))]
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn film_four_blows(&mut self, on: bool) {
        self.script.four = on;
    }

    /// A blow a film has ordered for this step: its guardian, the blow, where.
    pub(super) fn forced(&mut self) -> Option<(usize, Attack, Option<Vec2>)> {
        let (id, attack, aim) = self.script.forced?;
        let Some(e) = self.target(Some(id)) else {
            self.script.forced = None;
            return None;
        };
        if e.frozen > 0. {
            // It starts as soon as the guardian thaws.
            return None;
        }
        self.script.forced = None;
        // Its earlier warnings never land.
        self.fx
            .retain(|f| !matches!(f.contact, Contact::Warning { owner, .. } if owner == id));
        Some((id, attack, aim))
    }

    /// A warning has run out: its blow lands on this tick.
    pub(super) fn land(&mut self, f: &Fx, owner: usize, damage: f32, attack: Attack) {
        let boss = self.target(Some(owner)).is_some_and(|e| e.kind >= 3);
        let cue = |name| Cue {
            name,
            attack: attack.name(),
            id: owner,
            at: f.to,
            radius: f.radius,
        };
        // The ward's ripple and what bursts from the ground begin on this tick.
        self.fx.push(Fx::new(8, f.from, f.to, 0.6, f.radius));
        // With the phone's two blows the landing is the burst of 0.7 alone.
        let four = self.script.four;
        let life = if attack == Attack::Stomp { 1.3 } else { 0.8 };
        let rising = |to: Vec2, radius: f32| {
            let mut fx = Fx::new(16, f.from, to, life, radius);
            fx.palm = vec2(attack.index(), f32::from(u8::from(boss)));
            fx
        };
        if four {
            self.fx.push(rising(f.to, f.radius));
        }
        if boss {
            self.cues.push(cue("boss_impact"));
            if attack == Attack::Stomp {
                self.cues.push(cue("stomp_foot_down"));
            }
            if four {
                self.cues.push(cue("eruption_start"));
            }
        }
        let safe = self.act == 4 && self.phase * ROLL_TIME <= 0.35;
        let inside = self.pos.distance(f.to) <= f.radius;
        // A film can script one fatal guardian blow, of any kind.
        #[cfg(feature = "film")]
        let doom = inside && boss && std::mem::take(&mut self.doom);
        #[cfg(not(feature = "film"))]
        let doom = false;
        let hurt = doom || (!safe && self.shield <= 0. && inside);
        if four && attack == Attack::Stomp && hurt {
            // One crystal comes up right under whoever the stomp wounds. A
            // ward that holds keeps the ground under her whole.
            self.fx.push(rising(self.pos, 0.));
        }
        if inside && self.shield > 0. {
            self.cues
                .push(cue(if doom { "ward_break" } else { "ward_hit" }));
        }
        if doom {
            if self.shield > 0. {
                // The ward is seen to burst under the blow it cannot hold.
                self.fx.push(Fx::new(17, self.pos, self.pos, 0.7, f.radius));
            }
            self.shield = 0.;
            self.hp = 0.;
            self.hurt_at = self.t;
        } else if !safe && self.shield <= 0. && inside {
            self.hp = (self.hp - damage).max(0.);
            self.hurt_at = self.t;
        }
    }

    /// Film scripting only: the order of blows guardians use on their own
    /// clock, by name (`slam`, `row`, `stomp`, `volley`), cycled. Unknown
    /// names are left out. An empty order gives the game's own.
    #[cfg(feature = "film")]
    pub fn film_attacks(&mut self, order: &[&str]) {
        self.script.order = order.iter().filter_map(|name| Attack::named(name)).collect();
    }

    /// Film scripting only: the nearest awake guardian starts this blow on the
    /// next step, whatever its clock says, and carries on from there. `at`
    /// moves it off the mage (or, for a stomp, off the guardian). False when
    /// the name is unknown or no guardian is awake.
    #[cfg(feature = "film")]
    pub fn film_force_attack(&mut self, name: &str, at: Option<Vec2>) -> bool {
        let boss = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0. && e.kind >= 3 && e.awake)
            .min_by(|a, b| {
                a.pos
                    .distance_squared(self.pos)
                    .total_cmp(&b.pos.distance_squared(self.pos))
            })
            .map(|e| e.id);
        let forced = Attack::named(name).zip(boss).map(|(attack, id)| (id, attack, at));
        self.script.forced = forced.or(self.script.forced);
        forced.is_some()
    }
}

#[cfg(test)]
#[path = "bosses_tests.rs"]
mod tests;
