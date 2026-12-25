//! Alpine Vale's results screen. The scene is hero-independent, and the
//! reward medallions use the very same art and counters as the pickups.
use super::*;

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn jewel(p: Vec2, h: f32, w: f32, a: Color, b: Color) {
    let top = p - Vec2::Y * h;
    let bottom = p + Vec2::Y * h;
    draw_triangle(top, p - Vec2::X * w, bottom, a);
    draw_triangle(top, bottom, p + Vec2::X * w, b);
}

fn sparkle(p: Vec2, h: f32, c: Color) {
    jewel(p, h, h * 0.16, c, c);
    jewel(p, h * 0.13, h * 0.82, c, c);
}

fn engraving(p: Vec2, opening: f32, extent: f32) {
    for sign in [-1., 1.] {
        let start = p + Vec2::X * (opening * sign);
        let end = p + Vec2::X * (extent * sign);
        draw_triangle(start - Vec2::Y * 0.9, start + Vec2::Y * 0.9, end, BRASS);
        jewel(start, 3.6, 3., IVORY, BRASS);
    }
}

fn plaque(p: Vec2, w: f32, h: f32, c: Color) {
    let cut = h * 0.46;
    draw_rectangle(p.x - w + cut, p.y - h, (w - cut) * 2., h * 2., c);
    for sign in [-1., 1.] {
        let inner = p + Vec2::X * ((w - cut) * sign);
        let outer = p + Vec2::X * (w * sign);
        let mut prev = inner - Vec2::Y * h;
        for v in [
            outer - Vec2::Y * (h - cut),
            outer + Vec2::Y * (h - cut),
            inner + Vec2::Y * h,
        ] {
            draw_triangle(inner, prev, v, c);
            prev = v;
        }
    }
}

fn replay(ui: &Ui, p: Vec2, age: f32) {
    let gold = Color::from_hex(0xffd07a);
    let bevel = Color::from_hex(0x946129);
    plaque(p + vec2(0., 3.), 108., 25., Color::from_hex(0x040e1a));
    plaque(p, 106., 24., bevel);
    plaque(p - Vec2::Y, 105.5, 23., gold);
    plaque(p, 104., 22., Color::from_hex(0x08182d));
    plaque(p, 101.5, 19.5, Color::from_hex(0x729fad));
    plaque(p, 101., 19., Color::from_hex(0x123c56));
    for sign in [-1., 1.] {
        let at = p + vec2(sign * 83., 0.);
        jewel(at, 7., 4., gold, bevel);
        jewel(at, 4., 2., IVORY, Color::from_hex(0x43d9ed));
    }
    label(ui.title.as_ref(), "New run", p - Vec2::Y, 20., IVORY);
    let t = (age * 0.27).fract();
    sparkle(
        p + vec2(180. * t - 90., -23.),
        5. * (t * std::f32::consts::PI).sin(),
        IVORY,
    );
}

impl Ui {
    // Upright, the chest fills the top of the screen and the night below it
    // holds the rewards. Returns where the painting was drawn.
    fn backdrop_upright(&self, ui: &Layout, age: f32) -> (Vec2, Vec2) {
        let art = vec2(self.victory.width(), self.victory.height());
        let size = vec2(ui.width, ui.height);
        let dest = art * (ui.victory_art() / art.y);
        // Centre the chest. Never show past the left edge of the painting.
        let offset = vec2(
            (size.x * 0.5 - dest.x * 0.218).clamp(size.x - dest.x, 0.),
            0.,
        );
        let night = Color::from_hex(0x061227);
        draw_rectangle(0., dest.y - 1., size.x, size.y - dest.y + 1., night);
        draw_texture_ex(
            &self.victory,
            offset.x,
            offset.y,
            alpha(WHITE, ease(age / 0.23)),
            DrawTextureParams {
                dest_size: Some(dest),
                ..Default::default()
            },
        );
        // The rock under the chest sinks into the night, so the title reads.
        let from = dest.y * 0.78;
        let band = (dest.y - from) / 32.;
        for i in 0..32 {
            let depth = ease((i as f32 + 1.) / 32.);
            draw_rectangle(
                0.,
                from + i as f32 * band,
                size.x,
                band + 0.5,
                alpha(night, depth),
            );
        }
        (offset, dest)
    }

