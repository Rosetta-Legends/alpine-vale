//! The advert camera: desktop `film` builds only, never in the APK.
//!
//! It plays the real game (battle, pad, land, actors, sparks, ui) at the
//! fixed 60 Hz step, seeded from the command line. Scripted thumbs touch the
//! real stick and spell wheel through `Pad::read_touches`. Each frame is drawn
//! into an off-screen canvas of the chosen size, so a 1080x1920 take never
//! depends on the desktop. The window itself is tiny and opens off-screen. The
//! desktop build has no audio, so a film is always silent. The simulation never
//! reads the frame size, so one seed and script give the same take at every size.
//!
//! ```text
//! AlpineFilm.exe --out DIR --frames 900 --seed 7 --size 1920x1080
//!                [--script FILE] [--pos 6000,100] [--fps 30|60] [--words] [--endcards] [--dry] [--bars damaged]
//! ```
//! Writes `f0000.png ...`, `events.tsv`, `state.tsv`, `foes.tsv`, `loot.tsv` and `film log.txt` to DIR.
//! `--dry` plays the same game without drawing, saving frames or waiting on the display.
//! `--words` keeps the interface's words. By default only numbers stay. With
//! `--endcards`, the Defeated sheet and the Victory art are drawn after the run
//! ends. By default the field keeps playing under them.
use crate::battle::{Game, RANGE};
use crate::pad::{Events, Layout, Pad};
use macroquad::prelude::*;
use std::cell::RefCell;
use std::fmt::Write as _;
use std::path::PathBuf;

pub const TITLE: &str = "Alpine Vale Film";
const CHILD: &str = "ALPINE_FILM_CHILD";
const DT: f32 = 1. / 60.;
const HEIGHT: [f32; crate::battle::TALL.len()] = crate::battle::TALL;
// A hit counts as visibly touched when a drawn spell quad is this close (metres).
const CONTACT: f32 = 0.3;

thread_local! {
    static CANVAS: RefCell<Option<RenderTarget>> = const { RefCell::new(None) };
}

/// The off-screen frame the game is drawing into, while filming.
pub(crate) fn canvas() -> Option<RenderTarget> {
    CANVAS.with(|c| c.borrow().clone())
}

fn arg(key: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}
fn flag(key: &str) -> bool {
    std::env::args().any(|a| a == key)
}
fn pair<T: std::str::FromStr>(s: &str, sep: char) -> Option<(T, T)> {
    let (a, b) = s.split_once(sep)?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}
fn size() -> (u32, u32) {
    arg("--size")
        .and_then(|s| pair(&s, 'x'))
        .filter(|&(w, h): &(u32, u32)| (16..=8192).contains(&w) && (16..=8192).contains(&h))
        .unwrap_or((1920, 1080))
}
fn position() -> (i32, i32) {
    arg("--pos").and_then(|s| pair(&s, ',')).unwrap_or((6000, 100))
}

