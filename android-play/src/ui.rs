use crate::{
    battle::{self, Game},
    chart::Chart,
    pad::{Layout, Pad, LABEL},
};
use crate::unpack::{Job, Picture, Queue};
use macroquad::prelude::*;
mod bars;
mod cleared;
mod cooldown;
mod field;
mod spell;
mod upright;
mod victory;
pub use bars::{bar_shown, guardian_bar};
#[cfg(feature = "film")]
pub use field::items;
pub use field::hidden_ground;
pub const BRASS: Color = Color::new(0.92, 0.74, 0.41, 1.);
const IVORY: Color = Color::new(1., 0.94, 0.81, 1.);
const DARK: Color = Color::new(0.056, 0.068, 0.084, 0.95);
fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}
// The smallest words on the field. Upright, nothing drops below 14 units.
fn small(ui: &Layout) -> f32 {
    if ui.portrait {
        14.
    } else {
        13.
    }
}
fn settings_icon(p: Vec2) {
    draw_circle(p.x, p.y, 21., alpha(DARK, 0.9));
    draw_circle_lines(p.x, p.y, 21., 1.8, BRASS);
    // A solid cog with a cut-out hub, independent of the Android font.
    for i in 0..8 {
        let axis = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
        let a = p + axis * 7.;
        let b = p + axis * 12.5;
        let base = axis.perp() * 3.3;
        let end = axis.perp() * 1.95;
        draw_triangle(a - base, a + base, b + end, IVORY);
        draw_triangle(a - base, b + end, b - end, IVORY);
    }
    draw_circle(p.x, p.y, 9.3, IVORY);
    draw_circle(p.x, p.y, 4.3, alpha(DARK, 1.));
}
pub struct Ui {
    icons: Vec<Texture2D>,
    victory: Texture2D,
    pub font: Option<Font>,
    title: Option<Font>,
    // Where the pickup notice stands while it shows (field/covered.rs).
    notice_low: std::cell::Cell<Option<bool>>,
}
pub fn font(path: &str) -> Option<Font> {
    std::fs::read(path)
        .ok()
        .and_then(|data| load_ttf_font_from_bytes(&data).ok())
}

