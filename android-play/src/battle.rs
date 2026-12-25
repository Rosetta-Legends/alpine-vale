//! Alpine Vale, fixed-step field combat. Coordinates are metres right and along the trail.
//! The renderer and damage checks consume the same projectile and warning clocks.
use macroquad::prelude::{vec2, Vec2};
use std::f32::consts::TAU;
#[path = "battle/assist.rs"]
mod assist;
#[path = "battle/bosses.rs"]
pub mod bosses;
#[cfg(test)]
#[path = "battle/cleared.rs"]
mod cleared;
#[path = "battle/embers.rs"]
mod embers;
#[cfg(feature = "film")]
#[path = "battle/filming.rs"]
mod filming;
#[cfg(feature = "film")]
pub use filming::rules;
#[path = "../../exploration.rs"]
mod exploration;
#[path = "battle/footwork.rs"]
mod footwork;
#[path = "battle/frost.rs"]
mod frost;
#[cfg(test)]
#[path = "battle/pack_tests.rs"]
mod pack_tests;
#[path = "battle/gait.rs"]
mod gait;
#[path = "battle/gesture.rs"]
pub mod gesture;
#[path = "battle/foe_magic.rs"]
pub mod foe_magic;
#[path = "battle/roster.rs"]
pub mod roster;
use roster::FOES;
#[path = "battle/hordes.rs"]
mod hordes;
#[path = "battle/mob.rs"]
mod mob;
#[path = "battle/pickup.rs"]
pub mod pickup;
#[path = "battle/shatter.rs"]
pub mod shatter;
#[path = "battle/spacing.rs"]
mod spacing;
#[path = "battle/view.rs"]
pub mod view;
#[path = "battle/stormcrawl.rs"]
pub mod stormcrawl;

const CAMPS: [(f32, f32); 14] = [
    (24., 0.),
    (65., 0.),
    (106., 0.),
    (147., 0.),
    (10., -34.),
    (53., -37.),
    (94., -32.),
    (138., -41.),
    (173., -33.),
    (14., 36.),
    (49., 32.),
    (89., 41.),
    (132., 33.),
    (169., 37.),
];
const FINAL: usize = CAMPS.len();
// Every camp has a slot: the game's own, the last guardian's, and room for
// the few a film may add (never used on a phone).
const CAMP_SLOTS: usize = FINAL + 5 + hordes::COUNT;
// Where a camp's enemies stand around its middle: along the trail, across it.
const SLOTS: [(f32, f32); 7] = [
    (-2., 0.),
    (-0.7, -2.1),
    (0.5, 2.3),
    (2., -3.5),
    (3., 3.1),
    (-1.3, 3.8),
    (0.9, -0.5),
];
pub const COOLDOWN: [f32; 6] = [3.2, 1.09, 6., 0.345, 2.29, 2.29];
const RELEASE: [f32; 6] = [0., 0.38, 0.38, 0.27, 0.38, 0.38];
pub const RANGE: [f32; 6] = [0., 5.5, 16., 13., 14., 16.];
const DEFENCE_BUFFER: f32 = 0.16;
const SHIELD_SECONDS: f32 = 30.;
const DAMAGE: [f32; 6] = [0., 68., 45., 59., 96., 88.];
const GUARDIAN_DAMAGE_TAKEN: f32 = 0.5;
const ROLL_TIME: f32 = 0.45;
pub const ROLL_CD: f32 = 1.2;
const DEATH_TIME: f32 = 1.05;
/// A cleared run ends this long after its last drop was picked up.
pub const FAREWELL: f32 = 1.5;

pub fn half(y: f32) -> f32 {
    const WIDTH: [f32; 13] = [
        27., 48., 59., 54., 63., 56., 61., 52., 64., 57., 54., 34., 16.,
    ];
    let u = ((y + 28.) / 20.).clamp(0., 12.);
    let i = (u as usize).min(WIDTH.len() - 2);
    let t = u - i as f32;
    WIDTH[i] + (WIDTH[i + 1] - WIDTH[i]) * t * t * (3. - 2. * t)
}

fn ground(p: Vec2) -> Vec2 {
    let p = crate::land::resolve(p);
    let y = p.y.clamp(-28., 210.);
    let w = half(y);
    vec2(p.x.clamp(-w, w), y)
}

// Same SplitMix64 streams and draw order as the desktop encounter generator.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16_777_216.
    }

    fn jitter(&mut self, range: f32) -> f32 {
        (self.unit() * 2. - 1.) * range
    }
}

fn guardians(seed: u64) -> [bool; FINAL] {
    let mut rng = Rng(seed ^ 0x5641_4c45_5041_434b);
    let mut plan = CAMPS.map(|_| rng.next() % 100 < 40);
    for n in plan.iter().filter(|&&v| v).count()..3 {
        let pick = (rng.next() % (FINAL - n) as u64) as usize;
        *plan.iter_mut().filter(|v| !**v).nth(pick).unwrap() = true;
    }
    plan
}

pub struct Enemy {
    pub pos: Vec2,
    pub dir: Vec2,
    pub hp: f32,
    pub max: f32,
    pub act: usize,
    pub phase: f32,
    pub kind: usize,
    /// Which sheet it is drawn with (roster.rs).
    pub body: usize,
    pub frozen: f32,
    pub shocked: f32,
    pub awake: bool,
    pub id: usize,
    home: Vec2,
    camp: usize,
    role: usize,
    recovery: f32,
    windup: f32,
    // Length of the wind-up now playing, and how much of it has passed.
    warn: f32,
    swing: f32,
    // Its steps (gait.rs): where it stood when this step began, its speed and
    // heading, how far it drifted off its feet, and how long it has stood.
    was: Vec2,
    way: Vec2,
    pace: f32,
    slid: f32,
    still: f32,
    back: bool,
    // Making room for her, its steps aside still to take (which way by sign),
    // the rest until the next, and how many it has chosen.
    backing: bool,
    shift: f32,
    rest: f32,
    choices: u32,
    // Whether its whole body shows, how far out it would (view.rs), and which
    // way round it goes to come into view.
    seen: bool,
    room: f32,
    side: f32,
    // Its clump in a horde (mob.rs), and when it woke.
    clump: u16,
    woke: f32,
    // Where its place in the clump is, seen from her, and whether it walks there.
    slot: Option<Vec2>,
    going: bool,
    // How long and where it has stood, and the step aside it then takes
    // (mob.rs): time left for it, whereto, which way, and how many so far.
    idle: f32,
    stood_at: Vec2,
    aside: f32,
    spot: Vec2,
    aside_way: Vec2,
    steps: u32,
    // The side it last went to in a small camp (footwork.rs).
    last_shift: f32,
    // The nearest it came to its place in the clump on this walk, and when.
    closest: f32,
    closer: f32,
    // It stays where it now is until its clump moves on.
    stay: bool,
    // The picture is full: this many ticks until it looks for a place again.
    full: u8,
    // How long it has stood waiting, and how often it then changed its place.
    stood: f32,
    moods: u32,
    // How long it has walked against others without getting on, how much of
    // its way aside is left, and to which hand.
    jam: f32,
    mark: Vec2,
    detour: f32,
    veer: f32,
    // Time left of its turn to step in and strike, and when it last struck.
    turn: f32,
    last_blow: f32,
    // Walking up to its place, not waiting at it.
    advancing: bool,
    attacks: u32,
    // The heavy step it is taking to a stomp (bosses.rs).
    step: bosses::Step,
    // How long it has been kept from a blow because part of it was out of sight.
    kept: f32,
}


