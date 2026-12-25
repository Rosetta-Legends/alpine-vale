//! The look of a guardian's mark: the struck ground cracks open and glows,
//! brighter until the blow.
use super::*;

pub(super) fn lay(f: &Fx) -> Ground {
    let seed = f.id.wrapping_mul(7919);
    let attack = Attack::of(f);
    // Wider ground breaks into bigger pieces with bigger grains.
    let (piece, wide) = match attack {
        Attack::Stomp => (1.05, 1.35),
        Attack::Volley => (0.52, 0.85),
        _ => (0.76, 1.),
    };
    let per = |n: f32| (area(f) * n / (wide * wide)) as u32;
    let (soot, bed, crack) = (34., 22., 160.);
    let reach = f.radius - 0.02;
    let grains = |count: u32, reach: f32, salt: u32| -> Vec<Grain> {
        scatter(count, reach, seed.wrapping_add(salt)).map(|(q, key)| Grain::at(q, f, key)).collect()
    };
    let cracks: Vec<Grain> = scatter(per(crack), reach, seed.wrapping_add(700_001))
        .map(|(q, key)| {
            let loose = polar(noise(key + 5) * TAU) * (0.016 * wide * noise(key + 6));
            let spot = onto_crack(q, piece, seed) + loose;
            Grain::at(spot.clamp_length_max(reach), f, key)
        })
        .collect();
    let mut bed = grains(per(bed), reach, 500_001);
    fill_rim(&mut bed, &cracks, f, seed.wrapping_add(900_001));
    Ground {
        id: f.id,
        at: f.to,
        soot: grains(per(soot), f.radius - 0.07 * wide, 300_001),
        bed,
        cracks,
    }
}

// No crack may happen to meet a stretch of the rim, least of all on the small
// marks of a volley. Loose embers fill such a stretch, so that the danger
// always shows to its edge, whatever pattern the ground breaks into.
fn fill_rim(bed: &mut Vec<Grain>, cracks: &[Grain], f: &Fx, seed: u32) {
    const PARTS: usize = 24;
    const LEAST: u32 = 4;
    let mut full = [0u32; PARTS];
    for e in cracks.iter().filter(|e| e.out > 0.86) {
        full[(e.angle.rem_euclid(TAU) / TAU * PARTS as f32) as usize % PARTS] += 1;
    }
    for (part, n) in full.into_iter().enumerate() {
        for i in n..LEAST {
            let key = seed.wrapping_add((part as u32 * LEAST + i) * 31);
            let angle = (part as f32 + noise(key)) / PARTS as f32 * TAU;
            let far = f.radius * (0.91 + 0.07 * noise(key + 1));
            bed.push(Grain::at(polar(angle) * far, f, key));
        }
    }
}

impl Floor {
    pub(super) fn warn(&mut self, ground: &Ground, f: &Fx, g: &Game) {
        let p = crate::project(f.to - g.pos);
        let way = lane(f, g);
        let (from, ice) = (f.from - f.to, icy(f).then(|| front(f)));
        // After the blow it holds its last moment, until the ice has passed.
        let mut held = *f;
        (held.age, held.life) = (STOMP_WARN, STOMP_WARN);
        let f = if ice.is_some() { &held } else { f };
        let u = (f.age / f.life).clamp(0., 1.);
        let flare = 1. - ease(0., FLARE, f.life - f.age);
        let on = |e: &Grain| {
            let left = ice.map_or(1., |far| 1. - ease(0., PASS, far - e.spot.distance(from)));
            left * ease(0., 0.5, f.age / APPEAR - 0.5 * e.dice.x)
        };
        let wide = match Attack::of(f) {
            Attack::Stomp => 1.35,
            Attack::Volley => 0.85,
            _ => 1.,
        };
        let flat = |r: f32| vec2(r, r * 0.8);
        // Soot first: the ground chars, so the light on it stands out on
        // grass and on the road alike. Each grain also holds a dull heat.
        for e in &ground.soot {
            let r = (0.15 + 0.06 * e.dice.x) * wide;
            let warm = BLOOD * (0.10 + 0.12 * u + 0.20 * lit(e, f, u, way) + 0.15 * flare);
            let at = p + crate::project(e.spot);
            self.grain(1, at, flat(r), warm * on(e), 0.58 * on(e));
        }
        // Loose embers between the cracks, thicker and hotter at the edge.
        for e in &ground.bed {
            let edge = ease(0.88, 0.97, e.out);
            let beat = 0.15 * (g.t * (4. + 5. * e.dice.y) + e.dice.x * TAU).sin();
            let heat = 0.28 + 0.3 * lit(e, f, u, way) + 0.4 * edge + beat;
            let r = (0.05 + 0.05 * e.dice.y) * wide;
            self.grain(0, p + crate::project(e.spot), flat(r), glowing(heat) * on(e), 0.15);
        }
        // The far wall of each crack lies in shadow, so it reads as a cleft.
        for e in ground.cracks.iter().step_by(3) {
            let at = p + crate::project(e.spot) + UP * (0.045 * wide);
            self.grain(1, at, flat(0.10 * wide), Vec3::ZERO, 0.55 * on(e));
        }
        // The cracks: heat moves through them the way the blow falls.
        for e in &ground.cracks {
            // Neighbours glow alike, so a crack reads as one hot seam.
            let vein = 0.5 + 0.5 * (e.spot.x * 4.1 + g.t * 2.3).sin() * (e.spot.y * 3.7 - g.t * 1.7).cos();
            let lit = lit(e, f, u, way);
            let heat = 0.42 + 0.14 * vein + 0.12 * u + 0.42 * lit + 0.18 * ease(0.86, 0.97, e.out) + 0.28 * flare;
            let light = glowing(heat).lerp(PEAK, flare * 0.7 * vein);
            let r = (0.048 + 0.050 * e.dice.x * e.dice.x + 0.03 * lit + 0.02 * flare) * wide;
            self.grain(0, p + crate::project(e.spot), flat(r), light * on(e), 0.85);
        }
        if ice.is_none() {
            self.lifting(ground, f, g, way);
        }
    }

    // A few sparks leave the cracks and climb, more as the blow nears.
    fn lifting(&mut self, ground: &Ground, f: &Fx, g: &Game, way: (Vec2, Vec2)) {
        let p = crate::project(f.to - g.pos);
        let u = (f.age / f.life).clamp(0., 1.);
        for e in ground.cracks.iter().step_by(9) {
            let climb = (g.t * (0.8 + 0.8 * e.dice.y) + e.dice.x * 7.).fract();
            let tall = (0.25 + 0.5 * e.dice.y) * (0.5 + 0.8 * u);
            let sway = vec2(0.06 * (g.t * 5. + e.dice.x * 9.).sin() * climb, 0.);
            let at = p + crate::project(e.spot) + sway + UP * (tall * climb * PITCH);
            let heat = 1. + 0.2 * lit(e, f, u, way) - 0.7 * climb;
            let r = 0.055 * (1. - 0.5 * climb);
            self.grain(0, at, vec2(r, r * 1.4), glowing(heat) * (1. - climb) * (f.age / APPEAR).min(1.), 0.);
        }
    }
}
