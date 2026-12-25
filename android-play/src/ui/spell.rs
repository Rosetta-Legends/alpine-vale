//! Portraits on the spell dial. The original library files include a square
//! frame. Discard it before fitting the painting to the round socket.
use super::*;
use crate::unpack::Picture;

const SIDE: usize = 224;
const R: f32 = 96.;
const FACE: f32 = 0.905;
const ENAMEL: [u32; 11] = [
    0xffd77c, 0x69baff, 0xff923f, 0x91eaff, 0xc5a0ff, 0xb49fff, 0x87eedc, 0xea98ff, 0xffba49,
    0x92ceff, 0x82ffdc,
];

pub(super) fn element(i: usize) -> Color {
    Color::from_hex(ENAMEL[i])
}

// Leave the middle intact. Towards the rim, fit the corners of the
// painting inside the circle, especially the seven outer fireballs.
fn sample(p: Vec2, d: f32, slot: usize) -> Vec2 {
    let reach = d / p.abs().max_element().max(0.0001);
    let weight = match slot {
        2 => 0.99,
        3 | 6 => 0.89,
        _ => 0.56,
    };
    let k = 1. + (reach - 1.) * weight * (d / FACE).powi(2);
    Vec2::splat(0.5) + p * (0.448 * k / FACE)
}

// A recessed coloured wire, a dark groove, then a bevel reflecting
// light from the upper left. Bake the finish once at load time.
fn metal(p: Vec2, d: f32, gem: Vec3, silver: bool) -> Vec3 {
    let light = p.dot(vec2(-0.48, -0.88));
    let highlight = p.dot(vec2(0.83, -0.56)).abs().powi(12).min(1.);
    let bronze = if silver {
        vec3(0.33, 0.51, 0.61)
    } else {
        vec3(0.43, 0.24, 0.09)
    };
    let glint = if silver {
        vec3(0.94, 1., 1.)
    } else {
        vec3(1., 0.87, 0.55)
    };
    let t = ((d - FACE) / (1. - FACE)).clamp(0., 1.);
    let shine = (0.55 + (0.38 - 1.4 * t) * -light + highlight * 0.4).clamp(0., 1.);
    if t < 0.17 {
        gem * (0.67 + 0.3 * light.abs())
    } else if t < 0.35 {
        bronze * 0.46
    } else if t < 0.63 {
        bronze.lerp(glint, (0.41 - light * 0.41 + 0.4 * highlight).clamp(0., 1.))
    } else {
        bronze.lerp(glint, shine) + Vec3::splat(0.24 * (1. - ((t - 0.67) * 6.).abs()).max(0.))
    }
}

fn socket(bytes: &[u8], slot: usize) -> Vec<u8> {
    let source = ::image::load_from_memory(bytes)
        .unwrap()
        .resize_exact(256, 256, ::image::imageops::FilterType::Triangle)
        .into_rgba8();
    let c = element(slot);
    let gem = vec3(c.r, c.g, c.b);
    let mut out = vec![0; SIDE * SIDE * 4];
    for (n, pixel) in out.chunks_exact_mut(4).enumerate() {
        let p =
            (vec2((n % SIDE) as f32, (n / SIDE) as f32) - Vec2::splat((SIDE - 1) as f32 * 0.5)) / R;
        let d = p.length();
        let (rgb, opacity) = if d > 1. {
            (
                vec3(0.025, 0.035, 0.055),
                ((1.14 - d + 0.016 * p.y) * 8.).clamp(0., 1.).powi(2),
            )
        } else if d > FACE {
            (metal(p, d, gem, slot == 3 || slot == 6), 1.)
        } else {
            let uv = sample(p, d, slot) * 255.;
            let s = ::image::imageops::interpolate_bilinear(&source, uv.x, uv.y)
                .unwrap()
                .0;
            let art = vec3(s[0] as f32, s[1] as f32, s[2] as f32) / 255.;
            let edge = (d / FACE).powi(6);
            let sheen = (1. - (p - vec2(-0.26, -0.75)).length_squared() * 2.4).max(0.);
            (
                art * (1.08 - edge * 0.5) + gem * (0.105 * edge + 0.13 * sheen.powi(2)),
                1.,
            )
        };
        pixel.copy_from_slice(&[
            (rgb.x * 255.) as u8,
            (rgb.y * 255.) as u8,
            (rgb.z * 255.) as u8,
            (opacity * 255.) as u8,
        ]);
    }
    out
}

