//! Ember Volley. Each live orb keeps its own flicker through the transition
//! from its circular path into a projectile. The simulation supplies the head.
use super::*;

const CRIMSON: Color = Color::new(0.80, 0.032, 0.005, 1.);
const FLAME: Color = Color::new(1., 0.49, 0.045, 1.);
const MOLTEN: Color = Color::new(1., 0.79, 0.24, 1.);
const PITCH: f32 = 0.61566;
const CHEST: f32 = 1.;

fn flight(f: &Fx, hero: Vec2, u: f32) -> Vec2 {
    let h = f.palm.y + (CHEST - f.palm.y) * u + 1.35 * u * (1. - u);
    crate::project(f.from.lerp(f.to, u) - hero) + UP * (h * PITCH)
}

impl Batch {
    pub(super) fn fireball(&mut self, g: &Game, f: &Fx) {
        let flying = f.kind == 14;
        let id = f.palm.x as u32;
        let seed = 3011 + 139 * id;
        let size = if id == 6 { 1.25 } else { 1. };
        let time = g.t + noise(seed) * 9.;
        let arm = f.to - f.from;
        // Continue to show the embers already shed around the caster while
        // the first part of the new trail grows out of the release point.
        // A fireball carries how long it had circled, so a new cast of the
        // spell cannot disturb one that is already in the air.
        let orbit_time = if flying { f.circled } else { f.age };
        // An unspent core shrinks away when its time is up: nothing pops,
        // and nothing is left behind in the air or on the ground.
        let left = f.ember();
        let spin = if flying {
            orbit_time * 3.3 + TAU * f.palm.x / 7.
        } else {
            arm.y.atan2(arm.x)
        };
        let reach = if flying { 1.75 } else { arm.length() };
        let origin = if flying {
            f.from - polar(spin) * reach
        } else {
            f.from
        };
        let trail = if flying { 0.172 } else { 0.193 };
        let point = |ago: f32| {
            if flying && ago <= f.age {
                return flight(f, g.pos, ((f.age - ago) / f.life).clamp(0., 1.));
            }
            if ago == 0. {
                return crate::project(f.to - g.pos) + UP * (f.palm.y * PITCH);
            }
            let lag = if flying { ago - f.age } else { ago };
            let age = (orbit_time - lag).max(0.);
            let angle = spin - 3.3 * lag;
            let growth = age.min(0.22) / orbit_time.clamp(0.001, 0.22);
            let bob = (angle * 2. + age * 2.).sin() - (spin * 2. + orbit_time * 2.).sin();
            let height = f.palm.y + 0.18 * bob;
            crate::project(origin - g.pos + polar(angle) * (reach * growth)) + UP * (height * PITCH)
        };
        let head = point(0.);
        let forward = (head - point(0.014)).try_normalize().unwrap_or(UP);
        let side = vec2(-forward.y, forward.x);
        let scale = size
            * (1. + 0.043 * (time * 17.).sin())
            * (0.45 + 0.55 * (orbit_time / 0.125).clamp(0., 1.))
            * (0.35 + 0.65 * left);
        let count = if flying { 21 } else { 14 };
        let ground = if flying {
            f.from.lerp(f.to, f.age / f.life)
        } else {
            f.to
        };
        self.piece(
            0,
            crate::project(ground - g.pos),
            Vec2::X * 0.41,
            0.26,
            FLAME,
            0.18 * left,
        );
        // Red outer flame, then separate moving tongues and rising sparks.
        for i in (0..count).rev() {
            let v = i as f32 / count as f32;
            if !flying && v * trail > f.age {
                continue;
            }
            let curl = (v * 10. - 16. * time).sin() * 0.1 * v;
            let p = point(v * trail) + side * curl + UP * (0.25 * v * v);
            let hot = (1. - v) * left;
            let width = scale * (0.1 + 0.17 * (1. - v));
            self.glow(p, width * 1.42, CRIMSON, hot * 0.36);
            let split = (time * 13. - 12. * v).cos() * 0.11 * v;
            self.glow(p + side * split, width * 0.94, FLAME, hot * 0.96);
            let tongue = (time * 14. - v * 16.).sin() * v * 0.19;
            self.glow(p + side * tongue, width * 0.52, MOLTEN, hot * (1. - v));
        }
        for i in 0..18 {
            let key = seed + i * 7;
            let v = (g.t * (2.9 + noise(key) * 1.6) + noise(key + 1)).fract();
            if !flying && v * trail > f.age {
                continue;
            }
            let drift = (noise(key + 2) - 0.5) * (0.13 + v * 0.62);
            let p = point(trail * v) + side * drift + UP * (v * v * noise(key + 3) * 0.56);
            let alpha = (1. - v * v) * (10. * v).min(1.) * left;
            self.piece(
                0,
                p,
                forward * (0.047 + 0.083 * noise(key + 4)),
                0.023 + 0.016 * noise(key + 5),
                if i % 3 == 0 { MOLTEN } else { AMBER },
                alpha,
            );
        }
        // Overlapping hot lobes give the core an irregular, breathing edge.
        self.glow(head, 0.58 * scale, CRIMSON, 0.56 * left);
        for i in 0..7 {
            let key = seed + 53 * i;
            let dir = polar(noise(key) * TAU + 5. * time);
            let p = head + dir * scale * (0.087 + 0.033 * (17. * time + i as f32).sin());
            self.glow(p, 0.178 * scale, FLAME, 0.92 * left);
            self.glow(p, 0.107 * scale, MOLTEN, 0.82 * left);
        }
        self.glow(head, 0.224 * scale, FLAME, left);
        self.glow(head, 0.169 * scale, MOLTEN, left);
        self.glow(head, 0.113 * scale, PEARL, left);
        self.glow(head + forward * 0.022, 0.062 * scale, WHITE, left);
    }

