//! The Zoom bar in the settings sheet: the always-visible way to set the
//! camera that a pinch also moves.
use super::zooming::{SHAPES, TICK};
use super::*;
use TouchPhase::*;

#[test]
fn the_zoom_bar_in_the_settings_sets_the_camera_in_both_shapes() {
    for (w, h) in SHAPES {
        let ui = Layout::new(w, h);
        let g = Game::new(7);
        let mut pad = Pad::new();
        let touch = |pad: &mut Pad, id, p, phase| pad.finger(&ui, &g, id, p, phase, TICK, 80., Vec2::ZERO);
        touch(&mut pad, 0, ui.settings, Started);
        assert!(pad.paused);
        // The bar lies inside the sheet, clear of the other bars and buttons.
        let (bar, mid, half) = (ui.slider(2), vec2(ui.width, ui.height) * 0.5, ui.sheet(0) * 0.5);
        assert!((bar.x - 71. - mid.x).abs() <= half.x - 6. && (bar.x + 208. - mid.x).abs() <= half.x - 6.);
        assert!((bar.y - mid.y).abs() + 19. <= half.y - 6., "{w}x{h}");
        for other in [ui.slider(0), ui.slider(1)] {
            assert!((bar.y - other.y).abs() >= 38. || (bar.x - other.x).abs() >= 290.);
        }
        for button in [ui.switch_mode, ui.switch_guide, ui.resume] {
            assert!((button.y - bar.y).abs() >= 26. + 19., "{w}x{h}");
        }
        if !ui.portrait {
            // Sideways it shares its row with the loot counters on the right.
            assert!(bar.x + Layout::SLIDER + 38. + 20. <= mid.x + 26. - 13.);
            assert!(mid.x + 26. + 3. * 72. + 32. + 18. <= mid.x + half.x - 6.);
        }
        // Its ends are the farthest and the closest view, in steps of a tenth.
        assert_eq!(pad.zoomed(), (Pad::ZOOM - Pad::FAR) / (Pad::NEAR - Pad::FAR));
        let along = |tenths: f32| bar + Vec2::X * Layout::SLIDER * tenths / 16.;
        touch(&mut pad, 1, along(7.), Started);
        assert_eq!(pad.zoom, Pad::ZOOM, "{w}x{h}");
        for (tenths, zoom) in [(-3., Pad::FAR), (0., 1.), (3.4, 1.3), (12., 2.2), (16., 2.6), (20., Pad::NEAR)] {
            touch(&mut pad, 1, along(tenths), Moved);
            assert_eq!(pad.zoom, zoom, "{w}x{h} {tenths}");
        }
        touch(&mut pad, 1, along(12.), Ended);
        assert!(pad.zoom == 2.2 && pad.volumes == [30, 85] && pad.paused && pad.tap.is_none());
        // The sound bars still answer, and leave the camera alone.
        touch(&mut pad, 2, ui.slider(1), Started);
        touch(&mut pad, 2, ui.slider(1), Ended);
        assert!(pad.volumes == [30, 0] && pad.zoom == 2.2);
        // Back in the run the camera stays where the bar put it. A new run
        // copies `zoom` over with the other settings (see `lib.rs`).
        touch(&mut pad, 3, ui.resume, Started);
        assert!(!pad.paused && pad.zoom == 2.2 && !pad.restart);
    }
}
