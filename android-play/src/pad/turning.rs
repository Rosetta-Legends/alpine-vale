//! Thumbs on an upright screen, and what happens when the phone turns.
use super::shapes::TALL;
use super::tests::contact;
use super::*;

#[test]
fn upright_thumbs_move_cast_and_reach_every_sheet_button() {
    use TouchPhase::*;
    for (w, h) in TALL {
        let ui = Layout::new(w, h);
        let mut g = Game::new(7);
        let mut pad = Pad::new();
        // The left thumb takes the stick where it is drawn and keeps it.
        contact(&mut pad, &ui, &g, 0, ui.stick, Started);
        contact(&mut pad, &ui, &g, 0, ui.stick - Vec2::Y * 60., Moved);
        let hub = ui.wheel[3];
        for (slot, way) in [(1, -Vec2::X), (2, -Vec2::Y), (4, Vec2::X), (5, Vec2::Y)] {
            contact(&mut pad, &ui, &g, 1, hub + vec2(5., -4.), Started);
            contact(&mut pad, &ui, &g, 1, hub + vec2(5., -4.) + way * 40., Moved);
            assert_eq!(pad.selected(), Some(slot), "{w}x{h}");
            contact(&mut pad, &ui, &g, 1, hub + vec2(5., -4.) + way * 40., Ended);
            assert_eq!(pad.tap.take().map(|shot| shot.0), Some(slot));
            // The direction icons are tappable too.
            contact(&mut pad, &ui, &g, 1, ui.wheel[slot], Started);
            assert_eq!(pad.selected(), Some(slot));
            contact(&mut pad, &ui, &g, 1, ui.wheel[slot], Ended);
            assert_eq!(pad.tap.take().map(|shot| shot.0), Some(slot));
        }
        // The ward and the dodge answer on press.
        contact(&mut pad, &ui, &g, 2, ui.wheel[0], Started);
        assert_eq!(pad.tap.take(), Some((0, None)));
        contact(&mut pad, &ui, &g, 3, ui.wheel[6], Started);
        assert!(std::mem::take(&mut pad.roll));
        assert!(pad.knob().is_some_and(|(start, _)| start == ui.stick));
        // A tap on open ground is neither the stick nor a spell.
        let (feet, _) = ui.field(Pad::ZOOM);
        contact(&mut pad, &ui, &g, 4, feet - Vec2::Y * 120., Started);
        assert!(pad.cast.is_none() && pad.tap.is_none() && !pad.paused && !pad.map);
        // The gear opens the sheet and lets go of the stick.
        contact(&mut pad, &ui, &g, 5, ui.settings, Started);
        assert!(pad.paused && pad.knob().is_none());
        for i in 0..2 {
            let bar = ui.slider(i);
            contact(&mut pad, &ui, &g, 6, bar + Vec2::X * 100., Started);
            contact(&mut pad, &ui, &g, 6, bar - Vec2::X * 20., Moved);
            contact(&mut pad, &ui, &g, 6, bar, Ended);
            assert_eq!(pad.volumes[i], 0);
            assert_eq!(pad.volumes[1 - i], if i == 0 { 85 } else { 0 });
        }
        contact(&mut pad, &ui, &g, 7, ui.switch_guide, Started);
        assert!(pad.paused && !pad.guide && pad.wheel);
        contact(&mut pad, &ui, &g, 7, ui.switch_mode, Started);
        assert!(pad.paused && !pad.guide && !pad.wheel);
        contact(&mut pad, &ui, &g, 7, ui.resume, Started);
        assert!(!pad.paused && !pad.restart && pad.tap.is_none());
        // Spell buttons: each fires from its own centre.
        for (i, &at) in ui.spells.iter().enumerate() {
            contact(&mut pad, &ui, &g, 8, at, Started);
            contact(&mut pad, &ui, &g, 8, at, Ended);
            if i == 6 {
                assert!(std::mem::take(&mut pad.roll));
            } else {
                assert_eq!(pad.tap.take().map(|shot| shot.0), Some(i), "{w}x{h}");
            }
        }
        // The map opens from the oval or its badge and closes anywhere.
        for p in [ui.map + Vec2::X * 80., ui.map_badge()] {
            contact(&mut pad, &ui, &g, 9, p, Started);
            assert!(pad.map);
            contact(&mut pad, &ui, &g, 9, feet, Started);
            assert!(!pad.map);
        }
        // Defeat and victory each restart from their own button only.
        for (result, button, other) in [
            (2, ui.new_run, ui.victory_replay()),
            (1, ui.victory_replay(), ui.new_run),
        ] {
            g.result = result;
            let mut pad = Pad::new();
            assert!((button - other).abs().y >= 52.);
            contact(&mut pad, &ui, &g, 0, other, Started);
            // Nor from where a settings button would be: the sheet is not open.
            contact(&mut pad, &ui, &g, 1, ui.switch_mode, Started);
            assert!(!pad.restart);
            contact(&mut pad, &ui, &g, 2, button, Started);
            assert!(pad.restart);
        }
    }
}

