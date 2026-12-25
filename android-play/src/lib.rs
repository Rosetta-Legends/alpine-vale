use macroquad::prelude::*;
mod actors;
mod battle;
mod chart;
#[cfg(feature = "film")]
pub mod film;
mod land;
mod pad;
#[cfg(any(target_os = "android", test, feature = "film"))]
// A desktop film build uses only the cue logic, not the mixer.
#[cfg_attr(all(feature = "film", not(target_os = "android")), allow(dead_code))]
mod sound;
mod sparks;
mod ui;
use battle::{gesture, Game};
use pad::{Layout, Pad};
use ui::{Ui, BRASS};

pub fn project(p: Vec2) -> Vec2 {
    p * vec2(1., -0.788)
}

// Where a frame is drawn. The phone always draws to its screen. Only a `film`
// build can draw into an off-screen canvas instead, at any size.
fn canvas() -> Option<RenderTarget> {
    #[cfg(feature = "film")]
    if let Some(t) = film::canvas() {
        return Some(t);
    }
    None
}
/// The size of the frame in pixels.
pub(crate) fn view() -> Vec2 {
    canvas().map_or_else(
        || vec2(screen_width(), screen_height()),
        |t| vec2(t.texture.width(), t.texture.height()),
    )
}
/// Draw in frame pixels again after a logical-unit camera.
pub(crate) fn pixel_camera() {
    match canvas() {
        None => set_default_camera(),
        Some(t) => {
            let size = vec2(t.texture.width(), t.texture.height());
            set_camera(&Camera2D {
                target: size * 0.5,
                zoom: vec2(2. / size.x, 2. / size.y),
                render_target: Some(t),
                ..Default::default()
            })
        }
    }
}


fn bar(p: Vec2, h: f32, fraction: f32, hero: bool) {
    let (w, b) = (h * 0.88, h * 0.055);
    draw_rectangle(
        p.x - w * 0.5 - 1.,
        p.y - 1.,
        w + 2.,
        b + 2.,
        Color::from_hex(0x140e10),
    );
    draw_rectangle(p.x - w * 0.5, p.y, w, b, Color::from_hex(0x852f23));
    draw_rectangle(
        p.x - w * 0.5,
        p.y,
        w * fraction.clamp(0., 1.),
        b,
        Color::from_hex(if hero { 0x54ec97 } else { 0xf2a455 }),
    );
}
fn shadow(p: Vec2, h: f32, alpha: f32) {
    for n in 1..=5 {
        let r = h * (0.09 + n as f32 * 0.035);
        draw_ellipse(
            p.x + r * 0.11,
            p.y + r * 0.06,
            r,
            r * 0.56,
            0.,
            Color::new(0.02, 0.01, 0., alpha * 0.15),
        );
    }
}
struct Field {
    actors: actors::Actors,
    land: land::Land,
    sparks: sparks::Sparks,
    ui: Ui,
}
impl Field {
    fn render(&self, g: &Game, center: Vec2, ppm: f32, pad: &Pad) {
        let at = |p| center + project(p - g.pos) * ppm;
        let height = |k: usize| ppm * [gesture::HEIGHT, 1.62, 1.54, 2.65, 3.65][k];
        let screen = view();
        // Living enemies and drops near her, so no tree hides what threatens her.
        let near: Vec<Vec2> = g
            .enemies
            .iter()
            .filter(|e| e.hp > 0.)
            .map(|e| e.pos)
            .chain(g.loot.iter().map(|l| l.pos))
            .filter(|p| p.distance(g.pos) <= land::TREE_WATCH)
            .collect();
        self.land.ground(g.pos, center, ppm, g.t, screen, &near);
        let visible = |p: Vec2| {
            p.x > -ppm * 3.
                && p.y > -ppm * 2.
                && p.x < screen.x + ppm * 3.
                && p.y < screen.y + ppm * 4.
        };
        let mut group = Vec::with_capacity(20);
        group.push((0, center, g.dir, g.act, g.phase, WHITE));
        for e in &g.enemies {
            let p = at(e.pos);
            if !visible(p) {
                continue;
            }
            let mut tint = if e.frozen > 0. {
                Color::new(0.45, 0.83, 1., 1.)
            } else if e.shocked > 0. {
                Color::new(0.67, 0.75, 1., 1.)
            } else {
                WHITE
            };
            if e.hp <= 0. {
                tint.a = ((1. - e.phase) * 3.).clamp(0., 1.)
            }
            group.push((e.kind, p, e.dir, e.act, e.phase, tint));
        }
        group.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        for &(k, p, _, _, _, c) in &group {
            shadow(p, height(k), c.a);
        }
        for (k, p, d, act, phase, tint) in group {
            let moving = if k == 0 { gesture::frame(g) } else { None };
            self.actors
                .draw(k, p, d, height(k), act, phase, tint, moving);
        }
        self.land.foreground(g.pos, center, ppm, g.t, screen, &near);
        self.sparks.draw(g, center, ppm, screen);
        for e in &g.enemies {
            let p = at(e.pos);
            if !visible(p) || e.hp <= 0. {
                continue;
            }
            let top = p - Vec2::Y * (height(e.kind) * 0.89);
            // Every bar, guardians included, waits for the first wound (ui/bars.rs).
            if ui::bar_shown(e.hp, e.max) {
                bar(
                    top,
                    ppm * if e.kind >= 3 { 2.2 } else { 1.18 },
                    e.hp / e.max,
                    false,
                );
            }
            if e.kind >= 3 {
                let a = top - Vec2::Y * ppm * 0.21;
                draw_poly(a.x, a.y, 4, ppm * 0.14, 0., Color::from_hex(0x482a20));
                draw_poly(
                    a.x,
                    a.y,
                    4,
                    ppm * 0.104,
                    0.,
                    if e.kind == 4 { GOLD } else { ORANGE },
                );
            }
        }
        if ui::bar_shown(g.hp, g.max) {
            bar(center - Vec2::Y * ppm * 1.8, ppm * 1.75, g.hp / g.max, true);
        }
        if let Some(q) = pad.drag_aim().map(|q| q + g.pos).or_else(|| pad.lock(g)) {
            let p = at(q);
            let r = ppm * 0.6;
            for j in 0..32 {
                let a = j as f32 * 0.19635 + g.t * 1.8;
                let pt = p + vec2(a.cos(), 0.64 * a.sin()) * r;
                draw_circle(pt.x, pt.y, ppm * 0.03, BRASS);
            }
        }
    }
}
fn loading(font: Option<&Font>, progress: f32) {
    clear_background(Color::from_hex(0x0f1b1a));
    let p = vec2(screen_width(), screen_height()) * 0.5;
    let u = screen_height().min(screen_width()) / 400.;
    ui::label(font, "Alpine Vale", p - vec2(0., 18. * u), 30. * u, BRASS);
    draw_rectangle(
        p.x - 108. * u,
        p.y + 20. * u,
        216. * u,
        2. * u,
        Color::from_hex(0x423529),
    );
    draw_rectangle(
        p.x - 108. * u,
        p.y + 20. * u,
        216. * u * progress,
        2. * u,
        BRASS,
    );
}

