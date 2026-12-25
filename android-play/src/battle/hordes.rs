//! The big mixed hordes on the road between the guardians, and the small
//! bands on the side trails, so she meets a fight every few seconds of
//! running. The first horde stands just ahead of where she starts. They are
//! camps like any other: asleep until she is near, and they never hold a
//! guardian. They draw from a number stream of their own and come after
//! everyone else, so the camps and guardians of a seed stay as they were.
use super::*;

/// Along the valley, across it, and how many stand there.
#[rustfmt::skip]
const HORDES: [(f32, f32, usize); 10] = [
    // On the road, between the game's own camps and clear of the map finds.
    (15., 0., 24), (34., -6., 20), (93., 1., 26), (134., 1., 32), (173., 8., 40),
    // On the trail to the left, and on the one to the right.
    (25., -38., 8), (74., -36., 8), (125., -36., 8), (76., 39., 8), (119., 33., 8),
];
pub(super) const COUNT: usize = HORDES.len();
/// Bodies stand about 1.5 m apart, the distance they keep in a fight.
const APART: f32 = 0.9;
const CLOSEST: f32 = 1.3;
/// A body one shard cannot break. They are at most a quarter of a horde and stand
/// this far apart, so a chain always finds its way round them.
const TOUGH: f32 = shatter::DAMAGE;
const SPREAD: f32 = 2.4;
/// Who stands in the first horde, over and over: the plain and the magical, so
/// the game opens on several kinds, and none of them fast.
const OPENING: [usize; 8] = [0, 6, 0, 9, 0, 12, 0, 1];
/// Who fills a place of each class when the pick would be one tough body too many.
const PLAIN: [usize; 4] = [0, 1, 10, 6];

/// Is this camp one of the hordes?
pub(super) fn holds(camp: usize) -> bool {
    (FINAL + 1..=FINAL + COUNT).contains(&camp)
}

/// The horde the game opens on, and the camp behind it, which often joins in.
/// They take turns for as long as anybody of that horde lives.
pub(super) fn opens(camp: usize) -> bool {
    camp == FINAL + 1 || camp == 0
}
/// Seconds they rest after a blow or a spell of theirs, longer after a harder
/// one, so that a new player wins with most of the health left, whichever
/// spell is used.
pub(super) fn breath(damage: f32) -> f32 {
    0.2 * damage
}

pub(super) fn add(seed: u64, first: usize, roster: &mut Vec<Enemy>) {
    let mut rng = Rng(seed ^ 0x484f_5244_4553);
    for (n, (along, across, count)) in HORDES.into_iter().enumerate() {
        // The first is a wide, shallow front that sleeps until she walks up.
        let (wide, deep, stray) = if n == 0 { (1.4, 0.62, 0.2) } else { (1., 1., 1.) };
        let middle = vec2(across + rng.jitter(stray), along + rng.jitter(stray));
        let turn = rng.unit() * TAU;
        let start = roster.len();
        let mut mix = roster::Mix::new(seed, first + n);
        // Those that shoot stand at the back; the first horde has no runners
        // and only two of them, as a new player meets it.
        let shooters = count / 8;
        for i in 0..count * 3 {
            let placed = roster.len() - start;
            if placed == count {
                break;
            }
            let way = Vec2::from_angle(turn + i as f32 * 2.399_963) * (APART * (i as f32 + 0.5).sqrt());
            let spot = ground(middle + way * vec2(wide, deep));
            // Clear of the map finds, which lie in quiet places.
            let find = |&(x, y): &(i16, i16)| spot.distance(vec2(x.into(), y.into())) < 8.2;
            if n > 0 && exploration::SITES.iter().any(find) {
                continue;
            }
            // Not on a tree's edge where another already stands.
            if roster[start..].iter().any(|e| e.pos.distance(spot) < CLOSEST) {
                continue;
            }
            let class = if placed + shooters >= count {
                if placed + 1 == count { 3 } else { 1 }
            } else if rng.unit() < 0.25 {
                2
            } else {
                0
            };
            let role = if n == 0 {
                OPENING[placed % OPENING.len()]
            } else {
                let tough = || roster[start..].iter().filter(|e| e.hp > TOUGH);
                let room = (tough().count() + 1) * 4 <= count && tough().all(|e| e.pos.distance(spot) >= SPREAD);
                // One that a whole Frost Bolt cannot break stands inside, never in
                // the outer row: there it would stop the chain before it began.
                let inside = spot.distance(middle) < 0.55 * APART * (count as f32).sqrt();
                let fits = |&r: &usize| FOES[r].hp <= TOUGH || (room && (inside || FOES[r].hp <= DAMAGE[3]));
                (0..4).map(|_| mix.pick(class)).find(fits).unwrap_or(PLAIN[class])
            };
            Enemy::spawn(roster, first + n, role, spot);
        }
    }
}

#[cfg(test)]
#[path = "hordes_tests.rs"]
mod tests;
