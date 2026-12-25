//! What the player can see. No lesser enemy starts a blow or a shot from
//! where its body is cut off by the edge of the picture or lies under the
//! controls: it walks in, or round her, until all of it shows.
use super::*;

/// A box in metres as drawn on the screen, from the mage's feet: top left and
/// bottom right.
pub type Pane = (Vec2, Vec2);

/// The picture as the battle knows it. The screen sets it on every frame.
/// Without one (tests, the walk) everything counts as seen.
#[derive(Clone, Default)]
pub struct View {
    /// Ground the controls hide, in metres from the mage. Drops land beside it.
    pub hidden: Vec<(Vec2, Vec2)>,
    /// The whole picture, and the parts of it under the controls and the map.
    pub picture: Option<Pane>,
    pub covers: Vec<Pane>,
}

/// It counts as in view once it is this far inside, so that it does not turn
/// back on the very edge.
const INSIDE: f32 = 0.2;
/// Steps along a bearing, and between bearings, when looking for a place.
/// Ticks between two looks for a free place while the picture is full.
const LOOK: u8 = 40;
const PACE: f32 = 0.25;
const SWEEP: f32 = TAU / 24.;

impl View {
    /// How much of a body that reaches so far from its feet, in metres on the
    /// screen, lies inside the picture, 0 to 1. The controls
    /// over the picture do not count against it.
    pub fn part(&self, at: Vec2, [left, right, up, down]: [f32; 4]) -> f32 {
        let Some((lo, hi)) = self.picture else {
            return 1.;
        };
        let feet = crate::project(at);
        let (a, b) = (feet - vec2(left, up), feet + vec2(right, down));
        let seen = (b.min(hi) - a.max(lo)).max(Vec2::ZERO);
        seen.x * seen.y / ((b.x - a.x) * (b.y - a.y))
    }

    /// Whether a body `tall` and twice `half` wide shows whole at `at`, metres
    /// from the mage on the ground, with `spare` metres to every edge.
    pub fn shows(&self, at: Vec2, half: f32, tall: f32, spare: f32) -> bool {
        let Some(picture) = self.picture else {
            return true;
        };
        let feet = crate::project(at);
        let a = feet - vec2(half + spare, tall + spare);
        let b = feet + vec2(half + spare, 0.1 + spare);
        a.cmpge(picture.0).all()
            && b.cmple(picture.1).all()
            && !self.covers.iter().any(|c| b.cmpgt(c.0).all() && a.cmplt(c.1).all())
    }
}

impl Enemy {
    pub(super) fn shown_at(&self, view: &View, at: Vec2, spare: f32) -> bool {
        view.shows(at, self.footprint(), self.height() * 0.9, spare)
    }

    // How far out along `out` it still shows, from the nearest place it may
    // stand. Zero when not even that place shows.
    fn room(&self, view: &View, out: Vec2) -> f32 {
        let mut last = 0.;
        let mut r = self.stand_off() + 0.05;
        while r < 12. && self.shown_at(view, out * r, INSIDE) {
            last = r;
            r += PACE;
        }
        last
    }

