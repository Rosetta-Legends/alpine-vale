//! Was the hit seen? A record of the particles drawn in a frame, and the
//! measure a film and the tests use: on the tick an enemy is hurt, the spell
//! that did it and its impact must both be drawn on that enemy.
//! Only films and tests read the record: the game itself never asks.
#![cfg_attr(not(any(test, feature = "film")), allow(dead_code))]
use super::*;
use crate::battle::Strike;

// Opacity at which a single particle clearly reads on the phone.
const VISIBLE: f32 = 0.25;
// A hit counts as shown when it is drawn this close to the body, in metres.
const REACH: f32 = 0.3;

// One drawn particle, kept only while a film or a test audits contacts.
#[derive(Clone, Copy)]
pub(super) struct Seen {
    pub(super) at: Vec2,
    pub(super) reach: f32,
    pub(super) alpha: f32,
    // Serial of the spell effect it belongs to, zero for everything else.
    pub(super) tag: u32,
}

// Metres from a point to a path of straight pieces.
fn gap(path: &[Vec2], at: Vec2) -> f32 {
    path.windows(2)
        .map(|s| {
            let d = s[1] - s[0];
            let u = ((at - s[0]).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.);
            (s[0] + d * u).distance(at)
        })
        .fold(f32::INFINITY, f32::min)
}

impl Batch {
    // Among the clearly drawn particles that `wanted` accepts: metres from the
    // nearest one to a body, and how many lie within reach of it. The body is
    // `path` (projected metres, feet to head) widened by `girth` either side.
    fn nearest(&self, path: &[Vec2], girth: f32, wanted: impl Fn(u32) -> bool) -> (f32, u32) {
        let (mut best, mut count) = (f32::INFINITY, 0);
        for q in self.seen.iter().flatten() {
            if q.alpha < VISIBLE || !wanted(q.tag) {
                continue;
            }
            let d = (gap(path, q.at) - girth - q.reach * 0.5).max(0.);
            best = best.min(d);
            count += u32::from(d <= REACH);
        }
        (best, count)
    }

    // How a hit was shown in the frame just composed: metres from the struck
    // body to the spell that dealt it and to its impact, and how many clear
    // impact particles sit on the body.
    fn judge(&self, g: &Game, s: &Strike) -> (f32, f32, u32) {
        let feet = crate::project(s.pos - g.pos);
        let head = feet + UP * (s.height * PITCH);
        let touch = crate::project(s.touch - g.pos);
        let by = |tag: u32| tag != 0 && tag == s.by;
        let (spell, _) = self.nearest(&[touch, feet, head], s.girth, by);
        let (mark, particles) = self.nearest(&[feet, head], s.girth, |tag| {
            tag != 0 && tag == s.mark
        });
        (spell, mark, particles)
    }
}

impl Sparks {
    /// Keep a record of every drawn particle so a film can audit contacts.
    pub fn audit(&self) {
        self.batch.borrow_mut().seen.get_or_insert_with(Vec::new);
    }

    /// After `draw`, with `audit` on: metres from the enemy's body (feet to
    /// `height` above them) to the nearest clearly visible particle of any of
    /// the mage's spells drawn this frame.
    pub fn contact(&self, g: &Game, enemy: Vec2, height: f32) -> f32 {
        let feet = crate::project(enemy - g.pos);
        let body = [feet, feet + UP * height];
        self.batch.borrow().nearest(&body, 0., |tag| tag != 0).0
    }

