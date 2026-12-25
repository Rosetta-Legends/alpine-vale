//! Ember Volley. Each orbiting core becomes its own homing projectile.
//! Unspent cores circle the mage far longer than the spell's cooldown, so a
//! new cast takes the place of whatever still circles: there is never more
//! than one set of seven, and a fireball already in the air flies on.
use super::*;

const CORES: usize = 7;
// Unspent cores circle the mage this long, each ready for an enemy in range.
const HOLD: f32 = 15.;
// Then they shrink away over this long. A fading core is not let go.
const FADE: f32 = 0.25;
const SWIRL: f32 = 0.75;
const STAGGER: f32 = 0.16;
const ORBIT: f32 = 1.75;
const SPEED: f32 = 20.;

#[derive(Default)]
pub(super) struct Volley {
    focus: Option<usize>,
    fired: [Option<usize>; CORES],
    next: usize,
    launch_at: f32,
}

impl Fx {
    /// How much of a circling ember core is left to draw: 1 for the whole of
    /// its hold, then down to 0 while an unspent core shrinks away.
    pub fn ember(&self) -> f32 {
        if self.kind == 2 {
            ((self.life - self.age) / FADE).clamp(0., 1.)
        } else {
            1.
        }
    }
}

impl Game {
    pub(super) fn summon_embers(&mut self, focus: Option<usize>) {
        // The cores still circling from the cast before give way to this one.
        self.fx.retain(|f| f.kind != 2);
        self.volley = Volley {
            focus,
            launch_at: SWIRL,
            ..Default::default()
        };
        for index in 0..CORES {
            let mut core = Fx::new(2, self.pos, self.pos, HOLD + FADE, 0.18);
            core.palm.x = index as f32;
            self.fx.push(core);
        }
    }

