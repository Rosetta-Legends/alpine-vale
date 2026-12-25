//! The ice shatter chain. A cold spell that kills a lesser enemy breaks its
//! body on the tick of the hit, and the broken body throws up to six shards at
//! the enemies near it. A shard freezes whoever it strikes; if it kills them
//! they break too and throw their own, until the chain runs out.
//!
//! The rules that keep it fair:
//! - only cold kills break a body; every other death is a fall,
//! - a guardian never breaks and no shard ever seeks one,
//! - each link is weaker than the last and there are at most `LINKS`,
//! - one Frost Bolt breaks at most `BODIES` enemies,
//! - nothing here rolls a die or reads a serial number to decide anything, so
//!   the same seed and input always give the same chain.
use super::*;

/// Effect kind of a breaking body, and of a shard in flight.
pub const BREAK: usize = 6;
pub const SHARD: usize = 19;
/// How long the pieces of a body can lie there, in seconds. Their own
/// sheet says when each is gone: all by 1.5, so loot is easy to see.
const BREAK_LIFE: f32 = 1.8;
/// The approved shards (fx_engine::death_shards, "shards v3 star"): six from a
/// body, four metres, at this many metres a second, never quicker than this.
pub const SHARDS: usize = 6;
pub const REACH: f32 = 4.;
const SPEED: f32 = 10.5;
const MIN_FLIGHT: f32 = 0.3;
/// Seconds the grains of a shard that came down are drawn.
pub const LAND: f32 = 0.28;
/// Damage of the first link's shards, and what each further link keeps of it.
pub const DAMAGE: f32 = 46.;
pub const FALLOFF: f32 = 0.9;
/// The longest chain in links (the approved three, more for the big hordes),
/// and the most bodies one Frost Bolt can break.
pub const LINKS: u8 = 10;
pub const BODIES: u32 = 40;
/// Most shards in the air at once; past it only shards with a target fly.
const CROWD: usize = 60;

/// What an ice effect carries: the body it shows, and its place in a chain.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Ice {
    /// Which enemy broke, and the way it faced.
    pub kind: usize,
    pub dir: Vec2,
    /// The way a shard bursts out of the body, before it turns to its enemy.
    pub out: Vec2,
    /// A shard with somebody to strike, and how long one that has come down had flown.
    pub seeking: bool,
    pub flown: f32,
    /// Keys the pattern of a shard, in the air and where it comes down.
    pub seed: u32,
    /// Serial of the Frost Bolt that began the chain. Only ever compared.
    cast: u32,
    link: u8,
}

#[derive(Clone, Copy)]
struct Broken {
    pos: Vec2,
    ice: Ice,
}

#[derive(Default)]
pub(super) struct Chain {
    /// The chain the hit now being applied belongs to.
    now: Ice,
    /// Bodies broken on this tick, which throw their shards at its end.
    broken: Vec<Broken>,
    /// Bodies each running chain has broken so far.
    count: Vec<(u32, u32)>,
}

impl Chain {
    /// A projectile is about to deliver its hit: what it breaks is its chain's.
    pub fn carry(&mut self, f: &Fx) {
        self.now = f.ice;
        if f.kind == 3 {
            self.now.cast = f.id;
        }
    }

    pub fn link(&self) -> Ice {
        self.now
    }

    /// Does this hit break the body? Only cold, only a kill, never a guardian.
    pub fn breaks(killed: bool, cold: bool, kind: usize) -> bool {
        killed && cold && !(3..=4).contains(&kind)
    }

    /// The impact becomes the break itself: one event, one effect.
    pub fn shatter(&mut self, impact: &mut Fx, kind: usize, dir: Vec2) {
        impact.kind = BREAK;
        impact.life = BREAK_LIFE;
        impact.ice = Ice { kind, dir, ..self.now };
        self.broken.push(Broken {
            pos: impact.to,
            ice: impact.ice,
        });
    }

    /// The bolt that shattered its target leaves everyone the shards can
    /// reach to them. Its own split serves only those further out.
    pub fn split_from(&self, origin: Vec2) -> f32 {
        let near = |b: &Broken| b.pos.distance_squared(origin) < 0.01;
        if self.broken.iter().any(near) { REACH } else { 0. }
    }
}