    pub(super) fn fire_hit(&mut self, at: Vec2, f: &Fx, seed: u32) {
        let u = (f.age / f.life).clamp(0., 1.);
        let lift = 1. - u;
        let center = at + UP * (PITCH * CHEST);
        let flare = lift * lift;
        let size = if f.palm.x == 6. { 1.32 } else { 1. };
        self.glow(center, 1.48 * size, CRIMSON, 0.73 * flare);
        for i in 0..11 {
            let key = seed + i * 19;
            let curl = (u * 9. + i as f32).sin();
            let dir = polar(noise(key) * TAU + curl * 0.29);
            let p = center
                + dir * size * (0.12 + u * (0.24 + noise(key + 1) * 0.59))
                + UP * (u * (0.38 + 0.80 * noise(key + 2)));
            self.glow(p, 0.50 * lift, FIRE, lift);
            self.glow(p + UP * (0.095 * u), 0.29 * lift, AMBER, flare);
        }
        for i in 0..23 {
            let key = seed + 177 + i * 13;
            let velocity = polar(noise(key) * TAU) * (0.55 + noise(key + 1) * 1.22) + UP * 0.44;
            let p = center + velocity * (u * size) + Vec2::Y * (0.94 * u * u);
            let dir = (velocity + Vec2::Y * (1.88 * u)).normalize_or_zero();
            self.piece(0, p, dir * (0.035 + 0.16 * lift), 0.044, AMBER, lift);
            self.glow(p, 0.052, PEARL, lift);
        }
        self.glow(center, 0.94 * lift * size, MOLTEN, flare);
        self.glow(center, 0.52 * lift * size, PEARL, flare);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_seven_hot_cores_follow_the_running_mage_with_aegis() {
        let mut g = Game::new(7);
        g.enemies.clear();
        for i in 0..57 {
            let spell = match i {
                0 => Some(0),
                1 => Some(2),
                _ => None,
            };
            g.step(1. / 60., Vec2::Y, true, spell, None, false);
        }
        let mut batch = Batch::new(None);
        let center = vec2(720., 340.);
        let ppm = 60.;
        batch.compose(&g, center, ppm, center * 2.);
        assert!(g.shield > 0. && batch.used < GROUP * 2);
        let mut count = 0;
        for core in g.fx.iter().filter(|f| f.kind == 2) {
            count += 1;
            let start = crate::project(core.to - g.pos) + UP * (PITCH * core.palm.y);
            let white_core = batch.groups.iter().any(|mesh| {
                mesh.vertices.chunks_exact(4).any(|v| {
                    let p = (v[0].position + v[2].position).truncate() * 0.5;
                    v[0].color == [255; 4] && p.distance(center + start * ppm) < 2.
                })
            });
            assert!(white_core, "missing hot center {}", core.palm.x);
            let mut shot = *core;
            shot.from = core.to;
            shot.to = g.pos + vec2(2., -4.);
            assert!(flight(&shot, g.pos, 0.).distance(start) < 0.0001);
            let end = crate::project(shot.to - g.pos) + UP * (PITCH * CHEST);
            assert!(flight(&shot, g.pos, 1.).distance(end) < 0.0001);
        }
        assert_eq!(count, 7);
    }

    #[test]
    fn unspent_cores_stay_whole_for_fifteen_seconds_then_shrink_away_without_a_pop() {
        let mut g = Game::new(7);
        g.enemies.clear();
        g.step(1. / 60., Vec2::ZERO, false, Some(2), None, false);
        while g.fx.is_empty() {
            g.step(1. / 60., Vec2::ZERO, false, None, None, false);
        }
        let mut batch = Batch::new(None);
        batch.seen = Some(Vec::new());
        // The frame drawn this long after the cores appeared: how many cores
        // show their white-hot centre, the widest particle, all the light
        // drawn, and how many particles there are.
        let mut look = |seconds: f32| {
            while g.t - g.released_at[2] < seconds - 0.5 / 60. {
                g.step(1. / 60., Vec2::ZERO, false, None, None, false);
            }
            batch.compose(&g, vec2(960., 621.), 80., vec2(1920., 1080.));
            let seen = batch.seen.as_deref().unwrap();
            let hot = g
                .fx
                .iter()
                .filter(|core| {
                    let at = crate::project(core.to - g.pos) + UP * (PITCH * core.palm.y);
                    seen.iter()
                        .any(|q| q.alpha > 0.95 && q.reach < 0.09 && q.at.distance(at) < 0.04)
                })
                .count();
            let widest = seen.iter().map(|q| q.reach).fold(0., f32::max);
            let light = seen.iter().map(|q| q.alpha).sum::<f32>();
            (hot, widest, light, batch.used)
        };
        // Whole and white-hot from the first second to the last.
        let early = look(1.);
        for seconds in [5., 10., 14.9] {
            let now = look(seconds);
            assert_eq!(now.0, 7, "{seconds} s");
            assert!(now.2 > early.2 * 0.85 && now.3 >= early.3 - 30, "{seconds} s: {now:?}");
        }
        // Then each frame is dimmer and no larger than the one before: no
        // flash, no burst, nothing new.
        let mut last = look(14.9);
        for seconds in [15.06, 15.12, 15.18, 15.23] {
            let now = look(seconds);
            assert!(now.2 < last.2 * 0.9, "{seconds} s: {now:?} after {last:?}");
            // (A spark or two may pass the edge of sight between frames.)
            assert!(now.1 <= last.1 && now.3 <= last.3 + 3, "{seconds} s: {now:?}");
            last = now;
        }
        assert!(last.2 < early.2 * 0.2);
        // Nothing at all is left, in the air or on the ground.
        assert_eq!(look(15.3).3, 0);
    }
}