    pub(super) fn advance_embers(&mut self) {
        let elapsed = self.t - self.released_at[2];
        if elapsed >= HOLD + FADE || self.volley.next >= CORES {
            return;
        }
        let mut source = None;
        for (i, core) in self.fx.iter_mut().enumerate().filter(|(_, f)| f.kind == 2) {
            let n = core.palm.x as usize;
            let angle = elapsed * 3.3 + TAU * core.palm.x / CORES as f32;
            let radius = ORBIT * (elapsed / 0.22).clamp(0., 1.);
            core.from = self.pos;
            core.to = self.pos + Vec2::from_angle(angle) * radius;
            core.age = elapsed;
            core.palm.y = 1.35
                + 0.18 * (angle * 2. + elapsed * 2.).sin()
                + if n == CORES - 1 { 0.85 } else { 0. };
            if n == self.volley.next {
                source = Some(i);
            }
        }
        let ready = elapsed >= self.volley.launch_at && elapsed < HOLD;
        let Some(source) = source.filter(|_| ready) else {
            return;
        };
        // Spread shots across living enemies before doubling back. A reserved
        // lethal hit already on its way leaves this core free for a walk-in.
        let target = self
            .enemies
            .iter()
            .filter(|e| {
                e.hp > 0.
                    && e.pos.distance_squared(self.pos) <= RANGE[2].powi(2)
                    && !self.incoming_lethal(e)
            })
            .min_by_key(|e| {
                let sent = self
                    .volley
                    .fired
                    .iter()
                    .filter(|&&id| id == Some(e.id))
                    .count();
                (
                    sent,
                    self.volley.focus != Some(e.id),
                    assist::priority(e, e.pos.distance(self.pos)).to_bits(),
                    e.id,
                )
            });
        let Some(e) = target else { return };
        let core = &mut self.fx[source];
        core.kind = 14;
        core.from = core.to;
        core.to = e.pos;
        core.age = 0.;
        // Kept with the fireball, so a new cast cannot disturb its flight.
        core.circled = elapsed;
        core.life = (core.from.distance(core.to) / SPEED).max(0.15);
        core.contact = Contact::Projectile {
            target: Some(e.id),
            damage: if self.volley.next == CORES - 1 {
                68.
            } else {
                DAMAGE[2]
            },
        };
        self.volley.fired[self.volley.next] = Some(e.id);
        self.volley.next += 1;
        self.volley.launch_at = elapsed + STAGGER;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1. / 60.;

    fn tick(g: &mut Game, n: usize) {
        for _ in 0..n {
            g.step(DT, Vec2::ZERO, false, None, None, false);
        }
    }

    // Press Ember Volley and step until its cores appear. Returns how many
    // steps the gesture took.
    fn cast(g: &mut Game, movement: Vec2) -> usize {
        let before = g.released_at[2];
        g.step(DT, movement, movement != Vec2::ZERO, Some(2), None, false);
        assert_eq!(g.casting_slot(), Some(2));
        let mut steps = 1;
        while g.released_at[2] == before {
            g.step(DT, movement, movement != Vec2::ZERO, None, None, false);
            steps += 1;
            assert!(steps < 90, "the cast never let go");
        }
        steps
    }

    // Step until this many seconds have passed since the cores appeared.
    fn until(g: &mut Game, seconds: f32, movement: Vec2) {
        while g.t - g.released_at[2] < seconds - 0.5 * DT {
            g.step(DT, movement, movement != Vec2::ZERO, None, None, false);
        }
    }

    fn cores(g: &Game) -> Vec<&Fx> {
        g.fx.iter().filter(|f| f.kind == 2).collect()
    }

    #[test]
    fn unspent_cores_are_alive_at_14_9_s_and_gone_by_15_3_s_with_no_enemies() {
        let mut g = Game::new(7);
        g.enemies.clear();
        cast(&mut g, Vec2::Y);
        // All seven circle a running mage for the whole hold, at full strength.
        for seconds in [0.5, 5.2, 10., 14.9] {
            until(&mut g, seconds, Vec2::Y);
            assert_eq!(g.act, if seconds > 1. { 2 } else { g.act });
            assert_eq!(g.fx.len(), CORES, "{seconds} s");
            for (i, f) in g.fx.iter().enumerate() {
                assert_eq!((f.kind, f.palm.x, f.from), (2, i as f32, g.pos));
                assert!((f.to.distance(g.pos) - ORBIT).abs() < 0.001);
                assert_eq!(f.ember(), 1., "{seconds} s");
            }
        }
        // They do not all sit at one height: each keeps its own slow bob.
        let heights: Vec<f32> = g.fx.iter().take(CORES - 1).map(|f| f.palm.y).collect();
        let (low, high) = heights
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), &y| (l.min(y), h.max(y)));
        assert!(high - low > 0.2, "{heights:?}");
        // The spell has long been ready again, on its unchanged cooldown.
        assert_eq!((COOLDOWN[2], g.cd[2]), (6., 0.));
        // Past fifteen seconds they shrink away, still circling, and are gone.
        until(&mut g, 15.1, Vec2::Y);
        assert_eq!(cores(&g).len(), CORES);
        assert!(g.fx.iter().all(|f| f.ember() > 0.2 && f.ember() < 0.8));
        until(&mut g, 15.3, Vec2::Y);
        assert!(g.fx.is_empty());
    }

    #[test]
    fn a_core_launches_at_an_enemy_that_walks_into_range_at_12_s() {
        let mut g = Game::new(7);
        g.enemies.retain(|e| e.kind == 4);
        cast(&mut g, Vec2::ZERO);
        until(&mut g, 12., Vec2::ZERO);
        assert_eq!(cores(&g).len(), CORES);
        assert_eq!(g.enemies[0].hp, stone_hp());
        g.enemies[0].pos = g.pos + vec2(0., 8.);
        tick(&mut g, 1);
        let shot = g.fx.iter().find(|f| f.kind == 14).unwrap();
        assert_eq!((shot.age, shot.to), (0., g.enemies[0].pos));
        assert!((shot.circled - 12.).abs() < 0.04, "{}", shot.circled);
        assert_eq!(cores(&g).len(), CORES - 1);
        // All seven go, one after another, and every one of them lands.
        let (mut hits, mut last) = (vec![], stone_hp());
        for _ in 0..130 {
            tick(&mut g, 1);
            g.hp = g.max;
            let hp = g.enemies[0].hp;
            if hp < last {
                // The fireball that dealt it is still there on this tick.
                let s = g.struck.iter().find(|s| s.slot == 2).unwrap();
                assert!(g.fx.iter().any(|f| f.id == s.by && f.kind == 14));
                hits.push(last - hp);
                last = hp;
            }
        }
        assert_eq!(hits, [22.5, 22.5, 22.5, 22.5, 22.5, 22.5, 34.]);
        assert!(g.fx.iter().all(|f| !matches!(f.kind, 2 | 14)));
    }

    #[test]
    fn a_core_that_is_fading_is_not_let_go() {
        let mut g = Game::new(7);
        g.enemies.retain(|e| e.kind == 4);
        cast(&mut g, Vec2::ZERO);
        until(&mut g, 15.05, Vec2::ZERO);
        g.enemies[0].pos = g.pos + vec2(0., 8.);
        tick(&mut g, 30);
        assert_eq!(g.enemies[0].hp, stone_hp());
        assert!(g.fx.iter().all(|f| !matches!(f.kind, 2 | 14)));
    }

    #[test]
    fn a_recast_at_6_s_leaves_exactly_seven_cores() {
        let mut g = Game::new(7);
        g.enemies.clear();
        cast(&mut g, Vec2::ZERO);
        until(&mut g, 6.2, Vec2::ZERO);
        let old: Vec<u32> = cores(&g).iter().map(|f| f.id).collect();
        assert_eq!((old.len(), g.cd[2]), (CORES, 0.));
        cast(&mut g, Vec2::ZERO);
        // The seven that circled gave way to seven new ones on the same tick.
        let fresh = cores(&g);
        assert_eq!((fresh.len(), g.fx.len()), (CORES, CORES));
        for (i, f) in fresh.iter().enumerate() {
            assert_eq!((f.palm.x, f.age), (i as f32, 0.));
            assert!(!old.contains(&f.id));
        }
        assert_eq!((g.volley.next, g.volley.fired), (0, [None; CORES]));
        // They live their own fifteen seconds from here.
        until(&mut g, 14.9, Vec2::ZERO);
        assert_eq!(cores(&g).len(), CORES);
        until(&mut g, 15.3, Vec2::ZERO);
        assert!(g.fx.is_empty());
    }

    #[test]
    fn a_fireball_in_the_air_flies_on_through_a_recast_and_no_core_goes_twice() {
        let mut g = Game::new(7);
        g.enemies.retain(|e| e.kind == 4);
        let gesture = cast(&mut g, Vec2::ZERO);
        until(&mut g, 6.2, Vec2::ZERO);
        // Press again, and let the guardian walk in just before the release:
        // one old core is let go and is still flying when the new set comes.
        g.step(DT, Vec2::ZERO, false, Some(2), None, false);
        tick(&mut g, gesture - 3);
        g.enemies[0].pos = g.pos + vec2(0., 8.);
        tick(&mut g, 1);
        let old = *g.fx.iter().find(|f| f.kind == 14).unwrap();
        assert!(old.circled > 6.2 && g.t - g.released_at[2] > 6.2);
        tick(&mut g, 1);
        assert!(g.t - g.released_at[2] < 0.001, "the new set came");
        assert_eq!(cores(&g).len(), CORES);
        let flying: Vec<&Fx> = g.fx.iter().filter(|f| f.kind == 14).collect();
        assert_eq!(flying.len(), 1);
        assert_eq!((flying[0].id, flying[0].circled), (old.id, old.circled));
        // It lands once, and then the seven new ones land once each.
        let (mut hits, mut last, mut launched) = (vec![], stone_hp(), 0);
        for _ in 0..200 {
            tick(&mut g, 1);
            g.hp = g.max;
            launched += g.fx.iter().filter(|f| f.kind == 14 && f.age == 0.).count();
            let hp = g.enemies[0].hp;
            if hp < last {
                hits.push(last - hp);
                last = hp;
            }
        }
        assert_eq!(launched, CORES);
        assert_eq!(hits, [22.5, 22.5, 22.5, 22.5, 22.5, 22.5, 22.5, 34.]);
        assert!(g.fx.iter().all(|f| !matches!(f.kind, 2 | 14)));
    }

    #[test]
    fn late_lone_boss_takes_seven_real_hits_with_the_strongest_last() {
        let mut g = Game::new(7);
        g.enemies.retain(|e| e.kind == 4);
        g.step(DT, Vec2::ZERO, false, Some(2), None, false);
        tick(&mut g, 100);
        assert!(g.fx.iter().all(|f| f.kind == 2));
        g.enemies[0].pos = vec2(0., 8.);
        tick(&mut g, 1);
        assert_eq!(g.enemies[0].hp, stone_hp());
        assert!(g.fx.iter().any(|f| f.kind == 14 && f.age == 0.));
        let mut hits = vec![];
        let mut last = stone_hp();
        for _ in 0..130 {
            tick(&mut g, 1);
            let hp = g.enemies[0].hp;
            if hp < last {
                hits.push(last - hp);
                last = hp;
            }
            for f in &g.fx {
                assert!(!matches!(f.kind, 10..=13));
                if f.kind == 14 && f.palm.x == 6. {
                    assert!(f.palm.y > 1.95);
                }
            }
        }
        assert_eq!(hits, [22.5, 22.5, 22.5, 22.5, 22.5, 22.5, 34.]);
        assert_eq!((g.enemies[0].frozen, g.enemies[0].shocked), (0., 0.));
    }

    #[test]
    fn reserves_distinct_living_targets_and_ignores_out_of_range() {
        let mut g = Game::new(7);
        g.enemies.truncate(4);
        for (e, x) in g.enemies.iter_mut().zip([-2., 0., 2., 28.]) {
            e.pos = vec2(x, 8.);
            e.home = e.pos;
            e.hp = 40.;
        }
        g.enemies[2].hp = 0.;
        g.step(DT, Vec2::ZERO, false, Some(2), None, false);
        tick(&mut g, 114);
        assert_eq!(g.volley.next, 2);
        assert_ne!(g.volley.fired[0], g.volley.fired[1]);
        assert_eq!(g.fx.iter().filter(|f| f.kind == 2).count(), 5);
    }
}
