//! Every enemy of the valley: how it looks, moves and fights. A role is a row
//! of `FOES`; a body is a sheet of `assets/actors`, a size and a stride.
use super::foe_magic::Magic;
use super::*;

/// How a body is drawn and how much room it takes.
pub struct Body {
    /// Standing height in metres, as drawn.
    pub tall: f32,
    /// Metres walked in one loop of its sheet, measured from the planted foot
    /// when the sheet was baked. It must land together with the sheet.
    pub stride: f32,
    /// Its natural walking speed, metres a second.
    pub pace: f32,
    /// The two moments of the walk nearest to its standing pose.
    pub stands: [f32; 2],
    /// Half its width in metres.
    pub girth: f32,
}

const fn body(tall: f32, girth: f32, stride: f32, pace: f32, stands: [f32; 2]) -> Body {
    Body { tall, stride, pace, stands, girth }
}

/// The mage, then every enemy, in the order of the sheets in actors.rs.
pub const BODIES: [Body; 13] = [
    body(gesture::HEIGHT, 0.30, 1.85, 1.60, [0., 0.5]),
    body(1.62, 0.42, 1.66, 1.24, [0.30, 0.76]), // Grunt
    body(1.54, 0.42, 1.52, 1.14, [0.29, 0.76]), // Slinger
    body(2.65, 0.82, 2.12, 1.60, [0.263, 0.763]), // Brute
    body(3.65, 1.10, 2.263, 1.60, [0.21, 0.71]), // Stonewarden
    body(1.66, 0.42, 1.46, 1.10, [0.29, 0.79]), // Shaman
    body(1.74, 0.42, 1.50, 1.12, [0.28, 0.76]), // Hexer
    body(1.80, 0.44, 1.60, 1.20, [0.29, 0.70]), // StaffGuard
    body(1.76, 0.44, 1.70, 1.27, [0.29, 0.75]), // Spearguard
    body(1.58, 0.42, 3.29, 3.52, [0.16, 0.64]), // Skirmisher
    body(1.98, 0.52, 2.05, 1.54, [0.31, 0.76]), // Berserker
    body(1.50, 0.42, 1.50, 1.12, [0.28, 0.81]), // Sapper
    body(2.05, 0.70, 2.50, 3.75, [0.25, 0.73]), // Wolf Rider
];

/// The drawn heights alone.
pub const fn tall() -> [f32; BODIES.len()] {
    let mut out = [0.; BODIES.len()];
    let mut i = 0;
    while i < out.len() {
        out[i] = BODIES[i].tall;
        i += 1;
    }
    out
}

#[derive(Clone, Copy)]
pub(super) struct Foe {
    /// Rank: 1 fights up close, 2 from afar, 3 and 4 are guardians.
    pub kind: usize,
    pub body: usize,
    pub hp: f32,
    pub speed: f32,
    pub reach: f32,
    /// The nearest it stays to her.
    pub hold: f32,
    /// A caster walks backwards while she is nearer than this.
    pub keep: f32,
    pub damage: f32,
    pub gap: f32,
    pub warn: f32,
    pub radius: f32,
    pub magic: Magic,
}

// Close fighters press her; casters keep several metres away.
#[allow(clippy::too_many_arguments)]
const fn near(body: usize, hp: f32, speed: f32, damage: f32, gap: f32, warn: f32, radius: f32, magic: Magic) -> Foe {
    // The plain grunt strikes by hand; the others cast from further off.
    let (hold, reach) = if body == 1 { (1.95, 2.35) } else { (2.9, 3.8) };
    Foe { kind: 1, body, hp, speed, reach, hold, keep: 0., damage, gap, warn, radius, magic }
}
#[allow(clippy::too_many_arguments)]
const fn far(body: usize, hp: f32, speed: f32, reach: f32, damage: f32, gap: f32, warn: f32, radius: f32, magic: Magic) -> Foe {
    Foe { kind: 2, body, hp, speed, reach, hold: 2.25, keep: reach * 0.62, damage, gap, warn, radius, magic }
}
const fn guardian(kind: usize, hp: f32, reach: f32, hold: f32, warn: f32, radius: f32) -> Foe {
    Foe { kind, body: kind, hp, speed: 1.6, reach, hold, keep: 0., damage: 35., gap: 0.9, warn, radius, magic: Magic::Blow }
}

