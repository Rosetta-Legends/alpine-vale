//! Many blows on one place: together their sparks are no more than one blow's,
//! and the mage always stays readable on top.
use super::*;

/// A mote's light: brightest in the middle and in the last moment. A lesser
/// enemy's mark is lit more evenly, so that one alone shows to its edge.
pub(super) fn heat(centre: f32, u: f32) -> f32 {
    (0.50 + 0.50 * centre) * (0.62 + 0.38 * u)
}

// Whether another mark is the stronger one at this spot, so that
// shared ground is lit once.
fn taken(f: &Fx, spot: Vec2, others: &[&Fx]) -> bool {
    let at = |o: &Fx, q: Vec2| heat((1. - q.length() / o.radius).max(0.).powi(2), o.age / o.life);
    let own = at(f, spot);
    others.iter().any(|o| {
        let q = f.to + spot - o.to;
        let other = at(o, q);
        q.length() < o.radius && (other > own || (other == own && o.id < f.id))
    })
}

fn field(f: &Fx) -> bool {
    f.kind == 7 && !danger::guardian(f)
}

// Loose sparks of a plain blow: grit, or the phone's own landing burst.
fn loose(f: &Fx, g: &Game) -> bool {
    match f.kind {
        8 => !g.four_blows() && !ward_contact(g, f),
        16 => matches!(Attack::of(f), Attack::Slam | Attack::Row),
        _ => false,
    }
}

/// How one effect shares its place with others like it.
#[derive(Clone, Copy)]
pub(super) struct Part {
    share: f32,
    count: u32,
    // Loose sparks fade where they would cover the mage.
    veil: bool,
    // The soft first glow of a burst lies behind her; its sparks fly in front.
    behind: Option<bool>,
}

impl Part {
    pub(super) const ALL: Self = Self { share: 1., count: 0, veil: false, behind: None };

    /// What is left of a piece's light, given its place among the effect's own.
    pub(super) fn light(&mut self, at: Vec2, alpha: f32) -> f32 {
        if self.share >= 1. && !self.veil && self.behind.is_none() {
            return alpha;
        }
        let i = self.count;
        self.count += 1;
        if self.behind.is_some_and(|behind| behind != (i == 0)) {
            return 0.;
        }
        if self.behind == Some(true) {
            return alpha * self.share;
        }
        // Each spark has its own turn to go, so none blinks as others land.
        let keep = ((self.share * 1.125 - noise(i * 37 + 5)) * 8.).clamp(0., 1.);
        // Her body from the feet to the hood.
        let off = (at - UP * 0.56) / vec2(0.42, 0.72);
        let clear = if self.veil { ease_out(off.length()) } else { 1. };
        alpha * keep * clear
    }
}

fn ease_out(d: f32) -> f32 {
    let u = ((d - 0.75) / 0.35).clamp(0., 1.);
    0.08 + 0.92 * u * u * (3. - 2. * u)
}

impl Batch {
    // The part of a burst's sparks it keeps beside others on the same place:
    // together they hold what the strongest one alone would.
    fn part(f: &Fx, g: &Game) -> Part {
        let left = |o: &Fx| (1. - o.age / o.life).clamp(0.02, 1.);
        let all: f32 = g
            .fx
            .iter()
            .filter(|o| o.kind == f.kind && loose(o, g))
            .map(|o| left(o) * (1. - o.to.distance(f.to) / (0.6 * (o.radius + f.radius)).max(0.01)).clamp(0., 1.))
            .sum();
        Part { share: (left(f) / all.max(0.001)).min(1.), veil: true, ..Part::ALL }
    }

    /// A blow's sparks, thinned where several land together.
    pub(super) fn landing(&mut self, f: &Fx, g: &Game) {
        if loose(f, g) {
            self.part = Part { behind: (f.kind == 8).then_some(false), ..Self::part(f, g) };
        }
        self.spell(f, g);
        self.part = Part::ALL;
    }

    /// Warned ground and the glow of a landing: under every body.
    pub(super) fn under(&mut self, g: &Game) {
        self.clear();
        let marks: Vec<&Fx> = g.fx.iter().filter(|f| field(f)).collect();
        // A crowd that asks for more than the layer holds keeps every patch,
        // each a little thinner.
        let asked: u32 = marks.iter().map(|f| motes(f.radius)).sum();
        self.thin = (WARNINGS as f32 / asked.max(1) as f32).min(1.);
        self.limit = WARNINGS;
        for f in marks.iter().copied() {
            let p = crate::project(f.to - g.pos);
            let near: Vec<&Fx> = marks
                .iter()
                .copied()
                .filter(|o| o.id != f.id && o.to.distance(f.to) < o.radius + f.radius)
                .collect();
            self.warning(p, f.radius, f.age / f.life, g.t, |spot| taken(f, spot, &near));
        }
        self.limit = GROUP * GROUPS;
        for f in g.fx.iter().filter(|f| f.kind == 8 && loose(f, g)) {
            self.part = Part { behind: Some(true), ..Self::part(f, g) };
            self.spell(f, g);
            self.part = Part::ALL;
        }
    }
}

#[cfg(test)]
#[path = "crowd_tests.rs"]
mod tests;
