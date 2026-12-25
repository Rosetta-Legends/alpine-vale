//! After the last guardian falls the run stays open: its drops lie on the
//! ground like any others, and the player gathers them for as long as she
//! likes. The run ends once they are gathered, or when she says so.
use super::*;

const DT: f32 = 1. / 60.;

fn wait(g: &mut Game, frames: usize) {
    for _ in 0..frames {
        g.step(DT, Vec2::ZERO, false, None, None, false);
    }
}

fn guardians(g: &Game, main_first: bool) -> Vec<usize> {
    let mut bosses: Vec<_> = g.enemies.iter().filter(|e| e.kind >= 3).collect();
    bosses.sort_by_key(|e| (e.kind == 4) != main_first);
    bosses.into_iter().map(|e| e.id).collect()
}

// Fell every guardian from afar, the final one first or last.
fn clear(g: &mut Game, main_first: bool) {
    for id in guardians(g, main_first) {
        assert!(!g.cleared() && g.result == 0);
        // A second blow on a fallen guardian must not drop its loot again.
        g.hit(id, 9999., Element::Shock);
        assert!(g.target(Some(id)).is_none());
        g.hit(id, 9999., Element::Shock);
        wait(g, 1);
    }
}

#[test]
fn loot_arrow_takes_over_and_retargets_until_the_counter_is_zero() {
    for main_first in [true, false] {
        let mut g = Game::new(7);
        g.put(0, 5, vec2(0., 4.), 0., Source::Monster);
        assert!(g.next_drop().is_none());
        clear(&mut g, main_first);
        wait(&mut g, 75);
        while g.drops_left() != 0 {
            let item = g.next_drop().expect("a remaining drop has a bearing");
            assert!(!item.is_find());
            assert!(g.loot.iter().all(|p| p.is_find()
                || p.pos.distance_squared(g.pos) >= item.pos.distance_squared(g.pos)));
            let (uid, spot) = (item.uid, item.pos);
            g.pos = spot;
            g.step(DT, Vec2::ZERO, false, None, None, false);
            assert!(g.loot.iter().all(|p| p.uid != uid));
        }
        assert!(g.next_drop().is_none());
    }
}

#[test]
fn the_last_guardians_fall_leaves_the_run_open_and_its_drops_on_the_ground() {
    for main_first in [false, true] {
        let mut g = Game::new(7);
        let finds = g.loot.len();
        let minis = g.enemies.iter().filter(|e| e.kind == 3).count();
        clear(&mut g, main_first);
        assert!(g.cleared() && g.result == 0);
        // Nothing is swept into the bag: each guardian's drops lie where it fell.
        assert_eq!(g.bag, [0; 4]);
        assert_eq!(g.drops_left(), 7 + 3 * minis);
        assert_eq!(g.loot.len(), finds + 7 + 3 * minis);
        // However long she takes, the run stays open and nothing is lost.
        wait(&mut g, 60 * 30);
        assert!(g.cleared() && g.bag == [0; 4]);
        assert_eq!(g.drops_left(), 7 + 3 * minis);
        assert!(g.enemies.iter().all(|e| e.kind < 3));
    }
}

#[test]
fn walking_over_the_drops_gathers_them_and_the_run_ends_once_the_last_pickup_is_seen() {
    let mut g = Game::new(7);
    let minis = g.enemies.iter().filter(|e| e.kind == 3).count() as u32;
    clear(&mut g, false);
    let mut piles = 0;
    while let Some(drop) = g.loot.iter().find(|p| !p.is_find()).map(|p| p.pos) {
        assert!(g.cleared(), "the run ended with drops still on the ground");
        let before = g.drops_left();
        g.pos = drop;
        wait(&mut g, 60);
        assert!(g.drops_left() < before, "standing on a drop did not pick it up");
        piles += 1;
    }
    assert!(piles > minis as usize);
    assert_eq!(g.bag[1], 2 + minis);
    assert!(g.bag[0] >= 25 && g.bag[2] >= 2 && g.bag[3] >= 2);
    // The last pickup is still being shown: the run is open a little longer.
    let seen = g.pickup_at;
    assert!(g.cleared() && g.t - seen < FAREWELL);
    while g.result == 0 {
        assert!(g.t - seen < FAREWELL + 2. * DT, "the run did not end by itself");
        wait(&mut g, 1);
    }
    assert_eq!(g.result, 1);
    assert!(g.t - seen >= FAREWELL);
}

#[test]
fn finish_ends_a_cleared_run_at_once_and_leaves_the_ground_alone() {
    let mut g = Game::new(7);
    g.finish();
    assert_eq!(g.result, 0, "only a cleared run can be finished");
    clear(&mut g, true);
    let (bag, left) = (g.bag, g.loot.len());
    g.finish();
    assert_eq!((g.result, g.bag, g.loot.len()), (1, bag, left));
    assert!(!g.cleared());
    wait(&mut g, 80);
    assert_eq!((g.result, g.bag, g.loot.len()), (1, bag, left));
}

#[test]
fn older_drops_and_map_finds_survive_the_last_guardian() {
    let mut g = Game::new(7);
    let finds = g.loot.len();
    // Just out of reach of the start, and far from every map find.
    let old = ground(vec2(0., 4.4));
    assert!(old.length() > pickup::TOUCH + 0.5);
    g.put(0, 5, old, 0., Source::Monster);
    clear(&mut g, false);
    assert!(g.loot.iter().any(|p| p.pos == old && p.count == 5));
    assert_eq!(g.loot.iter().filter(|p| p.is_find()).count(), finds);
    g.pos = old;
    wait(&mut g, 30);
    assert_eq!(g.bag, [5, 0, 0, 0]);
    assert!(g.cleared());
}

#[test]
fn death_wins_a_tie_with_the_last_guardian() {
    let mut g = Game::new(7);
    let ids = guardians(&g, false);
    for (i, &id) in ids.iter().enumerate() {
        g.hit(id, 9999., Element::Shock);
        assert!(g.target(Some(id)).is_none());
        if i + 1 == ids.len() {
            g.hp = 0.;
        }
        wait(&mut g, 1);
    }
    assert_eq!((g.result, g.bag), (-1, [0; 4]));
    assert!(!g.cleared());
    g.finish();
    assert_eq!(g.result, -1);
}

#[test]
fn a_cleared_valley_stands_down_and_cannot_hurt_her() {
    let mut g = Game::new(7);
    // Stand in a camp until it is awake and swinging at her.
    let camp = g.enemies.iter().find(|e| e.kind < 3).unwrap().pos;
    g.pos = ground(camp - Vec2::Y * 2.);
    let mut ticks = 0;
    while !g.fx.iter().any(|f| matches!(f.kind, 7 | 20 | 21)) {
        wait(&mut g, 1);
        ticks += 1;
        assert!(ticks < 240, "the camp never attacked");
    }
    assert!(g.enemies.iter().any(|e| e.awake));
    clear(&mut g, false);
    let hp = g.hp;
    wait(&mut g, 1);
    // Every camp sleeps, the blows already on their way never land.
    assert!(g.enemies.iter().all(|e| !e.awake));
    assert!(g.fx.iter().all(|f| !matches!(f.kind, 7 | 20 | 21)));
    for _ in 0..60 * 20 {
        wait(&mut g, 1);
        assert!(g.hp >= hp && g.fx.iter().all(|f| !matches!(f.kind, 7 | 20 | 21)));
    }
    assert!(g.cleared() && g.enemies.iter().all(|e| !e.awake));
}
