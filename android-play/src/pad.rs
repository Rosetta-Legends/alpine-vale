use crate::battle::{Game, RANGE};
use macroquad::prelude::*;

#[derive(Default)]
pub struct Events {
    pub log: Vec<Touch>,
    minimized: bool,
}
impl macroquad::miniquad::EventHandler for Events {
    fn draw(&mut self) {}
    fn update(&mut self) {}
    fn touch_event(&mut self, p: macroquad::miniquad::TouchPhase, id: u64, x: f32, y: f32) {
        self.log.push(Touch {
            id,
            phase: p.into(),
            position: vec2(x, y),
        });
    }
    fn window_minimized_event(&mut self) {
        self.minimized = true;
    }
}

pub const LABEL: [&str; 7] = [
    "Aureate Aegis",
    "Stormcrawl",
    "Ember Volley",
    "Frost Bolt",
    "Storm Crown",
    "Lightning Strike",
    "Dodge",
];
// Logical units are independent of the render resolution.
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    /// Held upright: taller than wide. A wide screen keeps every value it had
    /// before the upright layout existed.
    pub portrait: bool,
    pub spells: [Vec2; 7],
    pub wheel: [Vec2; 7],
    pub stick: Vec2,
    pub map: Vec2,
    pub settings: Vec2,
    pub resume: Vec2,
    pub switch_mode: Vec2,
    pub switch_guide: Vec2,
    pub new_run: Vec2,
}
impl Layout {
    pub const MAP_SIZE: Vec2 = Vec2::new(174., 154.);
    pub const SLIDER: f32 = 150.;
    // Spell buttons, measured in from the right and bottom edges.
    const SPELLS: [(f32, f32); 7] = [
        (110., 210.),
        (179., 183.),
        (202., 118.),
        (119., 98.),
        (188., 53.),
        (51., 162.),
        (52., 64.),
    ];
    /// How far down the screen her feet are, wide and upright: low, between the
    /// stick and the wheel, so most of the picture is the ground ahead of her.
    const FEET: (f32, f32) = (0.7, 0.6);
    /// Upright, the boss arrow still passes between her feet and the thumbs, so a
    /// short screen lowers her less, down to where she stood before (0.47).
    const THUMBS: f32 = 370.;
    // The victory painting is 1858 by 846.
    const PAINTING: f32 = 1858. / 846.;
    /// The bars of the settings sheet: music, effects, then the zoom.
    pub fn slider(&self, index: usize) -> Vec2 {
        if self.portrait {
            // Upright, the bars stack instead of sitting side by side.
            return vec2(
                self.width * 0.5 - 66.,
                self.height * 0.5 + 114. + index as f32 * 40.,
            );
        }
        // Music and effects side by side, the zoom under the music.
        vec2(
            self.width * 0.5 + ((index % 2) as f32 - 0.5) * 304. - 66.,
            self.height * 0.5 + 48. + (index / 2) as f32 * 39.,
        )
    }
    pub fn map_badge(&self) -> Vec2 {
        self.map + Vec2::Y * (Self::MAP_SIZE.y * 0.5 + 9.)
    }
    fn map_hit(&self, p: Vec2) -> bool {
        ((p - self.map) / (Self::MAP_SIZE * 0.5)).length_squared() <= 1.1
            || (p - self.map_badge()).abs().cmple(vec2(62., 17.)).all()
    }
    pub fn field(&self, zoom: f32) -> (Vec2, f32) {
        if self.portrait {
            // The short side sets the size of the mage, exactly as it does on
            // a wide screen. The extra height becomes ground ahead and behind.
            // Her head stays under the notices and the boss arrow above it,
            // so a close camera moves her feet down the screen instead.
            let metres = self.width / 13.5 * zoom;
            let head = 233. + crate::battle::gesture::HEIGHT * metres;
            let low = (self.height * Self::FEET.1).min(self.height - Self::THUMBS).max(self.height * 0.47);
            return (
                vec2(self.width * 0.5, head.max(low)),
                metres,
            );
        }
        (
            vec2(self.width * 0.5, self.height * Self::FEET.0),
            self.height / 13.5 * zoom,
        )
    }
    /// The settings sheet, or the defeat sheet once the run is lost.
    pub fn sheet(&self, result: i32) -> Vec2 {
        match (self.portrait, result) {
            (false, _) => vec2(630., 374.),
            (true, 0) => vec2(376., 672.),
            (true, _) => vec2(376., 340.),
        }
    }
    // Half the touch width of a sheet button. The primary one resumes or restarts.
    fn reach(&self, result: i32, primary: bool) -> f32 {
        match (self.portrait, result) {
            (true, 0) if primary => 110.,
            (true, 0) => 88.,
            (false, 0) => 94.,
            _ => 106.,
        }
    }
    // Whether a new touch here takes hold of the movement stick.
    fn steers(&self, p: Vec2) -> bool {
        if self.portrait {
            p.x < self.width * 0.45 && p.y > self.height - 255.
        } else {
            p.x < self.width * 0.43 && p.y > self.height * 0.44
        }
    }
    pub fn new(w: f32, h: f32) -> Self {
        let portrait = h > w;
        let (short, long) = if portrait { (w, h) } else { (h, w) };
        let scale = (short / 400.).min(long / 704.).max(0.1);
        let (width, height) = (w / scale, h / scale);
        if portrait {
            return Self::upright(width, height, scale);
        }
        let spells = Self::SPELLS.map(|(x, y)| vec2(width - x, height - y));
        let center = vec2(width - 144., height - 120.);
        let wheel = [
            vec2(width - 46., height - 192.),
            center - Vec2::X * 72.,
            center - Vec2::Y * 72.,
            center,
            center + Vec2::X * 72.,
            center + Vec2::Y * 72.,
            vec2(width - 46., height - 48.),
        ];
        let new_run = vec2(width / 2., height / 2. + 138.);
        Self {
            width,
            height,
            scale,
            portrait: false,
            spells,
            wheel,
            stick: vec2(103., height - 95.),
            map: vec2(105., 85.),
            settings: vec2(width - 50., 39.),
            resume: new_run + Vec2::X * 200.,
            switch_mode: new_run - Vec2::X * 200.,
            switch_guide: new_run,
            new_run,
        }
    }
    // Upright, both thumbs rest above the bottom corners. The stick sits on the
    // left. The spell wheel sits on the right, with the ward above its right
    // arm and the dodge below it. The map, the gear and the counters keep
    // their corners at the top.
    fn upright(width: f32, height: f32, scale: f32) -> Self {
        let spells = Self::SPELLS.map(|(x, y)| vec2(width - x, height - y - 30.));
        let center = vec2(width - 112., height - 150.);
        let wheel = [
            vec2(width - 46., height - 236.),
            center - Vec2::X * 72.,
            center - Vec2::Y * 72.,
            center,
            center + Vec2::X * 72.,
            center + Vec2::Y * 72.,
            vec2(width - 46., height - 64.),
        ];
        let mid = vec2(width, height) * 0.5;
        Self {
            width,
            height,
            scale,
            portrait: true,
            spells,
            wheel,
            stick: vec2(103., height - 125.),
            map: vec2(105., 85.),
            settings: vec2(width - 50., 39.),
            resume: mid + vec2(0., 296.),
            switch_mode: mid + vec2(-92., 242.),
            switch_guide: mid + vec2(92., 242.),
            new_run: mid + vec2(0., 116.),
        }
    }
    /// Height of the victory painting when it sits above the rewards (upright).
    pub fn victory_art(&self) -> f32 {
        (self.height * 0.55).min(self.width / (0.375 * Self::PAINTING))
    }
    /// Centre of the victory column: the title, the rewards and the plaque.
    pub fn victory(&self) -> Vec2 {
        if self.portrait {
            return vec2(
                self.width * 0.5,
                (self.victory_art() * 0.93 + self.height - 14.) * 0.5,
            );
        }
        vec2(self.width * 0.704, self.height * 0.5)
    }
    pub fn victory_replay(&self) -> Vec2 {
        if self.portrait {
            return self.victory() + Vec2::Y * 135.;
        }
        vec2(self.width * 0.704, self.height / 2. + 135.)
    }
    pub fn button(&self, p: Vec2, wheel: bool) -> Option<usize> {
        let centers = if wheel { &self.wheel } else { &self.spells };
        centers
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                c.distance(p)
                    <= match i {
                        3 => 42.,
                        0 if wheel => 34.,
                        6 => 34.,
                        _ => 29.,
                    }
            })
            .min_by(|a, b| a.1.distance_squared(p).total_cmp(&b.1.distance_squared(p)))
            .map(|(i, _)| i)
    }
}
#[derive(Default)]
struct Finger {
    id: u64,
    start: Vec2,
    at: Vec2,
    held: f32,
    slot: usize,
    cancelled: bool,
    repeated: bool,
}
impl Finger {
    // Once a direction was chosen, returning to neutral cancels rather than
    // firing Frost Bolt. Different engage/release radii absorb thumb jitter.
    fn steer(&mut self) {
        let d = self.at - self.start;
        if d.length() < 13. {
            self.cancelled |= self.slot != 3;
            return;
        }
        if d.length() < 23. {
            return;
        }
        let horizontal = if d.x < 0. { 1 } else { 4 };
        let vertical = if d.y < 0. { 2 } else { 5 };
        let bias = if self.slot == horizontal {
            1.18
        } else if self.slot == vertical {
            0.85
        } else {
            1.
        };
        self.slot = if d.x.abs() * bias > d.y.abs() {
            horizontal
        } else {
            vertical
        };
        self.cancelled = false;
    }
}
#[derive(Default)]
pub struct Pad {
    pub wheel: bool,
    pub guide: bool,
    pub volumes: [u8; 2],
    slider: Option<(u64, usize)>,
    pub paused: bool,
    pub map: bool,
    pub restart: bool,
    pub zoom: f32,
    stick: Option<Finger>,
    cast: Option<Finger>,
    pub sprint: bool,
    pub tap: Option<(usize, Option<Vec2>)>,
    pub roll: bool,
    pub target: Option<(usize, f32)>,
    pub last: Option<(usize, f32)>,
    // The fingers on open ground, and the two that may be pinching.
    ground: Vec<pinch::Ground>,
    pinch: Option<pinch::Pair>,
    /// The Finish button was pressed: end the cleared run at the next tick.
    pub finish: bool,
    pub moved: bool,
    // Which way up the phone was at the last read.
    upright: Option<bool>,
}
impl Pad {
    /// How close the camera starts, and how far a pinch may pull it out or
    /// push it in. The far end is the view the game first shipped with.
    pub const ZOOM: f32 = 1.7;
    pub const FAR: f32 = 1.;
    pub const NEAR: f32 = 2.6;
    pub fn new() -> Self {
        Self {
            zoom: Self::ZOOM,
            wheel: true,
            guide: true,
            volumes: [30, 85],
            ..Default::default()
        }
    }
    pub fn knob(&self) -> Option<(Vec2, Vec2)> {
        // A pinch that has hold of the thumb keeps the heading it found.
        let push = |f: &Finger| (f.at - f.start).clamp_length_max(55.);
        self.stick
            .as_ref()
            .map(|f| (f.start, self.held().unwrap_or(push(f))))
    }
    /// The zoom a place along its settings bar stands for, in tenths.
    fn notch(fraction: f32) -> f32 {
        let steps = ((Self::NEAR - Self::FAR) * 10.).round();
        ((Self::FAR * 10.).round() + (fraction.clamp(0., 1.) * steps).round()) / 10.
    }
    /// How far along its settings bar the zoom stands.
    pub fn zoomed(&self) -> f32 {
        ((self.zoom - Self::FAR) / (Self::NEAR - Self::FAR)).clamp(0., 1.)
    }
    pub fn selected(&self) -> Option<usize> {
        self.cast.as_ref().filter(|f| !f.cancelled).map(|f| f.slot)
    }
    pub fn wheel_cancelled(&self) -> bool {
        self.wheel && self.cast.as_ref().is_some_and(|f| f.cancelled)
    }
    pub fn wheel_drag(&self) -> Option<Vec2> {
        self.cast
            .as_ref()
            .filter(|f| self.wheel && f.slot != 0)
            .map(|f| (f.at - f.start).clamp_length_max(56.))
    }
    fn stop(&mut self) {
        self.slider = None;
        self.stick = None;
        self.cast = None;
        self.tap = None;
        self.pinch = None;
        self.ground.clear();
        self.roll = false;
        self.sprint = false;
    }
    fn drag(f: &Finger) -> Option<Vec2> {
        let d = (f.at - f.start) * vec2(1., -1. / 0.788);
        if f.slot == 0 || d.length() < 10. {
            None
        } else {
            Some((d / 74.).clamp_length_max(1.) * RANGE[f.slot])
        }
    }
    pub fn drag_aim(&self) -> Option<Vec2> {
        self.cast
            .as_ref()
            .filter(|_| !self.wheel)
            .and_then(Self::drag)
    }
    fn finger(
        &mut self,
        ui: &Layout,
        g: &Game,
        id: u64,
        p: Vec2,
        phase: TouchPhase,
        dt: f32,
        ppm: f32,
        centre: Vec2,
    ) {
        let finished = matches!(phase, TouchPhase::Cancelled | TouchPhase::Ended);
        let cancel = phase == TouchPhase::Cancelled;
        if self.paused && g.result == 0 {
            if phase == TouchPhase::Started && self.slider.is_none() {
                self.slider = (0..3)
                    .find(|&i| {
                        let d = p - ui.slider(i);
                        d.y.abs() <= 19. && (-14. ..=Layout::SLIDER + 14.).contains(&d.x)
                    })
                    .map(|i| (id, i));
            }
            if let Some((_, index)) = self.slider.filter(|&(fid, _)| fid == id) {
                if !cancel {
                    let fraction = (p.x - ui.slider(index).x) / Layout::SLIDER;
                    if index == 2 {
                        self.zoom = Self::notch(fraction);
                    } else {
                        self.volumes[index] = ((fraction.clamp(0., 1.) * 20.).round() as u8) * 5;
                    }
                }
                if finished {
                    self.slider = None;
                }
                return;
            }
        }
        if let Some(s) = self.stick.as_mut().filter(|s| s.id == id) {
            s.at = p;
            if finished {
                self.stick = None;
                self.sprint = false
            }
            return;
        }
        if let Some(f) = self.cast.as_mut().filter(|s| s.id == id) {
            f.at = p;
            f.held += dt;
            if self.wheel && f.slot != 0 {
                f.steer();
            }
            if finished {
                let fire = self.cast.take().unwrap();
                if !cancel && !fire.cancelled && (fire.slot != 3 || !fire.repeated) {
                    self.last = Some((fire.slot, g.t + 0.82));
                    let manual = if self.wheel { None } else { Self::drag(&fire) };
                    self.tap = Some((
                        fire.slot,
                        manual
                            .map(|q| g.pos + q)
                            .or_else(|| self.in_range(g, fire.slot)),
                    ));
                }
            }
            return;
        }
        if !matches!(phase, TouchPhase::Started) {
            return;
        }
        if self.paused || g.result != 0 {
            let inside = |c: Vec2, primary: bool| {
                (p.x - c.x).abs() < ui.reach(g.result, primary) && (p.y - c.y).abs() < 26.
            };
            if g.result == 0 && inside(ui.switch_mode, false) {
                self.stop();
                self.last = None;
                self.wheel = !self.wheel;
            } else if g.result == 0 && inside(ui.switch_guide, false) {
                self.guide = !self.guide;
            } else if inside(
                match g.result {
                    0 => ui.resume,
                    1 => ui.victory_replay(),
                    _ => ui.new_run,
                },
                true,
            ) {
                self.restart = g.result != 0;
                self.paused = false;
                self.stop()
            }
            return;
        }
        if self.map {
            self.map = false;
            self.stop();
            return;
        }
        if g.cleared() && ui.finish_hit(p) {
            self.stop();
            self.finish = true;
            return;
        }
        if p.distance(ui.settings) < 28. {
            self.stop();
            self.paused = true;
            return;
        }
        if ui.map_hit(p) {
            self.stop();
            self.map = true;
            return;
        }
        if let Some(i) = ui.button(p, self.wheel) {
            self.last = matches!(i, 0 | 6).then_some((i, g.t + 0.82));
            // Defences respond on press. Neither consumes the thumb holding Frost Bolt.
            if i == 0 {
                self.tap = Some((0, None));
                return;
            }
            if i == 6 {
                self.roll = true;
                return;
            }
            self.cast = Some(Finger {
                id,
                // Direction icons are also tappable. A center flick always
                // starts at the actual finger, even on an off-center press.
                start: if self.wheel && matches!(i, 1 | 2 | 4 | 5) {
                    ui.wheel[3]
                } else {
                    p
                },
                at: p,
                slot: i,
                ..Default::default()
            });
        } else if ui.steers(p) && self.stick.is_none() {
            self.fresh(id);
            self.stick = Some(Finger {
                id,
                start: p,
                at: p,
                ..Default::default()
            });
        } else {
            // Open ground: a tap locks the enemy under it, and the finger
            // may yet turn out to be half of a pinch.
            let before = self.target;
            self.target = g
                .enemies
                .iter()
                .filter(|e| e.hp > 0.)
                .map(|e| {
                    (
                        e.id,
                        (centre + crate::project(e.pos - g.pos) * ppm
                            - vec2(
                                0.,
                                ppm * match e.kind {
                                    4 => 1.52,
                                    3 => 1.12,
                                    _ => 0.65,
                                },
                            )
                            - p * ui.scale)
                            .length(),
                    )
                })
                .filter(|(_, d)| *d < ui.scale * 40.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| (i, g.t + 5.));
            self.land(id, before);
        }
    }
    fn locked(&self, g: &Game) -> Option<Vec2> {
        self.target.and_then(|(i, end)| {
            g.enemies
                .iter()
                .find(|e| e.id == i && e.hp > 0. && end > g.t && e.pos.distance(g.pos) <= 16.)
                .map(|e| e.pos)
        })
    }
    pub fn lock(&self, g: &Game) -> Option<Vec2> {
        self.locked(g)
    }
    fn in_range(&self, g: &Game, slot: usize) -> Option<Vec2> {
        self.locked(g)
            .filter(|p| p.distance_squared(g.pos) <= RANGE[slot].powi(2))
    }
    pub fn read(
        &mut self,
        ui: &Layout,
        g: &Game,
        dt: f32,
        ppm: f32,
        centre: Vec2,
        events: &mut Events,
    ) {
        self.read_touches(ui, g, dt, ppm, centre, events, &touches());
    }
    /// `read` with the fingers currently down supplied by the caller
    /// (the film hook's scripted thumbs). The phone passes `touches()`.
    #[allow(clippy::too_many_arguments)]
    pub fn read_touches(
        &mut self,
        ui: &Layout,
        g: &Game,
        dt: f32,
        ppm: f32,
        centre: Vec2,
        events: &mut Events,
        ts: &[Touch],
    ) {
        self.fingers(ui, g, dt, ppm, centre, events, ts);
        if is_key_pressed(KeyCode::Escape) {
            self.stop();
            if self.map {
                self.map = false;
            } else {
                self.paused = !self.paused;
            }
        }
    }
    // Everything `read_touches` does with fingers. It needs no window, so the
    // tests can drive it.
    #[allow(clippy::too_many_arguments)]
    fn fingers(
        &mut self,
        ui: &Layout,
        g: &Game,
        dt: f32,
        ppm: f32,
        centre: Vec2,
        events: &mut Events,
        ts: &[Touch],
    ) {
        let active = |id| {
            ts.iter().any(|t| {
                t.id == id && !matches!(t.phase, TouchPhase::Cancelled | TouchPhase::Ended)
            })
        };
        // Turning the phone between upright and sideways moves every control.
        // Thumbs that were down during the turn belong to the old layout: let
        // go of what they held, pause a live run, and count them again only
        // once they lift and touch anew.
        if self
            .upright
            .replace(ui.portrait)
            .is_some_and(|was| was != ui.portrait)
        {
            self.stop();
            events.log.clear();
            self.paused |= g.t > 1. && g.result == 0;
        }
        if (std::mem::take(&mut events.minimized) || dt > 0.8) && g.t > 1. && g.result == 0 {
            self.stop();
            self.paused = true;
        }
        // Consume every transition even when a quick tap starts and ends in a single frame.
        if let Some(f) = &mut self.cast {
            f.held += dt.min(0.12);
        }
        // How long the thumb has had the stick (see `pinch::YOUNG`).
        if let Some(f) = &mut self.stick {
            f.held += dt.min(0.12);
        }
        for t in events.log.drain(..) {
            self.finger(ui, g, t.id, t.position / ui.scale, t.phase, 0., ppm, centre);
        }
        if self.stick.as_ref().is_some_and(|f| !active(f.id)) {
            self.stick = None;
            self.sprint = false;
        }
        if self.cast.as_ref().is_some_and(|f| !active(f.id)) {
            self.cast = None;
        }
        if self.paused || self.map || g.result != 0 {
            self.pinch = None;
            self.ground.clear();
        } else {
            self.pinch(ui, ts, dt);
        }
    }
    pub fn tick(&mut self, g: &mut Game) {
        if std::mem::take(&mut self.finish) {
            g.finish();
        }
        let d = self.knob().map_or(Vec2::ZERO, |(_, d)| d);
        self.sprint = d.length() > if self.sprint { 40. } else { 49. };
        let mv = if d.length() < 6. {
            Vec2::ZERO
        } else {
            self.moved = true;
            d * vec2(1., -1.)
        };
        let shot = self.tap.take().or_else(|| {
            let f = self.cast.as_mut()?;
            let hold = if self.wheel { 0.22 } else { 0.135 };
            if f.slot != 3
                || f.cancelled
                || f.held < hold
                || (self.wheel && f.at.distance(f.start) > 13.)
            {
                return None;
            }
            f.repeated = true;
            Some((
                3,
                self.drag_aim()
                    .map(|q| q + g.pos)
                    .or_else(|| self.in_range(g, 3)),
            ))
        });
        g.step(
            1. / 60.,
            mv,
            self.sprint,
            shot.map(|a| a.0),
            shot.and_then(|a| a.1),
            std::mem::take(&mut self.roll),
        );
    }
}

mod finish;
mod pinch;
#[cfg(test)]
mod shapes;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod turning;
#[cfg(test)]
mod wide;
#[cfg(test)]
mod zoom_bar;
#[cfg(test)]
mod zooming;
