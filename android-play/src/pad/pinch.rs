//! Two fingers on open ground zoom the camera. It does not matter which one
//! lands first, how long apart they land, or whether the first is already
//! steering: the pair becomes a pinch as soon as the finger that is not
//! steering has itself opened or closed the gap between them.
use super::*;

/// How far the gap must change before a pair is a pinch, in layout units:
/// about two millimetres of glass. Resting and tapping fingers stay under
/// it, so they never nudge the view.
pub(super) const SLACK: f32 = 12.;
/// A stick pushed less than this far stands still (see `Pad::tick`).
const STILL: f32 = 6.;
/// A thumb that has been down for less than this is not steering yet: with
/// a second finger landing right after it, the two are a pinch whose first
/// finger happened to touch the stick's corner.
pub(super) const YOUNG: f32 = 0.2;
/// The finger beside a steering thumb is resting once it has lain still
/// this long. A resting finger never keeps hold of the heading.
pub(super) const REST: f32 = 0.35;
// How far a finger may wander and still be lying still.
const WANDER: f32 = 2.;
// The place a finger is measured from trails after it this slowly, so a
// hand that creeps across the glass never opens the dead zone.
const TRAIL: f32 = 0.6;
// Two fingertips never come closer than this, which keeps the ratio sane.
const NARROW: f32 = 4.;

/// A finger that came down on open ground: not on the stick, a spell, the
/// gear, the map or the Finish button. Only these fingers and the steering
/// thumb can pinch.
pub(super) struct Ground {
    pub(super) id: u64,
    // The target as this finger's landing left it, and as it was before.
    // A pinch is not a tap: when one begins, the earlier target comes back.
    set: Option<(usize, f32)>,
    before: Option<(usize, f32)>,
}

/// Two fingers that may be pinching. `first` is the steering thumb when
/// `steers` is set; otherwise both lie on open ground.
pub(super) struct Pair {
    first: u64,
    second: u64,
    steers: bool,
    // Where the two were when they met.
    from: (Vec2, Vec2),
    // Where the gap is measured from: these places trail slowly after the
    // fingers, and the second finger's is taken again whenever it rests.
    lag: (Vec2, Vec2),
    // The gap and the zoom at the moment the pair became a pinch.
    live: Option<(f32, f32)>,
    // What the stick answers in place of its thumb: the heading it had when
    // the pinch began, or nothing for a thumb that had not started to steer
    // when the second finger landed.
    held: Option<Vec2>,
    mark: Vec2,
    quiet: f32,
}

impl Pad {
    /// The push the stick keeps while a pinch has hold of its thumb.
    pub(super) fn held(&self) -> Option<Vec2> {
        self.pinch.as_ref().and_then(|pair| pair.held)
    }

    /// Whether two fingers are zooming right now.
    pub fn pinching(&self) -> bool {
        self.pinch.as_ref().is_some_and(|pair| pair.live.is_some())
    }

    /// A finger landed on open ground. `before` is the target it found there.
    pub(super) fn land(&mut self, id: u64, before: Option<(usize, f32)>) {
        self.fresh(id);
        self.ground.retain(|finger| finger.id != id);
        self.ground.push(Ground {
            id,
            set: self.target,
            before,
        });
    }

    /// A finger just came down: whatever pair an earlier finger with the
    /// same number was in is over.
    pub(super) fn fresh(&mut self, id: u64) {
        if self
            .pinch
            .as_ref()
            .is_some_and(|pair| pair.first == id || pair.second == id)
        {
            self.pinch = None;
        }
    }

    /// Let go of the pair. A thumb that was held through a pinch steers
    /// again from where it now lies, so the heading does not jump.
    pub(super) fn part(&mut self) {
        let Some(pair) = self.pinch.take() else {
            return;
        };
        let thumb = self
            .stick
            .as_mut()
            .filter(|thumb| pair.steers && thumb.id == pair.first);
        if let (Some(_), Some(push), Some(thumb)) = (pair.live, pair.held, thumb) {
            thumb.start = thumb.at - push;
        }
    }