    /// After `draw`, with `audit` on: how the hit `s` was shown this frame.
    /// First the metres from the struck body to the nearest clear particle of
    /// the spell that dealt it, then to the nearest of the impact drawn for
    /// it. Zero is on the body. Infinity means it was not drawn at all.
    pub fn landed(&self, g: &Game, s: &Strike) -> (f32, f32) {
        let (spell, mark, _) = self.batch.borrow().judge(g, s);
        (spell, mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The frame a phone or a film draws: its size, where the mage stands on
    // it, and pixels per metre. Landscape, upright, and a small landscape.
    const CAMERAS: [(Vec2, Vec2, f32); 3] = [
        (Vec2::new(1920., 1080.), Vec2::new(960., 621.), 80.),
        (Vec2::new(1080., 1920.), Vec2::new(540., 1104.), 142.2),
        (Vec2::new(1440., 680.), Vec2::new(720., 391.), 50.37),
    ];
    const NAMES: [(usize, &str); 8] = [
        (19, "Ice shard"),
        (1, "Stormcrawl spark"),
        (14, "Ember Volley fireball"),
        (3, "Frost Bolt"),
        (13, "Frost shard"),
        (4, "Storm Crown strike"),
        (12, "Storm Crown link"),
        (5, "Lightning Strike"),
    ];
    const ORDERS: [[usize; 5]; 5] = [
        [4, 2, 1, 5, 3],
        [3, 1, 2, 5, 4],
        [2, 3, 5, 1, 4],
        [1, 5, 3, 4, 2],
        [5, 3, 4, 2, 1],
    ];

    // Whether the whole body, with room around it, is inside the frame.
    fn in_frame(g: &Game, s: &Strike, (bounds, centre, ppm): (Vec2, Vec2, f32)) -> bool {
        let feet = centre + crate::project(s.pos - g.pos) * ppm;
        let side = (s.girth + REACH) * ppm;
        feet.x >= side
            && feet.x <= bounds.x - side
            && feet.y <= bounds.y - REACH * ppm
            && feet.y - (s.height * PITCH + REACH) * ppm >= 0.
    }

    // The valley check's own player: walk at the nearest guardian, stand and
    // fight whatever comes within `hold` metres, the Aegis first and then the
    // spells in the given order.
    fn play(g: &mut Game, order: [usize; 5], hold: f32, mut judge: impl FnMut(&Game)) {
        let (mut previous, mut stuck, mut jog, mut side) = (g.pos, 0, 0, Vec2::X);
        for _ in 0..60 * 150 {
            let alive = || g.enemies.iter().filter(|e| e.hp > 0.);
            let Some(boss) = alive()
                .filter(|e| e.kind >= 3)
                .map(|e| e.pos)
                .min_by(|a, b| a.distance(g.pos).total_cmp(&b.distance(g.pos)))
            else {
                break;
            };
            let near = alive()
                .map(|e| e.pos.distance(g.pos))
                .fold(f32::INFINITY, f32::min);
            let wish = (boss - g.pos).normalize_or_zero();
            let mut mv = if near < hold { Vec2::ZERO } else { wish };
            if jog > 0 {
                mv = side;
                jog -= 1;
            }
            let ready = |s: usize| g.cd[s] < 0.001 && (s != 1 || near < 5.2);
            let cast = (near < 11.)
                .then(|| ready(0).then_some(0).or_else(|| order.into_iter().find(|&s| ready(s))))
                .flatten();
            g.step(1. / 60., mv, true, cast, None, false);
            judge(g);
            stuck = if mv != Vec2::ZERO && previous.distance(g.pos) < 0.02 {
                stuck + 1
            } else {
                0
            };
            if stuck == 6 {
                (side, jog, stuck) = (Vec2::new(wish.y, -wish.x), 16, 0);
            }
            previous = g.pos;
            if g.result != 0 {
                break;
            }
        }
    }

    // The owner's rule: no enemy is hurt, and above all none dies, without
    // the spell that did it drawn on that enemy on the same tick. Whole fights
    // are played on three seeds with every spell leading in turn, at two
    // stand-off distances, on each screen shape. Every hit on a visible enemy
    // is judged twice: on the tick its damage lands, and one tick later for a
    // phone or a film that draws every second tick.
    #[test]
    fn every_hit_is_drawn_on_its_enemy_on_the_tick_it_lands() {
        // Per spell: hits, kills, worst gap to the spell, worst gap to the
        // impact, fewest clear impact particles on the body.
        let mut table = [(0u32, 0u32, 0f32, 0f32, u32::MAX); 8];
        let mut faults: Vec<String> = Vec::new();
        let (mut hidden, mut most) = (0u32, 0usize);
        let mut batch = Batch::new(None);
        batch.seen = Some(Vec::new());
        for seed in [7u64, 11, 23] {
            for (o, order) in ORDERS.into_iter().enumerate() {
                for hold in [7.5, 3.] {
                    for camera in CAMERAS {
                        let (bounds, centre, ppm) = camera;
                        let mut g = Game::new(seed);
                        // Hits of the tick before, to be judged once more.
                        let mut again: Vec<(Strike, usize)> = Vec::new();
                        play(&mut g, order, hold, |g| {
                            if g.struck.is_empty() && again.is_empty() {
                                return;
                            }
                            batch.compose(g, centre, ppm, bounds);
                            most = most.max(batch.used);
                            let mut fault = |what: String, s: &Strike, row: usize| {
                                faults.push(format!(
                                    "seed {seed} order {o} hold {hold} {}x{} t={:.2} enemy {} {} by {}: {what}",
                                    bounds.x,
                                    bounds.y,
                                    g.t,
                                    s.id,
                                    if s.killed { "KILLED" } else { "hit" },
                                    NAMES[row].1
                                ));
                            };
                            for (mut s, row) in again.drain(..) {
                                // The body may have moved or been removed.
                                let Some(e) = g.enemies.iter().find(|e| e.id == s.id) else {
                                    continue;
                                };
                                s.touch += e.pos - s.pos;
                                s.pos = e.pos;
                                if !in_frame(g, &s, camera) {
                                    continue;
                                }
                                let (spell, mark, particles) = batch.judge(g, &s);
                                if mark > REACH || particles < 12 {
                                    let what = format!("one tick later its impact is {mark:.2} m away with {particles} clear particles");
                                    fault(what, &s, row);
                                }
                                // A ground spark has run on by then.
                                if spell > REACH && s.slot != 1 {
                                    fault(format!("one tick later the spell is {spell:.2} m away"), &s, row);
                                }
                            }
                            for s in &g.struck {
                                let by = g.fx.iter().find(|f| f.id == s.by);
                                let Some(row) = by.and_then(|f| NAMES.iter().position(|n| n.0 == f.kind)) else {
                                    panic!("a hit by spell slot {} names no drawn spell", s.slot);
                                };
                                if !in_frame(g, s, camera) {
                                    hidden += 1;
                                    continue;
                                }
                                let (spell, mark, particles) = batch.judge(g, s);
                                let line = &mut table[row];
                                line.0 += 1;
                                line.1 += u32::from(s.killed);
                                line.2 = line.2.max(spell.min(99.));
                                line.3 = line.3.max(mark.min(99.));
                                line.4 = line.4.min(particles);
                                if spell > REACH {
                                    fault(format!("the spell is {spell:.2} m from the body"), s, row);
                                }
                                if mark > REACH || particles < 12 {
                                    let what = format!("its impact is {mark:.2} m away with {particles} clear particles");
                                    fault(what, s, row);
                                }
                                let dead = g.enemies.iter().find(|e| e.id == s.id);
                                // A body broken by cold is gone at once: its pieces are the impact.
                                let broke = g.fx.iter().any(|f| f.id == s.mark && f.kind == 6 && f.age == 0.);
                                let began = |e: &crate::battle::Enemy| e.act == 5 && if broke { e.phase >= 1. } else { e.phase < 0.05 };
                                if s.killed && !dead.is_some_and(began) {
                                    fault("the death did not start on this tick".into(), s, row);
                                }
                                again.push((*s, row));
                            }
                        });
                    }
                }
            }
        }
        eprintln!("every hit on an enemy wholly in the frame, judged on the tick its damage landed and one tick later (3 seeds x 5 spell orders x 2 stand-off distances x 3 screens)");
        eprintln!("spell | hits | kills | worst gap from the body to the spell, m | worst gap to its impact, m | fewest clear impact particles on the body");
        for ((_, name), line) in NAMES.iter().zip(table) {
            eprintln!(
                "{name} | {} | {} | {:.2} | {:.2} | {}",
                line.0, line.1, line.2, line.3, line.4
            );
        }
        eprintln!("hits on enemies not wholly in the frame (not judged): {hidden}");
        eprintln!("most particles in one frame: {most} of {}", GROUP * GROUPS);
        for line in faults.iter().take(16) {
            eprintln!("{line}");
        }
        assert!(faults.is_empty(), "{} hits were not shown on their enemy", faults.len());
        // Every spell must have been put to the proof, kills included.
        for ((_, name), line) in NAMES.iter().zip(table) {
            assert!(line.0 > 0 && line.1 > 0, "{name} was never judged on a kill");
        }
    }

    // A boss row, five blows on the ward and a dozen kills in one tick: every
    // warning stays whole and no hit loses its mark.
    #[test]
    fn a_crowded_frame_keeps_every_warning_and_every_hit() {
        let (bounds, centre, ppm) = CAMERAS[0];
        let mut g = Game::new(7);
        g.step(1. / 60., Vec2::ZERO, false, Some(0), None, false);
        let template = *g.fx.iter().find(|f| f.kind == 0).unwrap();
        g.fx.clear();
        let mut extras = Vec::new();
        for i in 0..8 {
            let mut f = template;
            (f.radius, f.to) = (2.6, g.pos);
            if i < 5 {
                (f.kind, f.age, f.life) = (8, 0.05, 0.6);
                f.from = g.pos + polar(i as f32 * 1.3) * 5.;
            } else {
                (f.kind, f.age, f.life) = (7, 0.5, 1.);
                f.to += Vec2::X * (i as f32 - 6.) * 5.3;
            }
            extras.push(f);
        }
        // Park a dozen weak enemies in view and strike them with one cast.
        let mut parked = 0;
        for e in g.enemies.iter_mut().filter(|e| e.kind < 3).take(12) {
            e.pos = g.pos + vec2(-5.5 + parked as f32, 3. + (parked % 3) as f32);
            e.hp = 1.;
            parked += 1;
        }
        assert_eq!(parked, 12);
        let mut batch = Batch::new(None);
        batch.seen = Some(Vec::new());
        let mut floor = danger::Floor::bare();
        let (mut marked, mut cast) = (0, Some(4));
        let aim = g.pos + vec2(0., 4.);
        for _ in 0..90 {
            g.step(1. / 60., Vec2::ZERO, false, cast.take(), Some(aim), false);
            if g.struck.is_empty() {
                continue;
            }
            // The boss row and the five ward blows arrive on this same tick.
            let own = g.fx.len();
            g.fx.extend(extras.iter().copied());
            // The struck ground has a layer of its own that spells never touch.
            floor.compose(&g, centre, ppm, bounds);
            assert!(floor.used > 1500 && floor.used < danger::MOST, "{} grains", floor.used);
            let ends = batch.compose(&g, centre, ppm, bounds);
            g.fx.truncate(own);
            assert!(ends[1] - ends[0] > 2000, "the ward lost its blows");
            assert!(batch.used <= GROUP * GROUPS);
            for s in &g.struck {
                let (spell, mark, particles) = batch.judge(&g, s);
                assert!(
                    spell <= REACH && mark <= REACH && particles >= 12,
                    "enemy {}: spell {spell:.2} m, impact {mark:.2} m, {particles} particles",
                    s.id
                );
                marked += 1;
            }
        }
        assert!(marked >= 8, "only {marked} of the dozen were struck");
    }

    // Ember cores that circled for twelve seconds before anything walked in
    // still show their kills: the fireball and its burst are on the body on
    // the tick it dies.
    #[test]
    fn no_kill_without_its_seen_hit_after_the_cores_waited_twelve_seconds() {
        let (bounds, centre, ppm) = CAMERAS[0];
        let mut g = Game::new(7);
        let hero = g.pos;
        g.enemies.retain(|e| e.kind < 3 && e.pos.distance(hero) > 40.);
        g.enemies.truncate(5);
        assert_eq!(g.enemies.len(), 5);
        g.step(1. / 60., Vec2::ZERO, false, Some(2), None, false);
        while g.t - g.released_at[2] < 12. {
            g.step(1. / 60., Vec2::ZERO, false, None, None, false);
        }
        assert_eq!(g.fx.iter().filter(|f| f.kind == 2).count(), 7);
        for (i, e) in g.enemies.iter_mut().enumerate() {
            e.pos = hero + vec2(-4. + 2. * i as f32, 5.);
            e.hp = 40.;
        }
        let mut batch = Batch::new(None);
        batch.seen = Some(Vec::new());
        let mut kills = 0;
        for _ in 0..180 {
            g.step(1. / 60., Vec2::ZERO, false, None, None, false);
            if g.struck.is_empty() {
                continue;
            }
            batch.compose(&g, centre, ppm, bounds);
            for s in &g.struck {
                assert!(s.slot == 2 && s.killed, "enemy {} at t={:.2}", s.id, g.t);
                let (spell, mark, particles) = batch.judge(&g, s);
                assert!(
                    spell <= REACH && mark <= REACH && particles >= 12,
                    "enemy {}: fireball {spell:.2} m, burst {mark:.2} m, {particles} particles",
                    s.id
                );
                let body = g.enemies.iter().find(|e| e.id == s.id).unwrap();
                assert!(body.act == 5 && body.phase < 0.05, "the death came late");
                kills += 1;
            }
        }
        assert_eq!(kills, 5);
    }
}