/// The Stonewarden's whole health, for the tests that fight it.
#[cfg(test)]
fn stone_hp() -> f32 {
    FOES.iter().find(|f| f.kind == 4).unwrap().hp
}

impl Enemy {
    fn is_guardian(&self) -> bool {
        matches!(self.kind, 3 | 4)
    }

    // Auto-aim and impact must agree on when an incoming shot is lethal.
    fn damage_taken(&self, damage: f32, brittle: bool) -> f32 {
        if self.is_guardian() {
            damage * GUARDIAN_DAMAGE_TAKEN
        } else if brittle {
            damage * 1.5
        } else {
            damage
        }
    }

    fn spawn(roster: &mut Vec<Enemy>, camp: usize, role: usize, pos: Vec2) {
        let id = roster.len();
        let f = FOES[role];
        let pos = ground(pos);
        let phase = (id as f32 * 0.618034).fract();
        roster.push(Self {
            id,
            home: pos,
            pos,
            camp,
            role,
            kind: f.kind,
            body: f.body,
            dir: -Vec2::Y,
            hp: f.hp,
            max: f.hp,
            act: 0,
            phase,
            awake: false,
            frozen: 0.,
            shocked: 0.,
            recovery: phase * 0.55,
            windup: 0.,
            warn: f.warn,
            swing: 0.,
            was: pos,
            way: Vec2::Y,
            pace: 0.,
            slid: 0.,
            still: 0.,
            back: false,
            backing: false,
            shift: 0.,
            rest: phase * 2.,
            choices: 0,
            seen: true,
            room: f32::INFINITY,
            side: 0.,
            clump: 0,
            woke: 0.,
            slot: None,
            going: false,
            idle: 0.,
            stood_at: pos,
            aside: 0.,
            spot: pos,
            aside_way: Vec2::Y,
            steps: 0,
            last_shift: if id % 2 == 0 { 1. } else { -1. },
            closest: 0.,
            closer: 0.,
            stay: false,
            full: 0,
            stood: 0.,
            moods: 0,
            jam: 0.,
            mark: pos,
            detour: 0.,
            veer: if id % 2 == 0 { 1. } else { -1. },
            turn: 0.,
            last_blow: 0.,
            advancing: true,
            attacks: 0,
            step: bosses::Step::default(),
            kept: 0.,
        });
    }

    #[cfg_attr(not(feature = "film"), allow(dead_code))]
    pub fn camp(&self) -> usize {
        self.camp
    }

    pub fn footprint(&self) -> f32 {
        roster::BODIES[self.body].girth
    }

    /// Standing height in metres, as drawn.
    pub fn height(&self) -> f32 {
        TALL[self.body]
    }
}

/// Drawn height in metres of the mage, then of every body of roster.rs.
pub const TALL: [f32; roster::BODIES.len()] = roster::tall();

fn encounters(seed: u64) -> Vec<Enemy> {
    let mut roster = Vec::with_capacity(320);
    let mut rng = Rng(seed ^ 0x4649_454c_4453);
    let plan = guardians(seed);
    for (camp, (along, across)) in CAMPS.into_iter().enumerate() {
        let y = along + rng.jitter(2.);
        let x = across + rng.jitter(1.5);
        let sign = if rng.unit() < 0.5 { -1. } else { 1. };
        let count = 5 + (rng.next() % 3) as usize;
        let mut mix = roster::Mix::new(seed, camp);
        for (j, (dy, dx)) in SLOTS.into_iter().take(count).enumerate() {
            let role = match j {
                0 => 0,
                1 | 2 | 5 => {
                    if rng.unit() < 0.5 {
                        0
                    } else {
                        2
                    }
                }
                _ => {
                    if rng.unit() < 0.65 {
                        1
                    } else {
                        3
                    }
                }
            };
            // The class decides the place in the fight, the camp's mix who fills it.
            let role = mix.pick(role);
            let sy = y + dy + rng.jitter(0.42);
            let sx = x + sign * dx + rng.jitter(0.35);
            Enemy::spawn(&mut roster, camp, role, vec2(sx, sy));
        }
        if plan[camp] {
            Enemy::spawn(&mut roster, camp, 4, vec2(x, y + 4.));
        }
    }
    Enemy::spawn(&mut roster, FINAL, 5, vec2(0., 189.));
    hordes::add(seed, FINAL + 1, &mut roster);
    roster
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Monster,
    Guardian,
    Exploration,
}

pub struct Loot {
    /// Stays with the item for as long as it lies there.
    #[cfg_attr(not(feature = "film"), allow(dead_code))]
    pub uid: u32,
    pub pos: Vec2,
    pub kind: usize,
    pub count: u32,
    ready: f32,
    source: Source,
}

impl Loot {
    pub fn is_find(&self) -> bool {
        self.source == Source::Exploration
    }

    /// A drop is first drawn once the body that left it is down, and she
    /// can take it a moment later. A kill is never hidden under it.
    pub fn shown(&self, now: f32) -> bool {
        now >= self.ready
    }

    fn map_find((n, f): (usize, exploration::Find)) -> Self {
        use exploration::Reward::*;
        let (kind, count) = match f.reward {
            Minute => (3, 1),
            Gems(n) => (0, n),
            RandomTeleport => (2, 1),
        };
        Self {
            uid: n as u32 + 1,
            pos: pickup::safe_site(vec2(f.right.into(), f.forward.into())),
            kind,
            count,
            ready: 0.,
            source: Source::Exploration,
        }
    }
}

#[derive(Clone, Copy)]
enum Contact {
    Visual,
    Warning {
        owner: usize,
        damage: f32,
        attack: bosses::Attack,
    },
    // Ice running out over the ground from a guardian's foot (bosses.rs).
    Surge {
        owner: usize,
        damage: f32,
        attack: bosses::Attack,
    },
    Projectile { target: Option<usize>, damage: f32 },
    // A lesser enemy's spell, from its wind-up to its end (foe_magic.rs).
    Foe(foe_magic::Spell),
    // An impact rides on the body it struck, standing or fallen.
    Mark { on: usize },
}

enum Element {
    Ice,
    Shock,
    Fire(Vec2),
}

// Every effect has its own serial, so a film or a test can tell whose
// particles it is looking at. Zero never names an effect.
static SERIAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
// A projectile stays drawn on its target this long after it strikes. The frame
// that shows the damage then also shows what dealt it, even when the phone or
// a film draws only every second or third tick.
const LINGER: f32 = 0.05;

#[derive(Clone, Copy)]
pub struct Fx {
    pub kind: usize,
    pub from: Vec2,
    pub to: Vec2,
    pub age: f32,
    pub life: f32,
    pub radius: f32,
    // Capture the palm at release. The projectile must not follow the next stride.
    pub palm: Vec2,
    pub id: u32,
    /// Seconds an ember core had circled the mage when it was let go.
    pub circled: f32,
    /// Which body an ice break shows, and its place in a chain of them.
    pub ice: shatter::Ice,
    contact: Contact,
    hold: f32,
}

impl Fx {
    pub(crate) fn new(kind: usize, from: Vec2, to: Vec2, life: f32, radius: f32) -> Self {
        Self {
            kind,
            from,
            to,
            age: 0.,
            life,
            radius,
            palm: Vec2::ZERO,
            id: SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            circled: 0.,
            ice: shatter::Ice::default(),
            contact: Contact::Visual,
            hold: 0.,
        }
    }

