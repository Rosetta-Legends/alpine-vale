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
/// The blows in the order it uses them: a foot and a throw by turns.
const TURNS: [Attack; 4] = [Attack::Slam, Attack::Volley, Attack::Stomp, Attack::Row];
/// The same while the throw is off: a stomp every second time, and first of all,
/// so that no guardian falls without having stomped.
const STOMPS: [Attack; 4] = [Attack::Stomp, Attack::Slam, Attack::Stomp, Attack::Row];
/// After looking this long for a place to stomp from, it slams or sends a row
/// instead, and tries the stomp again after that.
pub const SEARCH: f32 = 1.5;
/// All of it shows, but for a hair of rounding.
const WHOLE: f32 = 0.999;
/// The first guardian notices her this near, horde or no horde: about where an
/// upright screen shows the whole of it.
pub(super) const NOTICE: f32 = 7.;
/// How fast the ice runs out from a guardian's foot, metres a second: the pace
/// of the owner's Glacier Rush. Whoever it reaches is struck on that tick.
pub const SURGE: f32 = 4.28 / 0.70833;
/// How far the stomp reaches around the foot.
pub const STOMP_RADIUS: f32 = 4.2;
/// Seconds from the first warning of a stomp to the blow: the guardian walks
/// on into it while the ground lights up, then its foot is off the ground for
/// the last `STOMP_LIFT` of them.
pub const STOMP_WARN: f32 = 0.95;
pub const STOMP_LIFT: f32 = 0.55;
/// Seconds after the blow until it walks on.
pub const STOMP_REST: f32 = 0.5;

/// When each picture of a stomp is first shown, in seconds from the blow: they
/// sit close together where the leg moves fast, and the blow has one of its
/// own. The baker (guardian_clips.rs) has the same table and prints the next
/// ones.
pub const STOMP_FRAMES: [f32; 24] = [
    -0.55, -0.50, -0.45, -0.40, -0.35, -0.30, -0.25, -0.20, -0.15, -0.10, -0.07, -0.045, -0.02,
    0., 0.03, 0.06, 0.09, 0.13, 0.18, 0.23, 0.29, 0.35, 0.40, 0.45,
];
#[cfg(test)]
const BLOW: usize = 13;

/// How far the body has gone on over its standing foot by each picture, and
/// by the end, in heights: moved exactly so, no foot slides. Brute first.
const COVERED: [[f32; 25]; 2] = [
    [0.0000, 0.0317, 0.0630, 0.0919, 0.1195, 0.1460, 0.1713, 0.1949, 0.2135, 0.2352, 0.2546, 0.2762, 0.3054, 0.3360, 0.3452, 0.3519, 0.3584, 0.3665, 0.3760, 0.3872, 0.4051, 0.4271, 0.4472, 0.4676, 0.4872],
    [0.0000, 0.0211, 0.0421, 0.0625, 0.0821, 0.1013, 0.1201, 0.1386, 0.1554, 0.1724, 0.1883, 0.2067, 0.2326, 0.2604, 0.2673, 0.2724, 0.2770, 0.2834, 0.2906, 0.2980, 0.3095, 0.3262, 0.3430, 0.3607, 0.3776],
];

/// Where the stomping foot comes down in each of the eight views, in heights
/// of the body: to its right and ahead.
const FEET: [[(f32, f32); 8]; 2] = [
    [(0.129, 0.314), (-0.096, 0.267), (0.129, 0.314), (0.129, 0.314), (-0.096, 0.267), (-0.096, 0.267), (-0.096, 0.267), (0.129, 0.314)],
    [(0.088, 0.208), (-0.087, 0.211), (0.088, 0.208), (0.088, 0.208), (-0.087, 0.211), (-0.087, 0.211), (-0.087, 0.211), (0.088, 0.208)],
];