/// Entry point of `AlpineFilm.exe`.
pub fn start() {
    #[cfg(windows)]
    if std::env::var_os(CHILD).is_none() {
        // Relaunch so the first window opens at --pos without activation:
        // nothing ever flashes on the owner's screens or takes her focus.
        std::process::exit(win::relaunch(position()));
    }
    macroquad::Window::from_config(
        Conf {
            window_title: TITLE.to_owned(),
            window_width: 320,
            window_height: 180,
            sample_count: 0,
            fullscreen: false,
            high_dpi: false,
            window_resizable: false,
            // No vsync: the film never waits on the display of a hidden window.
            platform: macroquad::miniquad::conf::Platform {
                swap_interval: Some(0),
                ..Default::default()
            },
            ..Default::default()
        },
        run(),
    );
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    #[repr(C)]
    struct StartupInfo {
        cb: u32,
        reserved: *mut u16,
        desktop: *mut u16,
        title: *mut u16,
        x: u32,
        y: u32,
        x_size: u32,
        y_size: u32,
        x_chars: u32,
        y_chars: u32,
        fill: u32,
        flags: u32,
        show: u16,
        reserved2_len: u16,
        reserved2: *mut u8,
        input: *mut c_void,
        output: *mut c_void,
        error: *mut c_void,
    }
    #[repr(C)]
    struct ProcessInfo {
        process: *mut c_void,
        thread: *mut c_void,
        pid: u32,
        tid: u32,
    }
    const STARTF_USESHOWWINDOW: u32 = 0x1;
    const STARTF_USEPOSITION: u32 = 0x4;
    const SW_SHOWNOACTIVATE: u16 = 4;
    const SWP_NOSIZE: u32 = 0x1;
    const SWP_NOZORDER: u32 = 0x4;
    const SWP_NOACTIVATE: u32 = 0x10;
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateProcessW(
            app: *const u16,
            cmd: *mut u16,
            process: *mut c_void,
            thread: *mut c_void,
            inherit: i32,
            flags: u32,
            env: *mut c_void,
            dir: *const u16,
            si: *mut StartupInfo,
            pi: *mut ProcessInfo,
        ) -> i32;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn GetExitCodeProcess(h: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
        fn GetCommandLineW() -> *const u16;
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn SetWindowPos(h: *mut c_void, after: *mut c_void, x: i32, y: i32, cx: i32, cy: i32, f: u32) -> i32;
    }

    pub fn relaunch((x, y): (i32, i32)) -> i32 {
        std::env::set_var(super::CHILD, "1");
        unsafe {
            let line = GetCommandLineW();
            let mut n = 0;
            while *line.add(n) != 0 {
                n += 1;
            }
            let mut cmd: Vec<u16> = std::slice::from_raw_parts(line, n).to_vec();
            cmd.push(0);
            let mut si: StartupInfo = std::mem::zeroed();
            si.cb = std::mem::size_of::<StartupInfo>() as u32;
            si.flags = STARTF_USEPOSITION | STARTF_USESHOWWINDOW;
            si.x = x as u32;
            si.y = y as u32;
            si.show = SW_SHOWNOACTIVATE;
            let mut pi: ProcessInfo = std::mem::zeroed();
            let made = CreateProcessW(
                std::ptr::null(),
                cmd.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                1,
                0,
                std::ptr::null_mut(),
                std::ptr::null(),
                &mut si,
                &mut pi,
            );
            if made == 0 {
                return 3;
            }
            WaitForSingleObject(pi.process, u32::MAX);
            let mut code = 1;
            GetExitCodeProcess(pi.process, &mut code);
            CloseHandle(pi.thread);
            CloseHandle(pi.process);
            code as i32
        }
    }

    /// Belt and braces: keep the film window parked off-screen.
    pub fn park((x, y): (i32, i32)) {
        let title: Vec<u16> = super::TITLE.encode_utf16().chain([0]).collect();
        unsafe {
            let h = FindWindowW(std::ptr::null(), title.as_ptr());
            if !h.is_null() {
                SetWindowPos(h, std::ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }
}
#[cfg(windows)]
use win::park;
#[cfg(not(windows))]
fn park(_: (i32, i32)) {}

// ---------------------------------------------------------------- script

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Find(bool),
    Hair(Option<Vec2>),
    Press(usize),
    Roll(Option<Vec2>),
    Bait(usize, Vec2, u32),
    Walk(Vec2),
    Run(Vec2),
    Stand,
    /// `attack <slam|row|stomp|volley> [X Y]`: the nearest awake guardian starts it now.
    Attack(String, Option<Vec2>),
    /// `camp X Y grunt runner ...`: a sleeping camp of lesser enemies (at most five).
    Camp(Vec2, Vec<String>),
    /// `tap gear|map|resume`: one real tap on that control.
    Tap(String),
    /// `fell guardians`: every living guardian falls as if killed (drops, cleared run).
    Fell,
    Doom,
}

#[derive(Default, Debug)]
struct Script {
    title: String,
    seed: Option<u64>,
    route: Vec<Vec2>,
    route2: Vec<Vec2>,
    attacks: Vec<String>,
    cues: Vec<(f32, Act)>,
    notes: Vec<String>,
    /// `auto = off`: the pilot does only what the script says.
    manual: bool,
    /// `zoom = 1.7`: the view scale at the start (default: the game's own).
    zoom: Option<f32>,
    /// `blows = phone` (slam and row with the old burst, as on the phone) or `blows = four`.
    four_blows: Option<bool>,
}

fn points(s: &str) -> Vec<Vec2> {
    s.split(';')
        .filter_map(|p| {
            let mut it = p.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
            Some(vec2(it.next()?, it.next()?))
        })
        .collect()
}

fn loot_kind(s: &str) -> Option<usize> {
    Some(match s {
        "gems" | "gem" | "find" => 0,
        "chest" => 1,
        "scroll" | "teleport" | "portal" => 2,
        "hourglass" | "speed" => 3,
        _ => return None,
    })
}

impl Script {
    fn parse(text: &str) -> Self {
        let mut s = Script::default();
        for (n, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("at ") {
                let w: Vec<&str> = rest.split_whitespace().collect();
                let t = w.first().and_then(|t| t.parse::<f32>().ok());
                let num = |i: usize| w.get(i).and_then(|v| v.parse::<f32>().ok());
                let act = match (t, w.get(1).copied()) {
                    (Some(_), Some("find")) => Some(Act::Find(w.get(2) == Some(&"right"))),
                    (Some(_), Some("hair")) => Some(Act::Hair(num(2).zip(num(3)).map(|(x, y)| vec2(x, y)))),
                    (Some(_), Some("roll")) => Some(Act::Roll(num(2).zip(num(3)).map(|(x, y)| vec2(x, y)))),
                    (Some(_), Some("stand")) => Some(Act::Stand),
                    (Some(_), Some("run")) => num(2).zip(num(3)).map(|(x, y)| Act::Run(vec2(x, y))),
                    (Some(_), Some("doom")) => Some(Act::Doom),
                    (Some(_), Some("press")) => w
                        .get(2)
                        .and_then(|v| v.parse::<usize>().ok())
                        .filter(|&s| s <= 6)
                        .map(Act::Press),
                    (Some(_), Some("walk")) => num(2).zip(num(3)).map(|(x, y)| Act::Walk(vec2(x, y))),
                    (Some(_), Some("attack")) => w
                        .get(2)
                        .map(|a| Act::Attack(a.to_string(), num(3).zip(num(4)).map(|(x, y)| vec2(x, y)))),
                    (Some(_), Some("camp")) => num(2)
                        .zip(num(3))
                        .map(|(x, y)| Act::Camp(vec2(x, y), w[4.min(w.len())..].iter().map(|r| r.to_string()).collect())),
                    (Some(_), Some("fell")) if w.get(2) == Some(&"guardians") => Some(Act::Fell),
                    (Some(_), Some("tap")) => w
                        .get(2)
                        .filter(|c| matches!(**c, "gear" | "map" | "resume"))
                        .map(|c| Act::Tap(c.to_string())),
                    (Some(_), Some("bait")) => {
                        let kind = w.get(2).and_then(|k| loot_kind(k));
                        let count = w.get(5).and_then(|v| v.parse::<u32>().ok()).unwrap_or(1);
                        match (kind, num(3), num(4)) {
                            (Some(k), Some(x), Some(y)) => Some(Act::Bait(k, vec2(x, y), count)),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                match (t, act) {
                    (Some(t), Some(a)) => s.cues.push((t, a)),
                    _ => s.notes.push(format!("line {}: not understood: {raw}", n + 1)),
                }
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                s.notes.push(format!("line {}: not understood: {raw}", n + 1));
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "title" => s.title = value.to_owned(),
                "seed" => s.seed = value.parse().ok(),
                "route" => s.route = points(value),
                "route2" => s.route2 = points(value),
                "attacks" => s.attacks = value.split_whitespace().map(str::to_owned).collect(),
                "track" => {}
                "blows" => match value {
                    "phone" => s.four_blows = Some(false),
                    "four" => s.four_blows = Some(true),
                    _ => s.notes.push(format!("line {}: blows is phone or four: {raw}", n + 1)),
                },
                "zoom" => s.zoom = value.parse().ok().filter(|z: &f32| z.is_finite() && *z > 0.),
                "auto" => s.manual = matches!(value, "off" | "no" | "false" | "0"),
                other => s.notes.push(format!("line {}: unknown key {other}", n + 1)),
            }
        }
        s.cues.sort_by(|a, b| a.0.total_cmp(&b.0));
        s
    }
}

// ---------------------------------------------------------------- pilot

/// What the two thumbs do on one tick. `push` is the stick offset in logical
/// units (screen y down, 55 = the rim), `press` starts a gesture on a wheel slot.
#[derive(Default, Clone, Copy)]
struct Thumbs {
    push: Option<Vec2>,
    press: Option<usize>,
}

fn stick(d: Vec2, speed: f32) -> Option<Vec2> {
    let d = d.normalize_or_zero();
    (d != Vec2::ZERO).then(|| vec2(d.x, -d.y) * speed)
}

#[derive(PartialEq)]
enum Leg {
    Route,
    Find(bool),
    Route2,
}

/// The film's player. It decides in world space only, from the game state.
struct Pilot {
    route: Vec<Vec2>,
    route2: Vec<Vec2>,
    leg: Leg,
    next: usize,
    order: usize,
    busy_until: f32,
    /// An armed dodge by a hair, optionally rolling toward a world point.
    hair: Option<Option<Vec2>>,
    /// A scripted walk or run target and its stick push (38 walks, 55 sprints).
    walk: Option<(Vec2, f32)>,
    /// Scripted wheel presses, last pops first; a roll may carry a direction.
    queued: Vec<(usize, Option<Vec2>)>,
    /// `auto = off`: no improvised shield, fighting, loot detours or dodges.
    manual: bool,
    /// Set when a walk or run target is reached (logged as `arrive`).
    arrived: Option<Vec2>,
    /// `stand`: no route or find leg until the next walk, run or find cue.
    halted: bool,
}

const SPELLS: [usize; 5] = [4, 2, 5, 1, 3];
// The pilot backs off inside the first distance and closes in beyond the second (metres).
const FIGHT: (f32, f32) = (4., 6.);
// Stick pushes: a walk stays under the pad's 40-unit sprint release, a run is the rim.
const WALK: f32 = 38.;
const RUN: f32 = 55.;

impl Pilot {
    fn new(script: &Script) -> Self {
        let route = if script.route.is_empty() && !script.manual {
            vec![vec2(0., 12.), vec2(0., 40.), vec2(0., 80.), vec2(0., 120.)]
        } else {
            script.route.clone()
        };
        Pilot {
            route,
            route2: script.route2.clone(),
            leg: Leg::Route,
            next: 0,
            order: 0,
            busy_until: 0.,
            hair: None,
            walk: None,
            queued: vec![],
            manual: script.manual,
            arrived: None,
            halted: false,
        }
    }

    fn think(&mut self, g: &Game) -> Thumbs {
        let mut th = Thumbs::default();
        if g.result != 0 || g.hp <= 0. {
            return th;
        }
        let t = g.t;
        let free = t >= self.busy_until;
        let press = |th: &mut Thumbs, slot: usize, busy: &mut f32| {
            th.press = Some(slot);
            *busy = t + if matches!(slot, 0 | 6) { 0.1 } else { 0.24 };
        };
        if free {
            if let Some((slot, toward)) = self.queued.pop() {
                press(&mut th, slot, &mut self.busy_until);
                // An aimed roll: the stick points there on the tick of the tap.
                if let Some(p) = toward.filter(|_| slot == 6) {
                    th.push = stick(p - g.pos, 45.);
                    return th;
                }
            }
        }
        // A scripted walk or run ignores the fight and the warnings.
        if let Some((to, speed)) = self.walk {
            if to.distance(g.pos) < 0.8 {
                self.walk = None;
                self.arrived = Some(g.pos);
            } else {
                th.push = stick(to - g.pos, speed);
                return th;
            }
        }
        // Marked ground under her: step out and roll (or, by a hair, wait).
        let danger = g
            .fx
            .iter()
            .filter(|f| f.kind == 7 && f.to.distance(g.pos) <= f.radius + 0.4)
            .map(|f| (f.life - f.age, f.to, f.radius))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((left, at, radius)) = danger {
            let boss = radius >= 2.;
            let hair = self.hair.filter(|_| boss);
            if hair.is_some() || !self.manual {
                if hair.is_some() && left > 0.2 {
                    return th;
                }
                let away = (g.pos - at).normalize_or(Vec2::X);
                let out = (away + vec2(away.x.signum(), 0.4) * 0.6).normalize_or_zero();
                let toward = hair.flatten().map_or(out, |p| p - g.pos);
                th.push = stick(toward, 45.);
                if (left < 0.45 || hair.is_some()) && g.dodge <= 0. && th.press.is_none() {
                    if hair.is_some() {
                        self.hair = None;
                    }
                    press(&mut th, 6, &mut self.busy_until);
                }
                return th;
            }
        }
        if !self.manual {
            if g.shield <= 0. && g.cd[0] <= 0. && t > 0.6 && free && th.press.is_none() {
                press(&mut th, 0, &mut self.busy_until);
            }
            let nearest = g
                .enemies
                .iter()
                .filter(|e| e.hp > 0. && e.awake)
                .map(|e| (e.pos.distance(g.pos), e.pos))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((d, at)) = nearest {
                let to = (at - g.pos).normalize_or_zero();
                let side = vec2(-to.y, to.x);
                // Fight 4-6 m away, so the fight stays inside both frame shapes.
                th.push = if d < FIGHT.0 {
                    stick(-to + side * 0.8, 40.)
                } else if d > FIGHT.1 {
                    stick(to, 40.)
                } else {
                    stick(side * 0.3 + to * 0.2, 20.)
                };
                if free && th.press.is_none() {
                    for k in 0..SPELLS.len() {
                        let s = SPELLS[(self.order + k) % SPELLS.len()];
                        if g.cd[s] > 0. || d > RANGE[s] {
                            continue;
                        }
                        press(&mut th, s, &mut self.busy_until);
                        self.order = (self.order + k + 1) % SPELLS.len();
                        break;
                    }
                }
                return th;
            }
            if let Some(l) = g
                .loot
                .iter()
                .filter(|l| !l.is_find() && l.pos.distance(g.pos) < 9.)
                .min_by(|a, b| a.pos.distance(g.pos).total_cmp(&b.pos.distance(g.pos)))
            {
                th.push = stick(l.pos - g.pos, 45.);
                return th;
            }
        }
        if self.halted {
            return th;
        }
        if let Leg::Find(right) = self.leg {
            // The nearest find on that side AHEAD of her, so the film keeps
            // travelling away from the camera. None ahead: carry on (route2).
            let find = g
                .loot
                .iter()
                .filter(|l| l.is_find() && (l.pos.x > 0.) == right && l.pos.y > g.pos.y - 2.)
                .min_by(|a, b| a.pos.distance(g.pos).total_cmp(&b.pos.distance(g.pos)));
            match find {
                Some(l) => {
                    th.push = stick(l.pos - g.pos, 45.);
                    return th;
                }
                None => {
                    self.leg = Leg::Route2;
                    self.next = 0;
                }
            }
        }
        let route = if self.leg == Leg::Route { &self.route } else { &self.route2 };
        while self.next < route.len() && route[self.next].distance(g.pos) < 1.5 {
            self.next += 1;
        }
        if let Some(&p) = route.get(self.next) {
            th.push = stick(p - g.pos, 45.);
        } else if self.leg == Leg::Route && !self.route2.is_empty() {
            self.leg = Leg::Route2;
            self.next = 0;
        }
        th
    }
}
// ---------------------------------------------------------------- thumbs to touches

/// Turns the pilot's intentions into real touch events on the stick and wheel.
#[derive(Default)]
struct Hands {
    stick: Option<Vec2>,
    gesture: Option<(u64, usize, u32)>,
    next_id: u64,
    /// A scripted tap: (where, already down). It lifts on the next tick.
    tap: Option<(Vec2, bool)>,
}

impl Hands {
    fn touch(id: u64, phase: TouchPhase, logical: Vec2, ui: &Layout) -> Touch {
        Touch {
            id,
            phase,
            position: logical * ui.scale,
        }
    }

    /// Queue this tick's events and return the fingers that stay down.
    fn feed(&mut self, ui: &Layout, th: Thumbs, events: &mut Events) -> Vec<Touch> {
        let mut down = Vec::with_capacity(2);
        match (self.stick, th.push) {
            (None, Some(d)) => {
                events.log.push(Self::touch(1, TouchPhase::Started, ui.stick, ui));
                events.log.push(Self::touch(1, TouchPhase::Moved, ui.stick + d, ui));
            }
            (Some(_), Some(d)) => events.log.push(Self::touch(1, TouchPhase::Moved, ui.stick + d, ui)),
            (Some(d), None) => events.log.push(Self::touch(1, TouchPhase::Ended, ui.stick + d, ui)),
            (None, None) => {}
        }
        self.stick = th.push;
        if let Some(d) = self.stick {
            down.push(Self::touch(1, TouchPhase::Moved, ui.stick + d, ui));
        }
        if self.gesture.is_none() {
            if let Some(slot) = th.press {
                self.next_id += 1;
                let id = 100 + self.next_id;
                let start = if matches!(slot, 0 | 3 | 6) { ui.wheel[slot] } else { ui.wheel[3] };
                events.log.push(Self::touch(id, TouchPhase::Started, start, ui));
                self.gesture = Some((id, slot, 0));
            }
        }
        if let Some((id, slot, age)) = self.gesture {
            let hub = ui.wheel[3];
            // Taps lift on the next tick, Frost Bolt after three, flicks travel
            // 40 units out from the hub over ten ticks and release on the twelfth.
            let (at, end) = match slot {
                0 | 6 => (ui.wheel[slot], 1),
                3 => (hub, 3),
                _ => {
                    let dir = (ui.wheel[slot] - hub).normalize_or_zero();
                    (hub + dir * 40. * (age as f32 / 10.).min(1.), 12)
                }
            };
            if age >= end {
                events.log.push(Self::touch(id, TouchPhase::Ended, at, ui));
                self.gesture = None;
            } else {
                if age > 0 {
                    events.log.push(Self::touch(id, TouchPhase::Moved, at, ui));
                }
                down.push(Self::touch(id, TouchPhase::Moved, at, ui));
                self.gesture = Some((id, slot, age + 1));
            }
        }
        match self.tap {
            Some((at, false)) => {
                events.log.push(Self::touch(90, TouchPhase::Started, at, ui));
                down.push(Self::touch(90, TouchPhase::Moved, at, ui));
                self.tap = Some((at, true));
            }
            Some((at, true)) => {
                events.log.push(Self::touch(90, TouchPhase::Ended, at, ui));
                self.tap = None;
            }
            None => {}
        }
        down
    }
}

// ---------------------------------------------------------------- record

const ELEMENT: [&str; 3] = ["ice", "shock", "fire"];
const LOOT: [&str; 4] = ["gems", "chest", "teleport", "speed"];

struct Watch {
    released: [f32; 6],
    ready: [f32; 7],
    dodge: f32,
    hp: f32,
    result: i32,
    awake: Vec<usize>,
}

impl Watch {
    fn new(g: &Game) -> Self {
        Self {
            released: g.released_at,
            ready: g.ready_at,
            dodge: g.dodge,
            hp: g.hp,
            result: g.result,
            awake: awake_camps(g),
        }
    }
}

fn awake_camps(g: &Game) -> Vec<usize> {
    let mut camps: Vec<usize> = g.enemies.iter().filter(|e| e.awake && e.hp > 0.).map(|e| e.camp()).collect();
    camps.sort_unstable();
    camps.dedup();
    camps
}

fn boss_at(g: &Game, p: Vec2) -> Option<&crate::battle::Enemy> {
    g.enemies.iter().find(|e| e.kind >= 3 && e.hp > 0. && e.pos.distance(p) < 0.75)
}

/// layout.tsv: boxes (frame pixels, top-left origin) over the field that words
/// must stay off. They follow the pickup keep-out rules in ui/field.rs; the
/// notice pill and the moving boss arrow are not fixed and are not listed.
fn keep_out(ui: &Layout) -> String {
    let (w, h, k) = (ui.width, ui.height, ui.scale);
    let badge = ui.map_badge().y + 39.;
    let wheel_top = ui.wheel[0].y.min(ui.wheel[2].y) - 56.;
    let boxes = [
        ("stick", ui.stick.x - 62., ui.stick.y - 92., ui.stick.x + 62., h),
        ("spell_wheel", ui.wheel[1].x - 30., wheel_top, w, h),
        ("gear", ui.settings.x - 40., ui.settings.y - 40., ui.settings.x + 40., ui.settings.y + 66.),
        ("map", ui.map.x - Layout::MAP_SIZE.x / 2., 0., ui.map.x + Layout::MAP_SIZE.x / 2., badge),
    ];
    let mut out = String::from("name\tx\ty\tw\th\n");
    for (name, x0, y0, x1, y1) in boxes {
        let (x0, y0, x1, y1) = (x0.max(0.), y0.max(0.), x1.min(w), y1.min(h));
        let _ = writeln!(out, "{name}\t{:.0}\t{:.0}\t{:.0}\t{:.0}", x0 * k, y0 * k, (x1 - x0) * k, (y1 - y0) * k);
    }
    out
}

/// One foes.tsv row per awake living enemy. `windup` is the time left on the
/// soonest ground mark this enemy is casting (0 when none).
fn foe_rows(g: &Game, out: &mut String) {
    for e in g.enemies.iter().filter(|e| e.awake && e.hp > 0.) {
        let windup = g
            .fx
            .iter()
            .filter(|f| f.kind == 7 && f.from.distance(e.pos) < 0.75)
            .map(|f| (f.life - f.age).max(0.))
            .fold(f32::INFINITY, f32::min);
        let windup = if windup.is_finite() { windup } else { 0. };
        let _ = writeln!(out, "{:.4}\t{}\t{}\t{:.3}\t{:.3}\t{:.1}\t{:.3}\t{:.2}", g.t, e.id, e.kind, e.pos.x, e.pos.y, e.hp, windup, e.footprint());
    }
}

/// One loot.tsv row per item on the ground. `shown` is 1 when its own icon is
/// drawn in this frame: a hidden drop, one out of view or a sheet over the field gives 0.
fn loot_rows(g: &Game, ui: &Layout, pad: &Pad, out: &mut String) {
    let drawn = if pad.map || pad.paused { vec![] } else { crate::ui::items::drawn(ui, pad.zoom, g) };
    for l in &g.loot {
        let shown = drawn.contains(&l.uid) as u8;
        let _ = writeln!(out, "{:.4}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{shown}", g.t, l.uid, LOOT[l.kind.min(3)], l.count, l.origin(), l.pos.x, l.pos.y);
    }
}

/// Rows for everything that happened during the tick that just ran.
fn happened(g: &Game, w: &mut Watch, out: &mut String) {
    let mut row = |kind: &str, detail: String, at: Vec2| {
        let _ = writeln!(out, "{:.4}\t{kind}\t{detail}\t{:.3}\t{:.3}", g.t, at.x, at.y);
    };
    for s in 0..6 {
        if g.released_at[s] > w.released[s] {
            if s == 0 {
                row("shield_up", String::new(), g.pos);
            } else {
                row("cast", s.to_string(), g.pos);
            }
        }
    }
    for s in 0..7 {
        if g.ready_at[s] > w.ready[s] {
            row("ready", s.to_string(), g.pos);
        }
    }
    if g.dodge > w.dodge + 0.5 {
        row("roll", String::new(), g.pos);
    }
    if g.hp < w.hp {
        row("hero_hit", format!("{:.0}", w.hp - g.hp), g.pos);
    }
    if g.result == -1 && w.result != -1 {
        row("hero_death", String::new(), g.pos);
    }
    if g.result == 1 && w.result != 1 {
        row("victory", String::new(), g.pos);
    }
    for s in &g.struck {
        row("enemy_hit", format!("{} {} {}", ELEMENT[s.element as usize], s.id, s.slot), s.pos);
        if s.killed {
            row("kill", format!("{} {}", ELEMENT[s.element as usize], s.id), s.pos);
        }
    }
    for p in &g.taken {
        let detail = format!("{} {} {} {:.3} {:.3} {:.3}", LOOT[p.kind.min(3)], p.count, p.uid, p.at.x, p.at.y, p.gap);
        row("pickup", detail, g.pos);
    }
    let awake = awake_camps(g);
    for c in awake.iter().filter(|c| !w.awake.contains(c)) {
        row("camp_awake", c.to_string(), g.pos);
    }
    // Guardian blows come from the game's own cues (detail: attack, enemy id,
    // radius): boss_windup, warning_start, boss_impact, stomp_foot_down,
    // eruption_start, ward_hit and ward_break. `g.cues` is emptied each step.
    for c in &g.cues {
        row(c.name, format!("{} {} {:.2}", c.attack, c.id, c.radius), c.at);
    }
    // Lesser enemies' marks have no cue: their warnings start with one tick of age.
    for f in g.fx.iter().filter(|f| f.kind == 7 && f.age <= DT * 1.01 && boss_at(g, f.from).is_none()) {
        row("warning_start", format!("mark - {:.2}", f.radius), f.to);
    }
    *w = Watch { awake, ..Watch::new(g) };
}

// ---------------------------------------------------------------- run

async fn run() {
    let (width, height) = size();
    let fps: u32 = arg("--fps").and_then(|s| s.parse().ok()).filter(|f| [30, 60].contains(f)).unwrap_or(30);
    let ticks = 60 / fps;
    let frames: u32 = arg("--frames").and_then(|s| s.parse().ok()).unwrap_or(300);
    let out = PathBuf::from(arg("--out").unwrap_or_else(|| "film-frames".into()));
    let pos = position();
    let script = arg("--script")
        .map(|p| Script::parse(&std::fs::read_to_string(&p).unwrap_or_default()))
        .unwrap_or_default();
    let seed: u64 = arg("--seed").and_then(|s| s.parse().ok()).or(script.seed).unwrap_or(7);
    crate::ui::set_wordless(!flag("--words"));
    // `--bars damaged` is still accepted: the game itself now hides every bar until the first wound.
    let bars_flag = arg("--bars");
    let endcards = flag("--endcards");
    // --dry: the same game, ticks, pilot and pad, but nothing drawn or saved
    // and no wait on the display. The contact audit needs drawn quads, so it is skipped.
    let dry = flag("--dry");
    let _ = std::fs::create_dir_all(&out);
    park(pos);

    let target = (!dry).then(|| {
        let target = render_target(width, height);
        target.texture.set_filter(FilterMode::Nearest);
        CANVAS.with(|c| *c.borrow_mut() = Some(target.clone()));
        target
    });

    let field = (!dry).then(|| {
        let mut queue = crate::pictures();
        crate::Field {
            ui: crate::ui::Ui::load(&mut queue),
            land: crate::land::Land::load(),
            actors: crate::actors::Actors::load(&mut queue),
            ice: crate::ice::Ice::load(&mut queue),
            rush: crate::rush::Rush::load(&mut queue),
            sparks: crate::sparks::Sparks::load(&mut queue),
        }
    });
    if let Some(field) = &field {
        field.sparks.audit();
    }
    let mut g = Game::new(seed);
    let mut chart = crate::chart::Chart::new();
    let mut pad = Pad::new();
    if let Some(z) = script.zoom {
        pad.zoom = z;
    }
    let mut events = Events::default();
    let mut hands = Hands::default();
    let mut pilot = Pilot::new(&script);

    let mut cues = script.cues.clone().into_iter().peekable();
    let mut watch = Watch::new(&g);
    let mut sounds = crate::sound::Cues::default();
    let mut ended = 0.;
    let mut log = String::new();
    let _ = writeln!(log, "Alpine Vale film: seed {seed}, {frames} frames at {fps} fps, {width}x{height}, script '{}'", script.title);
    // Where this seed's map finds and guardians are, for script authors.
    for l in g.loot.iter().filter(|l| l.is_find()) {
        let _ = writeln!(log, "map find: {} x{} at {:.1} {:.1}", LOOT[l.kind.min(3)], l.count, l.pos.x, l.pos.y);
    }
    for e in g.enemies.iter().filter(|e| e.kind >= 3) {
        let _ = writeln!(log, "guardian: id {} kind {} camp {} at {:.1} {:.1}", e.id, e.kind, e.camp(), e.pos.x, e.pos.y);
    }
    for e in &g.enemies {
        let _ = writeln!(log, "enemy {} camp {} kind {} hp {:.0} at {:.2} {:.2}", e.id, e.camp(), e.kind, e.max, e.pos.x, e.pos.y);
    }
    if dry {
        let _ = writeln!(log, "dry: nothing drawn or saved; contact audit skipped (it needs drawn frames)");
    }
    let _ = writeln!(log, "bars: as in the game, every bar waits for the first wound{}", if bars_flag.is_some() { " (--bars is no longer needed and changes nothing)" } else { "" });
    let _ = writeln!(log, "zoom: {:.2}{}", pad.zoom, if script.zoom.is_some() { " (script)" } else { " (game default)" });
    let _ = writeln!(log, "pilot: {}", if script.manual { "auto = off (only the script moves and casts)" } else { "auto = on" });
    let _ = writeln!(log, "{}", crate::battle::rules());
    for n in &script.notes {
        let _ = writeln!(log, "script: {n}");
    }
    if let Some(four) = script.four_blows {
        g.film_four_blows(four);
    }
    let _ = writeln!(log, "blows: {}", if g.four_blows() { "four (slam, row, stomp, volley)" } else { "phone (slam and row, old burst)" });
    if !script.attacks.is_empty() {
        let names: Vec<&str> = script.attacks.iter().map(String::as_str).collect();
        g.film_attacks(&names);
        let unknown: Vec<&str> = names.iter().copied().filter(|n| !["slam", "row", "stomp", "volley"].contains(n)).collect();
        let _ = writeln!(log, "attacks = {:?}: guardians cycle this order{}", script.attacks, if unknown.is_empty() { String::new() } else { format!(" (dropped unknown {unknown:?})") });
    }
    let mut ev = String::from("t\tkind\tdetail\tx\ty\n");
    let mut foes = String::from("t\tid\tkind\tx\ty\thp\twindup\tradius\n");
    let mut items = String::from("t\tuid\tkind\tcount\tsource\tx\ty\tshown\n");
    let mut sheets = (pad.paused, pad.map);
    let mut st = String::from("frame\tt\thero_x\thero_y\tfacing_x\tfacing_y\tawake_camps\thp\tshield\tscreen_x\tscreen_y\tppm\n");
    let (tx, rx) = std::sync::mpsc::sync_channel::<(PathBuf, Vec<u8>)>(6);
    let writer = std::thread::spawn(move || {
        let mut failed = vec![];
        for (p, bytes) in rx {
            if let Err(e) = image::save_buffer(&p, &bytes, width, height, image::ColorType::Rgba8) {
                failed.push(format!("could not save {}: {e}", p.display()));
            }
        }
        failed
    });
    let (mut kills, mut seen_kills, mut worst) = (0u32, 0u32, 0f32);
    for frame in 0..frames {
        let layout = Layout::new(width as f32, height as f32);
        let (origin, metres) = layout.field(pad.zoom);
        let (center, ppm) = (origin * layout.scale, metres * layout.scale);
        let mut strikes = vec![];
        for _ in 0..ticks {
            while let Some((_, act)) = cues.next_if(|(t, _)| *t <= g.t) {
                let _ = writeln!(ev, "{:.4}\tcue\t{act:?}\t{:.3}\t{:.3}", g.t, g.pos.x, g.pos.y);
                match act {
                    Act::Find(right) => {
                        pilot.leg = Leg::Find(right);
                        pilot.next = 0;
                        pilot.halted = false;
                    }
                    Act::Hair(toward) => pilot.hair = Some(toward),
                    Act::Press(slot) => pilot.queued.insert(0, (slot, None)),
                    Act::Roll(toward) => pilot.queued.insert(0, (6, toward)),
                    Act::Bait(kind, at, count) => g.film_bait(kind, at, count),
                    Act::Walk(to) => {
                        pilot.walk = Some((to, WALK));
                        pilot.halted = false;
                    }
                    Act::Run(to) => {
                        pilot.walk = Some((to, RUN));
                        pilot.halted = false;
                    }
                    Act::Stand => {
                        pilot.walk = None;
                        pilot.halted = true;
                    }
                    Act::Doom => g.doom = true,
                    Act::Attack(a, at) => {
                        if !g.film_force_attack(&a, at) {
                            let _ = writeln!(log, "{:.2} s attack {a}: refused (unknown blow or no guardian awake)", g.t);
                            let _ = writeln!(ev, "{:.4}\tattack_refused\t{a}\t{:.3}\t{:.3}", g.t, g.pos.x, g.pos.y);
                        }
                    }
                    Act::Camp(at, roles) => {
                        let names: Vec<&str> = roles.iter().map(String::as_str).collect();
                        match g.film_camp(at, &names) {
                            Some(c) => {
                                let _ = writeln!(ev, "{:.4}\tcamp_placed\t{c} {}\t{:.3}\t{:.3}", g.t, roles.join(" "), at.x, at.y);
                                for e in g.enemies.iter().filter(|e| e.camp() == c) {
                                    let _ = writeln!(log, "{:.2} s camp {c}: enemy {} kind {} hp {:.0} at {:.2} {:.2}", g.t, e.id, e.kind, e.max, e.pos.x, e.pos.y);
                                }
                            }
                            None => {
                                let _ = writeln!(log, "{:.2} s camp at {:.1} {:.1} {roles:?}: refused (no known role or no camp left)", g.t, at.x, at.y);
                            }
                        }
                    }
                    Act::Fell => {
                        let n = g.film_fell_guardians();
                        let _ = writeln!(ev, "{:.4}\tguardians_felled\t{n}\t{:.3}\t{:.3}", g.t, g.pos.x, g.pos.y);
                        let _ = writeln!(log, "{:.2} s fell guardians: {n} fell, cleared {}", g.t, g.cleared());
                    }
                    Act::Tap(c) => {
                        let at = match c.as_str() {
                            "gear" => layout.settings,
                            "map" => layout.map,
                            _ => layout.resume,
                        };
                        hands.tap = Some((at, false));
                    }
                }
            }
            let th = pilot.think(&g);
            if let Some(p) = pilot.arrived.take() {
                let _ = writeln!(ev, "{:.4}\tarrive\t\t{:.3}\t{:.3}", g.t, p.x, p.y);
            }
            let down = hands.feed(&layout, th, &mut events);
            pad.read_touches(&layout, &g, DT, ppm, center, &mut events, &down);
            g.hidden_ground = crate::ui::hidden_ground(&layout, pad.zoom, pad.wheel);
            pad.tick(&mut g);
            // Sheets opened or closed by a tap (scripted or not).
            if (pad.paused, pad.map) != sheets {
                for (now, was, open, shut) in [(pad.paused, sheets.0, "settings_open", "settings_closed"), (pad.map, sheets.1, "map_open", "map_closed")] {
                    if now != was {
                        let _ = writeln!(ev, "{:.4}\t{}\t\t{:.3}\t{:.3}", g.t, if now { open } else { shut }, g.pos.x, g.pos.y);
                    }
                }
                sheets = (pad.paused, pad.map);
            }
            happened(&g, &mut watch, &mut ev);
            strikes.extend(g.struck.iter().map(|s| (g.t, *s)));
            foe_rows(&g, &mut foes);
            if g.result != 0 {
                ended += DT;
            }
        }
        // The game's own effect cues, once per drawn frame as on the phone.
        for (name, level) in sounds.frame(&g, &pad) {
            let _ = writeln!(ev, "{:.4}\tsound\t{name} {level:.2}\t{:.3}\t{:.3}", g.t, g.pos.x, g.pos.y);
        }
        let _ = writeln!(
            st,
            "{frame}\t{:.4}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{:.1}\t{:.2}\t{:.1}\t{:.1}\t{:.3}",
            g.t,
            g.pos.x,
            g.pos.y,
            g.dir.x,
            g.dir.y,
            watch.awake.len(),
            g.hp,
            g.shield,
            center.x,
            center.y,
            ppm
        );
        loot_rows(&g, &layout, &pad, &mut items);
        let (Some(field), Some(target)) = (&field, &target) else {
            kills += strikes.iter().filter(|(_, s)| s.killed).count() as u32;
            continue;
        };
        let shown = if endcards { ended } else { 0. };
        crate::pixel_camera();
        clear_background(Color::from_hex(0x304420));
        if !endcards || g.result != 1 || ended <= 1.25 {
            field.render(&g, center, ppm, &pad);
            chart.update(&g);
        }
        field.ui.draw(&layout, &g, &pad, &chart, shown);
        // Audit: was each hit of this frame visibly touched by a drawn spell quad?
        for (t, s) in strikes {
            let kind = g.enemies.iter().find(|e| e.id == s.id).map_or(1, |e| e.body);
            let d = field.sparks.contact(&g, s.pos, HEIGHT[kind]);
            let _ = writeln!(ev, "{t:.4}\tdrawn\t{} {} {:.3}\t{:.3}\t{:.3}", s.id, s.slot, d.min(99.), s.pos.x, s.pos.y);
            if d <= CONTACT {
                let _ = writeln!(ev, "{t:.4}\tcontact\t{} {}\t{:.3}\t{:.3}", s.id, s.slot, s.pos.x, s.pos.y);
            }
            // The strict judge: this very spell and this very impact on the body.
            let (spell, mark) = field.sparks.landed(&g, &s);
            let (spell, mark) = (spell.min(99.), mark.min(99.));
            let _ = writeln!(ev, "{t:.4}\tlanded\t{} {} {spell:.3} {mark:.3} {}\t{:.3}\t{:.3}", s.id, s.slot, s.killed as u8, s.pos.x, s.pos.y);
            if s.killed {
                kills += 1;
                seen_kills += (spell <= CONTACT && mark <= CONTACT) as u32;
                worst = worst.max(spell.max(mark));
            }
        }
        // Show only a black window; the frame itself stays in the canvas.
        set_default_camera();
        clear_background(BLACK);
        next_frame().await;
        if frame == 0 {
            park(pos);
        }
        let image = target.texture.get_texture_data();
        let mut bytes = image.bytes;
        let row = width as usize * 4;
        // Turn rows over only if the canvas comes back bottom row first.
        if FLIP {
            let mut upright = vec![0u8; bytes.len()];
            for y in 0..height as usize {
                let from = (height as usize - 1 - y) * row;
                upright[y * row..(y + 1) * row].copy_from_slice(&bytes[from..from + row]);
            }
            bytes = upright;
        }
        for px in bytes.chunks_exact_mut(4) {
            px[3] = 255;
        }
        if tx.send((out.join(format!("f{frame:04}.png")), bytes)).is_err() {
            break;
        }
    }
    drop(tx);
    for e in writer.join().unwrap_or_default() {
        let _ = writeln!(log, "{e}");
    }
    let _ = writeln!(
        log,
        "end: t {:.2} s, hero {:.1} {:.1}, hp {:.0}, result {}, bag {:?}, kills {kills}, kills whose own spell and impact were drawn within {CONTACT} m {seen_kills}, worst kill gap {worst:.2} m",
        g.t, g.pos.x, g.pos.y, g.hp, g.result, g.bag
    );
    let _ = std::fs::write(out.join("events.tsv"), ev);
    let _ = std::fs::write(out.join("state.tsv"), st);
    let _ = std::fs::write(out.join("foes.tsv"), foes);
    let _ = std::fs::write(out.join("loot.tsv"), items);
    let _ = std::fs::write(out.join("layout.tsv"), keep_out(&Layout::new(width as f32, height as f32)));
    let _ = std::fs::write(out.join("film log.txt"), log);
    std::process::exit(0);
}

// Whether `get_texture_data` returns the canvas upside down. Checked on this PC:
// macroquad's render-target camera already stores it upright.
const FLIP: bool = false;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_parse_every_directive() {
        let s = Script::parse(
            "title = Greedy\nseed = 11 # comment\nroute = 0 12; 1.5 30\nroute2 = 0 60\nattacks = slam row stomp\n\
             at 4 find left\nat 9.5 hair\nat 3 press 2\nat 5 roll\nat 6 roll 1 70\nat 7 hair 0 70\nat 8 run 0 60\nat 8.5 stand\nauto = off\nzoom = 1.7\nat 12 bait gems 0.5 64 25\n\
             at 13 walk 0 64\nat 14 attack stomp\nat 15 doom\nat x nonsense\n\
             at 16 attack slam 1 70\nat 17 camp 0 80 grunt heavy\nat 18 tap gear\nat 19 tap nowhere\nat 20 camp 1\nat 21 fell guardians\nblows = phone\n",
        );
        assert!(s.cues.contains(&(21., Act::Fell)));
        assert_eq!(s.four_blows, Some(false));
        assert!(s.cues.contains(&(14., Act::Attack("stomp".into(), None))));
        assert!(s.cues.contains(&(16., Act::Attack("slam".into(), Some(vec2(1., 70.))))));
        assert!(s.cues.contains(&(17., Act::Camp(vec2(0., 80.), vec!["grunt".into(), "heavy".into()]))));
        assert!(s.cues.contains(&(18., Act::Tap("gear".into()))));
        assert_eq!(s.notes.len(), 3, "{:?}", s.notes);
        let s = Script { cues: s.cues.into_iter().filter(|c| c.0 < 16.).collect(), notes: s.notes.into_iter().take(1).collect(), ..s };
        assert_eq!((s.title.as_str(), s.seed), ("Greedy", Some(11)));
        assert_eq!(s.route, vec![vec2(0., 12.), vec2(1.5, 30.)]);
        assert_eq!(s.route2.len(), 1);
        assert_eq!(s.attacks.len(), 3);
        assert_eq!(s.cues.len(), 12);
        assert!(s.manual);
        assert_eq!(s.zoom, Some(1.7));
        assert!(s.cues.contains(&(6., Act::Roll(Some(vec2(1., 70.))))));
        assert!(s.cues.contains(&(9.5, Act::Hair(None))));
        assert!(s.cues.contains(&(8., Act::Run(vec2(0., 60.)))));
        assert_eq!(s.cues[0], (3., Act::Press(2)));
        assert!(s.cues.contains(&(12., Act::Bait(0, vec2(0.5, 64.), 25))));
        assert_eq!(s.notes.len(), 1);
    }

    #[test]
    fn thumbs_touch_the_same_way_at_every_size() {
        // The pilot decides in world space; the thumbs move by the same logical
        // offsets from the stick and from where each gesture starts. The pad's
        // simulation reads only those offsets, so every frame size plays the
        // same game. (Full runs at both sizes are compared from state.tsv.)
        let stream = |w: f32, h: f32| {
            let ui = Layout::new(w, h);
            let mut hands = Hands::default();
            let mut events = Events::default();
            let mut out = vec![];
            let mut starts = std::collections::HashMap::new();
            for tick in 0..120u32 {
                let th = Thumbs {
                    push: (tick % 50 < 40).then(|| vec2((tick as f32 * 0.1).cos(), (tick as f32 * 0.1).sin()) * 45.),
                    press: [Some(0), None, Some(4), None, Some(3), Some(6), None, Some(1)][(tick / 15) as usize % 8],
                };
                let down = hands.feed(&ui, th, &mut events);
                for t in events.log.drain(..).chain(down) {
                    let p = t.position / ui.scale;
                    let anchor = if t.id == 1 {
                        ui.stick
                    } else {
                        *starts.entry(t.id).or_insert(p)
                    };
                    out.push((t.id, format!("{:?}", t.phase), ((p - anchor) * 1000.).round()));
                }
            }
            out
        };
        let wide = stream(1920., 1080.);
        assert!(wide.len() > 200);
        for (w, h) in [(2400., 1080.), (1080., 1920.)] {
            let other = stream(w, h);
            assert_eq!(wide.len(), other.len(), "{w}x{h}");
            for (a, b) in wide.iter().zip(&other) {
                assert!(a.0 == b.0 && a.1 == b.1 && a.2.distance(b.2) < 1.5, "{w}x{h}: {a:?} vs {b:?}");
            }
        }
    }
}