    fn backdrop(&self, ui: &Layout, age: f32) {
        let size = vec2(ui.width, ui.height);
        let (offset, dest) = if ui.portrait {
            self.backdrop_upright(ui, age)
        } else {
            let art = vec2(self.victory.width(), self.victory.height());
            // Anchor on the chest, including on narrower tablet displays.
            let dest = art * (size.x / art.x).max(size.y / art.y);
            let mut offset = (size - dest) * vec2(0.13, 0.5);
            // Keep the bright right corner of the chest clear of the first reward on tablets.
            offset.x = offset.x.min(size.x * 0.443 - dest.x * 0.38);
            draw_texture_ex(
                &self.victory,
                offset.x,
                offset.y,
                alpha(WHITE, ease(age / 0.23)),
                DrawTextureParams {
                    dest_size: Some(dest),
                    ..Default::default()
                },
            );
            (offset, dest)
        };
        let light = offset + dest * vec2(0.247, 0.463);
        let intensity = ease(age / 0.4);
        // Upright, the night under the painting already gives the words their contrast.
        let shade = if ui.portrait {
            0.
        } else {
            ease((1.78 - size.x / size.y) * 2.4)
        };
        if shade > 0. {
            for i in 0..48 {
                let left = (0.35 + i as f32 * 0.004) * size.x;
                draw_rectangle(
                    left,
                    0.,
                    size.x - left,
                    size.y,
                    alpha(Color::from_hex(0x031129), 0.011 * shade),
                );
            }
        }
        for n in 0..64 {
            let i = n as f32;
            let t = (0.618034 * i + age * (0.19 + 0.08 * (i * 5.).sin())).fract();
            let x = (i * 2.45).sin() * (42. + 75. * t) + 15. * (age * 1.3 + i).sin();
            let p = light + vec2(x, -t * (90. + 65. * (i * 7.).cos()));
            let a = intensity * (t * std::f32::consts::PI).sin().powi(2);
            draw_circle(p.x, p.y, 1.9, alpha(ORANGE, a * 0.32));
            if n % 6 == 0 {
                sparkle(p, 3.6 * a, alpha(IVORY, a));
            } else {
                draw_circle(p.x, p.y, 0.8, alpha(IVORY, a));
            }
        }
    }

    pub(super) fn draw_victory(&self, ui: &Layout, g: &Game, age: f32) {
        self.backdrop(ui, age);
        let c = ui.victory();
        // Upright, the four rewards share the width of the screen.
        let sep = if ui.portrait {
            ((ui.width - 48.) / 4.).min(101.)
        } else {
            (ui.width * 0.113).min(101.)
        };
        let gold = Color::from_hex(0xffde91);
        let at = |y| c + vec2(0., y);
        let serif = self.title.as_ref();
        engraving(at(-151.), 74., 149.);
        label(serif, "ALPINE VALE", at(-151.), 15., gold);
        let title = at(-101. + 8. * (1. - ease(age / 0.45)));
        label(
            serif,
            "Victory",
            title + vec2(0., 3.),
            57.,
            Color::from_hex(0x512e12),
        );
        label(
            serif,
            "Victory",
            title + Vec2::Y,
            57.,
            Color::from_hex(0xcd8c42),
        );
        label(
            serif,
            "Victory",
            title - Vec2::Y,
            57.,
            Color::from_hex(0xffe6a7),
        );
        self.txt("All bosses defeated", at(-47.), 16., IVORY);
        engraving(at(-18.), 11., sep * 2.03);
        jewel(at(-18.), 9., 6., IVORY, BRASS);
        jewel(
            at(-18.),
            6.6,
            4.,
            Color::from_hex(0x53c4ff),
            Color::from_hex(0x1861af),
        );
        for (i, name) in ["Gems", "Chests", "Teleports", "Speed ups"]
            .iter()
            .enumerate()
        {
            let stage = ease((age - 0.12 - 0.10 * i as f32) / 0.34);
            let p = c + vec2((i as f32 - 1.5) * sep, 26. + 8. * (1. - stage));
            let r = 26. * stage;
            if r > 0.1 {
                let tint = spell::element(7 + i);
                for j in 0..5 {
                    draw_circle(p.x, p.y, r + 2. + j as f32 * 1.5, alpha(tint, 0.038));
                }
                self.icon(i + 7, p, r, false);
                sparkle(
                    p + vec2(0.68, -0.71) * r,
                    7. * (1. - (2. * stage - 1.).abs()),
                    IVORY,
                );
            }
            let count = g.bag[i].to_string();
            label(serif, &count, p + vec2(0., 43.), 21., alpha(gold, stage));
            self.txt(name, p + vec2(0., 64.), 14., alpha(IVORY, stage));
        }
        replay(self, ui.victory_replay(), age);
    }
}
