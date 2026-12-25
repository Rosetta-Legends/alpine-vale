//! The lesser enemies' spells as they look in the owner's Library: every
//! frame was drawn by the Studio's own engine from the effect file itself
//! (vfx-studio foe-flipbook) and is only placed, sized and blended here.
use crate::battle::{
    foe_magic::{Magic, FLIGHT, IMPACT},
    Game,
};
use crate::project;
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use crate::unpack::{Job, Picture, Queue};
use macroquad::prelude::*;

/// In the order of `battle::foe_magic::SPELLS`.
const DATA: [&[u8]; 9] = [
    include_bytes!("../../assets/foe-spells/Gloamfang.spell"),
    include_bytes!("../../assets/foe-spells/Violet Wake.spell"),
    include_bytes!("../../assets/foe-spells/Solstice Knot.spell"),
    include_bytes!("../../assets/foe-spells/Starling Brood.spell"),
    include_bytes!("../../assets/foe-spells/Coalflower.spell"),
    include_bytes!("../../assets/foe-spells/Sunspindle.spell"),
    include_bytes!("../../assets/foe-spells/Gale Shear.spell"),
    include_bytes!("../../assets/foe-spells/Copper Squall.spell"),
    include_bytes!("../../assets/foe-spells/Silk Tempest.spell"),
];
// Size beside the Library's stage: the wind-up is held in a small body's
// hand; flight and hit stay large enough to be seen coming on a phone.
const SCALE: [f32; 3] = [0.55, 0.72, 0.62];
// The flight's first cells show it leaving the hand; the rest are its travel.
const LEAVES: f32 = 3.;
const RATE: f32 = 20.;
// Where a spell meets her: chest height on the picture, in metres.
const CHEST: Vec2 = Vec2::new(0., -0.72);

struct Cell {
    offset: Vec2,
    source: Rect,
}

struct Sheet {
    ppm: f32,
    counts: [usize; 3],
    cells: Vec<Cell>,
}

/// One picture to put down: its cell, place, turn, mirroring and strength.
#[derive(Debug)]
struct Put {
    sheet: usize,
    cell: usize,
    at: Vec2,
    turn: f32,
    mirror: bool,
    scale: f32,
    alpha: f32,
}

impl Sheet {
    fn read(data: &[u8]) -> (Self, &[u8]) {
        let counts = [data[2], data[3], data[4]].map(usize::from);
        let all = counts[0] + counts[1] * 5 + counts[2];
        let (rows, png) = data[5..].split_at(all * 12);
        let cells = rows
            .chunks_exact(12)
            .map(|r| {
                let v = |i: usize| i16::from_le_bytes([r[2 * i], r[2 * i + 1]]) as f32;
                Cell {
                    offset: vec2(v(0), v(1)),
                    source: Rect::new(v(2), v(3), v(4), v(5)),
                }
            })
            .collect();
        let ppm = u16::from_le_bytes([data[0], data[1]]) as f32;
        (Self { ppm, counts, cells }, png)
    }

    // The two cells either side of a moment, and how far it is to the second.
    fn between(at: f32, len: usize) -> [(usize, f32); 2] {
        let at = at.clamp(0., (len - 1) as f32);
        let (i, t) = (at as usize, at.fract());
        [(i, 1. - t), ((i + 1).min(len - 1), t)]
    }
}