#[test]
fn turning_the_phone_lets_go_of_held_thumbs_without_casting() {
    use TouchPhase::*;
    const TICK: f32 = 1. / 60.;
    let wide = Layout::new(2400., 1080.);
    let tall = Layout::new(1080., 2400.);
    let touch = |id, phase, pixels: Vec2| Touch {
        id,
        phase,
        position: pixels,
    };
    let both = |a: Vec2, b: Vec2| vec![touch(4, Moved, a), touch(9, Moved, b)];

    // A turn in the opening second: nothing to pause yet.
    let mut g = Game::new(7);
    let mut pad = Pad::new();
    let mut events = Events::default();
    let (stick, hub) = (wide.stick * wide.scale, wide.wheel[3] * wide.scale);
    events.log.push(touch(4, Started, stick));
    events.log.push(touch(9, Started, hub));
    pad.fingers(&wide, &g, TICK, 80., Vec2::ZERO, &mut events, &both(stick, hub));
    assert!(pad.knob().is_some() && pad.selected() == Some(3));
    // Both thumbs are still down. The same pixels now mean another layout,
    // and the lift that would have fired a flick arrives during the turn.
    events.log.push(touch(9, Moved, hub - Vec2::X * 130.));
    events.log.push(touch(9, Ended, hub - Vec2::X * 130.));
    pad.fingers(&tall, &g, TICK, 80., Vec2::ZERO, &mut events, &both(stick, hub));
    assert!(pad.knob().is_none() && pad.selected().is_none());
    assert!(pad.tap.is_none() && !pad.roll && !pad.paused && events.log.is_empty());
    // The stale thumbs slide apart: no pinch, no stick, no spell.
    let start = g.pos;
    for step in 1..=12 {
        let spread = Vec2::X * step as f32 * 30.;
        let down = both(stick - spread, hub + spread);
        events.log.extend(down.iter().cloned());
        pad.fingers(&tall, &g, TICK, 80., Vec2::ZERO, &mut events, &down);
        pad.tick(&mut g);
    }
    assert_eq!((pad.zoom, g.cd, g.pos), (Pad::ZOOM, [0.; 6], start));
    assert!(pad.knob().is_none() && pad.cast.is_none());
    // One thumb lifts and lands on the upright stick. It works at once,
    // and the other, still stale, stays out of it.
    let knob = tall.stick * tall.scale;
    events.log.push(touch(4, Ended, stick));
    events.log.push(touch(4, Started, knob));
    events.log.push(touch(4, Moved, knob - Vec2::Y * 60. * tall.scale));
    let down = both(knob - Vec2::Y * 60. * tall.scale, hub + Vec2::X * 500.);
    pad.fingers(&tall, &g, TICK, 80., Vec2::ZERO, &mut events, &down);
    pad.tick(&mut g);
    assert!(pad.knob().is_some() && g.pos.y > start.y && pad.zoom == Pad::ZOOM);
    // Both lift. Two fresh fingers pinch again.
    pad.fingers(&tall, &g, TICK, 80., Vec2::ZERO, &mut events, &[]);
    assert!(pad.knob().is_none() && pad.ground.is_empty());
    let open = vec2(540., 900.);
    for step in 0..4 {
        let spread = Vec2::X * (100. + step as f32 * 40.);
        let down = both(open - spread, open + spread);
        if step == 0 {
            events.log.push(touch(4, Started, open - spread));
            events.log.push(touch(9, Started, open + spread));
        }
        pad.fingers(&tall, &g, TICK, 80., Vec2::ZERO, &mut events, &down);
        // The camera starts at 1.7. The first spread past the dead zone
        // begins the pinch without a jump; then it comes in as they part.
        assert_eq!(pad.pinching(), step > 0);
        assert!(if step < 2 { pad.zoom == Pad::ZOOM } else { pad.zoom > Pad::ZOOM });
    }
    // Spread wide, it stops at the closest view. Closed, at the farthest,
    // which is the view the game first shipped with.
    assert_eq!(pad.zoom, Pad::NEAR);
    let closed = Vec2::X * 20.;
    pad.fingers(&tall, &g, TICK, 80., Vec2::ZERO, &mut events, &both(open - closed, open + closed));
    assert_eq!(pad.zoom, Pad::FAR);
    // At either end the pinch takes a new hold, so the way back answers at
    // once: from the farthest view, fingers 1.7 times as far apart give 1.7.
    let half = closed * 1.7;
    pad.fingers(&tall, &g, TICK, 80., Vec2::ZERO, &mut events, &both(open - half, open + half));
    assert!((pad.zoom - Pad::ZOOM).abs() < 1e-5);

    // A turn in the middle of a run pauses it, and the turn back does too.
    let mut g = Game::new(7);
    let mut pad = Pad::new();
    events.log.push(touch(4, Started, stick));
    for _ in 0..70 {
        let down = vec![touch(4, Moved, stick - Vec2::Y * 60. * wide.scale)];
        events.log.extend(down.iter().cloned());
        pad.fingers(&wide, &g, TICK, 80., Vec2::ZERO, &mut events, &down);
        pad.tick(&mut g);
    }
    assert!(g.t > 1. && pad.sprint && !pad.paused);
    for (ui, other) in [(&tall, &wide), (&wide, &tall)] {
        events.log.push(touch(9, Started, other.wheel[3] * other.scale));
        let down = both(stick, other.wheel[3] * other.scale);
        pad.fingers(ui, &g, TICK, 80., Vec2::ZERO, &mut events, &down);
        assert!(pad.paused && pad.knob().is_none() && !pad.sprint);
        assert!(pad.cast.is_none() && pad.tap.is_none());
        // Resume sits where the new shape draws it.
        events.log.push(touch(4, Ended, stick));
        events.log.push(touch(9, Ended, stick));
        events.log.push(touch(4, Started, ui.resume * ui.scale));
        events.log.push(touch(4, Ended, ui.resume * ui.scale));
        pad.fingers(ui, &g, TICK, 80., Vec2::ZERO, &mut events, &[]);
        assert!(!pad.paused && !pad.restart && pad.ground.is_empty());
    }
    // Turning between the two sideways holds changes nothing.
    let mut pad = Pad::new();
    events.log.push(touch(4, Started, stick));
    pad.fingers(&wide, &g, TICK, 80., Vec2::ZERO, &mut events, &both(stick, hub));
    let flipped = Layout::new(2400., 1080.);
    pad.fingers(&flipped, &g, TICK, 80., Vec2::ZERO, &mut events, &both(stick, hub));
    assert!(pad.knob().is_some() && !pad.paused);
}