    /// A projectile that has struck stays on its target for a moment: how
    /// much of that stay is left, from 1 down to 0.
    pub fn landed(&self) -> Option<f32> {
        (self.hold > 0.).then(|| (self.hold / LINGER).min(1.))
    }
}

/// One applied hit: the enemy, the spell slot, 0 ice / 1 shock / 2 fire, where, and whether it killed.
#[derive(Clone, Copy, Debug, Default)]
// Read by films and tests; the game itself only fills it.
#[cfg_attr(not(any(test, feature = "film")), allow(dead_code))]
pub struct Strike {
    pub id: usize,
    pub slot: usize,
    pub element: u8,
    pub pos: Vec2,
    pub killed: bool,
    /// Serial of the effect that delivered the hit (bolt, shard, fireball,
    /// ground spark, link or sky strike), or zero when nothing carried it.
    pub by: u32,
    /// Serial of the impact drawn on the enemy for this hit.
    pub mark: u32,
    /// The struck body: standing height and half its width, in metres.
    pub height: f32,
    pub girth: f32,
    /// Where the spell met the ground: under the enemy, or beside it for a
    /// ground spark that shocked it in passing.
    pub touch: Vec2,
}

#[derive(Clone, Copy)]
struct Cast {
    slot: usize,
    target: Option<usize>,
    point: Vec2,
    timer: f32,
    start_phase: f32,
    assisted: bool,
}

