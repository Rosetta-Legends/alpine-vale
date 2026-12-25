//! The moving edge shows when the icon will be completely uncovered.
//! All feedback stays inside the existing press halo in either control layout.
use super::*;

const READY: f32 = 0.00001; // Same threshold as the game's cast checks.
const GLEAM: f32 = 0.28;

fn tenths(seconds: f32) -> u32 {
    // Round upward, allowing for residue from the fixed-step clock.
    (seconds * 10. - 0.0001).ceil().max(1.) as u32
}

fn gleam(age: f32, rapid: bool) -> f32 {
    if rapid || !(0.0..GLEAM).contains(&age) {
        return 0.;
    }
    (1. - age / GLEAM).powi(2)
}

pub(super) fn draw(ui: &Ui, g: &Game, slot: usize, at: Vec2, r: f32, pressed: bool) {
    ui.icon(slot, at, r, pressed);
    let (remaining, duration) = if slot == 6 {
        (g.dodge, battle::ROLL_CD)
    } else {
        (g.cd[slot], battle::COOLDOWN[slot])
    };
    let tint = spell::element(slot);
    // Keep rapid repeats on the rim. A held Frost Bolt should never flash
    // the whole icon or show a number that changes every few frames.
    let rapid = duration < 0.5;
    let age = g.t - g.ready_at[slot];
    if remaining <= READY {
        let light = gleam(age, rapid);
        if light > 0. {
            let radius = r - 1.6 + 3. * (age / GLEAM);
            draw_arc(
                at.x,
                at.y,
                44,
                radius,
                0.,
                2.2,
                360.,
                alpha(tint, light * 0.8),
            );
            draw_arc(at.x, at.y, 44, radius, -130., 2., 80., alpha(IVORY, light));
        }
        return;
    }

    let covered = remaining.clamp(0., 1.) * 360.;
    let revealed = 360. - covered;
    let angle = revealed - 90.;
    let track = r * 0.91 - 2.6;
    if !rapid {
        draw_arc(
            at.x,
            at.y,
            44,
            0.,
            angle,
            track,
            covered,
            alpha(BLACK, 0.73),
        );
    }
    draw_arc(at.x, at.y, 64, track, 0., 2.9, 360., alpha(BLACK, 0.81));
    if revealed > 0. {
        draw_arc(at.x, at.y, 64, track + 0.35, -90., 2.2, revealed, tint);
    }
    let axis = Vec2::from_angle(angle.to_radians());
    let head = at + axis * (track + 1.45);
    draw_circle(head.x, head.y, 3., alpha(tint, 0.33));
    draw_circle(head.x, head.y, 1.6, IVORY);
    if rapid {
        return;
    }

    let size = (r * 0.74).clamp(14., 17.);
    let inner = at + axis * (size * 0.64);
    draw_line(inner.x, inner.y, head.x, head.y, 1.25, alpha(IVORY, 0.82));
    let t = tenths(remaining * duration);
    pill(at, size * 1.86, size * 1.21, alpha(DARK, 0.94));
    ui.txt(&format!("{}.{}", t / 10, t % 10), at, size, WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_countdown_rounds_up_and_never_reads_zero() {
        assert_eq!(tenths(0.0001), 1);
        assert_eq!(tenths(0.1), 1);
        assert_eq!(tenths(0.101), 2);
        assert_eq!(tenths(1.200001), 12);
        assert_eq!(tenths(2.29), 23);
    }

    #[test]
    fn ready_cue_is_brief_and_suppressed_on_rapid_casts() {
        assert_eq!(gleam(-0.01, false), 0.);
        assert_eq!(gleam(5., false), 0.);
        assert_eq!(gleam(0., false), 1.);
        assert!(gleam(0.1, false) > gleam(0.2, false));
        assert_eq!(gleam(GLEAM, false), 0.);
        assert_eq!(gleam(0., true), 0.);
    }
}