pub(super) const FOES: [Foe; 14] = [
    near(1, 40., 2.3, 4., 1.2, 0.40, 1.00, Magic::Blow),
    far(2, 30., 2.1, 9.0, 7., 2.8, 0.72, 0.42, Magic::StarlingBrood),
    near(9, 35., 3.1, 10., 3.4, 0.60, 0.55, Magic::GaleShear),
    far(6, 45., 1.8, 10., 11., 4.0, 1.10, 0.55, Magic::VioletWake),
    guardian(3, 900., 5., 2.5, 1.12, 2.15),
    guardian(4, 975., 4.6, 2.9, 1.16, 2.6),
    far(5, 45., 1.8, 9.5, 9., 3.6, 0.95, 0.50, Magic::Gloamfang),
    far(6, 45., 1.8, 10., 11., 4.0, 1.10, 0.55, Magic::VioletWake),
    far(7, 58., 1.9, 8.0, 10., 3.8, 1.00, 0.70, Magic::SolsticeKnot),
    near(8, 55., 2.3, 7., 2.4, 0.62, 0.45, Magic::Sunspindle),
    near(9, 35., 3.1, 8., 3.0, 0.60, 0.55, Magic::GaleShear),
    near(10, 80., 2.6, 11., 3.0, 0.80, 0.70, Magic::CopperSquall),
    far(11, 34., 2.4, 8.5, 9., 3.8, 0.80, 1.40, Magic::Coalflower),
    near(12, 75., 3.4, 9., 2.8, 0.75, 0.65, Magic::SilkTempest),
];

/// The name a film script or a test calls each role by. A guardian has none.
pub const ROLES: [&str; FOES.len()] = [
    "grunt", "slinger", "runner", "heavy", "", "", "shaman", "hexer", "staffguard", "spearguard",
    "skirmisher", "berserker", "sapper", "wolfrider",
];

/// The role of that name, if it is one a camp may hold.
#[cfg(any(test, feature = "film"))]
pub fn named(name: &str) -> Option<usize> {
    let plain = name.to_ascii_lowercase().replace(['-', '_'], "");
    ROLES.iter().position(|role| !role.is_empty() && *role == plain)
}

// What may stand in for the generator's four classes of enemy.
const FRONT: [usize; 4] = [0, 9, 0, 11];
const FAST: [usize; 3] = [10, 13, 10];
const LIGHT: [usize; 4] = [1, 6, 12, 1];
const HEAVY: [usize; 2] = [7, 8];

/// The kinds of one camp: the generator's class for each place, with no kind
/// repeated while another of its class is still unused. The rolls are a stream
/// of their own, so places and drops stay as they were.
pub(super) struct Mix {
    rng: Rng,
    used: [u8; FOES.len()],
    camp: usize,
}

impl Mix {
    pub(super) fn new(seed: u64, camp: usize) -> Self {
        Self {
            rng: Rng(seed ^ 0x524f_5354_4552 ^ ((camp as u64) << 48)),
            used: [0; FOES.len()],
            camp,
        }
    }

    pub(super) fn pick(&mut self, class: usize) -> usize {
        let pool: &[usize] = match class {
            0 => &FRONT,
            1 => &LIGHT,
            2 => &FAST,
            _ => &HEAVY,
        };
        let from = self.rng.next() as usize % pool.len();
        // The first camp on the trail teaches: nothing heavy waits there.
        let fair = |role: usize| self.camp != 0 || FOES[role].hp <= 60.;
        let role = (0..pool.len())
            .map(|i| pool[(from + i) % pool.len()])
            .filter(|&r| fair(r))
            .min_by_key(|&r| self.used[r])
            .unwrap_or(pool[0]);
        self.used[role] += 1;
        role
    }
}
