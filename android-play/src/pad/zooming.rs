//! Zooming: a pinch whichever finger lands first and whenever the second one
//! lands, with a dead zone, and the Zoom bar in the settings.
use super::pinch::{REST, SLACK};
use super::*;
use TouchPhase::*;

pub(super) const TICK: f32 = 1. / 60.;
// A phone held sideways, a small one, and two held upright.
pub(super) const SHAPES: [(f32, f32); 4] = [(2388., 1080.), (1280., 720.), (1080., 2400.), (1080., 1920.)];

/// Fingers on the glass, in layout units, played through `Pad::fingers`
/// exactly as the phone feeds them: events first, then the fingers down.
struct Hand {
    ui: Layout,
    g: Game,
    pad: Pad,
    events: Events,
    down: Vec<(u64, Vec2)>,
}
impl Hand {
    fn new(w: f32, h: f32) -> Self {
        Self {
            ui: Layout::new(w, h),
            g: Game::new(7),
            pad: Pad::new(),
            events: Events::default(),
            down: Vec::new(),
        }
    }
    fn touch(&self, id: u64, phase: TouchPhase, p: Vec2) -> Touch {
        Touch {
            id,
            phase,
            position: p * self.ui.scale,
        }
    }
    fn put(&mut self, id: u64, p: Vec2) {
        self.events.log.push(self.touch(id, Started, p));
        self.down.push((id, p));
    }
    fn slide(&mut self, id: u64, p: Vec2) {
        self.events.log.push(self.touch(id, Moved, p));
        self.down.iter_mut().find(|f| f.0 == id).unwrap().1 = p;
    }
    fn lift(&mut self, id: u64) {
        let i = self.down.iter().position(|f| f.0 == id).unwrap();
        let (_, p) = self.down.remove(i);
        self.events.log.push(self.touch(id, Ended, p));
    }
    fn at(&self, id: u64) -> Vec2 {
        self.down.iter().find(|f| f.0 == id).unwrap().1
    }
    fn gap(&self, a: u64, b: u64) -> f32 {
        self.at(a).distance(self.at(b))
    }
    // One frame: read the fingers, then step the game.
    fn frame(&mut self) {
        let ts: Vec<Touch> = self.down.iter().map(|&(id, p)| self.touch(id, Moved, p)).collect();
        let (origin, metres) = self.ui.field(self.pad.zoom);
        let (centre, ppm) = (origin * self.ui.scale, metres * self.ui.scale);
        self.pad.fingers(&self.ui, &self.g, TICK, ppm, centre, &mut self.events, &ts);
        self.pad.tick(&mut self.g);
    }
    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame();
        }
    }
    // Open ground up and to the right of the mage: no control lies there.
    fn ground(&self) -> Vec2 {
        let (ui, p) = (&self.ui, vec2(self.ui.width * 0.6, self.ui.height * 0.3));
        assert!(!ui.steers(p) && !ui.map_hit(p) && p.distance(ui.settings) >= 28.);
        assert!(ui.button(p, true).is_none() && ui.button(p, false).is_none());
        p
    }
    // The thumb takes the stick and pushes it: she walks.
    fn steer(&mut self, push: Vec2, frames: usize) {
        let stick = self.ui.stick;
        self.put(1, stick);
        self.frame();
        self.slide(1, stick + push);
        self.frames(frames);
        assert!(self.g.act == 1 && self.pad.knob().is_some_and(|(_, knob)| knob == push));
    }
}

