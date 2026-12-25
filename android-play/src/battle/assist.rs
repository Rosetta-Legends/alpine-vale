//! Automatic spell targets. Explicit taps and stick directions stay in Game::aim.
use super::*;

pub(super) const SKY_RADIUS: [f32; 6] = [0., 0., 0., 0., 5.2, 3.6];

// Preserve the original ordering for a single target and for equal coverage.
pub(super) fn priority(enemy: &Enemy, distance: f32) -> f32 {
    distance
        + if distance < 3. {
            0.
        } else if enemy.kind >= 3 {
            3.
        } else {
            10.
        }
}

impl Game {
    pub(super) fn assisted_target(&self, slot: usize) -> Option<usize> {
        let range = *RANGE.get(slot)?;
        if range == 0. {
            return None;
        }
        let mut best = None;
        let mut best_key = (true, f32::INFINITY, f32::INFINITY, usize::MAX);
        for e in &self.enemies {
            let d2 = e.pos.distance_squared(self.pos);
            if e.hp <= 0. || d2 > range * range {
                continue;
            }
            let direct = priority(e, d2.sqrt());
            let cost = if SKY_RADIUS[slot] > 0. {
                self.sky_cost(e, direct, slot)
            } else {
                direct
            };
            // A lethal projectile is a soft exclusion. Keep the old fallback
            // when nothing else is in range, including a lone guardian.
            let covered = slot == 3 && self.incoming_lethal(e);
            let key = (covered, cost, direct, e.id);
            if key < best_key {
                best_key = key;
                best = Some(e.id);
            }
        }
        best
    }

    fn sky_cost(&self, centre: &Enemy, direct: f32, slot: usize) -> f32 {
        // Score the priority of the most dangerous enemy we can cover,
        // even if a different body makes a better centre for the strike.
        // Each additional link is worth six metres of targeting distance.
        let mut urgent = direct;
        let mut links = 0;
        for e in &self.enemies {
            if e.hp <= 0.
                || e.id == centre.id
                || e.pos.distance_squared(centre.pos) > SKY_RADIUS[slot].powi(2)
                || (slot == 5 && e.pos.distance_squared(self.pos) > RANGE[slot].powi(2))
            {
                continue;
            }
            urgent = urgent.min(priority(e, e.pos.distance(self.pos)));
            links += 1;
        }
        urgent - 6. * links.min(if slot == 5 { 2 } else { 10 }) as f32
    }

    pub(super) fn lightning_strike(&mut self, mut skill: Cast) -> bool {
        if skill.assisted
            && !self
                .target(skill.target)
                .is_some_and(|e| e.pos.distance_squared(self.pos) <= RANGE[5].powi(2))
        {
            skill.target = self.assisted_target(5);
            let Some(enemy) = self.target(skill.target) else {
                return false;
            };
            skill.point = enemy.pos;
        }
        let mut struck = [None; 3];
        for i in 0..struck.len() {
            let target = self
                .enemies
                .iter()
                .filter(|e| {
                    e.hp > 0.
                        && !struck.contains(&Some(e.id))
                        && e.pos.distance_squared(self.pos) <= RANGE[5].powi(2)
                        && e.pos.distance_squared(skill.point) <= SKY_RADIUS[5].powi(2)
                })
                .min_by_key(|e| {
                    (
                        Some(e.id) != skill.target,
                        priority(e, e.pos.distance(self.pos)).to_bits(),
                        e.id,
                    )
                });
            let Some(e) = target else {
                break;
            };
            let id = e.id;
            struck[i] = Some(id);
            let bolt = Fx::new(5, self.pos, e.pos, 0.48, 1.5);
            let serial = bolt.id;
            self.fx.push(bolt);
            self.strike(id, DAMAGE[5], Element::Shock, 5, serial, None);
        }
        struck[0].is_some()
    }

