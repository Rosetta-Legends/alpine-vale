//! A Frost Bolt whose target falls to something else on the way.
use super::*;

/// How near to the place a bolt was sent it looks for somebody else.
const ON: f32 = 4.;

impl Game {
    /// The bolt came down and nobody stands there. If it was sent at somebody,
    /// it is not wasted: it turns to the nearest one living there, or it
    /// bursts on the spot and splits. Sent at bare ground it fizzles.
    pub(super) fn fly_on(&mut self, bolt: &Fx, sent: bool) {
        let at = bolt.to;
        if !sent {
            self.fx.push(Fx::new(10, at, at, 0.22, 0.4));
            return;
        }
        // One who is sure to fall to what is already flying comes last.
        let next = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0. && e.pos.distance(at) <= ON)
            .map(|e| (self.incoming_lethal(e), e.pos.distance(at), e))
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.id.cmp(&b.2.id)));
        if let Some((_, far, e)) = next {
            // From chest height, where the first way ended: the bolt never jumps.
            let mut on = Fx::new(3, at, e.pos, (far / 21.).max(0.07), bolt.radius);
            on.palm = vec2(0., -0.75);
            on.contact = Contact::Projectile { target: Some(e.id), damage: DAMAGE[3] };
            self.fx.push(on);
            return;
        }
        self.fx.push(Fx::new(10, at, at, 0.29, 0.6));
        self.chain.carry(bolt);
        self.split(at, None, 3, 9.25);
    }
}

#[cfg(test)]
#[path = "frost_tests.rs"]
mod tests;
