#[path = "../../android-play/src/battle.rs"]
pub mod battle;
#[path = "../../android-play/src/sparks.rs"]
pub mod sparks;
#[path = "../../android-play/src/unpack.rs"]
pub mod unpack;
pub fn project(p: macroquad::prelude::Vec2) -> macroquad::prelude::Vec2 {
    p * macroquad::prelude::vec2(1., -0.788)
}
#[path = "../../android-play/src/land.rs"]
pub mod land;

#[test]
fn walk_the_valley() {
    use macroquad::prelude::Vec2;
    let mut g = battle::Game::new(7);
    let mut previous = g.pos;
    let mut stuck = 0;
    let mut jog = 0;
    let mut side = Vec2::X;
    let mut minimum: f32 = g.hp;
    let mut guardians = g.enemies.iter().filter(|e| e.kind >= 3).count();
    let mut cleared_at = None;
    for frame in 0..(60 * 240) {
        // Hunt the nearest guardian. Once the last has fallen the run stays
        // open: walk to the nearest drop until the ground is bare.
        let nearest = |points: &mut dyn Iterator<Item = Vec2>| {
            points.min_by(|a, b| {
                a.distance_squared(g.pos)
                    .total_cmp(&b.distance_squared(g.pos))
            })
        };
        let cleared = g.cleared();
        let goal = if cleared {
            nearest(&mut g.loot.iter().filter(|l| !l.is_find()).map(|l| l.pos))
        } else {
            nearest(
                &mut g
                    .enemies
                    .iter()
                    .filter(|e| e.hp > 0. && e.kind >= 3)
                    .map(|e| e.pos),
            )
        };
        let near = g
            .enemies
            .iter()
            .filter(|e| e.hp > 0.)
            .map(|e| e.pos.distance(g.pos))
            .fold(f32::INFINITY, f32::min);
        let wish = goal.map_or(Vec2::ZERO, |p| (p - g.pos).normalize_or_zero());
        let mut mv = if near < 7.5 && !cleared { Vec2::ZERO } else { wish };
        if jog > 0 {
            mv = side;
            jog -= 1;
        }
        let cast = if near < 11. && !cleared {
            [0, 4, 2, 1, 5, 3]
                .into_iter()
                .find(|&s| g.cd[s] < 0.001 && (![1, 5].contains(&s) || near < 5.))
        } else {
            None
        };
        g.step(1. / 60., mv, true, cast, None, false);
        minimum = minimum.min(g.hp);
        if mv != Vec2::ZERO && previous.distance(g.pos) < 0.02 {
            stuck += 1;
        } else {
            stuck = 0;
        }
        if stuck == 6 {
            side = Vec2::new(wish.y, -wish.x);
            jog = 16;
            stuck = 0;
        }
        let remaining = g
            .enemies
            .iter()
            .filter(|e| e.kind >= 3 && e.hp > 0.)
            .count();
        if remaining != guardians {
            eprintln!(
                "t={:.2} position={:?} HP={} bag={:?} remaining={remaining}",
                g.t, g.pos, g.hp, g.bag
            );
            guardians = remaining;
            if remaining == 0 {
                // The pinned reference: the tick the last guardian fell.
                eprintln!(
                    "t={:.2} position={:?} minimum HP={} bag={:?} guardians={guardians}",
                    g.t, g.pos, minimum, g.bag
                );
                assert!(g.cleared(), "the run must stay open for the loot");
                cleared_at = Some(g.t);
            }
        }
        previous = g.pos;
        if g.result != 0 || frame == 60 * 240 - 1 {
            break;
        }
    }
    eprintln!(
        "finished t={:.2} position={:?} minimum HP={} bag={:?} drops left={} result={}",
        g.t,
        g.pos,
        minimum,
        g.bag,
        g.drops_left(),
        g.result
    );
    assert!(cleared_at.is_some(), "the guardians were not all felled");
    assert_eq!(g.result, 1);
    assert_eq!(g.drops_left(), 0);
}