/// How far its pictures reach from its feet in each of the eight views, walking
/// or stomping, in heights of the body: left, right, up and down the screen.
/// `report_reach` in actors.rs measures it, and a test there holds it to that.
pub const DRAWN: [[[f32; 4]; 8]; 2] = [
    [[0.577, 0.644, 0.769, 0.327], [0.567, 0.519, 0.702, 0.327], [0.433, 0.442, 0.788, 0.394], [0.538, 0.510, 0.760, 0.298], [0.577, 0.663, 0.740, 0.317], [0.519, 0.567, 0.769, 0.298], [0.442, 0.433, 0.798, 0.394], [0.510, 0.538, 0.692, 0.337]],
    [[0.594, 0.703, 0.781, 0.273], [0.602, 0.578, 0.719, 0.375], [0.344, 0.461, 0.945, 0.430], [0.586, 0.555, 0.852, 0.289], [0.602, 0.703, 0.773, 0.242], [0.578, 0.602, 0.883, 0.305], [0.461, 0.336, 0.984, 0.461], [0.555, 0.586, 0.781, 0.398]],
];

/// The moment of the walk at which the leg on the body's left leaves the
/// ground; the other's is half a cycle later.
const LEAVES: [f32; 2] = [0.553, 0.500];

/// The picture of a stomp at a phase; the blow is at 0.5.
pub fn stomp_frame(phase: f32) -> usize {
    let half = (phase.clamp(0., 1.) - 0.5) * 2.;
    let t = half * if half < 0. { STOMP_LIFT } else { STOMP_REST };
    STOMP_FRAMES.iter().rposition(|&at| at <= t + 1e-4).unwrap_or(0)
}

/// Where the mage is, and how fast she goes.
pub type Mage = (Vec2, Vec2);

/// The heavy step into a stomp and out of it again.
#[derive(Clone, Copy, Default, Debug)]
pub struct Step {
    on: bool,
    /// The moment of the walk it began at, and the share of a cycle it walks
    /// before the foot goes up.
    from: f32,
    turn: f32,
    /// Its heading before, and the one it steps along.
    was: Vec2,
    way: Vec2,
    gone: f32,
    /// The heading that keeps all of it in the picture.
    aim: Option<Vec2>,
    /// A stomp it could not begin yet.
    owed: bool,
}

impl Step {
    pub fn on(&self) -> bool {
        self.on
    }
}

// Seen from this side, the moment of the walk at which the stomping foot goes up.
fn foot_up(kind: usize, dir: Vec2) -> f32 {
    let body = usize::from(kind >= 4);
    let left = FEET[body][gesture::facing(dir)].0 < 0.;
    (LEAVES[body] + if left { 0. } else { 0.5 }).fract()
}

// The moment of the walk a stomp ends in, from the baked pictures alone.
#[cfg(test)]
pub(super) fn walks_on(e: &Enemy) -> f32 {
    let on = COVERED[usize::from(e.kind >= 4)][24] * e.height() / roster::BODIES[e.kind].stride;
    (foot_up(e.kind, e.step.way) + on).fract()
}

/// How fast the body moves over the last pictures of its stomp, metres a second.
#[cfg(test)]
pub(super) fn ends_at(e: &Enemy) -> f32 {
    let covered = &COVERED[usize::from(e.kind >= 4)];
    (covered[24] - covered[21]) * e.height() / (STOMP_REST - STOMP_FRAMES[21])
}

/// Whether it is on the very picture of the blow.
#[cfg(test)]
pub fn on_the_blow(e: &Enemy) -> bool {
    e.act == 2 && stomp_frame(e.phase) == BLOW
}

