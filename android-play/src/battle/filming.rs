//! Film scripting only: what a film may add to the field. Built only with
//! the `film` switch; none of it is in the game on a phone.
use super::*;

/// The lesser enemies a film camp may hold, by name. Guardians are not here.
pub const CAMP_ROLES: [&str; FOES.len()] = roster::ROLES;

/// The rules a film is checked against, as one line of its log.
pub fn rules() -> String {
    let hold = |boss: bool| {
        FOES.iter()
            .filter(|f| (f.kind >= 3) == boss)
            .map(|f| f.hold)
            .fold(f32::INFINITY, f32::min)
    };
    format!(
        "rules: touch {} reveal {} small_min {} guardian_min {}",
        pickup::TOUCH,
        pickup::REVEAL,
        hold(false),
        hold(true)
    )
}

impl Loot {
    /// Who left it: `monster`, `guardian` or `find`.
    pub fn origin(&self) -> &'static str {
        match self.source {
            Source::Monster => "monster",
            Source::Guardian => "guardian",
            Source::Exploration => "find",
        }
    }
}

impl Game {
    /// One more small camp around `at`, laid out like the game's own camps.
    /// `roles` names its enemies: `grunt`, `slinger`, `runner` (a fast grunt
    /// that hits harder) or `heavy` (a tougher slinger). Unknown names are
    /// left out and at most five are taken; a guardian can never be asked
    /// for. The camp sleeps until she is within 11 m, like any camp, and its
    /// kills and drops count like any camp's. Returns the camp's number, or
    /// `None` when no name is known or four film camps already stand.
    pub fn film_camp(&mut self, at: Vec2, roles: &[&str]) -> Option<usize> {
        let known: Vec<usize> = roles
            .iter()
            .filter_map(|name| roster::named(name))
            .take(5)
            .collect();
        if known.is_empty() {
            return None;
        }
        // The first camp number after the game's own that nobody holds yet.
        let camp = (FINAL + 1..CAMP_SLOTS).find(|&c| self.enemies.iter().all(|e| e.camp != c))?;
        for (role, (dy, dx)) in known.into_iter().zip(SLOTS) {
            Enemy::spawn(&mut self.enemies, camp, role, at + vec2(dx, dy));
        }
        Some(camp)
    }

    /// Every living guardian falls on this step the way a kill fells it: it
    /// plays its fall, leaves its drops and is counted, so the run is cleared
    /// as if she had felled them all. No spell is cast, so no hit is booked.
    /// Returns how many fell.
    pub fn film_fell_guardians(&mut self) -> usize {
        let mut fell = Vec::new();
        for e in self.enemies.iter_mut().filter(|e| e.hp > 0. && e.kind >= 3) {
            (e.hp, e.act, e.phase, e.awake, e.windup) = (0., 5, 0., false, 0.);
            fell.push((e.kind, e.pos));
        }
        // Their warnings still on the ground go out by themselves: a blow
        // whose owner is down never lands.
        for &(kind, pos) in &fell {
            self.drop_loot(kind, pos, false);
        }
        fell.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;

    #[test]
    fn felling_the_guardians_clears_the_run_and_leaves_their_drops() {
        let mut g = Game::new(7);
        let guardians = g.bosses;
        assert!(guardians >= 2 && !g.cleared() && g.drops_left() == 0);
        assert_eq!(g.film_fell_guardians(), guardians);
        assert!(g.cleared() && g.bosses == 0 && g.result == 0);
        // Each is down and playing its fall, as after a killing hit.
        let fallen = g.enemies.iter().filter(|e| e.kind >= 3);
        assert_eq!(fallen.clone().count(), guardians);
        assert!(fallen.clone().all(|e| e.hp == 0. && e.act == 5 && !e.awake));
        // Three drops for each guardian on the way and seven for the last.
        assert_eq!(g.drops_left(), (guardians - 1) * 3 + 7);
        // No spell was cast, so no hit is booked, and nothing is left to fell.
        assert!(g.struck.is_empty());
        assert_eq!(g.film_fell_guardians(), 0);
        // The run stays open on its drops until the player ends it.
        for _ in 0..30 {
            g.step(DT, Vec2::ZERO, false, None, None, false);
        }
        assert!(g.cleared());
        g.finish();
        assert_eq!(g.result, 1);
    }

    #[test]
    fn a_film_camp_sleeps_until_she_is_near_and_never_holds_a_guardian() {
        let mut g = Game::new(7);
        let (before, guardians) = (g.enemies.len(), g.bosses);
        // In the long run between the first two camps of the trail.
        let at = vec2(0., 44.);
        assert_eq!(g.film_camp(at, &[]), None);
        assert_eq!(g.film_camp(at, &["brute", "stonewarden", "guardian", "x"]), None);
        assert_eq!(g.enemies.len(), before);
        let asked = ["grunt", "runner", "brute", "slinger", "heavy", "grunt", "grunt"];
        let camp = g.film_camp(at, &asked).unwrap();
        assert_eq!(camp, FINAL + 1 + hordes::COUNT);
        let new = &g.enemies[before..];
        assert_eq!(new.iter().map(|e| e.role).collect::<Vec<_>>(), [0, 2, 1, 3, 0]);
        for (i, e) in new.iter().enumerate() {
            assert_eq!((e.id, e.camp, e.awake), (before + i, camp, false));
            assert!(e.kind < 3 && e.hp == e.max && e.pos.distance(at) < 5.);
        }
        // Far away it sleeps where it stands.
        let home: Vec<Vec2> = new.iter().map(|e| e.pos).collect();
        for _ in 0..90 {
            g.step(DT, Vec2::ZERO, false, None, None, false);
        }
        let new = &g.enemies[before..];
        assert!(new.iter().zip(&home).all(|(e, &h)| !e.awake && e.pos == h));
        // Within 11 m it wakes and comes for her, like any camp.
        g.pos = ground(at - Vec2::Y * 9.);
        for _ in 0..30 {
            g.step(DT, Vec2::ZERO, false, None, None, false);
        }
        let new = &g.enemies[before..];
        assert!(new.iter().all(|e| e.awake));
        assert!(new.iter().zip(&home).any(|(e, &h)| e.pos != h));
        // Its kills are ordinary kills and it adds no guardian to the run.
        let ids: Vec<usize> = new.iter().map(|e| e.id).collect();
        for id in ids {
            g.strike(id, 999., Element::Ice, 3, 0, None);
        }
        assert_eq!(g.struck.iter().filter(|s| s.killed).count(), 5);
        assert!(g.enemies[before..].iter().all(|e| e.hp == 0. && e.act == 5));
        assert_eq!((g.bosses, g.cleared()), (guardians, false));
        // A film may add four camps in all.
        for n in 2..=4 {
            assert_eq!(g.film_camp(at + Vec2::X * 9. * n as f32, &["grunt"]), Some(FINAL + hordes::COUNT + n));
        }
        assert_eq!(g.film_camp(at, &["grunt"]), None);
    }
}