// Film builds only: draw the interface without its words. Numbers stay.
static WORDLESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(feature = "film")]
pub fn set_wordless(on: bool) {
    WORDLESS.store(on, std::sync::atomic::Ordering::Relaxed);
}
pub(crate) fn wordless() -> bool {
    cfg!(feature = "film") && WORDLESS.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn label(f: Option<&Font>, s: &str, p: Vec2, h: f32, c: Color) {
    if wordless() && s.chars().any(char::is_alphabetic) {
        return;
    }
    let size = (h * 3.).round() as u16;
    let m = measure_text(s, f, size, 1. / 3.);
    draw_text_ex(
        s,
        p.x - m.width * 0.5,
        p.y + h * 0.34,
        TextParams {
            font: f,
            font_size: size,
            font_scale: 1. / 3.,
            color: c,
            ..Default::default()
        },
    );
}
fn pill(at: Vec2, w: f32, h: f32, c: Color) {
    let r = h / 2.;
    draw_rectangle(at.x - w / 2. + r, at.y - r, w - h, h, c);
    for d in [-1., 1.] {
        draw_circle(at.x + d * (w / 2. - r), at.y, r, c);
    }
}
const ICONS: [&[u8]; 11] = [
    include_bytes!("../assets/hud/ward.png"),
    include_bytes!("../assets/hud/crawl.png"),
    include_bytes!("../assets/hud/ember.png"),
    include_bytes!("../assets/hud/frost.png"),
    include_bytes!("../assets/hud/crown.png"),
    include_bytes!("../assets/hud/strike.png"),
    include_bytes!("../assets/hud/dodge.png"),
    include_bytes!("../assets/hud/gem.png"),
    include_bytes!("../assets/hud/chest.png"),
    include_bytes!("../assets/hud/portal.png"),
    include_bytes!("../assets/hud/speed.png"),
];
impl Ui {
    pub fn pictures() -> Vec<Job> {
        let icon = |(i, bytes): (usize, &'static [u8])| Box::new(move || spell::picture(bytes, i)) as Job;
        let mut jobs: Vec<Job> = ICONS.into_iter().enumerate().map(icon).collect();
        jobs.push(Box::new(|| Picture::png(include_bytes!("../assets/hud/victory.png"))));
        jobs
    }

    pub fn load(queue: &mut Queue) -> Self {
        Self {
            notice_low: Default::default(),
            icons: ICONS.iter().map(|_| queue.texture()).collect(),
            victory: queue.texture(),
            font: font("/system/fonts/Roboto-Regular.ttf"),
            title: font("/system/fonts/NotoSerif-Regular.ttf"),
        }
    }
    fn txt(&self, s: &str, p: Vec2, h: f32, c: Color) {
        label(self.font.as_ref(), s, p, h, c)
    }
    pub fn icon(&self, i: usize, p: Vec2, r: f32, pressed: bool) {
        spell::icon(&self.icons[i], i, p, r, pressed);
    }
    fn spell_icon(&self, g: &Game, i: usize, at: Vec2, r: f32, pressed: bool) {
        cooldown::draw(self, g, i, at, r, pressed);
    }

    fn spell_stick(&self, ui: &Layout, g: &Game, pad: &Pad) {
        let hub = ui.wheel[3];
        let drag = pad.wheel_drag();
        let cancelled = pad.wheel_cancelled();
        let selected = pad.selected().filter(|_| !cancelled);
        let warning = Color::from_hex(0xffb59c);
        spell::compass(hub, selected);
        for (i, &at) in ui.wheel.iter().enumerate() {
            let r = match i {
                0 | 6 => 25.,
                3 => 31.,
                _ => 22.,
            };
            self.spell_icon(g, i, at, r, selected == Some(i));
        }
        if cancelled {
            draw_circle(hub.x, hub.y, 30., alpha(Color::from_hex(0x451f17), 0.78));
            draw_circle_lines(hub.x, hub.y, 33., 2.5, warning);
            for sign in [-1., 1.] {
                let d = vec2(10., sign * 10.);
                draw_line(
                    hub.x - d.x,
                    hub.y - d.y,
                    hub.x + d.x,
                    hub.y + d.y,
                    3.,
                    IVORY,
                );
            }
        } else if let Some(offset) = drag.filter(|d| d.length_squared() > 36.) {
            let p = hub + offset.clamp_length_max(36.);
            draw_circle(p.x, p.y, 6., alpha(DARK, 0.75));
            draw_circle_lines(p.x, p.y, 5., 1.5, WHITE);
            draw_circle(p.x, p.y, 2., IVORY);
        }
        // Upright, the ward sits right above the wheel, so the name rides higher.
        let here = hub - vec2(0., if ui.portrait { 137. } else { 125. });
        if wordless() {
            return;
        }
        let current = selected.or_else(|| pad.last.filter(|(_, end)| *end > g.t).map(|(i, _)| i));
        if !cancelled && current.is_none_or(|i| i == 5) && g.t - g.strike_missed_at < 0.85 {
            pill(here, 174., 29., alpha(DARK, 0.94));
            self.txt("No target in range", here, 15., BRASS);
        } else if cancelled || current.is_some() {
            let name = if cancelled {
                "Release to cancel"
            } else {
                LABEL[current.unwrap_or(3)]
            };
            let color = if cancelled { warning } else { IVORY };
            pill(here, 174., 29., alpha(DARK, 0.94));
            self.txt(name, here, 15., color);
        } else if g.t < 7. && !pad.moved && !g.cleared() {
            // An opening tip. A cleared run has the Finish button up there.
            let mut p = here - vec2(0., 6.);
            if ui.portrait {
                // The wheel sits nearer the edge upright. Keep the tip on the screen.
                p.x = p.x.min(ui.width - 119.);
            }
            pill(p, 226., 45., alpha(DARK, 0.90));
            self.txt("Tap or hold Frost Bolt", p - vec2(0., 9.), 14., IVORY);
            self.txt(
                "Flick from center and release",
                p + vec2(0., 9.),
                small(ui),
                BRASS,
            );
        }
    }

    // `sizes` are the heights of the spell's name and of its gesture.
    fn spell_card(&self, i: usize, cue: &str, p: Vec2, width: f32, sizes: (f32, f32)) {
        let x = p.x - width * 0.5;
        draw_rectangle(x, p.y - 22., width, 44., Color::from_hex(0x2d241e));
        draw_rectangle_lines(x, p.y - 22., width, 44., 1., alpha(BRASS, 0.49));
        self.icon(i, vec2(x + 22., p.y), 15., false);
        let text_x = x + 42.;
        for (s, offset, h, c) in [(LABEL[i], -8., sizes.0, IVORY), (cue, 9., sizes.1, BRASS)] {
            let advance =
                measure_text(s, self.font.as_ref(), (h * 3_f32).round() as u16, 1. / 3.).width;
            self.txt(s, vec2(text_x + advance * 0.5, p.y + offset), h, c);
        }
    }

    fn control_guide(&self, mid: Vec2, wheel: bool) {
        label(
            self.title.as_ref(),
            "Settings",
            mid - vec2(0., 145.),
            24.,
            BRASS,
        );
        self.txt(
            if wheel {
                "Spell stick"
            } else {
                "Spell buttons"
            },
            mid + vec2(-237., -145.),
            14.,
            IVORY,
        );
        self.txt("Paused", mid + vec2(249., -145.), 14., BRASS);
        self.txt(
            "Drag the left stick to run. Push farther to sprint. Tap an enemy to target it.",
            mid - vec2(0., 115.),
            14.,
            IVORY,
        );
        self.txt(
            if wheel {
                "Flick from Frost Bolt and release to cast. Return to center to cancel."
            } else {
                "Tap a spell for guided aim or drag to aim and release to cast."
            },
            mid - vec2(0., 94.),
            14.,
            IVORY,
        );
        for (index, (i, direction)) in [
            (2, "Flick up"),
            (1, "Flick left"),
            (4, "Flick right"),
            (5, "Flick down"),
        ]
        .into_iter()
        .enumerate()
        {
            let p = mid + vec2((index as f32 - 1.5) * 150., -54.);
            self.spell_card(
                i,
                if wheel { direction } else { "Tap or drag" },
                p,
                144.,
                (13.5, 12.5),
            );
        }
        for (index, (i, gesture)) in [(3, "Tap or hold"), (0, "Tap to shield"), (6, "Tap to roll")]
            .into_iter()
            .enumerate()
        {
            let p = mid + vec2((index as f32 - 1.) * 200., -3.);
            self.spell_card(i, gesture, p, 194., (13.5, 12.5));
        }
        self.txt(
            "Dodge in the direction you move. Pinch anywhere on the ground to zoom.",
            mid + vec2(0., 40.),
            14.,
            IVORY,
        );
    }

    fn sliders(&self, ui: &Layout, pad: &Pad) {
        for (i, name) in ["Music", "Effects", "Zoom"].iter().enumerate() {
            let pos = ui.slider(i);
            let extent = Vec2::X * Layout::SLIDER;
            // The third bar is the camera: the same zoom a pinch changes.
            let (value, words) = match pad.volumes.get(i) {
                Some(&volume) => (volume, format!("{volume}%")),
                None => ((pad.zoomed() * 100.) as u8, format!("{:.1}x", pad.zoom)),
            };
            let thumb = pos + extent * (value as f32 * 0.01);
            self.txt(name, pos - Vec2::X * 49., 15., IVORY);
            draw_line(
                pos.x,
                pos.y,
                pos.x + extent.x,
                pos.y,
                5.,
                Color::from_hex(0x55483c),
            );
            if value > 0 {
                draw_line(pos.x, pos.y, thumb.x, thumb.y, 5., BRASS);
            }
            draw_circle(thumb.x, thumb.y, 9., BRASS);
            draw_circle(thumb.x, thumb.y, 5.5, IVORY);
            self.txt(&words, pos + extent + Vec2::X * 38., 14., BRASS);
        }
    }

    fn sheet(&self, ui: &Layout, g: &Game, pad: &Pad) {
        let mid = vec2(ui.width, ui.height) * 0.5;
        draw_rectangle(0., 0., ui.width, ui.height, alpha(BLACK, 0.53));
        let Vec2 { x: w, y: h } = ui.sheet(g.result);
        let material = Color::from_hex(0x191411);
        draw_rectangle(
            mid.x - w * 0.5,
            mid.y - h * 0.5,
            w,
            h,
            alpha(material, 0.97),
        );
        draw_rectangle_lines(
            mid.x - w * 0.5,
            mid.y - h * 0.5,
            w,
            h,
            1.5,
            alpha(BRASS, 0.82),
        );
        if ui.portrait {
            return self.sheet_upright(ui, g, pad, material);
        }
        if g.result == 0 {
            self.control_guide(mid - vec2(0., 14.), pad.wheel);
            self.sliders(ui, pad);
            for button in [ui.switch_mode, ui.switch_guide] {
                pill(button, 188., 48., BRASS);
                pill(button, 185., 45., material);
            }
            self.txt(
                if pad.wheel {
                    "Use spell buttons"
                } else {
                    "Use spell stick"
                },
                ui.switch_mode,
                16.,
                IVORY,
            );
            self.txt(
                if pad.guide {
                    "Hide boss arrow"
                } else {
                    "Show boss arrow"
                },
                ui.switch_guide,
                16.,
                IVORY,
            );
            pill(ui.resume, 188., 48., BRASS);
            self.txt("Resume", ui.resume, 17., material);
        } else {
            label(
                self.title.as_ref(),
                "Defeated",
                mid - vec2(0., 135.),
                26.,
                BRASS,
            );
            self.txt(
                "Dodge the bright ground warnings to avoid the next strike.",
                mid - vec2(0., 78.),
                16.,
                IVORY,
            );
            self.txt(
                "Gems     /     Chests     /     Teleports     /     Speed ups",
                mid - vec2(0., 10.),
                16.,
                BRASS,
            );
            pill(ui.new_run, 212., 48., BRASS);
            self.txt("New run", ui.new_run, 17., material);
        }
        for (i, count) in g.bag.iter().enumerate() {
            // In the settings the loot shares its row with the zoom bar.
            let p = if g.result == 0 {
                mid + vec2(26. + i as f32 * 72., 87.)
            } else {
                mid + vec2(-173. + i as f32 * 103., 87.)
            };
            self.icon(i + 7, p, 13., false);
            self.txt(&count.to_string(), p + vec2(32., 0.), 15., IVORY);
        }
    }
    pub fn draw(&self, ui: &Layout, g: &Game, pad: &Pad, map: &Chart, ended: f32) {
        set_camera(&Camera2D {
            target: vec2(ui.width, ui.height) * 0.5,
            zoom: vec2(2. / ui.width, 2. / ui.height),
            render_target: crate::canvas(),
            ..Default::default()
        });
        let mid = vec2(ui.width, ui.height) * 0.5;
        if g.result == 1 {
            // Let the final hit settle without displaying an obsolete boss objective.
            if ended < 1.25 {
                draw_rectangle(
                    0.,
                    0.,
                    ui.width,
                    ui.height,
                    alpha(
                        Color::from_hex(0x061227),
                        ((ended - 0.62) / 0.38).clamp(0., 1.),
                    ),
                );
            }
            if ended > 1. {
                self.draw_victory(ui, g, ended - 1.);
            }
        } else if ended > 1. || pad.paused {
            self.sheet(ui, g, pad);
        } else if pad.map {
            draw_rectangle(0., 0., ui.width, ui.height, alpha(BLACK, 0.56));
            if ui.portrait {
                // Nearly the full width, and a title below the camera cut-out.
                map.draw(g, mid, vec2(ui.width - 24., ui.height - 150.), true);
                self.txt("Alpine Vale", vec2(mid.x, 50.), 19., BRASS);
                self.txt("Tap to return", vec2(mid.x, ui.height - 38.), 14., IVORY);
            } else {
                map.draw(g, mid, vec2(ui.width * 0.75, ui.height - 89.), true);
                self.txt("Alpine Vale", vec2(mid.x, 23.), 19., BRASS);
                self.txt("Tap to return", vec2(mid.x, ui.height - 24.), 14., IVORY);
            }
        } else {
            self.field_markers(ui, pad, g, map);
            map.draw(g, ui.map, Layout::MAP_SIZE, false);
            let left = g
                .enemies
                .iter()
                .filter(|e| e.kind == 3 && e.hp > 0.)
                .count();
            let badge = ui.map_badge();
            // Upright, the words grow to 14 units and their pills grow to hold them.
            let (objective_pill, ward_pill) = if ui.portrait {
                (vec2(126., 24.), 105.)
            } else {
                (vec2(117., 23.), 99.)
            };
            if !wordless() {
                pill(badge, objective_pill.x, objective_pill.y, alpha(DARK, 0.87));
            }
            let objective = if left > 0 {
                format!("Mini-bosses   {left}")
            } else if g.cleared() {
                format!("Loot left   {}", g.drops_left())
            } else {
                "Final boss".to_owned()
            };
            self.txt(
                &objective,
                badge,
                small(ui),
                if left > 0 { IVORY } else { BRASS },
            );
            settings_icon(ui.settings);
            self.cleared(ui, g);
            if g.shield > 0. && g.result == 0 {
                let badge = ui.settings + vec2(-14., 46.);
                if wordless() {
                    pill(badge - vec2(34., 0.), 25., 25., alpha(DARK, 0.90));
                } else {
                    pill(badge, ward_pill, 25., alpha(DARK, 0.90));
                }
                self.icon(0, badge - vec2(34., 0.), 10., false);
                self.txt(
                    &format!("Ward  {}s", g.shield.ceil() as u32),
                    badge + vec2(11., 0.),
                    small(ui),
                    BRASS,
                );
            }
            if g.bag[0] > 0 {
                let t = ui.settings - vec2(69., 0.);
                pill(t, 75., 28., alpha(DARK, 0.9));
                self.icon(7, t - vec2(20., 0.), 10., false);
                self.txt(&g.bag[0].to_string(), t + vec2(11., 0.), 15., IVORY);
            }
            let (s, d) = pad.knob().unwrap_or((ui.stick, Vec2::ZERO));
            let op = if pad.knob().is_some() { 1. } else { 0.72 };
            draw_circle(s.x, s.y, 55., alpha(DARK, 0.35 * op));
            draw_circle_lines(s.x, s.y, 55., 2.1, alpha(IVORY, 0.6 * op));
            let top = if pad.sprint { BRASS } else { IVORY };
            for x in [Vec2::Y, Vec2::X, -Vec2::Y, -Vec2::X] {
                let p = s + x * 47.;
                draw_triangle(
                    p + x * 4.,
                    p - x.perp() * 3. - x * 2.,
                    p + x.perp() * 3. - x * 2.,
                    alpha(top, 0.8 * op),
                );
            }
            let thumb = s + d;
            draw_circle(thumb.x, thumb.y, 22., alpha(DARK, 0.58));
            draw_circle(thumb.x, thumb.y, 20., alpha(top, 0.52 * op));
            draw_circle_lines(thumb.x, thumb.y, 20., 2.4, alpha(top, op));
            // The opening tips. They never share the screen with a cleared run.
            let opening = !pad.moved && g.t < 7. && g.result == 0 && !g.cleared();
            if opening && g.t - g.pickup_at > 1.65 && !wordless() {
                if ui.portrait {
                    self.opening_tip_upright(ui, pad.guide);
                } else {
                    let p = vec2(mid.x, 38.);
                    pill(p, 290., 32., alpha(DARK, 0.87));
                    self.txt(
                        if pad.guide {
                            "Follow the gold arrow to each boss"
                        } else {
                            "Tap the mini-map to see your route"
                        },
                        p,
                        14.,
                        IVORY,
                    );
                }
                self.txt("Move", s + vec2(0., 70.), 14., IVORY);
            }
            if pad.wheel {
                self.spell_stick(ui, g, pad);
            } else {
                for (i, &at) in ui.spells.iter().enumerate() {
                    let r = match i {
                        3 => 36.,
                        6 => 26.,
                        _ => 23.,
                    };
                    self.spell_icon(g, i, at, r, pad.selected() == Some(i));
                }
                if !pad.moved && !wordless() {
                    for (i, s) in [(3, "Frost Bolt"), (6, "Dodge")] {
                        if ui.portrait {
                            let p = ui.spells[i] + vec2(0., if i == 3 { 49. } else { 39. });
                            pill(p, if i == 3 { 82. } else { 60. }, 21., alpha(DARK, 0.83));
                            self.txt(s, p, 14., IVORY);
                            continue;
                        }
                        let p = ui.spells[i] + vec2(0., if i == 3 { 49. } else { 37. });
                        pill(p, if i == 3 { 74. } else { 58. }, 19., alpha(DARK, 0.83));
                        self.txt(s, p, 12., IVORY);
                    }
                }
                if wordless() {
                } else if g.t - g.strike_missed_at < 0.85 {
                    let p = vec2(mid.x, ui.height - 30.);
                    pill(p, 158., 26., alpha(DARK, 0.88));
                    self.txt("No target in range", p, 14., BRASS);
                } else if let Some((i, _)) = pad.last.filter(|(_, end)| *end > g.t) {
                    let p = vec2(mid.x, ui.height - 30.);
                    pill(p, 158., 26., alpha(DARK, 0.88));
                    self.txt(LABEL[i], p, 14., IVORY);
                }
            }
        }
        crate::pixel_camera();
    }
}