impl Game {
    /// Every body broken on this tick throws its shards, once all of the
    /// tick's hits are in: nobody already dead or doomed is thrown at.
    pub(super) fn throw_shards(&mut self) {
        // A shard that came down on this tick leaves its grains there.
        for i in 0..self.fx.len() {
            let f = self.fx[i];
            if f.kind == SHARD && f.hold == LINGER {
                let mut grains = Fx::new(SHARD, f.from, f.to, LAND, f.radius);
                grains.ice = Ice { flown: f.life, ..f.ice };
                self.fx.push(grains);
            }
        }
        let mut broken = std::mem::take(&mut self.chain.broken);
        if self.chain.count.len() > 8 {
            let fx = &self.fx;
            self.chain.count.retain(|&(cast, _)| fx.iter().any(|f| f.ice.cast == cast));
        }
        for b in broken.drain(..) {
            let chain = &mut self.chain.count;
            let at = chain.iter().position(|c| c.0 == b.ice.cast).unwrap_or_else(|| {
                chain.push((b.ice.cast, 0));
                chain.len() - 1
            });
            chain[at].1 += 1;
            // Shards already on their way count, so the cap is never passed.
            let flying = |f: &&Fx| f.kind == SHARD && f.ice.cast == b.ice.cast && f.seeks();
            let spent = chain[at].1 + self.fx.iter().filter(flying).count() as u32;
            let left = BODIES.saturating_sub(spent) as usize;
            let left = if b.ice.link < LINKS { left.min(SHARDS) } else { 0 };
            self.throw_from(b, left);
        }
        self.chain.broken = broken;
    }

    fn throw_from(&mut self, b: Broken, most: usize) {
        let damage = DAMAGE * FALLOFF.powi(b.ice.link.into());
        let ice = Ice { link: b.ice.link + 1, ..b.ice };
        let mut near: Vec<(f32, usize, Vec2)> = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0. && !(3..=4).contains(&e.kind))
            .map(|e| (e.pos.distance(b.pos), e.id, e.pos))
            .filter(|&(d, id, _)| d <= REACH && !self.doomed(id))
            .collect();
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        near.truncate(most);
        let flying = self.fx.iter().filter(|f| f.kind == SHARD).count() + near.len();
        // An even star round the body, turned by where it stood.
        let turn = (b.pos.x * 1.7 + b.pos.y * 2.3).rem_euclid(TAU);
        let mut arms: Vec<Vec2> =
            (0..SHARDS).map(|k| Vec2::from_angle(turn + TAU * k as f32 / SHARDS as f32)).collect();
        let mut fly = |out: Vec2, to: Vec2, life: f32, target: Option<(usize, f32)>| {
            let mut shard = Fx::new(SHARD, b.pos, to, life, 0.2);
            shard.contact = Contact::Projectile {
                target: target.map(|t| t.0),
                damage: target.map_or(0., |t| t.1),
            };
            shard.ice = Ice { out, seeking: target.is_some(), seed: shard.id, ..ice };
            self.fx.push(shard);
        };
        for (d, id, pos) in near {
            // It leaves on the arm of the star that points nearest to its enemy.
            let way = pos - b.pos;
            let best = (0..arms.len()).max_by(|&i, &j| arms[i].dot(way).total_cmp(&arms[j].dot(way)));
            let out = arms.remove(best.unwrap_or(0));
            fly(out, pos, (d * 1.06 / SPEED).max(MIN_FLIGHT), Some((id, damage)));
        }
        // The others fly their full range and come down on the ground.
        for out in arms.into_iter().take(CROWD.saturating_sub(flying)) {
            fly(out, b.pos + out * REACH, REACH / SPEED, None);
        }
    }

    /// Already sure to die of what is flying at it.
    fn doomed(&self, id: usize) -> bool {
        self.enemies.iter().find(|e| e.id == id).is_none_or(|e| self.incoming_lethal(e))
    }
}

impl Fx {
    /// A shard with somebody to strike, not one that flies free.
    pub fn seeks(&self) -> bool {
        matches!(self.contact, Contact::Projectile { target: Some(_), .. })
    }
}

#[cfg(test)]
impl Fx {
    /// A body that broke `age` seconds ago, struck in the face.
    pub fn broken(kind: usize, dir: Vec2, age: f32) -> Self {
        let mut f = Fx::new(BREAK, dir, Vec2::ZERO, BREAK_LIFE, 1.);
        (f.age, f.ice.kind, f.ice.dir) = (age, kind, dir);
        f
    }
}

#[cfg(test)]
#[path = "shatter_tests.rs"]
mod tests;