// The ground under the stomping foot of a body at `at` as it lands.
fn landing(kind: usize, height: f32, at: Vec2, dir: Vec2) -> Vec2 {
    let view = gesture::facing(dir);
    let (right, ahead) = FEET[usize::from(kind >= 4)][view];
    // The picture faces one of eight ways, whatever the exact heading is.
    let (sin, cos) = (view as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
    let face = vec2(sin, -cos);
    at + (face * ahead - vec2(-face.y, face.x) * right) * height
}

/// The ground under a guardian's stomping foot on the tick it lands.
pub fn foot_down(e: &Enemy) -> Vec2 {
    landing(e.kind, e.height(), e.pos, e.dir)
}

impl Enemy {
    /// For ui/covered_tests.rs: how much of it shows while it stomps.
    #[cfg(test)]
    #[allow(dead_code)]
    pub fn stomping_for_test(&self, view: &view::View, hero: Vec2) -> Option<f32> {
        let reach = DRAWN[usize::from(self.kind >= 4)][gesture::facing(self.dir)].map(|r| r * self.height());
        self.step.on.then(|| view.part(self.pos - hero, reach))
    }

    /// Whether it can go from its walk straight into this blow: the foot that
    /// is to stomp comes up within a good half of a cycle.
    pub(super) fn steps_into(&self, attack: Attack, dir: Vec2) -> bool {
        self.kind >= 3
            && attack.clip() == 2
            && (0.12..=0.6).contains(&(foot_up(self.kind, dir) - self.phase).rem_euclid(1.))
    }

    // The phase of the walk a stomp along `way` begins at, and how much of a
    // stride leads into it.
    fn leads(&self, way: Vec2) -> (f32, f32) {
        let up = foot_up(self.kind, way);
        // From standing it sets off on the foot that brings this one up next.
        let from = if self.act == 1 { self.phase } else { up - STAND_TO_UP };
        (from, (up - from).rem_euclid(1.))
    }

    // Its way over a whole stomp along `way`: to the blow, and to the end.
    fn covers(&self, way: Vec2) -> (f32, f32) {
        let (covered, tall) = (&COVERED[usize::from(self.kind >= 4)], self.height());
        let walked = self.leads(way).1 * roster::BODIES[self.kind].stride;
        (walked + covered[13] * tall, walked + covered[24] * tall)
    }

    // The heading of a stomp from `at`: straight on, or past her by `side`.
    fn path(&self, at: Vec2, side: f32, hero: Vec2) -> Vec2 {
        // It never walks into her: too near, it steps past her instead.
        let v = hero - at;
        let (d, keep) = (v.length(), self.stand_off() + 0.15);
        let way = v.normalize_or(self.dir);
        let far = self.covers(way).1;
        if d <= 0.01 || (way * v.dot(way).clamp(0., far)).distance(v) >= keep {
            return way;
        }
        // Its whole way stays clear of her, not only the end of it: it stops
        // short on that circle, or goes by along its edge.
        let cos = ((d * d + far * far - keep * keep) / (2. * d * far)).clamp(-1., 1.);
        let turn = if d * cos >= far { cos.acos() } else { (keep / d).min(1.).asin() };
        Vec2::from_angle(turn * side).rotate(way)
    }

    // How much of it shows, at the least, over a whole stomp along `way`: with
    // her where she is, and where she will be if she goes on by `drift` metres
    // a second.
    fn shown_along(&self, at: Vec2, view: &view::View, way: Vec2, (hero, drift): Mage) -> f32 {
        let body = usize::from(self.kind >= 4);
        let reach = |dir: Vec2| DRAWN[body][gesture::facing(dir)].map(|r| r * self.height());
        let (blow, end) = self.covers(way);
        let part = |gone: f32, dir: Vec2, t: f32| view.part(at + way * gone - hero - drift * t, reach(dir));
        // It turns into its way over the first steps.
        let walked = blow - COVERED[body][13] * self.height();
        let turning = (0..=10).map(|i| i as f32 * 0.0625).map(|u| {
            let dir = self.dir.lerp(way, (u * 1.6).min(1.)).normalize_or(way);
            part(walked * u, dir, 0.)
        });
        turning.chain([part(blow, way, 0.), part(end, way, 0.), part(blow, way, STOMP_WARN)])
            .fold(1., f32::min)
    }

    // Whether nothing stands in its way over a whole stomp.
    fn open(&self, at: Vec2, way: Vec2) -> bool {
        let far = self.covers(way).1;
        (1..=4).map(|i| at + way * (far * i as f32 * 0.25)).all(|p| ground(p).distance(p) < 0.01)
    }

    // The heading of a stomp from `at` that shows the most of it, and how much
    // that is: the usual one if that shows it all, else the nearest to it that
    // does and stays clear of her.
    fn best_way(&self, at: Vec2, view: &view::View, mage: Mage) -> (f32, Vec2) {
        let hero = mage.0;
        let v = hero - at;
        let toward = v.normalize_or(self.dir);
        let side = if self.attacks % 2 == 0 { 1. } else { -1. };
        let keep = (self.stand_off() + 0.15).min(v.length() - 0.01);
        let usual = [side, -side].map(|side| self.path(at, side, hero));
        let turned = (1..=7).flat_map(|n| [n as f32 * side, -n as f32 * side]);
        let turned = turned.map(|n| Vec2::from_angle(n * 0.26).rotate(toward)).filter(|&way| {
            let along = way * v.dot(way).clamp(0., self.covers(way).1);
            along.distance(v) >= keep
        });
        let mut best = (-1., toward);
        for way in usual.into_iter().chain(turned) {
            let part = if self.open(at, way) { self.shown_along(at, view, way, mage) } else { 0. };
            if part > best.0 + 1e-3 {
                best = (part, way);
            }
            if part >= WHOLE {
                break;
            }
        }
        best
    }

    // Set off into a stomp; gives the ground the foot will land on.
    fn set_off(&mut self, hero: Vec2) -> Vec2 {
        let side = if self.attacks % 2 == 0 { 1. } else { -1. };
        let way = self.step.aim.unwrap_or_else(|| self.path(self.pos, side, hero));
        let (from, turn) = self.leads(way);
        self.step = Step { on: true, from, turn, was: self.dir, way, owed: self.step.owed, ..Step::default() };
        landing(self.kind, self.height(), self.pos + way * self.covers(way).0, way)
    }

    /// A guardian begins a blow only where all of it shows until the end of it.
    /// After `SEARCH` seconds, when it no longer tries to stomp, nine tenths of it
    /// will do, and after twice that it strikes wherever it is.
    pub(super) fn may_begin(&mut self, view: &view::View, script: &Script, attack: Attack, mage: Mage, dt: f32) -> bool {
        self.step.aim = None;
        let part = if attack.clip() == 2 {
            let (part, way) = self.best_way(self.pos, view, mage);
            self.step.aim = Some(way);
            part
        } else {
            self.shown_along(self.pos, view, (mage.0 - self.pos).normalize_or(self.dir), mage)
        };
        let stomp = attack == Attack::Stomp;
        self.step.owed |= script.next(self) == Attack::Stomp;
        // Left alone it stomps only with the mage inside the stomp's reach.
        let far = stomp && script.order.is_empty() && mage.0.distance(self.pos) > STOMP_RADIUS - 0.2;
        let near = self.kept >= SEARCH;
        if !far && part >= WHOLE || (near && part >= 0.9) || self.kept >= 2. * SEARCH {
            self.kept = 0.;
            self.step.owed &= !stomp;
            return true;
        }
        self.kept += dt;
        false
    }

    /// The way into the picture: to the nearest place beside her from which a
    /// blow would show all of it.
    pub(super) fn way_into_view(&self, view: &view::View, mage: Mage) -> Vec2 {
        let hero = mage.0;
        let v = self.pos - hero;
        let (d, out) = (v.length(), v.normalize_or(Vec2::Y));
        let near = self.stand_off() + 0.2;
        let place = (0..=12).flat_map(|n| [n as f32, -n as f32]).find(|n| {
            [near, near + 0.7].into_iter().any(|r| {
                let at = hero + Vec2::from_angle(n * TAU / 24.).rotate(out) * r;
                self.best_way(at, view, mage).0 >= WHOLE
            })
        });
        let closer = ((d - near) * 1.5).clamp(-0.5, 1.);
        match place {
            Some(n) if n != 0. => {
                (-out * closer + out.perp() * n.signum() * (1.2 - closer.abs())).normalize_or(-out)
            }
            _ => -out * closer.signum(),
        }
    }

    /// One tick of the heavy step: the walk into it, the stomp, and back to
    /// the walk. Its clock is the warning's own.
    pub(super) fn tread(&mut self, dt: f32) {
        self.swing += dt;
        self.windup = (self.warn - self.swing).max(0.);
        self.pose_step();
    }

    fn pose_step(&mut self) {
        let t = if self.windup > 0. { -self.windup } else { self.swing - self.warn };
        let (s, stride) = (self.step, roster::BODIES[self.kind].stride);
        let covered = &COVERED[usize::from(self.kind >= 4)];
        let walked = s.turn * stride;
        let gone = if t < -STOMP_LIFT {
            let u = 1. - (-t - STOMP_LIFT) / (self.warn - STOMP_LIFT);
            self.dir = s.was.lerp(s.way, (u * 1.6).min(1.)).normalize_or(s.way);
            (self.act, self.phase) = (1, (s.from + s.turn * u).rem_euclid(1.));
            walked * u
        } else if t < STOMP_REST {
            self.dir = s.way;
            self.act = 2;
            self.phase = if self.windup > 0. {
                (0.5 + 0.5 * t / STOMP_LIFT).min(0.4999)
            } else {
                0.5 + 0.5 * t / STOMP_REST
            };
            walked + covered[stomp_frame(self.phase)] * self.height()
        } else {
            // On with the walk, on the foot that has just come down.
            self.act = 1;
            let on = covered[24] * self.height() / stride;
            self.phase = (s.from + s.turn + on).rem_euclid(1.);
            self.step.on = false;
            // It is under way, so it walks on or eases to a halt like any walker.
            (self.pace, self.way) = (1.1, s.way);
            self.still = 0.;
            walked + covered[24] * self.height()
        };
        // It holds to its way, whoever runs at it, so that its foot comes down in
        // the middle of the ground it warned. She stops against it or slides round
        // it (`keep_off_guardians` in spacing.rs).
        self.stride(s.way, gone - s.gone);
        self.step.gone = gone;
        // What it covered here is not walked a second time.
        self.was = self.pos;
    }
}
/// From standing with its feet together, the share of a cycle until the foot
/// behind goes up.
const STAND_TO_UP: f32 = 0.29;

/// A stomp lands with all of the guardian's damage, a mark with this share.
const MARK_SHARE: f32 = 0.7;
/// The marks of a volley are this much smaller and land this far apart.
const VOLLEY_SIZE: f32 = 0.55;
pub const VOLLEY_STEP: f32 = 0.16;
/// The stones leave the hand this long before the first of them lands.
pub const VOLLEY_FLIGHT: f32 = 0.42;
/// Whether guardians use all four blows, each with its own clip. The owner said
/// yes to the stomp on 2026-12-25, so every build has them; a film can still
/// order the two blows of 0.7.
pub const FOUR_BLOWS: bool = true;
/// Whether they throw. Off in every build, films too, until the owner has said
/// yes to the new throw. This one line turns it on.
const THROW: bool = false;

impl Attack {
    /// Every blow, in the order a guardian works through them on its own.
    #[cfg(any(test, feature = "film"))]
    pub const ALL: [Attack; 4] = ORDER;
    /// How many of them guardians use at present.
    #[cfg(test)]
    pub const USED: usize = if THROW { 4 } else { 3 };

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
        ORDER.into_iter().find(|a| (THROW || *a != Attack::Volley) && a.name() == name)
    }

    /// The blow a warning (kind 7) or its landing (kind 16) belongs to.
    pub fn of(f: &Fx) -> Self {
        ORDER[(f.palm.x as usize).min(ORDER.len() - 1)]
    }

    fn index(self) -> f32 {
        ORDER.iter().position(|&a| a == self).unwrap_or(0) as f32
    }

    // The baked clip a guardian plays: a stomp or a throw.
    fn clip(self) -> usize {
        match self {
            // Whatever opens the ground is let loose by the foot.
            Attack::Stomp | Attack::Slam | Attack::Row => 2,
            Attack::Volley => 4,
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
    /// Whether they throw as well.
    throws: bool,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            forced: None,
            four: FOUR_BLOWS,
            throws: THROW,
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
        self.hp > 0. && (self.step.on || matches!(self.act, 2 | 3 | 4 | 6))
    }
}

/// What a guardian does next on its own clock. A film may give the order.
/// What it cannot stomp from for `SEARCH` seconds it slams or sends a row from.
pub(super) fn choose(e: &Enemy, script: &Script) -> Attack {
    if e.kind < 3 {
        return Attack::Slam;
    }
    let instead = if e.attacks % 2 == 0 { Attack::Slam } else { Attack::Row };
    if !script.four {
        return script.next(e);
    }
    match script.next(e) {
        Attack::Stomp if e.kept >= SEARCH => instead,
        attack => attack,
    }
}

impl Script {
    // The blow that is up next, wherever she stands.
    fn next(&self, e: &Enemy) -> Attack {
        let turns = match (&self.order[..], self.four, self.throws) {
            ([], false, _) => &ORDER[..2],
            ([], true, true) => &TURNS[..],
            ([], true, false) => &STOMPS[..],
            (order, ..) => order,
        };
        if self.order.is_empty() && self.four && e.step.owed {
            return Attack::Stomp;
        }
        turns[e.attacks as usize % turns.len()]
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
        _ if boss && clips => (f.radius, STOMP_WARN, MARK_SHARE),
        _ => (f.radius, f.warn, MARK_SHARE),
    };
    let toward = (aim.unwrap_or(hero) - e.pos).try_normalize().unwrap_or(e.dir);
    let steps = boss && clips && attack.clip() == 2;
    let foot = if steps { e.set_off(hero) } else { e.pos };
    let centre = aim.unwrap_or(if attack == Attack::Stomp { foot } else { hero });
    if !steps {
        e.dir = toward;
        e.act = if boss && clips { attack.clip() } else { 3 };
    }
    // The clip's middle frame is the blow. A throw lets go that much earlier.
    let release = if attack == Attack::Volley { warn - VOLLEY_FLIGHT } else { 0. };
    e.warn = if release > 0. { release } else { warn };
    // The same clock as the warning, which advances once in contacts() on
    // this first tick: the middle frame and the blow then share one tick.
    e.swing = dt;
    e.windup = (e.warn - e.swing).max(0.);
    if steps {
        e.pose_step();
    } else {
        e.phase = 0.5 - 0.5 * e.windup / e.warn;
    }
    e.recovery = warn + f.gap;
    e.attacks += 1;
    let across = vec2(-toward.y, toward.x);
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
    /// For ui/covered_tests.rs: one guardian that only stomps, with her `off` from it.
    #[cfg(test)]
    #[allow(dead_code)]
    pub fn guardian_for_test(view: &view::View, kind: usize, off: Vec2) -> Game {
        let mut g = Game::new(7);
        g.enemies.retain(|e| e.kind == kind);
        g.enemies.truncate(1);
        g.script.four = true;
        g.script.order = vec![Attack::Stomp];
        g.pos = ground(g.enemies[0].pos + off);
        g.hidden_ground = view.clone();
        g
    }

    /// How far the picture is knocked off its middle, in metres on the ground:
    /// three short shakes as a guardian's foot lands.
    pub fn jolt(&self) -> Vec2 {
        const LIFE: f32 = 0.22;
        self.fx
            .iter()
            .filter(|f| f.kind == 16 && f.palm.y > 0. && f.radius > 0. && f.age < LIFE)
            .filter(|f| Attack::of(f) != Attack::Volley)
            .map(|f| {
                let left = 1. - f.age / LIFE;
                let near = (1.4 - f.from.distance(self.pos) / 10.).clamp(0.3, 1.);
                let swing = (f.age * TAU * 3. / LIFE).cos() * left * left;
                vec2(0.03, 0.13) * swing * near
            })
            .max_by(|a, b| a.length().total_cmp(&b.length()))
            .unwrap_or(Vec2::ZERO)
    }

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

    /// Tests of the throw keep running while it is switched off.
    #[cfg(test)]
    pub fn test_throws(&mut self) {
        self.script.throws = true;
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
        // What comes out of the ground comes from the foot that let it loose.
        let source = match self.target(Some(owner)) {
            Some(e) if boss && attack != Attack::Volley => foot_down(e),
            _ => f.from,
        };
        let cue = |name| Cue {
            name,
            attack: attack.name(),
            id: owner,
            at: f.to,
            radius: f.radius,
        };
        // With the phone's two blows the landing is the burst of 0.7 alone.
        let four = self.script.four;
        let ice = four && boss && attack != Attack::Volley;
        // The ward's ripple and what bursts from the ground begin on this tick.
        if !ice {
            self.fx.push(Fx::new(8, f.from, f.to, 0.6, f.radius));
        }
        if four {
            let life = if ice { 1.9 + source.distance(f.to) / SURGE } else { 0.8 };
            let mut burst = Fx::new(16, source, f.to, life, f.radius);
            // For a guardian one more than the way its first surge runs.
            let way = (self.pos - source).to_angle().rem_euclid(TAU);
            burst.palm = vec2(attack.index(), if boss { 1. + way } else { 0. });
            // A film's fatal blow is settled as its foot lands, so that no
            // earlier ice still on its way takes its place.
            #[cfg(feature = "film")]
            let damage = if ice && self.pos.distance(f.to) <= f.radius && std::mem::take(&mut self.doom) {
                f32::INFINITY
            } else {
                damage
            };
            if ice {
                burst.contact = Contact::Surge { owner, damage, attack };
            }
            self.fx.push(burst);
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
        if !ice {
            self.meets(f, owner, damage, attack);
        }
    }

    /// The ice running out from a guardian's foot has come this far: true once
    /// it has struck her.
    pub(super) fn surge(&mut self, f: &Fx, dt: f32, owner: usize, damage: f32, attack: Attack) -> bool {
        let far = self.pos.distance(f.from);
        let front = f.age * SURGE;
        let passing = far <= front && far > front - (SURGE * dt + 0.5);
        if !passing || self.pos.distance(f.to) > f.radius {
            return false;
        }
        self.fx.push(Fx::new(8, f.from, f.to, 0.6, f.radius));
        self.meets(f, owner, damage, attack);
        true
    }

    // A blow meets her where she stands: her ward, her roll or her health.
    fn meets(&mut self, f: &Fx, owner: usize, damage: f32, attack: Attack) {
        #[cfg(feature = "film")]
        let boss = self.target(Some(owner)).is_some_and(|e| e.kind >= 3);
        let cue = |name| Cue {
            name,
            attack: attack.name(),
            id: owner,
            at: f.to,
            radius: f.radius,
        };
        let safe = self.act == 4 && self.phase * ROLL_TIME <= 0.35;
        let inside = self.pos.distance(f.to) <= f.radius;
        // A film can script one fatal guardian blow, of any kind.
        #[cfg(feature = "film")]
        let doom = inside && boss && (damage.is_infinite() || (attack == Attack::Volley && std::mem::take(&mut self.doom)));
        #[cfg(not(feature = "film"))]
        let doom = false;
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
