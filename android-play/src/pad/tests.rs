//! The touch tests the game shipped with, moved out of `pad.rs` unchanged.
use super::*;
pub(super) fn contact(pad: &mut Pad, ui: &Layout, g: &Game, id: u64, p: Vec2, phase: TouchPhase) {
    pad.finger(ui, g, id, p, phase, 1. / 60., 80., Vec2::ZERO);
}

#[test]
fn sound_sliders_mute_independently_and_never_start_a_spell() {
    use TouchPhase::*;
    let ui = Layout::new(2388., 1080.);
    let g = Game::new(7);
    let mut pad = Pad::new();
    contact(&mut pad, &ui, &g, 0, ui.settings, Started);
    for i in 0..2 {
        let p = ui.slider(i);
        contact(&mut pad, &ui, &g, 1, p + Vec2::X * 100., Started);
        contact(&mut pad, &ui, &g, 1, p - Vec2::X * 20., Moved);
        contact(&mut pad, &ui, &g, 1, p, Ended);
        assert_eq!(pad.volumes[i], 0);
        if i == 0 {
            assert_eq!(pad.volumes[1], 85);
        }
    }
    assert!(pad.paused && pad.tap.is_none());
}

#[test]
fn gear_and_map_leave_room_for_movement_and_reset_held_input() {
    use TouchPhase::*;
    for (w, h) in [(2388., 1080.), (2424., 1014.), (1280., 720.), (1200., 900.)] {
        let ui = Layout::new(w, h);
        let g = Game::new(7);
        let mut pad = Pad::new();
        assert!(!ui.map_hit(ui.stick - Vec2::Y * 60.));
        contact(&mut pad, &ui, &g, 0, ui.stick, Started);
        contact(&mut pad, &ui, &g, 1, ui.settings, Started);
        assert!(pad.paused && pad.guide && pad.knob().is_none());
        contact(&mut pad, &ui, &g, 2, ui.switch_guide, Started);
        assert!(pad.paused && !pad.guide && pad.wheel);
        contact(&mut pad, &ui, &g, 3, ui.resume, Started);
        assert!(!pad.paused && !pad.restart);
        for p in [ui.map + Vec2::X * 80., ui.map_badge()] {
            contact(&mut pad, &ui, &g, 0, p, Started);
            assert!(pad.map);
            contact(&mut pad, &ui, &g, 1, ui.map, Started);
            assert!(!pad.map);
        }
    }
}

#[test]
fn victory_button_follows_the_art_and_ignores_the_old_position() {
    for (w, h) in [
        (2388., 1080.),
        (1920., 1080.),
        (1024., 768.),
        (2424., 1014.),
    ] {
        let ui = Layout::new(w, h);
        let mut g = Game::new(7);
        g.result = 1;
        let mut pad = Pad::new();
        let center = ui.victory_replay();
        assert!(center.x + 106. < ui.width && center.y + 26. < ui.height);
        contact(&mut pad, &ui, &g, 0, ui.new_run, TouchPhase::Started);
        assert!(!pad.restart);
        contact(&mut pad, &ui, &g, 1, center, TouchPhase::Started);
        assert!(pad.restart);
    }
}

#[test]
fn flicks_cast_once_on_release_without_releasing_the_other_thumb() {
    use TouchPhase::*;
    for (slot, direction) in [
        (1, -Vec2::X),
        (2, -Vec2::Y),
        (4, Vec2::X),
        (5, Vec2::Y),
        (3, Vec2::ZERO),
    ] {
        let ui = Layout::new(2424., 1014.);
        let mut g = Game::new(7);
        let mut pad = Pad::new();
        let from = ui.wheel[3] + vec2(-8., 7.);
        contact(&mut pad, &ui, &g, 0, ui.stick, Started);
        contact(&mut pad, &ui, &g, 0, ui.stick - Vec2::Y * 60., Moved);
        contact(&mut pad, &ui, &g, 1, from, Started);
        let end = from + direction * 40.;
        for _ in 0..if slot == 3 { 3 } else { 30 } {
            contact(&mut pad, &ui, &g, 1, end, Moved);
            pad.tick(&mut g);
            assert_eq!(pad.selected(), Some(slot));
            assert_eq!(g.cd, [0.; 6]);
        }
        contact(&mut pad, &ui, &g, 1, end, Ended);
        pad.tick(&mut g);
        let start = g.pos.y;
        let mut spell_frames = 0;
        for _ in 0..41 {
            pad.tick(&mut g);
            assert!(pad.sprint && g.act == 2);
            if crate::battle::gesture::frame(&g).is_some() {
                spell_frames += 1;
            }
        }
        assert!(spell_frames > 18);
        assert!(g.pos.y > start + 3.6);
        assert_eq!(pad.last.unwrap().0, slot);
        assert!(g
            .cd
            .iter()
            .enumerate()
            .all(|(i, &cd)| i == slot || cd == 0.));
    }
}