#[test]
fn a_second_finger_zooms_whenever_it_lands_and_she_keeps_walking() {
    for (w, h) in SHAPES {
        // 50 ms, 300 ms and two seconds after the thumb began to steer.
        for wait in [3, 18, 120] {
            let mut hand = Hand::new(w, h);
            let push = vec2(18., -24.);
            hand.steer(push, wait);
            let (heading, zoom) = (hand.g.dir, hand.pad.zoom);
            assert!(heading.distance(vec2(0.6, 0.8)) < 1e-4, "{w}x{h} {wait}");
            // A thumb down for only 50 ms is not steering yet: its pinch
            // zooms just the same, and she stands instead of walking on.
            let young = (wait + 1) as f32 * TICK < super::pinch::YOUNG;
            let held = if young { Vec2::ZERO } else { push };
            let ground = hand.ground();
            let away = (ground - hand.at(1)).normalize();
            hand.put(2, ground);
            hand.frame();
            // Inside the dead zone nothing happens.
            hand.slide(2, ground + away * (SLACK - 1.));
            hand.frame();
            assert!(!hand.pad.pinching() && hand.pad.zoom == zoom, "{w}x{h} {wait}");
            // Past it the pinch begins, and the view does not jump.
            hand.slide(2, ground + away * (SLACK + 1.));
            hand.frame();
            assert!(hand.pad.pinching() && hand.pad.zoom == zoom, "{w}x{h} {wait}");
            // From there the camera follows the fingers, and she walks on
            // the way she was heading although the thumb wanders too.
            let base = hand.gap(1, 2);
            let mut last = hand.g.pos;
            for step in 1..=20 {
                hand.slide(2, ground + away * (SLACK + 1. + step as f32 * 4.));
                hand.slide(1, hand.ui.stick + push + vec2(-1., 0.5) * step as f32);
                hand.frame();
                let fits = (zoom * hand.gap(1, 2) / base).clamp(Pad::FAR, Pad::NEAR);
                assert!((hand.pad.zoom - fits).abs() < 1e-4, "{w}x{h} {wait} step {step}");
                if young {
                    assert!(hand.g.pos == last, "{w}x{h} step {step}");
                } else {
                    assert!(hand.g.dir.distance(heading) < 1e-5 && hand.g.act == 1);
                    assert!(hand.g.pos.distance(last) > 0.01, "she stopped");
                }
                last = hand.g.pos;
            }
            assert!(hand.pad.zoom > zoom + 0.2 && hand.pad.knob().unwrap().1 == held);
            // The second finger lifts. The thumb steers again from where it
            // lies: the heading does not jump, and it answers at once.
            hand.lift(2);
            hand.frame();
            let near = hand.pad.zoom;
            assert!(!hand.pad.pinching() && hand.pad.knob().unwrap().1.distance(held) < 1e-4);
            assert!(hand.g.dir.distance(heading) < 1e-5 && hand.g.act == usize::from(!young));
            hand.slide(1, hand.at(1) + vec2(-40., 0.));
            hand.frames(2);
            let turned = ((held + vec2(-40., 0.)) * vec2(1., -1.)).normalize();
            assert!(hand.g.dir.distance(turned) < 1e-4 && hand.pad.zoom == near);
            // Closing the fingers zooms back out, in the same way.
            hand.put(3, ground + away * 90.);
            hand.frame();
            hand.slide(3, ground + away * 60.);
            hand.frame();
            hand.slide(3, ground);
            hand.frame();
            assert!(hand.pad.pinching() && hand.pad.zoom < near, "{w}x{h} {wait}");
        }
    }
}

#[test]
fn two_fingers_landing_in_the_stick_corner_zoom_and_she_stands_still() {
    for (w, h) in SHAPES {
        // Together, then 50 ms, 300 ms and two seconds apart.
        for wait in [0, 3, 18, 120] {
            let mut hand = Hand::new(w, h);
            let (a, b) = (hand.ui.stick - Vec2::X * 20., hand.ui.stick + vec2(40., -10.));
            assert!(hand.ui.steers(a) && hand.ui.steers(b));
            let (start, zoom) = (hand.g.pos, hand.pad.zoom);
            hand.put(1, a);
            hand.frames(wait);
            hand.put(2, b);
            hand.frame();
            let apart = (b - a).normalize();
            for step in 1..=15 {
                hand.slide(1, a - apart * step as f32 * 3.);
                hand.slide(2, b + apart * step as f32 * 3.);
                hand.frame();
                assert!(hand.g.pos == start && hand.g.act == 0, "{w}x{h} {wait} step {step}");
            }
            assert!(hand.pad.pinching() && hand.pad.zoom > zoom + 0.3, "{w}x{h} {wait}");
            // One finger lifts first: she still does not walk off.
            hand.lift(2);
            hand.frames(3);
            assert!(hand.g.pos == start && hand.pad.knob().unwrap().1 == Vec2::ZERO);
            // The finger that stayed is the stick, and steers when pushed.
            hand.slide(1, hand.at(1) + vec2(0., -30.));
            hand.frames(3);
            assert!(hand.g.pos.y > start.y && hand.g.act == 1, "{w}x{h} {wait}");
        }
    }
}