// Which of the five drawn sides a flight along `dir` shows, whether it is
// mirrored, and how far the picture still has to turn.
fn side(dir: Vec2) -> (usize, bool, f32) {
    let across = dir.x.abs();
    let k = (across.atan2(-dir.y) / std::f32::consts::FRAC_PI_4).round().clamp(0., 4.) as usize;
    let drawn = k as f32 * std::f32::consts::FRAC_PI_4;
    let on_screen = |v: Vec2| project(v).to_angle();
    let turn = on_screen(vec2(across, dir.y)) - on_screen(vec2(drawn.sin(), -drawn.cos()));
    let turn = (turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    (k, dir.x < 0., if dir.x < 0. { -turn } else { turn })
}

fn puts(sheets: &[Sheet], g: &Game) -> Vec<Put> {
    let mut out = vec![];
    let mut put = |sheet: usize, first: usize, at: f32, len: usize, place: (Vec2, f32, bool, f32), alpha: f32| {
        let (at_place, turn, mirror, scale) = place;
        for (i, share) in Sheet::between(at, len) {
            if share * alpha > 0.01 {
                out.push(Put { sheet, cell: first + i, at: at_place, turn, mirror, scale, alpha: share * alpha });
            }
        }
    };
    for e in g.enemies.iter() {
        let Some((sheet, share, palm)) = e.charging() else {
            continue;
        };
        let Some(s) = sheets.get(sheet) else { continue };
        let at = project(e.pos - g.pos) + palm;
        let place = (at, 0., e.dir.x < 0., SCALE[0]);
        put(sheet, 0, share * s.counts[0] as f32 - 0.5, s.counts[0], place, 1.);
    }
    for f in g.fx.iter().filter(|f| matches!(f.kind, FLIGHT | IMPACT)) {
        let sheet = Magic::sheet(f);
        let Some(s) = sheets.get(sheet) else { continue };
        let u = (f.age / f.life).clamp(0., 1.);
        if f.kind == FLIGHT {
            let (k, mirror, turn) = side(f.to - f.from);
            let last = (s.counts[1] - 1) as f32;
            let t = f.age * RATE;
            // Out of the hand, then to and fro through its travel.
            let back = last - LEAVES;
            let at = if t < last { t } else { LEAVES + ((t - last) % (2. * back) - back).abs() };
            let ground = project(f.from.lerp(f.to, u) - g.pos);
            let place = (ground + f.palm.lerp(CHEST, (u * 2.).min(1.)), turn, mirror, SCALE[1]);
            // One that finds nobody thins out instead of vanishing.
            put(sheet, s.counts[0] + k * s.counts[1], at, s.counts[1], place, ((1. - u) * 8.).min(1.));
        } else {
            let place = (project(f.to - g.pos) + CHEST, 0., f.to.x < f.from.x, SCALE[2]);
            put(sheet, s.counts[0] + 5 * s.counts[1], u * s.counts[2] as f32 - 0.35, s.counts[2], place, ((1. - u) * 6.).min(1.));
        }
    }
    out
}

pub struct FoeMagic {
    sheets: Vec<Sheet>,
    pages: Vec<Texture2D>,
    light: Option<Material>,
}

const VERTEX: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying highp vec2 uv;
varying lowp vec4 tint;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    tint = color0 / 255.0;
    uv = texcoord;
}";
const FRAGMENT: &str = "#version 100
varying highp vec2 uv;
varying lowp vec4 tint;
uniform sampler2D Texture;
void main() {
    gl_FragColor = texture2D(Texture, uv) * tint.a;
}";

impl FoeMagic {
    pub fn pictures() -> Vec<Job> {
        DATA.iter().map(|data| Box::new(|| Picture::png(Sheet::read(data).1)) as Job).collect()
    }

    pub fn load(queue: &mut Queue) -> Self {
        let (sheets, pages) = DATA.iter().map(|data| (Sheet::read(data).0, queue.texture())).unzip();
        // Light adds to the ground and dark hides it, as in the Library: the
        // pictures hold light already weighed by cover.
        let over = BlendState::new(
            Equation::Add,
            BlendFactor::One,
            BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
        );
        let light = load_material(
            ShaderSource::Glsl { vertex: VERTEX, fragment: FRAGMENT },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(over),
                    alpha_blend: Some(over),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .ok();
        Self { sheets, pages, light }
    }

    pub fn draw(&self, g: &Game, centre: Vec2, ppm: f32) {
        let list = puts(&self.sheets, g);
        if list.is_empty() {
            return;
        }
        let Some(light) = &self.light else { return };
        gl_use_material(light);
        for p in list {
            let (s, page) = (&self.sheets[p.sheet], &self.pages[p.sheet]);
            let c = &s.cells[p.cell];
            let scale = ppm * p.scale / s.ppm;
            let size = vec2(c.source.w, c.source.h) * scale;
            let mut offset = c.offset * scale;
            if p.mirror {
                offset.x = -offset.x - size.x;
            }
            let at = centre + p.at * ppm;
            draw_texture_ex(
                page,
                at.x + offset.x,
                at.y + offset.y,
                Color::new(1., 1., 1., p.alpha),
                DrawTextureParams {
                    dest_size: Some(size),
                    source: Some(c.source),
                    rotation: p.turn,
                    flip_x: p.mirror,
                    pivot: Some(at),
                    ..Default::default()
                },
            );
        }
        gl_use_default_material();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flight_is_drawn_along_the_way_it_goes() {
        for i in 0..72 {
            let dir = Vec2::from_angle(i as f32 * 5_f32.to_radians());
            let (k, mirror, turn) = side(dir);
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let mut drawn = project(vec2(a.sin(), -a.cos()));
            if mirror {
                drawn.x = -drawn.x;
            }
            let shown = Vec2::from_angle(turn).rotate(drawn).normalize();
            assert!(shown.distance(project(dir).normalize()) < 1e-3, "{dir} {shown}");
            assert!(turn.abs() < 0.5, "{dir} turns {turn}");
        }
    }

    #[test]
    fn every_sheet_holds_whole_cells_inside_its_page() {
        for data in DATA {
            let (s, png) = Sheet::read(data);
            let page = Image::from_file_with_format(png, Some(ImageFormat::Png)).unwrap();
            assert!(page.width() <= 2048 && page.height() <= 2048);
            assert_eq!(s.cells.len(), s.counts[0] + 5 * s.counts[1] + s.counts[2]);
            for c in &s.cells {
                assert!(c.source.x + c.source.w <= page.width() as f32);
                assert!(c.source.y + c.source.h <= page.height() as f32);
            }
        }
    }
}