    pub(super) fn incoming_lethal(&self, enemy: &Enemy) -> bool {
        let mut remaining = enemy.hp;
        for fx in &self.fx {
            let Contact::Projectile {
                target: Some(id),
                damage,
            } = fx.contact
            else {
                continue;
            };
            if id != enemy.id || fx.age >= fx.life {
                continue;
            }
            let brittle = fx.kind == 12 && enemy.frozen > fx.life - fx.age;
            remaining -= enemy.damage_taken(damage, brittle);
            if remaining <= 0. {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(points: &[Vec2]) -> Game {
        let mut g = Game::new(7);
        g.enemies.truncate(points.len());
        for (e, &pos) in g.enemies.iter_mut().zip(points) {
            e.pos = pos;
            e.hp = 40.;
            e.kind = 1;
        }
        g
    }

    #[test]
    fn sky_spells_use_their_own_link_radius_and_keep_explicit_aim() {
        let mut g = field(&[vec2(0., 4.), vec2(0., 8.), vec2(0., 12.)]);
        assert_eq!(g.assisted_target(5), Some(0));
        assert_eq!(g.assisted_target(4), Some(1));
        assert_eq!(g.aim(4, Some(g.enemies[2].pos)).target, Some(2));
        g.enemies[2].hp = 0.;
        assert_eq!(g.assisted_target(4), Some(0));
    }

    #[test]
    fn a_centre_can_cover_a_close_attacker_and_a_guardian() {
        let mut g = field(&[vec2(0., 2.), vec2(0., 5.), vec2(0., 8.)]);
        g.enemies[2].kind = 3;
        assert_eq!(g.assisted_target(5), Some(1));
        assert_eq!(g.assisted_target(3), Some(0));
        g.enemies[0].hp = 0.;
        assert_eq!(g.assisted_target(5), Some(2));
        assert_eq!(g.assisted_target(3), Some(2));
    }

    #[test]
    fn lightning_strikes_at_most_three_live_in_range_targets_from_above() {
        let mut g = field(&[
            vec2(0., 15.),
            vec2(1., 14.),
            vec2(-1., 14.),
            vec2(0., 13.),
            vec2(0., 16.5),
            vec2(1., 13.),
        ]);
        for e in &mut g.enemies {
            e.hp = 140.;
        }
        g.enemies[4].kind = 4;
        g.enemies[5].hp = 0.;
        let cast = g.aim(5, Some(g.enemies[0].pos));
        g.launch(cast, Vec2::Y);
        assert_eq!(g.fx.iter().filter(|f| f.kind == 5).count(), 3);
        // The strike is instant: nothing is left in flight, only what is drawn.
        assert!(g
            .fx
            .iter()
            .all(|f| matches!(f.contact, Contact::Visual | Contact::Mark { .. })));
        assert_eq!(g.enemies[0].hp, 52.);
        assert_eq!(g.enemies.iter().filter(|e| e.hp == 52.).count(), 3);
        assert_eq!(g.enemies[4].hp, 140.);
        assert_eq!(g.enemies[5].shocked, 0.);
        for f in g.fx.iter().filter(|f| f.kind == 5) {
            assert!(g.enemies.iter().any(|e| e.pos == f.to && e.shocked > 0.));
        }
        let mut distant = field(&[vec2(0., 17.)]);
        let cast = distant.aim(5, None);
        distant.launch(cast, Vec2::Y);
        assert!(distant.fx.is_empty());
    }

    #[test]
    fn lightning_rechecks_at_release_and_empty_casts_are_free() {
        let mut g = field(&[vec2(0., 20.)]);
        let cast = g.aim(5, None);
        g.cd[5] = 0.8;
        g.launch(cast, Vec2::Y);
        assert_eq!(g.cd[5], 0.);
        assert!(g.released_at[5] < 0.);
        assert_eq!(g.strike_missed_at, g.t);
        g.enemies[0].pos = vec2(3., 4.);
        g.cd[5] = 0.8;
        g.launch(cast, Vec2::Y);
        assert_eq!(g.cd[5], 0.8);
        assert_eq!(g.released_at[5], g.t);
        assert!(g.fx.iter().any(|f| f.kind == 5 && f.to == vec2(3., 4.)));
    }

    #[test]
    fn assisted_aim_waits_for_enough_damage_to_finish_a_guardian() {
        for kind in [3, 4] {
            let mut g = field(&[vec2(0., 6.), vec2(0., 7.)]);
            g.enemies[0].kind = kind;
            let mut ice = Fx::new(3, g.pos, g.enemies[0].pos, 0.25, 0.18);
            ice.contact = Contact::Projectile { target: Some(0), damage: DAMAGE[3] };
            g.fx.push(ice);
            assert_eq!(g.assisted_target(3), Some(0));
            g.fx.push(ice);
            assert_eq!(g.assisted_target(3), Some(1));
        }
    }

    #[test]
    fn held_frost_redirects_only_when_in_flight_damage_is_lethal() {
        let mut g = field(&[vec2(0., 6.), vec2(0., 7.), vec2(0., 14.)]);
        let mut ice = Fx::new(13, g.pos, g.enemies[0].pos, 0.25, 0.18);
        ice.contact = Contact::Projectile {
            target: Some(0),
            damage: 22.,
        };
        g.fx.push(ice);
        assert_eq!(g.assisted_target(3), Some(0));
        g.fx.push(ice);
        assert_eq!(g.assisted_target(3), Some(1));
        assert_eq!(g.aim(3, Some(g.enemies[0].pos)).target, Some(0));
        g.enemies[1].hp = 0.;
        assert_eq!(g.assisted_target(3), Some(0));
        g.enemies[0].hp = 0.;
        assert_eq!(g.assisted_target(3), None);
    }
}