#[test]
fn returning_to_center_or_android_cancel_does_not_cast() {
    use TouchPhase::*;
    let ui = Layout::new(2424., 1014.);
    let mut g = Game::new(7);
    let mut pad = Pad::new();
    let hub = ui.wheel[3];
    for (p, phase) in [(hub, Started), (ui.wheel[1], Moved), (hub, Moved)] {
        contact(&mut pad, &ui, &g, 0, p, phase);
    }
    assert!(pad.wheel_cancelled() && pad.selected().is_none());
    for _ in 0..20 {
        contact(&mut pad, &ui, &g, 0, hub, Moved);
        pad.tick(&mut g);
    }
    contact(&mut pad, &ui, &g, 0, hub, Ended);
    pad.tick(&mut g);
    contact(&mut pad, &ui, &g, 2, hub, Started);
    contact(&mut pad, &ui, &g, 2, ui.wheel[4], Cancelled);
    pad.tick(&mut g);
    assert_eq!(g.cd, [0.; 6]);
    for p in [ui.settings, ui.switch_mode, ui.resume] {
        contact(&mut pad, &ui, &g, 1, p, Started);
        contact(&mut pad, &ui, &g, 1, p, Ended);
    }
    assert!(!pad.paused && !pad.wheel && !pad.restart);
}

#[test]
fn every_spell_preserves_visible_stride_and_direction_while_steering() {
    let ui = Layout::new(2388., 1080.);
    for slot in [3, 1, 2, 4, 5, 0] {
        let mut g = Game::new(7);
        let mut control = Game::new(7);
        let mut pad = Pad::new();
        pad.wheel = false;
        let mut stride = 0.;
        let mut casts = 0;
        for frame in 0..90 {
            let mut touch = |id, point, phase| {
                pad.finger(&ui, &g, id, point, phase, 1. / 60., 80., Vec2::ZERO);
            };
            if frame == 0 {
                touch(5, ui.stick, TouchPhase::Started);
            }
            let sprint = (24..62).contains(&frame);
            let d = if (14..48).contains(&frame) {
                Vec2::X
            } else {
                Vec2::Y
            };
            let knob = d * vec2(1., -1.) * if sprint { 55. } else { 30. };
            touch(5, ui.stick + knob, TouchPhase::Moved);
            if frame == 4 {
                touch(12, ui.spells[slot], TouchPhase::Started);
            } else if (5..=if slot == 3 { 71 } else { 7 }).contains(&frame) {
                let end = frame == if slot == 3 { 71 } else { 7 };
                touch(
                    12,
                    ui.spells[slot] - Vec2::X * 60.,
                    if end {
                        TouchPhase::Ended
                    } else {
                        TouchPhase::Moved
                    },
                );
            }
            let old = g.pos;
            let cd = g.cd[slot];
            pad.tick(&mut g);
            control.step(1. / 60., d, sprint, None, None, false);
            if g.cd[slot] > cd {
                casts += 1;
            }
            stride = (stride + old.distance(g.pos) / if sprint { 2.45 } else { 1.85 }).fract();
            assert!(
                g.pos.distance(control.pos) < 1e-5,
                "slot {slot} travel tick {frame}"
            );
            assert_eq!(
                g.act,
                if sprint { 2 } else { 1 },
                "slot {slot} gait tick {frame}"
            );
            assert!(g.dir.distance(d) < 1e-5, "slot {slot} facing tick {frame}");
            assert!(
                (g.phase - stride).abs() < 1e-5,
                "slot {slot} stride tick {frame}"
            );
        }
        assert!(
            casts >= if slot == 3 { 3 } else { 1 },
            "slot {slot} never fired"
        );
    }
}

#[test]
fn two_thumbs_move_and_fire() {
    let mut g = Game::new(7);
    let ui = Layout::new(2400., 1080.);
    let mut pad = Pad::new();
    for frame in 0..50 {
        let ph = if frame == 0 {
            TouchPhase::Started
        } else {
            TouchPhase::Moved
        };
        pad.finger(
            &ui,
            &g,
            4,
            ui.stick - Vec2::Y * if frame == 0 { 0. } else { 60. },
            ph,
            1. / 60.,
            60.,
            Vec2::ZERO,
        );
        pad.finger(&ui, &g, 9, ui.wheel[3], ph, 1. / 60., 60., Vec2::ZERO);
        pad.tick(&mut g);
    }
    assert!(g.pos.y > 3.8 && pad.sprint && g.cd[3] > 0.);
    pad.finger(
        &ui,
        &g,
        9,
        ui.wheel[3],
        TouchPhase::Cancelled,
        0.,
        60.,
        Vec2::ZERO,
    );
    assert!(pad.cast.is_none() && pad.stick.is_some());
}
#[test]
fn independent_touch_zones() {
    for w in [640., 720., 854., 960.] {
        let l = Layout::new(w, 400.);
        for (i, c) in l.spells.iter().enumerate() {
            assert_eq!(l.button(*c, false), Some(i));
            assert_eq!(l.button(l.wheel[i], true), Some(i));
            assert!(l.wheel[i].x > l.width * 0.5 && l.wheel[i].y < l.height - 32.);
            assert!(c.x > l.width * 0.5 && c.x < l.width - 32. && c.y < l.height - 32.);
            assert!(l
                .spells
                .iter()
                .enumerate()
                .all(|(j, p)| i == j || p.distance(*c) > 60.))
        }
    }
}
