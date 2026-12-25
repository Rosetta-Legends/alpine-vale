//! Both shapes of the screen: a wide one keeps the layout it always had, and
//! an upright one puts every control under a thumb, apart and off the mage.
use super::wide::WIDE;
use super::*;

pub(super) const SIDEWAYS: [(f32, f32); 6] = [
    (1920., 1080.),
    (2400., 1080.),
    (2388., 1080.),
    (2424., 1014.),
    (1280., 720.),
    (1024., 768.),
];
pub(super) const TALL: [(f32, f32); 7] = [
    (1080., 1920.),
    (1080., 2400.),
    (1080., 2388.),
    (1080., 2340.),
    (720., 1280.),
    (768., 1024.),
    (1200., 1920.),
];

// Every number a wide screen takes from the layout, in a fixed order.
fn flat(ui: &Layout) -> Vec<f32> {
    let mut v = vec![ui.width, ui.height, ui.scale];
    let fixed = [
        ui.stick,
        ui.map,
        ui.settings,
        ui.resume,
        ui.switch_mode,
        ui.switch_guide,
        ui.new_run,
    ];
    for p in ui.spells.iter().chain(&ui.wheel).chain(&fixed) {
        v.extend([p.x, p.y]);
    }
    let (origin, metres) = ui.field(1.);
    v.extend([
        origin.x,
        origin.y,
        metres,
        ui.field(1.55).1,
        ui.field(0.75).1,
    ]);
    for p in [
        ui.slider(0),
        ui.slider(1),
        ui.map_badge(),
        ui.victory_replay(),
    ] {
        v.extend([p.x, p.y]);
    }
    v
}