fn config() -> Conf {
    Conf {
        window_title: "Alpine Vale".to_owned(),
        window_width: 1440,
        window_height: 680,
        sample_count: 0,
        fullscreen: cfg!(target_os = "android"),
        high_dpi: true,
        ..Default::default()
    }
}
/// The advert camera (desktop `film` builds only; see src/film.rs).
#[cfg(feature = "film")]
pub fn film_main() {
    film::start();
}
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn quad_main() {
    main()
}

#[macroquad::main(config)]
pub async fn main() {
    simulate_mouse_with_touch(false);
    let title = ui::font("/system/fonts/NotoSerif-Regular.ttf");
    loading(title.as_ref(), 0.08);
    next_frame().await;
    let ui = Ui::load();
    loading(title.as_ref(), 0.26);
    next_frame().await;
    let land = land::Land::load();
    loading(title.as_ref(), 0.46);
    next_frame().await;
    let actors = actors::Actors::load();
    loading(title.as_ref(), 0.96);
    next_frame().await;
    let field = Field {
        actors,
        land,
        ui,
        sparks: sparks::Sparks::load(),
    };
    // A cold start should not repeat the first map of every session.
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let mut g = Game::new(seed);
    let mut chart = chart::Chart::new();
    let mut pad = Pad::new();
    let mut clock = 0.;
    let mut ended = 0.;
    let feed = macroquad::input::utils::register_input_subscriber();
    let mut events = pad::Events::default();
    #[cfg(target_os = "android")]
    let mut audio = sound::Audio::new();
    loop {
        let (w, h) = (screen_width(), screen_height());
        if w < 16. || h < 16. {
            next_frame().await;
            continue;
        }
        let layout = Layout::new(w, h);
        let (origin, metres) = layout.field(pad.zoom);
        let (center, ppm) = (origin * layout.scale, metres * layout.scale);
        let dt = get_frame_time();
        macroquad::input::utils::repeat_all_miniquad_input(&mut events, feed);
        // A combat tap during the last hit must not activate an invisible replay button.
        if g.result != 0 && ended <= 1. {
            events.log.clear();
        }
        pad.read(&layout, &g, dt, ppm, center, &mut events);
        if pad.restart {
            seed = seed.wrapping_add(1);
            g = Game::new(seed);
            // A new run keeps her settings and her pinched view.
            let (wheel, guide, volumes, zoom) = (pad.wheel, pad.guide, pad.volumes, pad.zoom);
            pad = Pad::new();
            pad.wheel = wheel;
            pad.guide = guide;
            pad.volumes = volumes;
            pad.zoom = zoom;
            chart = chart::Chart::new();
            ended = 0.;
            clock = 0.;
        }
        if !pad.paused && !pad.map {
            clock += dt.min(0.127);
            while clock >= 1. / 60. {
                pad.tick(&mut g);
                clock -= 1. / 60.;
                if g.result != 0 {
                    ended += 1. / 60.;
                }
            }
        }
        #[cfg(target_os = "android")]
        audio.update(&g, &pad, ended > 1.);
        clear_background(Color::from_hex(0x304420));
        if g.result != 1 || ended <= 1.25 {
            field.render(&g, center, ppm, &pad);
            chart.update(&g);
        }
        field.ui.draw(&layout, &g, &pad, &chart, ended);
        next_frame().await;
    }
}