    /// Look where it stands in the picture.
    pub(super) fn look(&mut self, view: &View, hero: Vec2, crowd: &mob::Crowd) {
        if view.picture.is_none() {
            (self.seen, self.room) = (true, f32::INFINITY);
            return;
        }
        let at = self.pos - hero;
        let out = at.normalize_or(Vec2::Y);
        self.room = self.room(view, out);
        let there = self.seen || at.length() <= self.room + PACE + 0.05;
        self.seen = self.shown_at(view, at, if there { 0. } else { INSIDE });
        if self.clump != 0 {
            // Its clump finds the places that show (mob.rs).
            self.room = f32::INFINITY;
            return;
        }
        // Whether a place along `way` shows and is not taken: where the strip
        // beside the controls is full, the next one goes round.
        let (id, least) = (self.id, self.stand_off() + 0.05);
        let free = |way: Vec2, room: f32| {
            let (mut r, mut found) = (least, false);
            while r <= room && !found {
                let spot = hero + way * r;
                found = !crowd.iter().any(|c| c.0 != id && c.1.distance(spot) < 1.3);
                r += PACE;
            }
            found
        };
        self.full = if self.seen { 0 } else { self.full.saturating_sub(1) };
        if self.full > 0 {
            self.room = f32::INFINITY;
            return;
        }
        let mut open = self.room > 0. && (self.seen || free(out, self.room));
        if open && self.side != 0. && !self.seen {
            // On its way round it goes well past the edge of the gap.
            let on = Vec2::from_angle(self.side * SWEEP).rotate(out);
            open = self.room(view, on) > 0.;
        }
        if open {
            self.side = 0.;
            return;
        }
        self.room = 0.;
        if self.side == 0. {
            // The shorter way round to a free place, or at least to one that shows.
            let near = |empty: bool| {
                (1..=12).flat_map(|n| [n as f32, -(n as f32)]).find(|n| {
                    let way = Vec2::from_angle(n * SWEEP).rotate(out);
                    let room = self.room(view, way);
                    room > 0. && (!empty || free(way, room))
                })
            };
            let (place, shows) = (near(true), near(false).is_some());
            self.side = place.map_or(0., f32::signum);
            if self.side == 0. {
                if shows {
                    // The picture is full: it waits its turn in the rows behind
                    // instead of pushing in.
                    (self.full, self.room) = (LOOK, f32::INFINITY);
                } else {
                    // Nowhere at all: then it fights from where it is.
                    self.seen = true;
                }
            }
        }
    }

    /// The way into view for one that is out of it. `dir` points at her.
    pub(super) fn way_in(&self, dist: f32, dir: Vec2) -> Vec2 {
        if self.room > 0. {
            return dir;
        }
        // Round her, outside those who already stand there.
        let near = self.stand_off() + 2.;
        let inward = ((dist - near) * 0.6).clamp(-0.8, 0.8);
        ((-dir).perp() * self.side + dir * inward).normalize()
    }
}

// For ui/covered_tests.rs, which knows the real screens.
#[cfg(test)]
#[allow(dead_code)]
impl Game {
    /// Five of the pack awake `off` from her: fighters, or every other a shooter.
    pub fn pack_for_test(view: &View, off: Vec2, shooters: bool) -> Game {
        let mut g = Game::new(7);
        g.enemies.truncate(5);
        g.pos = ground(vec2(0., 40.));
        for (i, e) in g.enemies.iter_mut().enumerate() {
            let shoots = shooters && i % 2 == 0;
            (e.kind, e.role) = if shoots { (2, 1) } else { (1, i % 2 * 2) };
            e.body = FOES[e.role].body;
            (e.camp, e.hp) = (0, 40.);
            e.pos = ground(g.pos + off + vec2(i as f32 * 1.6 - 3.2, 0.));
        }
        g.hidden_ground = view.clone();
        g
    }

    /// One more plain grunt, awake, at `at`, in a fight without turns.
    pub fn grunt_for_test(&mut self, at: Vec2) {
        for e in self.enemies.iter_mut().filter(|e| e.camp == FINAL + 1) {
            e.camp = 0;
        }
        Enemy::spawn(&mut self.enemies, 0, 0, at);
        self.alert[0] = true;
    }

    /// Horde `n` alone and awake, with the mage 6 m in front of its middle.
    pub fn horde_for_test(view: &View, n: usize) -> Game {
        Game::horde_of_seed(view, n, 7)
    }

    pub fn horde_of_seed(view: &View, n: usize, seed: u64) -> Game {
        let mut g = Game::new(seed);
        g.enemies.retain(|e| e.camp == FINAL + 1 + n);
        let sum = g.enemies.iter().fold(Vec2::ZERO, |s, e| s + e.pos);
        g.pos = ground(sum / g.enemies.len() as f32 - Vec2::Y * 6.);
        g.hidden_ground = view.clone();
        g
    }

    /// Whether each one shows its walk.
    pub fn walks_for_test(&self) -> Vec<bool> {
        self.enemies.iter().map(|e| e.act == 1).collect()
    }

    /// Of each enemy: blows begun, place from her, and whether it shows there
    /// with `spare` metres to the edge.
    pub fn seen_for_test(&self, spare: f32) -> Vec<(u32, Vec2, bool)> {
        let row = |e: &Enemy| {
            let at = e.pos - self.pos;
            (e.attacks, at, e.shown_at(&self.hidden_ground, at, spare))
        };
        self.enemies.iter().map(row).collect()
    }
}