pub struct Game {
    pub pos: Vec2,
    pub dir: Vec2,
    pub hp: f32,
    pub max: f32,
    pub t: f32,
    pub act: usize,
    pub phase: f32,
    pub cast_phase: Option<f32>,
    pub shield: f32,
    pub cd: [f32; 6],
    pub ready_at: [f32; 7],
    pub released_at: [f32; 6],
    pub strike_missed_at: f32,
    pub dodge: f32,
    pub enemies: Vec<Enemy>,
    pub loot: Vec<Loot>,
    pub bag: [u32; 4],
    pub pickup: [u32; 4],
    pub pickup_at: f32,
    pub fx: Vec<Fx>,
    pub result: i32,
    /// Every hit applied during the last step, in order.
    pub struck: Vec<Strike>,
    /// Every item picked up during the last step, in order.
    #[cfg_attr(not(any(test, feature = "film")), allow(dead_code))]
    pub taken: Vec<pickup::Taken>,
    /// What the enemies' blows did during the last step, for films and sound.
    pub cues: Vec<bosses::Cue>,
    /// What the player sees of the ground and what the controls hide. The
    /// screen sets it. Drops are laid beside it.
    pub hidden_ground: view::View,
    clumps: Vec<mob::Clump>,
    /// Film scripting only: the next boss blow that lands on the mage is fatal.
    /// The game on a phone is built without this switch.
    #[cfg(feature = "film")]
    pub doom: bool,
    rng: Rng,
    alert: [bool; CAMP_SLOTS],
    bosses: usize,
    hurt_at: f32,
    roll: f32,
    dodge_buffer: f32,
    shield_buffer: f32,
    casting: Option<Cast>,
    queued: Option<(usize, Option<Vec2>, f32)>,
    held: Option<usize>,
    wave: u32,
    volley: embers::Volley,
    pub storm: stormcrawl::Storm,
    script: bosses::Script,
    chain: shatter::Chain,
    pending: Vec<Fx>,
    // Where this step began, and how many items were ever laid.
    trod: Vec2,
    laid: u32,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let enemies = encounters(seed);
        let bosses = enemies.iter().filter(|e| e.kind >= 3).count();
        Self {
            pos: Vec2::ZERO,
            dir: Vec2::Y,
            hp: 200.,
            max: 200.,
            t: 0.,
            act: 0,
            phase: 0.,
            cast_phase: None,
            shield: 0.,
            cd: [0.; 6],
            ready_at: [-5.; 7],
            released_at: [-5.; 6],
            strike_missed_at: -5.,
            dodge: 0.,
            enemies,
            loot: exploration::roll(seed)
                .into_iter()
                .enumerate()
                .map(Loot::map_find)
                .collect(),
            bag: [0; 4],
            pickup: [0; 4],
            pickup_at: -5.,
            fx: Vec::with_capacity(96),
            result: 0,
            struck: Vec::with_capacity(16),
            taken: Vec::with_capacity(8),
            cues: Vec::with_capacity(16),
            hidden_ground: view::View::default(),
            clumps: Vec::new(),
            #[cfg(feature = "film")]
            doom: false,
            rng: Rng(seed ^ 0x005E_ED0F_A0B0),
            alert: [false; CAMP_SLOTS],
            bosses,
            hurt_at: 0.,
            roll: 0.,
            dodge_buffer: 0.,
            shield_buffer: 0.,
            casting: None,
            queued: None,
            held: None,
            wave: 0,
            volley: embers::Volley::default(),
            storm: stormcrawl::Storm::default(),
            script: bosses::Script::default(),
            chain: shatter::Chain::default(),
            pending: Vec::with_capacity(96),
            trod: Vec2::ZERO,
            laid: exploration::SITES.len() as u32,
        }
    }

    pub fn step(
        &mut self,
        dt: f32,
        movement: Vec2,
        sprint: bool,
        cast: Option<usize>,
        aim: Option<Vec2>,
        roll: bool,
    ) {
        self.t += dt;
        self.struck.clear();
        self.taken.clear();
        self.cues.clear();
        self.trod = self.pos;
        for e in &mut self.enemies {
            e.shocked = (e.shocked - dt).max(0.);
            e.frozen = (e.frozen - dt).max(0.);
            if e.hp <= 0. {
                e.phase += dt / DEATH_TIME;
            }
        }
        self.enemies.retain(|e| e.hp > 0. || e.phase < 1.);
        if self.result != 0 {
            self.fx.retain_mut(|f| {
                f.age += dt;
                f.age < f.life
            });
            if self.hp <= 0. {
                self.phase = (self.phase + dt / DEATH_TIME).min(1.);
            }
            return;
        }
        self.shield = (self.shield - dt).max(0.);
        for (i, (cd, total)) in self
            .cd
            .iter_mut()
            .chain([&mut self.dodge])
            .zip(COOLDOWN.into_iter().chain([ROLL_CD]))
            .enumerate()
        {
            if *cd > 0. {
                *cd -= dt / total;
                if *cd <= 0.00001 {
                    *cd = 0.;
                    self.ready_at[i] = self.t;
                }
            }
        }
        self.player(dt, movement, sprint, cast.filter(|&s| s < 6), aim, roll);
        self.foes(dt);
        self.contacts(dt);
        self.advance_storm(dt);
        if self.hp > 0. {
            self.advance_embers();
        }
        if self.hp <= 0. {
            self.result = -1;
            self.act = 5;
            self.phase = 0.;
            self.cast_phase = None;
        } else {
            if self.t - self.hurt_at >= 4. {
                self.hp = (self.hp + dt * self.max * 0.03).min(self.max);
            }
            self.collect();
        }
    }

    fn player(
        &mut self,
        dt: f32,
        movement: Vec2,
        sprint: bool,
        cast: Option<usize>,
        aim: Option<Vec2>,
        roll: bool,
    ) {
        let axis = movement.normalize_or_zero();
        // Defensive input has its own short queue. A shield can save the mage
        // on this exact frame, even halfway through another spell's windup.
        if cast == Some(0) && self.cd[0] * COOLDOWN[0] <= DEFENCE_BUFFER {
            self.shield_buffer = DEFENCE_BUFFER + dt;
        }
        if self.shield_buffer > 0. && self.cd[0] <= 0.00001 {
            self.shield_buffer = 0.;
            self.shield = SHIELD_SECONDS;
            self.released_at[0] = self.t;
            self.cd[0] = 1.;
            self.fx.push(Fx::new(0, self.pos, self.pos, 0.55, 1.2));
        }
        self.shield_buffer = (self.shield_buffer - dt).max(0.);
        let cast = cast.filter(|&slot| slot != 0);
        let fresh = cast != self.held;
        self.held = cast;
        if roll && self.dodge * ROLL_CD <= DEFENCE_BUFFER {
            self.dodge_buffer = DEFENCE_BUFFER + dt;
        }
        let start_roll = self.dodge_buffer > 0. && self.dodge <= 0.00001;
        self.dodge_buffer = (self.dodge_buffer - dt).max(0.);
        if start_roll {
            self.dodge_buffer = 0.;
            self.roll = ROLL_TIME;
            self.dodge = 1.;
            self.casting = None;
            self.cast_phase = None;
            self.queued = None;
            if axis != Vec2::ZERO {
                self.dir = axis;
            }
        }
        // A tap on a different slot during the gesture or roll survives
        // finger-up. Avoid repeatedly extending a long cooldown by holding it.
        if fresh && !start_roll {
            let buffer = self
                .roll
                .max(0.32)
                .max(self.casting.map_or(0., |c| c.timer));
            if let Some(s) = cast.filter(|&s| self.cd[s] * COOLDOWN[s] <= buffer) {
                self.queued = Some((s, aim, self.t + buffer + dt));
            }
        }
        if self.roll > 0. {
            let step = self.dir * (6. * dt.min(self.roll) / ROLL_TIME);
            self.pos = ground(crate::land::clear_rocks(self.pos + step));
            self.roll = (self.roll - dt).max(0.);
            self.act = 4;
            self.phase = 1. - self.roll / ROLL_TIME;
            return;
        }
        let moving = axis != Vec2::ZERO;
        let old = self.pos;
        let next = old + axis * dt * if sprint { 5.30 } else { 3.95 };
        self.pos = ground(if moving { crate::land::clear_rocks(next) } else { next });
        // Travel owns the feet and body direction, even if aiming behind us.
        if moving {
            self.dir = axis;
            if !matches!(self.act, 1 | 2) {
                self.phase = 0.;
            }
            self.act = if sprint { 2 } else { 1 };
            let stride = if sprint { 2.45 } else { 1.85 };
            self.phase = (self.phase + old.distance(self.pos) / stride).fract();
        }

        self.queued = self.queued.filter(|&(_, _, until)| until >= self.t);
        if self.casting.is_none() {
            let request = self.queued.or_else(|| cast.map(|s| (s, aim, self.t)));
            if let Some((slot, point, _)) = request.filter(|&(s, _, _)| self.cd[s] <= 0.00001) {
                self.queued = None;
                self.cd[slot] = 1.;
                self.casting = Some(self.aim(slot, point));
            }
        }
        if let Some(mut skill) = self.casting {
            // Retarget once if the selected enemy fell during windup. Never
            // redirect a deliberate ground cast or restart the release clock.
            if skill.assisted && skill.target.is_some() && self.target(skill.target).is_none() {
                skill.target = self.assisted_target(skill.slot);
            }
            if let Some(e) = self.target(skill.target) {
                skill.point = e.pos;
            }
            let aim_dir = (skill.point - self.pos).try_normalize().unwrap_or(self.dir);
            if !moving {
                self.dir = aim_dir;
            }
            skill.timer -= dt;
            self.cast_phase =
                Some(0.5 - (0.5 - skill.start_phase) * skill.timer.max(0.) / RELEASE[skill.slot]);
            if skill.timer <= 0. {
                self.casting = None;
                self.launch(skill, aim_dir);
            } else {
                self.casting = Some(skill);
            }
        } else {
            self.cast_phase = self.cast_phase.map(|p| p + dt * 2.5).filter(|&p| p < 1.);
        }
        if !moving {
            if let Some(phase) = self.cast_phase {
                self.act = 3;
                self.phase = phase;
            } else {
                if self.act != 0 {
                    self.phase = 0.;
                }
                self.act = 0;
                self.phase = (self.phase + dt / 3.333).fract();
            }
        }
    }

    pub fn casting_slot(&self) -> Option<usize> {
        self.casting.map(|c| c.slot)
    }

    fn target(&self, id: Option<usize>) -> Option<&Enemy> {
        let id = id?;
        self.enemies.iter().find(|e| e.id == id && e.hp > 0.)
    }

    fn aim(&self, slot: usize, point: Option<Vec2>) -> Cast {
        let range = RANGE[slot];
        let axis = point
            .and_then(|p| (p - self.pos).try_normalize())
            .unwrap_or(self.dir);
        let default = if matches!(slot, 2 | 4 | 5) {
            point.map(|p| (p - self.pos).clamp_length_max(range))
        } else {
            None
        };
        let mut result = Cast {
            slot,
            point: self.pos + default.unwrap_or(axis * range),
            target: None,
            timer: RELEASE[slot],
            // Chained shots begin with the arm still raised from recovery.
            start_phase: self.cast_phase.map_or(0., |p| (1. - p).clamp(0., 0.32)),
            assisted: point.is_none(),
        };
        let Some(p) = point else {
            result.target = self.assisted_target(slot);
            if let Some(enemy) = self.target(result.target) {
                result.point = enemy.pos;
            }
            return result;
        };
        let mut best = f32::INFINITY;
        for e in self.enemies.iter().filter(|e| e.hp > 0.) {
            let delta = e.pos - self.pos;
            let d = delta.length();
            if d > range {
                continue;
            }
            let score = {
                let near = p.distance(e.pos);
                if near <= e.footprint() + 0.38 {
                    near
                } else if slot == 3 {
                    // A direct shot wins over a nearby body outside the line of fire.
                    let along = axis.dot(delta);
                    if along <= 0. {
                        continue;
                    }
                    let miss = (delta - axis * along).length() - e.footprint();
                    if miss <= 0. {
                        2. + along
                    } else if miss <= (0.125 * along).min(1.15) {
                        20. + miss / along
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }
            };
            if score < best {
                best = score;
                result.target = Some(e.id);
                result.point = e.pos;
            }
        }
        result
    }

    fn launch(&mut self, skill: Cast, aim_dir: Vec2) {
        let slot = skill.slot;
        if slot == 5 {
            // A pack can move or die during the gesture. Only a real hit
            // consumes Lightning Strike and plays thunder.
            if self.lightning_strike(skill) {
                self.released_at[slot] = self.t;
                self.strike_missed_at = -5.;
            } else {
                self.cd[slot] = 0.;
                self.strike_missed_at = self.t;
            }
            return;
        }
        self.released_at[slot] = self.t;
        match slot {
            1 => self.summon_storm(aim_dir),
            2 => self.summon_embers(skill.target),
            3 => {
                let dist = self.pos.distance(skill.point);
                let mut bolt = Fx::new(3, self.pos, skill.point, (dist / 21.).max(0.07), 0.25);
                bolt.palm = gesture::hand(self);
                bolt.contact = Contact::Projectile {
                    target: skill.target,
                    damage: DAMAGE[3],
                };
                self.fx.push(bolt);
            }
            4 => {
                let pos = skill.point;
                let radius = assist::SKY_RADIUS[slot];
                let sky = Fx::new(slot, self.pos, pos, 0.55, radius);
                let serial = sky.id;
                self.fx.push(sky);
                let primary = self
                    .target(skill.target)
                    .or_else(|| {
                        self.enemies
                            .iter()
                            .filter(|e| e.hp > 0. && e.pos.distance(pos) <= e.footprint())
                            .min_by(|a, b| {
                                a.pos
                                    .distance_squared(pos)
                                    .total_cmp(&b.pos.distance_squared(pos))
                            })
                    })
                    .map(|e| e.id);
                if let Some(id) = primary {
                    self.strike(id, DAMAGE[slot], Element::Shock, slot, serial, None);
                }
                self.split(pos, primary, slot, radius);
            }
            _ => {}
        }
    }

    fn split(&mut self, origin: Vec2, primary: Option<usize>, slot: usize, radius: f32) {
        // A bolt that shattered its target leaves the nearest to the shards.
        let clear = if slot == 3 { self.chain.split_from(origin) } else { 0. };
        let mut nearby: Vec<_> = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0. && Some(e.id) != primary)
            .map(|e| (e.pos.distance(origin), e))
            .filter(|(d, _)| *d <= radius && *d >= clear)
            .collect();
        nearby.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (d, e) in nearby.into_iter().take(10) {
            let (kind, life, share) = if slot == 3 {
                (13, (0.23 + d * 0.034).min(0.52), 0.56)
            } else {
                (12, 0.055 + d * 0.039, 0.90 - d / radius * 0.23)
            };
            let mut link = Fx::new(kind, origin, e.pos, life, 0.18);
            link.contact = Contact::Projectile {
                target: Some(e.id),
                damage: DAMAGE[slot] * share,
            };
            if slot == 3 {
                link.ice = self.chain.link();
            }
            self.fx.push(link);
        }
    }

    fn foes(&mut self, dt: f32) {
        let mut closest = [f32::INFINITY; CAMP_SLOTS];
        for e in self.enemies.iter().filter(|e| e.hp > 0.) {
            closest[e.camp] = closest[e.camp].min(self.pos.distance_squared(e.pos));
        }
        // Once the last guardian has fallen every camp stands down for good:
        // nothing wakes, and what was fighting walks home.
        let peace = self.bosses == 0;
        for (alert, d2) in self.alert.iter_mut().zip(closest) {
            if peace {
                *alert = false;
            } else if d2 <= 11. * 11. {
                *alert = true;
            } else if d2 > 23. * 23. {
                *alert = false;
            }
        }
        let forced = self.forced();
        let mut casting = self.enemies.iter().filter(|e| e.winding()).count();
        let four = self.script.four_blows();
        let (now, hero) = (self.t, self.pos);
        let legs = self.legs();
        self.form_clumps();
        self.lead_clumps();
        let tick = (self.t * 60.).round() as usize;
        let crowd: Vec<_> = self
            .enemies
            .iter()
            .filter(|e| e.awake && e.hp > 0.)
            .map(|e| (e.id, e.pos, e.clump))
            .collect();
        // The spots some are stepping to are taken as well.
        let spots: Vec<_> = self.enemies.iter().filter(|e| e.hp > 0. && e.aside > 0.).map(|e| (e.id, e.spot, e.clump)).collect();
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0. && self.alert[e.camp] && e.kind < 3) {
            e.look(&self.hidden_ground, self.pos, &crowd);
        }
        self.take_turns(&crowd, dt);
        let mut shots = self.enemies.iter().filter(|e| e.hp > 0. && e.shooter() && e.windup > 0.).count();
        // The first horde takes its turns: one blow, then a breath, longer
        // after a harder blow.
        let opening = self.enemies.iter().any(|e| e.camp == FINAL + 1 && e.awake && e.hp > 0.);
        let horde = self.alert[FINAL + 1] && self.enemies.iter().any(|e| e.camp == FINAL + 1 && e.hp > 0.);
        let opens = |camp: usize| opening && hordes::opens(camp);
        let mut rested = self.enemies.iter().filter(|e| opens(e.camp)).fold(-9f32, |t, e| t.max(e.last_blow + hordes::breath(FOES[e.role].damage)));
        for e in &mut self.enemies {
            if e.hp <= 0. {
                continue;
            }
            e.was = e.pos;
            // The first guardian leaves her to the first horde, unless she hits it
            // or comes to it. Once awake it stays so.
            let waits = e.kind >= 3 && e.camp == 0 && horde && !e.awake && e.hp >= e.max;
            e.awake = self.alert[e.camp] && (!waits || e.pos.distance(self.pos) < bosses::NOTICE);
            if e.frozen > 0. {
                continue;
            }
            let f = FOES[e.role];
            e.recovery = (e.recovery - dt).max(0.);
            e.count_standing(dt);
            if let Some((_, attack, aim)) = forced.filter(|&(id, ..)| id == e.id) {
                bosses::begin(e, attack, aim, four, self.pos, dt, &mut self.fx, &mut self.cues);
                continue;
            }
            if e.step.on() {
                e.tread(dt);
                continue;
            }
            if e.windup > 0. && e.awake {
                // One clock with its warning: the blow and the middle frame
                // of the clip fall on the same tick.
                e.swing += dt;
                e.windup = (e.warn - e.swing).max(0.);
                e.phase = 0.5 - 0.5 * e.windup / e.warn;
                continue;
            }
            if e.striking() && e.phase >= 0.5 && e.phase < 1. {
                e.phase = (e.phase + dt * 1.45).min(1.);
                continue;
            }
            let delta = if e.awake { self.pos } else { e.home } - e.pos;
            let dist = delta.length();
            let dir = delta.normalize_or_zero();
            let held = e.shooter() && shots >= footwork::SHOOTERS
                || e.casts() && casting >= foe_magic::AT_ONCE
                || e.kind < 3 && opens(e.camp) && now < rested;
            if e.awake && e.recovery <= 0. && !held && e.may_strike(dist, &crowd, &legs) {
                let attack = bosses::choose(e, &self.script);
                if e.kind >= 3 && four && !e.may_begin(&self.hidden_ground, &self.script, attack, (hero, (hero - self.trod) / dt), dt) {
                    let way = spacing::round(e.id, e.pos, e.way_into_view(&self.hidden_ground, (hero, (hero - self.trod) / dt)), &crowd);
                    e.go(way, f.speed, dt);
                    continue;
                }
                if e.act == 1 && !(four && e.steps_into(attack, dir)) {
                    // It comes to a stand before it strikes.
                    e.halt(dt);
                    continue;
                }
                if e.casts() {
                    if opens(e.camp) {
                        rested = now + hordes::breath(f.damage);
                    }
                    (e.turn, e.last_blow, e.advancing) = (0., now, false);
                    e.aside = 0.;
                    foe_magic::begin(e, self.pos, dt, &mut self.fx);
                    casting += 1;
                    shots += usize::from(e.shooter());
                    continue;
                }
                if opens(e.camp) {
                    rested = now + hordes::breath(f.damage);
                }
                shots += usize::from(e.shooter());
                (e.turn, e.last_blow, e.advancing) = (0., now, false);
                e.aside = 0.;
                // Guardians have four blows; bosses.rs lays their warnings.
                bosses::begin(e, attack, None, four, self.pos, dt, &mut self.fx, &mut self.cues);
            } else if e.retreats(dist) {
                e.go(-dir, f.speed * 0.8, dt);
            } else if e.awake && e.kind < 3 && e.restless(self.pos, [&crowd, &spots], &self.hidden_ground, tick, dt) {
                // It steps aside.
            } else if let Some(way) = e.slot.filter(|_| e.awake && e.turn <= 0.) {
                e.keep_with_clump(way, delta, &crowd, now, dt);
            } else if e.awake && e.fighter() {
                e.footwork(dist, dir, dt, &crowd, &self.hidden_ground);
            } else if e.awake && e.shooter() && !e.seen && e.room.is_finite() {
                // Out of sight it walks on until the player can see it.
                let way = spacing::round(e.id, e.pos, e.way_in(dist, dir), &crowd);
                e.go(way, f.speed * e.brisk(), dt);
            } else if e.follows(dist, dir, self.pos) {
                let (dir, near) = if e.awake {
                    (spacing::round(e.id, e.pos, dir, &crowd), f.reach - 0.1)
                } else {
                    (dir, 0.)
                };
                e.go(dir, f.speed.min((dist - near).max(0.) / gait::EASE), dt);
            } else {
                e.halt(dt);
            }
        }

        self.make_room(dt);
        self.show_gaits(dt);
    }

    fn contacts(&mut self, dt: f32) {
        // New secondary projectiles start on this exact impact frame. Never
        // advance them twice, even when a cast kills several actors together.
        std::mem::swap(&mut self.fx, &mut self.pending);
        for i in 0..self.pending.len() {
            let mut f = self.pending[i];
            f.age += dt;
            match f.contact {
                Contact::Visual => {
                    if f.kind == 0 {
                        f.to = self.pos;
                    }
                    if f.hold > 0. {
                        // A spent projectile rests on what it struck.
                        f.age = f.life;
                        f.hold -= dt;
                        if f.hold > 0. {
                            self.fx.push(f);
                        }
                        continue;
                    }
                }
                Contact::Foe(spell) => {
                    let prev = f.age - dt;
                    if self.foe_spell(&mut f, prev, spell) {
                        self.fx.push(f);
                    }
                    continue;
                }
                Contact::Mark { on } => {
                    if let Some(e) = self.enemies.iter().find(|e| e.id == on) {
                        f.from += e.pos - f.to;
                        f.to = e.pos;
                    }
                }
                Contact::Surge { owner, damage, attack } => {
                    if self.surge(&f, dt, owner, damage, attack) {
                        f.contact = Contact::Visual;
                    }
                }
                Contact::Warning {
                    owner,
                    damage,
                    attack,
                } => {
                    if !self
                        .target(Some(owner))
                        .is_some_and(|e| e.awake && e.frozen <= 0.)
                    {
                        continue;
                    }
                    if f.age >= f.life {
                        self.land(&f, owner, damage, attack);
                    }
                }
                Contact::Projectile { target, damage } => {
                    if let Some(e) = self.target(target) {
                        f.to = e.pos;
                    }
                    if f.age >= f.life {
                        if let Some(e) = self.target(target) {
                            let id = e.id;
                            self.chain.carry(&f);
                            let (element, slot) = match f.kind {
                                14 => (Element::Fire(f.palm), 2),
                                12 => (Element::Shock, 4),
                                _ => (Element::Ice, 3),
                            };
                            self.strike(id, damage, element, slot, f.id, Some(f.from));
                            if f.kind == 3 {
                                self.split(f.to, Some(id), 3, 9.25);
                            }
                        } else if f.kind == 3 {
                            self.fly_on(&f, target.is_some());
                        }
                        // The damage and the arrival are one event: keep the
                        // projectile drawn on its target on this very tick.
                        f.age = f.life;
                        f.hold = LINGER;
                        f.contact = Contact::Visual;
                        self.fx.push(f);
                        continue;
                    }
                }
            }
            if f.age < f.life {
                self.fx.push(f);
            }
        }
        self.pending.clear();
        self.throw_shards();
    }

    #[cfg(test)]
    #[cfg_attr(test, allow(dead_code))]
    pub fn fell_for_test(&mut self, index: usize) {
        let id = self.enemies[index].id;
        self.strike(id, 9999., Element::Shock, 4, 0, None);
    }

    #[cfg(test)]
    fn hit(&mut self, id: usize, damage: f32, element: Element) {
        let slot = match element {
            Element::Ice => 3,
            Element::Fire(_) => 2,
            Element::Shock => 4,
        };
        self.strike(id, damage, element, slot, 0, None)
    }

    /// Apply one hit. `by` is the serial of the effect that delivered it and
    /// `from` the ground point it came from. Its impact is born on the enemy
    /// on this same tick, and the strike record names both, so what the
    /// player was shown can be checked against what was dealt.
    fn strike(
        &mut self,
        id: usize,
        damage: f32,
        element: Element,
        slot: usize,
        by: u32,
        from: Option<Vec2>,
    ) {
        let Some(e) = self.enemies.iter_mut().find(|e| e.id == id && e.hp > 0.) else {
            return;
        };
        let tag = match element {
            Element::Ice => 0,
            Element::Shock => 1,
            Element::Fire(_) => 2,
        };
        self.alert[e.camp] = true;
        let brittle = e.frozen > 0. && matches!(element, Element::Shock);
        let (pos, kind, camp) = (e.pos, e.kind, e.camp);
        let (height, girth) = (e.height(), e.footprint() * 0.8);
        let radius = e.footprint() * 1.4;
        let mut impact = match element {
            Element::Ice => {
                // A guardian's blow and its warning keep running through the hit.
                if !e.is_guardian() {
                    e.frozen = 1.5;
                    e.windup = 0.;
                    e.act = 0;
                    e.phase = 0.;
                }
                Fx::new(10, pos, pos, 0.29, radius)
            }
            Element::Shock => {
                e.shocked = 0.53;
                Fx::new(11, pos, pos, 0.29, radius)
            }
            Element::Fire(palm) => {
                let mut fx = Fx::new(15, pos, pos, 0.34, radius);
                fx.palm = palm;
                fx
            }
        };
        e.hp = (e.hp - e.damage_taken(damage, brittle)).max(0.);
        let killed = e.hp <= 0.;
        let breaks = shatter::Chain::breaks(killed, tag == 0, kind);
        // The burst stays on the body it struck, and remembers where the
        // blow came from.
        impact.from = from.unwrap_or(pos);
        impact.contact = Contact::Mark { on: id };
        if breaks {
            // The body is the ice: it is gone, and its pieces are the impact.
            self.chain.shatter(&mut impact, e.body, e.dir);
        }
        self.struck.push(Strike {
            id,
            slot,
            element: tag,
            pos,
            killed,
            by,
            // A sky strike is its own impact: its flare is drawn on the body.
            mark: if slot == 5 { by } else { impact.id },
            height,
            girth,
            // Only a ground spark touches beside the body it shocks.
            touch: if slot == 1 { impact.from } else { pos },
        });
        self.fx.push(impact);
        if killed {
            e.act = 5;
            // A shattered body leaves no fall to play.
            e.phase = if breaks { 1. } else { 0. };
            e.awake = false;
            self.drop_loot(kind, pos, hordes::holds(camp));
        }
    }

    /// Film scripting only: lay free loot on the ground, collected like a drop.
    #[cfg(feature = "film")]
    pub fn film_bait(&mut self, kind: usize, pos: Vec2, count: u32) {
        self.put(kind.min(3), count.max(1), ground(pos), self.t, Source::Monster);
    }

    /// Every guardian has fallen and the run is still open: the player may
    /// gather what lies on the ground for as long as she likes.
    pub fn cleared(&self) -> bool {
        self.bosses == 0 && self.result == 0
    }

    /// The player ends a cleared run now. What is still on the ground stays
    /// there and is not added to the bag.
    pub fn finish(&mut self) {
        if self.cleared() {
            self.result = 1;
        }
    }

    /// Drops still lying on the ground. Map finds are not counted: they never
    /// hold a cleared run open.
    pub fn drops_left(&self) -> usize {
        self.loot.iter().filter(|p| !p.is_find()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1. / 60.;

    fn wait(g: &mut Game, frames: usize) {
        for _ in 0..frames {
            g.step(DT, Vec2::ZERO, false, None, None, false);
        }
    }

    fn tap(g: &mut Game, slot: usize) {
        g.step(DT, Vec2::ZERO, false, Some(slot), None, false);
    }

    #[test]
    fn every_site_can_be_walked_to_from_the_start() {
        // Flood half-metre steps through the actual baked terrain with
        // clearance at intermediate positions. No teleport or dodge.
        use std::collections::{HashSet, VecDeque};
        let mut queue = VecDeque::from([(0i16, 0i16)]);
        let mut visited = HashSet::from([(0i16, 0i16)]);
        while let Some((x, y)) = queue.pop_front() {
            for (a, b) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if visited.contains(&(a, b)) {
                    continue;
                }
                let p = vec2(f32::from(a), f32::from(b)) * 0.5;
                let mid = vec2(f32::from(a + x), f32::from(b + y)) * 0.25;
                if ground(p) == p && ground(mid) == mid {
                    visited.insert((a, b));
                    queue.push_back((a, b));
                }
            }
        }
        for (i, &(x, y)) in exploration::SITES.iter().enumerate() {
            let p = vec2(x.into(), y.into());
            assert!(visited.contains(&(2 * x, 2 * y)), "unreachable {p:?}");
            assert!(crate::land::path(p), "not on trail {p:?}");
            assert!(p.length() >= 9.);
            for &(a, b) in &exploration::SITES[..i] {
                assert!(p.distance(vec2(a.into(), b.into())) > 2. * pickup::TOUCH);
            }
        }
    }

    #[test]
    fn same_seed_has_same_finds_and_does_not_change_combat_rolls() {
        for seed in 0..256 {
            let mut g = Game::new(seed);
            let mut control = Game::new(seed);
            control.loot.clear();
            let initial = g.loot.len();
            let sites: Vec<_> = g.loot.iter().map(|l| (l.pos, l.kind, l.count)).collect();
            for &(pos, kind, _) in &sites {
                assert_ne!(kind, 1);
                assert!(
                    g.enemies
                        .iter()
                        // The first horde meets her beside the find at the start.
                        .filter(|e| e.camp != FINAL + 1)
                        .all(|e| e.pos.distance(pos) > 8.),
                    "camp near {pos:?} on seed {seed}"
                );
            }
            for i in 0..100 {
                let pos = vec2((i % 24) as f32, i as f32);
                g.drop_loot(1, pos, false);
                control.drop_loot(1, pos, false);
            }
            let snapshot = |l: &Loot| (l.pos, l.kind, l.count);
            assert!(g.loot[..initial].iter().map(snapshot).eq(sites));
            assert!(g.loot[initial..]
                .iter()
                .map(snapshot)
                .eq(control.loot.iter().map(snapshot)));
        }
    }

    #[test]
    fn map_finds_are_present_at_spawn_and_only_nearby_ones_are_collected() {
        let mut g = Game::new(7);
        assert!((1..=10).contains(&g.loot.len()));
        let initial = g.loot.len();
        wait(&mut g, 60);
        assert_eq!(g.bag, [0; 4]);
        assert_eq!(g.loot.len(), initial);
        let p = &g.loot[0];
        let mut expected = [0; 4];
        expected[p.kind] = p.count;
        let pos = p.pos;
        g.pos = pos;
        wait(&mut g, 2);
        assert_eq!(g.loot.len(), initial - 1);
        assert_eq!(g.pos, pos);
        assert_eq!(g.bag, expected);
        assert_eq!(g.pickup, expected);
    }

    #[test]
    fn seed_is_stable_and_ensures_three_distinct_mini_camps() {
        for seed in 0..5000 {
            let mut rng = Rng(seed ^ 0x5641_4c45_5041_434b);
            let raw = CAMPS.map(|_| rng.next() % 100 < 40);
            let plan = guardians(seed);
            assert!(raw
                .iter()
                .zip(plan)
                .all(|(&rolled, finalized)| !rolled || finalized));
            assert_eq!(
                plan.iter().filter(|&&v| v).count(),
                raw.iter().filter(|&&v| v).count().max(3)
            );
        }
        let mut g = Game::new(7);
        let start: Vec<_> = g.enemies.iter().map(|e| e.pos).collect();
        assert_eq!(g.bosses, 4);
        wait(&mut g, 300);
        assert!(g
            .enemies
            .iter()
            .zip(start)
            .all(|(e, p)| e.act == 0 && e.pos == p && !e.awake));
        assert_eq!(g.hp, g.max);
    }

    #[test]
    fn first_camp_smart_aim_waits_for_impact_and_clears() {
        let mut g = Game::new(7);
        g.enemies.retain(|e| e.camp <= FINAL);
        for _ in 0..280 {
            g.step(DT, Vec2::Y, false, None, None, false);
            if g.alert[0] {
                break;
            }
        }
        assert!(g.alert[0]);
        assert!(g.enemies.iter().all(|e| e.camp == 0 || !e.awake));
        tap(&mut g, 3);
        wait(&mut g, 18);
        assert!(g.fx.iter().any(|f| f.kind == 3));
        assert!(!g.fx.iter().any(|f| f.kind == 13));
        assert!(g.enemies.iter().all(|e| e.hp == e.max));
        let mut split = false;
        for _ in 0..480 {
            tap(&mut g, 3);
            split |= g.fx.iter().any(|f| f.kind == 13);
            if !g.enemies.iter().any(|e| e.camp == 0 && e.hp > 0.) {
                break;
            }
        }
        assert!(split);
        assert!(g.enemies.iter().all(|e| e.camp != 0 || e.hp == 0.));
        assert!(g.hp > 0.);
    }

    #[test]
    fn stop_restart_and_dodge_during_a_cast_keep_aim_independent() {
        let mut g = Game::new(7);
        g.step(DT, Vec2::Y, false, Some(3), Some(vec2(-9., 0.)), false);
        assert_eq!(g.dir, Vec2::Y);
        wait(&mut g, 4);
        assert_eq!(g.act, 3);
        assert!(g.dir.x < -0.99);
        for _ in 0..12 {
            g.step(DT, Vec2::X, true, None, None, false);
            assert_eq!(g.act, 2);
        }
        let bolt = g.fx.iter().find(|f| f.kind == 3).unwrap();
        assert!(bolt.to.x < -8. && bolt.palm.is_finite() && bolt.palm.length() > 0.2);
        assert_eq!(g.dir, Vec2::X);
        g.step(DT, Vec2::Y, true, None, None, true);
        assert!(g.act == 4 && g.cast_phase.is_none());
    }

    #[test]
    fn taps_survive_cooldown_and_roll_and_full_speed_casting() {
        let mut g = Game::new(7);
        tap(&mut g, 3);
        wait(&mut g, 9);
        tap(&mut g, 3);
        wait(&mut g, 12);
        assert!(g.cd[3] > 0.85);
        g.step(DT, Vec2::Y, true, None, None, true);
        tap(&mut g, 4);
        wait(&mut g, 27);
        assert!(g.cd[4] > 0.9);
        assert!((g.pos.y - 6.).abs() < 0.02);
        assert!(g.dodge > 0.);
        for _ in 0..30 {
            g.step(DT, Vec2::Y, true, Some(3), None, false);
        }
        assert!((g.pos.y - 8.65).abs() < 0.02);
    }

    #[test]
    fn warning_is_fixed_ward_blocks_damage_and_regen_waits() {
        let mut g = Game::new(7);
        // Its slam is up next, which marks the ground under her.
        g.enemies.iter_mut().filter(|e| e.kind >= 3).for_each(|e| e.attacks = 1);
        g.pos = vec2(0., 184.);
        wait(&mut g, 45);
        let mark = g.fx.iter().find(|f| f.kind == 7).unwrap().to;
        assert_eq!(mark, g.pos);
        assert_eq!(g.hp, g.max);
        tap(&mut g, 0);
        assert_eq!(g.shield, 30.);
        wait(&mut g, 60 * 30 - 1);
        assert_eq!(g.hp, g.max);
        assert!(g.shield > 0.);
        wait(&mut g, 180);
        assert_eq!(g.shield, 0.);
        assert!(g.hp < g.max);
        let damaged = g.hp;
        g.pos = Vec2::ZERO;
        wait(&mut g, 60);
        assert_eq!(g.hp, damaged);
        wait(&mut g, 240);
        assert!(g.hp > damaged);
    }

    #[test]
    fn frost_preserves_both_guardians_attacks_and_all_hits_deal_half_damage() {
        let mut g = Game::new(7);
        for kind in [3, 4] {
            let e = g.enemies.iter_mut().find(|e| e.kind == kind).unwrap();
            let (id, hp) = (e.id, e.hp);
            (e.windup, e.act, e.phase) = (0.5, 4, 0.25);
            g.hit(id, 59., Element::Ice);
            let e = g.target(Some(id)).unwrap();
            assert_eq!((e.hp, e.frozen), (hp - 29.5, 0.));
            assert_eq!((e.windup, e.act, e.phase), (0.5, 4, 0.25));
            g.hit(id, 45., Element::Fire(Vec2::Y));
            g.hit(id, 88., Element::Shock);
            assert_eq!(g.target(Some(id)).unwrap().hp, hp - 29.5 - 22.5 - 44.);
        }
        let e = g.enemies.iter().find(|e| e.kind < 3).unwrap();
        let (id, hp) = (e.id, e.hp);
        g.hit(id, 3., Element::Ice);
        assert_eq!(g.target(Some(id)).unwrap().frozen, 1.5);
        g.hit(id, 4., Element::Shock);
        assert_eq!(g.target(Some(id)).unwrap().hp, hp - 3. - 6.);
    }

    #[test]
    fn ground_rays_sweep_once_and_a_missed_bolt_never_splits() {
        {
            let slot = 1;
            let mut g = Game::new(7);
            let boss = g.enemies.iter_mut().find(|e| e.kind == 4).unwrap();
            boss.pos = vec2(0., 3.8);
            tap(&mut g, slot);
            wait(&mut g, 23);
            let rays = g.fx.iter().filter(|f| f.kind == slot).count();
            assert_eq!(rays, stormcrawl::SPARKS);
            assert_eq!(g.enemies.iter().find(|e| e.kind == 4).unwrap().hp, stone_hp());
            wait(&mut g, 45);
            assert_eq!(g.enemies.iter().find(|e| e.kind == 4).unwrap().hp, stone_hp() - 34.);
            g.step(DT, Vec2::ZERO, false, Some(3), Some(-Vec2::Y * 8.), false);
            for _ in 0..80 {
                wait(&mut g, 1);
                assert!(!g.fx.iter().any(|f| f.kind == 13));
            }
            assert_eq!(g.enemies.iter().find(|e| e.kind == 4).unwrap().hp, stone_hp() - 34.);
        }
    }

    #[test]
    fn defensive_taps_survive_short_cooldowns_and_shield_does_not_cancel_frost() {
        let mut g = Game::new(7);
        tap(&mut g, 3);
        tap(&mut g, 0);
        assert!(g.shield > 3.99 && g.casting.is_some());
        wait(&mut g, 16);
        assert!(g.fx.iter().any(|f| f.kind == 3));
        g.shield = 0.;
        g.cd[0] = 0.13 / COOLDOWN[0];
        g.dodge = 0.13 / ROLL_CD;
        g.step(DT, Vec2::X, true, Some(0), None, true);
        assert!(g.shield == 0. && g.roll == 0.);
        wait(&mut g, 9);
        assert!(g.shield > 3.8 && g.roll > 0.);
    }

    #[test]
    fn a_lost_target_only_redirects_an_assisted_cast() {
        for manual in [false, true] {
            let mut g = Game::new(7);
            g.enemies.truncate(2);
            let first = vec2(5., 0.);
            g.enemies[0].pos = first;
            g.enemies[1].pos = vec2(0., 6.);
            g.step(
                DT,
                Vec2::ZERO,
                false,
                Some(3),
                manual.then_some(first),
                false,
            );
            assert_eq!(g.casting.unwrap().target, Some(g.enemies[0].id));
            g.enemies[0].hp = 0.;
            wait(&mut g, 1);
            let cast = g.casting.unwrap();
            if manual {
                assert_eq!(cast.point, first);
            } else {
                assert_eq!(cast.target, Some(g.enemies[1].id));
            }
        }
    }

    #[test]
    fn stored_teleports_and_speedups_are_collected_without_activation() {
        let mut g = Game::new(7);
        let initial = g.loot.len();
        let id = g.enemies.iter().find(|e| e.kind == 4).unwrap().id;
        g.hit(id, 2. * g.target(Some(id)).unwrap().hp, Element::Shock);
        wait(&mut g, 40);
        assert_eq!(g.loot.len(), initial + 7);
        assert_eq!(g.bag, [0; 4]);
        // She steps onto each of the seven in turn.
        while let Some(p) = g.loot.iter().find(|l| !l.is_find()).map(|l| l.pos) {
            assert!(p.distance(vec2(0., 189.)) < 3.);
            g.pos = p;
            wait(&mut g, 30);
            assert!(g.loot.iter().all(|l| l.pos != p));
        }
        g.pos = vec2(0., 189.);
        assert_eq!(g.loot.len(), initial);
        assert!(g.loot.iter().all(Loot::is_find));
        assert_eq!(g.bag, [25, 2, 2, 2]);
        g.step(DT, Vec2::Y, false, None, None, false);
        assert!((g.pos.y - 189. - 3.95 * DT).abs() < 0.00002);
    }

    #[test]
    fn undodged_marks_can_end_the_run() {
        let mut g = Game::new(7);
        g.pos = vec2(0., 184.);
        wait(&mut g, 60 * 25);
        assert_eq!(g.result, -1);
        assert_eq!(g.hp, 0.);
        assert_eq!(g.act, 5);
        assert_eq!(g.bag, [0; 4]);
    }
}