#[test]
fn a_careless_pinch_whose_first_finger_slides_on_the_stick_does_not_walk_her_off() {
    for (w, h) in SHAPES {
        let mut hand = Hand::new(w, h);
        let (a, b) = (hand.ui.stick - Vec2::X * 20., hand.ui.stick + vec2(40., -10.));
        let apart = (b - a).normalize();
        let zoom = hand.pad.zoom;
        // The first finger lands on the stick's corner and is already
        // sliding outward when the second lands, 50 ms later.
        hand.put(1, a);
        for step in 1..=3 {
            hand.slide(1, a - apart * step as f32 * 4.);
            hand.frame();
        }
        assert!(hand.pad.knob().is_some_and(|(_, push)| push.length() > 10.));
        hand.put(2, b);
        hand.frame();
        // From the moment the second finger is down she stands, and the
        // two fingers zoom.
        let start = hand.g.pos;
        for step in 4..=18 {
            hand.slide(1, a - apart * step as f32 * 4.);
            hand.slide(2, b + apart * (step - 3) as f32 * 4.);
            hand.frame();
            assert!(hand.g.pos == start, "{w}x{h} step {step}");
        }
        assert!(hand.pad.pinching() && hand.pad.zoom > zoom + 0.3, "{w}x{h}");
        hand.lift(1);
        hand.lift(2);
        hand.frames(3);
        assert!(hand.g.pos == start && hand.pad.knob().is_none() && !hand.pad.pinching());
        // A thumb that has steered for longer than a blink keeps walking
        // through a pinch instead (the test above).
        assert!(super::pinch::YOUNG < 3. * TICK + 0.16);
    }
}

#[test]
fn a_tap_locks_its_target_and_a_resting_finger_or_a_spell_never_zooms() {
    for (w, h) in SHAPES {
        let mut hand = Hand::new(w, h);
        // A wolf two metres ahead of her.
        let wolf = hand.g.enemies.iter().find(|e| e.kind < 3 && e.hp > 0.).unwrap();
        let (id, den) = (wolf.id, wolf.pos);
        hand.g.pos = den - Vec2::Y * 2.;
        hand.steer(vec2(30., 0.), 12);
        let zoom = hand.pad.zoom;
        let mark = |hand: &Hand| {
            let wolf = hand.g.enemies.iter().find(|e| e.id == id).unwrap();
            let (origin, metres) = hand.ui.field(hand.pad.zoom);
            origin + crate::project(wolf.pos - hand.g.pos) * metres - Vec2::Y * metres * 0.65
        };
        // A quick tap with a little tremble is a target lock, not a pinch.
        let p = mark(&hand);
        hand.put(2, p);
        hand.frame();
        hand.slide(2, p + vec2(3., -2.));
        hand.frames(2);
        hand.lift(2);
        hand.frame();
        assert_eq!(hand.pad.target.map(|lock| lock.0), Some(id), "{w}x{h}");
        assert!(hand.pad.zoom == zoom && !hand.pad.pinching() && hand.g.act == 1);
        // A finger that turns out to be pinching gives the lock back.
        let locked = hand.pad.target;
        let ground = hand.ground();
        let away = (ground - hand.at(1)).normalize();
        hand.put(3, ground);
        hand.frame();
        hand.slide(3, ground + away * 30.);
        hand.frame();
        assert!(hand.pad.pinching() && hand.pad.target == locked, "{w}x{h}");
        hand.lift(3);
        hand.frame();
        let zoom = hand.pad.zoom;
        // A finger resting on the ground while the thumb steers in circles,
        // for two seconds, trembling as fingers do: no zoom, and she walks.
        hand.put(4, ground);
        let mut walked = 0.;
        for i in 0..120 {
            let last = hand.g.pos;
            hand.slide(1, hand.ui.stick + Vec2::from_angle(i as f32 * 0.1) * 45.);
            hand.slide(4, ground + vec2((i % 3) as f32 - 1., (i / 3 % 3) as f32 - 1.));
            hand.frame();
            walked += hand.g.pos.distance(last);
            assert!(hand.pad.zoom == zoom && !hand.pad.pinching(), "{w}x{h} frame {i}");
        }
        assert!(walked > 3., "{w}x{h}: the resting finger held the stick back");
        hand.lift(4);
        // The same with the resting finger down first and the thumb after.
        hand.lift(1);
        hand.frame();
        hand.put(4, ground);
        hand.frame();
        hand.put(1, hand.ui.stick);
        hand.frame();
        // She walks a circle, so it is the way walked that counts.
        let mut walked = 0.;
        for i in 0..60 {
            let last = hand.g.pos;
            hand.slide(1, hand.ui.stick + Vec2::from_angle(i as f32 * 0.1) * 45.);
            hand.frame();
            walked += hand.g.pos.distance(last);
            assert!(hand.pad.zoom == zoom && !hand.pad.pinching(), "{w}x{h} frame {i}");
        }
        assert!(walked > 1.5, "{w}x{h}");
        hand.lift(4);
        hand.frame();
        // A finger that starts on a spell never joins a pinch: not the Frost
        // Bolt thumb, not one left lying on the ward or the dodge.
        for wheel in [true, false] {
            hand.pad.wheel = wheel;
            let spells = if wheel { hand.ui.wheel } else { hand.ui.spells };
            for slot in [3, 0, 6, 1] {
                hand.put(5, spells[slot]);
                hand.frame();
                for step in 1..=12 {
                    hand.slide(5, spells[slot] - Vec2::X * step as f32 * 8.);
                    hand.frame();
                    assert!(hand.pad.zoom == zoom && !hand.pad.pinching(), "{w}x{h} {slot}");
                }
                hand.lift(5);
                hand.frame();
            }
        }
        assert!(hand.pad.knob().is_some());
    }
}