pub(super) fn picture(bytes: &[u8], slot: usize) -> Picture {
    Picture { width: SIDE, height: SIDE, bytes: socket(bytes, slot) }
}

pub(super) fn icon(tex: &Texture2D, slot: usize, p: Vec2, r: f32, pressed: bool) {
    let scale = SIDE as f32 / (R * 2.);
    let span = r * scale;
    draw_texture_ex(
        tex,
        p.x - span,
        p.y - span,
        WHITE,
        DrawTextureParams {
            dest_size: Some(Vec2::splat(2. * span)),
            ..Default::default()
        },
    );
    if pressed {
        draw_arc(
            p.x,
            p.y,
            64,
            r + 0.3,
            0.,
            4.3,
            360.,
            alpha(element(slot), 0.38),
        );
        draw_arc(p.x, p.y, 64, r + 1.1, 0., 1.7, 360., IVORY);
    }
}

fn diamond(p: Vec2, d: Vec2, h: f32, w: f32, light: Color, shade: Color) {
    let a = p - d * h;
    let b = p + d * h;
    draw_triangle(a, p + d.perp() * w, b, light);
    draw_triangle(a, b, p - d.perp() * w, shade);
}

// Open quadrants leave the terrain visible between the spokes. The
// lozenges are part of the compass, never additional action targets.
pub(super) fn compass(center: Vec2, selected: Option<usize>) {
    let dark = Color::from_hex(0x101722);
    let gold = Color::from_hex(0xeec283);
    let copper = Color::from_hex(0x8a5425);
    draw_circle(center.x, center.y, 48., alpha(dark, 0.56));
    for i in 0..4 {
        let angle = i as f32 * 90.;
        let radial = Vec2::from_angle((angle + 45.).to_radians());
        let arc = |r, start, w, span, color| {
            draw_arc(center.x, center.y, 104, r, angle + start, w, span, color);
        };
        arc(42., 0., 27., 90., alpha(dark, 0.31));
        arc(64., 15., 7., 60., alpha(dark, 0.8));
        arc(69., 15., 1.15, 60., gold);
        arc(65., 15., 0.82, 60., alpha(gold, 0.64));
        arc(46., 17., 1., 56., alpha(gold, 0.58));
        for angle in [-0.19f32, -0.105, 0.105, 0.19] {
            let dir = radial.rotate(Vec2::from_angle(angle));
            let point = center + dir * 67.5;
            let h = if angle.abs() > 0.15 { 1.8 } else { 3.3 };
            draw_line(
                point.x - dir.x * h,
                point.y - dir.y * h,
                point.x + dir.x * h,
                point.y + dir.y * h,
                1.1,
                gold,
            );
        }
        let p = center + radial * 67.5;
        diamond(p, radial, 8., 5.4, dark, dark);
        diamond(p, radial, 6.6, 4.25, gold, copper);
        diamond(
            p,
            radial,
            4.1,
            2.5,
            Color::from_hex(0x47767a),
            Color::from_hex(0x152e3c),
        );
    }
    for (slot, d) in [(1, -Vec2::X), (2, -Vec2::Y), (4, Vec2::X), (5, Vec2::Y)] {
        let lit = selected == Some(slot);
        let p = center + d * 40.5;
        diamond(p, d, 10., 7.8, dark, dark);
        diamond(
            p,
            d,
            7.3,
            5.2,
            if lit { WHITE } else { gold },
            if lit { element(slot) } else { copper },
        );
        let cut = p - d * 8.;
        draw_triangle(p - d * 1.2, cut + d.perp() * 5., cut - d.perp() * 5., dark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spell_samples_inside_the_painted_square_frame() {
        for slot in 0..ENAMEL.len() {
            for n in 0..360 {
                for radius in [0., 0.5, 0.8, 1.] {
                    let p = Vec2::from_angle((n as f32).to_radians()) * FACE * radius;
                    let uv = sample(p, p.length(), slot);
                    assert!((uv - Vec2::splat(0.5)).abs().max_element() < 0.45);
                }
            }
        }
    }
}