    /// Once a frame, with the fingers that are down: find the pair, see
    /// whether it has become a pinch, and let a pinch move the camera.
    pub(super) fn pinch(&mut self, ui: &Layout, ts: &[Touch], dt: f32) {
        let at = |id: u64| {
            ts.iter()
                .find(|t| {
                    t.id == id && !matches!(t.phase, TouchPhase::Cancelled | TouchPhase::Ended)
                })
                .map(|t| t.position / ui.scale)
        };
        self.ground.retain(|finger| at(finger.id).is_some());
        let thumb = self
            .stick
            .as_ref()
            .map(|thumb| thumb.id)
            .filter(|&id| at(id).is_some());
        // A pinch that has begun stays with its two fingers until one lifts.
        let kept = self.pinch.as_ref().is_some_and(|pair| {
            pair.live.is_some()
                && at(pair.second).is_some()
                && if pair.steers {
                    thumb == Some(pair.first)
                } else {
                    at(pair.first).is_some()
                }
        });
        if !kept {
            // Two fingers on the ground pinch between themselves and leave a
            // steering thumb alone. A single one pairs with the thumb.
            let want = match (self.ground.as_slice(), thumb) {
                ([a, b, ..], _) => Some((a.id, b.id, false)),
                ([b], Some(a)) => Some((a, b.id, true)),
                _ => None,
            };
            let same = match (&self.pinch, want) {
                (Some(pair), Some(want)) => {
                    pair.live.is_none() && (pair.first, pair.second, pair.steers) == want
                }
                (None, None) => true,
                _ => false,
            };
            if !same {
                self.part();
                if let Some((first, second, steers)) = want {
                    let (Some(a), Some(b)) = (at(first), at(second)) else {
                        return;
                    };
                    let idle = self.knob().is_none_or(|(_, push)| push.length() < STILL)
                        || self.stick.as_ref().is_none_or(|thumb| thumb.held < YOUNG);
                    self.pinch = Some(Pair {
                        first,
                        second,
                        steers,
                        from: (a, b),
                        lag: (a, b),
                        live: None,
                        // A thumb that is not steering yet waits to see
                        // whether the two fingers are a pinch.
                        held: (steers && idle).then_some(Vec2::ZERO),
                        mark: b,
                        quiet: 0.,
                    });
                }
            }
        }
        let Some(mut pair) = self.pinch.take() else {
            return;
        };
        let (Some(a), Some(b)) = (at(pair.first), at(pair.second)) else {
            return;
        };
        let gap = a.distance(b).max(NARROW);
        if pair.steers {
            if b.distance(pair.mark) > WANDER {
                pair.mark = b;
                pair.quiet = 0.;
            } else {
                // A long frame is not a long rest.
                pair.quiet += dt.min(0.05);
            }
            if pair.quiet > REST {
                // The second finger rests: it is no pinch, or no longer one.
                pair.lag.1 = b;
                if pair.live.take().is_some() {
                    let push = pair.held.take().unwrap_or(Vec2::ZERO);
                    if let Some(thumb) = &mut self.stick {
                        thumb.start = thumb.at - push;
                    }
                    pair.from = (a, b);
                    pair.held = (push.length() < STILL).then_some(Vec2::ZERO);
                }
            }
        }
        if pair.live.is_none() {
            let before = if pair.steers {
                // Only the finger that is not steering can open or close the
                // gap. A thumb steering beside a resting finger never zooms.
                pair.lag.1.distance(a)
            } else {
                pair.lag.0.distance(pair.lag.1)
            };
            if (gap - before.max(NARROW)).abs() > SLACK {
                pair.live = Some((gap, self.zoom));
                if pair.steers {
                    // She keeps walking the way she was while she zooms.
                    let push = self
                        .stick
                        .as_ref()
                        .map_or(Vec2::ZERO, |thumb| thumb.at - thumb.start);
                    pair.held = pair.held.or(Some(push.clamp_length_max(55.)));
                }
                for id in [pair.second, pair.first] {
                    let landed = self.ground.iter().find(|finger| finger.id == id);
                    if let Some(finger) = landed.filter(|finger| finger.set == self.target) {
                        self.target = finger.before;
                    }
                }
            } else if pair.held.is_some() {
                // The waiting thumb moves on its own: it is steering after all.
                let (thumb, other) = (a.distance(pair.from.0), b.distance(pair.from.1));
                if thumb > SLACK && thumb > other * 2. {
                    pair.held = None;
                }
            }
        }
        if let Some((base, zoom)) = pair.live {
            let wanted = zoom * (gap / base);
            self.zoom = wanted.clamp(Self::FAR, Self::NEAR);
            if wanted != self.zoom {
                // At either end the pinch takes a new hold of the view, so
                // turning the fingers back answers at once.
                pair.live = Some((gap, self.zoom));
            }
        } else {
            let trail = (dt / TRAIL).min(1.);
            pair.lag.1 = pair.lag.1.lerp(b, trail);
            if !pair.steers {
                pair.lag.0 = pair.lag.0.lerp(a, trail);
            }
        }
        self.pinch = Some(pair);
    }
}