#[test]
fn free_fingers_pinch_past_the_dead_zone_and_a_pinch_that_rests_gives_the_thumb_back() {
    for (w, h) in SHAPES {
        let mut hand = Hand::new(w, h);
        hand.steer(vec2(0., -30.), 10);
        let (zoom, ground) = (hand.pad.zoom, hand.ground());
        // Two fingers on the ground while a third steers. Resting and
        // trembling, they leave the view alone.
        hand.put(2, ground);
        hand.put(3, ground + Vec2::X * 80.);
        hand.frame();
        for i in 0..90 {
            hand.slide(2, ground + vec2((i % 5) as f32 - 2., (i % 3) as f32 - 1.));
            hand.slide(3, ground + vec2(80. - (i % 4) as f32, (i % 2) as f32));
            hand.frame();
            assert!(hand.pad.zoom == zoom && !hand.pad.pinching(), "{w}x{h} frame {i}");
        }
        // Apart by more than the dead zone they zoom, and the thumb still steers.
        hand.slide(2, ground);
        hand.slide(3, ground + Vec2::X * (80. + SLACK + 2.));
        hand.frame();
        assert!(hand.pad.pinching() && hand.pad.zoom == zoom, "{w}x{h}");
        hand.slide(3, ground + Vec2::X * 140.);
        hand.slide(1, hand.ui.stick + vec2(30., 0.));
        hand.frames(2);
        let fits = zoom * 140. / (80. + SLACK + 2.);
        assert!((hand.pad.zoom - fits).abs() < 1e-4 && hand.g.dir.distance(Vec2::X) < 1e-4);
        hand.lift(3);
        hand.frame();
        assert!(!hand.pad.pinching());
        // The finger left on the ground pinches with the thumb. Then it
        // stops: after a moment it is resting, and the thumb steers again.
        let (near, away) = (hand.pad.zoom, (ground - hand.at(1)).normalize());
        hand.slide(2, ground + away * 40.);
        hand.frame();
        assert!(hand.pad.pinching() && hand.pad.zoom == near, "{w}x{h}");
        hand.slide(2, ground + away * 60.);
        hand.frame();
        let closer = hand.pad.zoom;
        assert!(closer > near);
        hand.slide(1, hand.ui.stick + vec2(0., 30.));
        hand.frames(3);
        assert!(hand.g.dir.distance(Vec2::X) < 1e-4, "{w}x{h}: the thumb steered a pinch");
        hand.frames((REST / TICK) as usize + 2);
        assert!(!hand.pad.pinching() && hand.pad.zoom == closer);
        hand.slide(1, hand.at(1) + vec2(-60., 0.));
        hand.frames(2);
        assert!(hand.g.dir.distance(-Vec2::X) < 1e-4, "{w}x{h}: the thumb did not get the stick back");
        // Moving again, the same finger zooms again, without a jump.
        hand.slide(2, ground + away * (60. + SLACK + 4.));
        hand.frame();
        assert!(hand.pad.pinching() && hand.pad.zoom == closer, "{w}x{h}");
    }
}