#[test]
fn a_wide_screen_keeps_the_layout_it_had_before_upright_play() {
    for (w, h, old) in WIDE {
        let ui = Layout::new(w, h);
        assert!(!ui.portrait, "{w}x{h}");
        let now = flat(&ui);
        assert_eq!(now.len(), old.len());
        for (i, (a, b)) in now.iter().zip(old).enumerate() {
            // Value 46 is how far down her feet are: lowered for the owner on
            // 2026-12-25, to show more of the ground ahead.
            let b = if i == 46 { ui.height * 0.7 } else { b };
            assert_eq!(a.to_bits(), b.to_bits(), "{w}x{h} value {i}: {a} was {b}");
        }
        // The touch areas that used to be written inline, against their old formulas.
        for x in 0..=48 {
            for y in 0..=48 {
                let p = vec2(ui.width * x as f32 / 48., ui.height * y as f32 / 48.);
                assert_eq!(
                    ui.steers(p),
                    p.x < ui.width * 0.43 && p.y > ui.height * 0.44
                );
            }
        }
        assert_eq!(
            [0, 1, 2].map(|result| (ui.reach(result, false), ui.reach(result, true))),
            [(94., 94.), (106., 106.), (106., 106.)]
        );
        assert_eq!([ui.sheet(0), ui.sheet(2)], [vec2(630., 374.); 2]);
        assert_eq!(ui.victory(), vec2(ui.width * 0.704, ui.height * 0.5));
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Zone {
    pub(super) name: &'static str,
    pub(super) at: Vec2,
    pub(super) half: Vec2,
    round: bool,
}
fn disc(name: &'static str, at: Vec2, r: f32) -> Zone {
    Zone {
        name,
        at,
        half: Vec2::splat(r),
        round: true,
    }
}
pub(super) fn slab(name: &'static str, at: Vec2, half: Vec2) -> Zone {
    Zone {
        name,
        at,
        half,
        round: false,
    }
}
pub(super) fn apart(a: &Zone, b: &Zone) -> bool {
    let d = (a.at - b.at).abs();
    match (a.round, b.round) {
        (true, true) => d.length() >= a.half.x + b.half.x,
        (false, false) => d.x >= a.half.x + b.half.x || d.y >= a.half.y + b.half.y,
        (true, false) => (d - b.half).max(Vec2::ZERO).length() >= a.half.x,
        (false, true) => (d - a.half).max(Vec2::ZERO).length() >= b.half.x,
    }
}
const SPELL: [&str; 7] = [
    "ward", "crawl", "ember", "frost", "crown", "strike", "dodge",
];
// Touch areas in the wheel layout. Drawn sizes for the spell buttons, whose
// touch areas have always met at Frost Bolt and Dodge (nearest wins).
fn radius(i: usize, wheel: bool) -> f32 {
    match (wheel, i) {
        (true, 3) => 42.,
        (true, 0 | 6) => 34.,
        (true, _) => 29.,
        (false, 3) => 36.,
        (false, 6) => 26.,
        (false, _) => 23.,
    }
}
pub(super) fn controls(ui: &Layout, wheel: bool) -> Vec<Zone> {
    let mut zones = vec![
        disc("stick", ui.stick, 55.),
        disc("gear", ui.settings, 28.),
        slab("gems", ui.settings - vec2(69., 0.), vec2(37.5, 14.)),
        slab("ward badge", ui.settings + vec2(-14., 46.), vec2(52.5, 12.5)),
        // The oval map and the objective badge hanging from it.
        slab("map", ui.map + vec2(0., 13.), vec2(87., 90.)),
    ];
    let spells = if wheel { &ui.wheel } else { &ui.spells };
    for (i, &at) in spells.iter().enumerate() {
        zones.push(disc(SPELL[i], at, radius(i, wheel)));
    }
    zones
}
// The mage with a little air and the ground she stands on, then her health
// bar, at the farthest, the starting and the closest camera.
pub(super) fn keep_clear(ui: &Layout) -> Vec<Zone> {
    let mut zones = Vec::new();
    for zoom in [Pad::FAR, Pad::ZOOM, Pad::NEAR] {
        let (feet, metres) = ui.field(zoom);
        let (above, below) = (1.95 * metres, 0.35 * metres);
        zones.push(slab(
            "mage",
            feet + Vec2::Y * (below - above) * 0.5,
            vec2(0.5 * metres, (above + below) * 0.5),
        ));
        zones.push(slab(
            "health bar",
            feet - Vec2::Y * 1.8 * metres,
            vec2(0.875 * metres, 5.),
        ));
    }
    zones
}

#[test]
fn both_shapes_keep_every_control_apart_on_screen_and_off_the_mage() {
    for (w, h) in SIDEWAYS.into_iter().chain(TALL) {
        let ui = Layout::new(w, h);
        assert_eq!(ui.portrait, h > w);
        let mage = keep_clear(&ui);
        for wheel in [true, false] {
            let zones = controls(&ui, wheel);
            for (i, a) in zones.iter().enumerate() {
                let (low, high) = (a.at - a.half, a.at + a.half);
                assert!(
                    low.min_element() >= 0. && high.x <= ui.width && high.y <= ui.height,
                    "{w}x{h}: {} leaves the screen",
                    a.name
                );
                for part in &mage {
                    assert!(apart(a, part), "{w}x{h}: {} covers the {}", a.name, part.name);
                }
                for b in &zones[i + 1..] {
                    assert!(apart(a, b), "{w}x{h}: {} overlaps {}", a.name, b.name);
                }
            }
            // Each control answers at its own centre, and nothing else does.
            let spells = if wheel { &ui.wheel } else { &ui.spells };
            for (i, &at) in spells.iter().enumerate() {
                assert_eq!(ui.button(at, wheel), Some(i), "{w}x{h}");
                assert!(!ui.map_hit(at) && at.distance(ui.settings) >= 28.);
            }
            assert!(ui.button(ui.stick, wheel).is_none() && ui.steers(ui.stick));
            assert!(!ui.map_hit(ui.stick) && !ui.map_hit(ui.settings));
            assert!(ui.button(ui.settings, wheel).is_none() && !ui.steers(ui.settings));
            assert!(ui.button(ui.map, wheel).is_none() && !ui.steers(ui.map));
        }
        // The wheel keeps its compass: flicks left, up, right and down.
        let hub = ui.wheel[3];
        for (slot, way) in [(1, -Vec2::X), (2, -Vec2::Y), (4, Vec2::X), (5, Vec2::Y)] {
            assert_eq!(ui.wheel[slot], hub + way * 72., "{w}x{h}");
        }
        // The victory column and its plaque stay on the screen.
        let (column, plaque) = (ui.victory(), ui.victory_replay());
        assert!(column.x - 150. >= 0. && column.x + 150. <= ui.width);
        assert!(column.y - 160. >= 0. && plaque.y + 28. <= ui.height);
        assert_eq!(plaque, column + Vec2::Y * 135.);
    }
}

#[test]
fn upright_keeps_the_controls_under_the_thumbs_and_the_corners_at_the_top() {
    for (w, h) in TALL {
        let ui = Layout::new(w, h);
        // The short side is 400 units or more, the long side 704 or more.
        assert!(ui.width >= 399.99 && ui.height >= 703.99, "{w}x{h}");
        // Stick bottom left, wheel bottom right.
        assert!(ui.stick.x < ui.width * 0.3 && ui.stick.y > ui.height - 200.);
        let hub = ui.wheel[3];
        assert!(hub.x > ui.width * 0.6 && hub.y > ui.height - 200.);
        // The ward above the wheel, the dodge in the corner below it.
        assert!(ui.wheel[0].y < ui.wheel[2].y && ui.wheel[0].x > hub.x);
        assert!(ui.wheel[6].y > ui.wheel[4].y && ui.wheel[6].x > ui.wheel[5].x);
        // A thumb resting on a bottom corner reaches every fight control.
        let reach = 285.;
        assert!(ui.stick.distance(vec2(0., ui.height)) < reach);
        for (i, at) in ui.wheel.iter().chain(&ui.spells).enumerate() {
            assert!(at.distance(vec2(ui.width, ui.height)) < reach, "{w}x{h} {i}");
        }
        // Map top left, gear top right, as on a wide screen.
        assert_eq!(ui.map, vec2(105., 85.));
        assert_eq!(ui.settings, vec2(ui.width - 50., 39.));
        // The mage stands between the two blocks, with more ground ahead
        // and behind than a wide screen shows, at the same size in pixels.
        let wide = Layout::new(h, w);
        for zoom in [Pad::FAR, Pad::ZOOM, Pad::NEAR] {
            let ((feet, metres), (old, was)) = (ui.field(zoom), wide.field(zoom));
            assert!((metres * ui.scale - was * wide.scale).abs() < 1e-3);
            // At least the ground ahead a wide screen had before it was lowered too.
            assert!(feet.y / metres > wide.height * 0.575 / was, "{w}x{h} zoom {zoom}");
            assert!((ui.height - feet.y) / metres > (wide.height - old.y) / was);
            // Her head stays under the top block with room for the boss
            // arrow, and her feet above the stick ring and the wheel hub.
            let head = feet.y - crate::battle::gesture::HEIGHT * metres;
            assert!(head > ui.map_badge().y + 12. + 49., "{w}x{h} zoom {zoom}");
            assert!(feet.y + 0.35 * metres < ui.stick.y - 55.);
            assert!(feet.y + 0.35 * metres < ui.wheel[3].y - 42.);
        }
        // The camera starts closer than the game first shipped with, and the
        // farthest pinch is that first view: a wide screen's old 13.5 m.
        assert_eq!((Pad::FAR, Pad::ZOOM, Pad::NEAR), (1., 1.7, 2.6));
        assert_eq!(Pad::new().zoom, Pad::ZOOM);
        assert_eq!(wide.field(Pad::FAR).1, wide.height / 13.5);
        assert_eq!(ui.field(Pad::FAR), (vec2(ui.width * 0.5, (ui.height * 0.6).min(ui.height - 370.).max(ui.height * 0.47)), ui.width / 13.5));
    }
}
