//! Shared by both Alpine Vale playtests. Preview inventory only. Neither
//! a map seed nor a client-reported bag is an entitlement to account items.
use super::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reward {
    Minute,
    Gems(u32),
    RandomTeleport,
}

use Reward::*;

// Each entry corresponds to 1, 2, ... 10 placements. Roll once per map.
const COUNTS: [u32; 10] = [10, 21, 25, 18, 11, 7, 4, 2, 1, 1];
// General speedup_1m and random_teleport carry catalog costs of 1 and
// 20 gems. Never roll a chest, pack, instant effect or combat bonus here.
const ITEMS: [(Reward, u32); 6] = [
    (Minute, 52),
    (Gems(2), 28),
    (Gems(5), 13),
    (Gems(10), 5),
    (Gems(20), 1),
    (RandomTeleport, 1),
];
const GEM_LIMIT: u32 = 20;
const BUDGET: u32 = 30;
const STREAM: u64 = 0x5641_4c45_4649_4e44;

impl Reward {
    fn cost(self) -> u32 {
        match self {
            Minute => 1,
            Gems(n) => n,
            RandomTeleport => 20,
        }
    }
}

// Trail junctions, side paths and quiet gaps in the groves. Coordinates
// are (right, forward) in metres. See the walkability tests in each game.
#[rustfmt::skip]
pub const SITES: [(i16,i16); 21] = [
    (-16,8), (16,9), (4,9),
    (-22,31), (-45,35), (41,30), (-2,47), (15,47),
    (30,68), (-21,70), (-2,80), (21,93), (-38,113),
    (43,107), (-18,110), (-5,121), (-23,133), (17,143),
    (37,149), (-38,157), (-8,170),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Find {
    pub right: i16,
    pub forward: i16,
    pub reward: Reward,
}

fn pick(rng: &mut Rng, weights: &[u32]) -> usize {
    let mut ticket = (rng.next() % u64::from(weights.iter().sum::<u32>())) as u32;
    for (i, &weight) in weights.iter().enumerate() {
        if ticket < weight {
            return i;
        }
        ticket -= weight;
    }
    unreachable!("nonempty draw")
}

pub fn roll(seed: u64) -> Vec<Find> {
    let mut rng = Rng(seed ^ STREAM);
    let count = 1 + pick(&mut rng, &COUNTS);
    let mut sites = SITES;
    let mut gems = 0;
    let mut remaining = BUDGET;
    let mut finds = Vec::with_capacity(count);
    for i in 0..count {
        // Give larger maps a find near one of the opening forks. All other
        // sites are drawn without replacement. Never put a jackpot at spawn.
        let limit = if i == 0 && count >= 3 { 3 } else { sites.len() };
        let j = i + (rng.next() % (limit - i) as u64) as usize;
        sites.swap(i, j);
        let (right, forward) = sites[i];
        // Reserve the cheapest possible find for each remaining spot.
        // Reweight the eligible rows so caps can never reduce the count.
        let available = remaining - (count - i - 1) as u32;
        let weights = ITEMS.map(|(item, weight)| {
            if item.cost() > available
                || (forward < 30 && item.cost() > 5)
                || matches!(item, Gems(n) if gems+n > GEM_LIMIT)
            {
                0
            } else {
                weight
            }
        });
        let reward = ITEMS[pick(&mut rng, &weights)].0;
        if let Gems(n) = reward {
            gems += n;
        }
        remaining -= reward.cost();
        finds.push(Find {
            right,
            forward,
            reward,
        });
    }
    finds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exploration_economy() {
        assert_eq!(COUNTS.iter().sum::<u32>(), 100);
        assert_eq!(ITEMS.iter().map(|r| r.1).sum::<u32>(), 100);
        let mut sizes = [0; COUNTS.len()];
        let mut histogram = [0; ITEMS.len()];
        let mut totals = [0u64; 4];
        let mut max_cost = 0;
        let n = 100_000;
        for seed in 0..n {
            let finds = roll(seed);
            if seed < 20 {
                assert_eq!(finds, roll(seed));
            }
            assert!((1..=10).contains(&finds.len()));
            sizes[finds.len() - 1] += 1;
            let mut gems = 0;
            let mut scrolls = 0;
            let mut cost = 0;
            for (i, f) in finds.iter().enumerate() {
                assert!(finds[..i]
                    .iter()
                    .all(|p| (p.right, p.forward) != (f.right, f.forward)));
                if f.forward < 30 {
                    assert!(f.reward.cost() <= 5);
                }
                histogram[ITEMS.iter().position(|r| r.0 == f.reward).unwrap()] += 1;
                cost += f.reward.cost();
                match f.reward {
                    Minute => totals[0] += 1,
                    Gems(v) => gems += v,
                    RandomTeleport => scrolls += 1,
                }
            }
            assert!(gems <= GEM_LIMIT && scrolls <= 1 && cost <= BUDGET);
            max_cost = max_cost.max(cost);
            totals[1] += u64::from(gems);
            totals[2] += scrolls;
            totals[3] += u64::from(cost);
        }
        assert!(totals[1] < 6 * n && totals[3] < 10 * n);
        for (hits, percent) in sizes.iter().zip(COUNTS) {
            assert!((f64::from(*hits) * 100. / n as f64 - f64::from(percent)).abs() < 0.55);
        }
        assert!(histogram.iter().all(|&v| v > 0));
        println!("maps {n} sizes {sizes:?} items {histogram:?} totals [minutes, gems, teleports, catalog value] {totals:?} max {max_cost}");
        println!("example {:?}", roll(7));
    }
}
