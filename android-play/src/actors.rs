//! Embedded views of the fitted mage and the valley's actual creature rigs.
//! The desktop mobile_actor_pages and mobile_moving_mage tests bake the base
//! sheets and moving casts. phone-actors/idle.rs adds intermediate idle poses.
use crate::battle::bosses::{stomp_frame, STOMP_FRAMES};
use crate::battle::gesture::facing;
use crate::unpack::{Job, Picture, Queue};
use macroquad::prelude::*;

pub struct Actors {
    base: [Actor; BODIES],
    moving: Actor,
    idle: Actor,
}
const MOVING: &[u8] = include_bytes!("../assets/actors/Mage Moving.bin");
const IDLE: &[u8] = include_bytes!("../assets/actors/Mage Idle.bin");

const BODIES: usize = crate::battle::TALL.len();
// In the order of `roster::BODIES`.
const DATA: [&[u8]; BODIES] = [
    include_bytes!("../assets/actors/Female Mage.bin"),
    include_bytes!("../assets/actors/Grunt.bin"),
    include_bytes!("../assets/actors/Slinger.bin"),
    include_bytes!("../assets/actors/Brute.bin"),
    include_bytes!("../assets/actors/Stonewarden.bin"),
    include_bytes!("../assets/actors/Shaman.bin"),
    include_bytes!("../assets/actors/Hexer.bin"),
    include_bytes!("../assets/actors/StaffGuard.bin"),
    include_bytes!("../assets/actors/Spearguard.bin"),
    include_bytes!("../assets/actors/Skirmisher.bin"),
    include_bytes!("../assets/actors/Berserker.bin"),
    include_bytes!("../assets/actors/Sapper.bin"),
    include_bytes!("../assets/actors/Wolf Rider.bin"),
];

struct Actor {
    height: f32,
    // Idle, walk, sprint, attack, roll and fall. A guardian's wide sheet has a
    // clip for its blows: 2 the stomp, 4 the throw.
    clips: [(usize, usize); 8],
    frames: Vec<Frame>,
    pages: Vec<Texture2D>,
}

struct Frame {
    page: usize,
    offset: Vec2,
    source: Rect,
}

impl Actor {
    fn read(data: &'static [u8], mut upload: impl FnMut(&'static [u8]) -> Option<Texture2D>) -> Self {
        // Header: nominal unprojected height and six animation lengths. Each
        // frame has eight views, starting at +Z (toward the player). The top
        // bit of the height marks a wide sheet, which has eight lengths.
        let raw = u16::from_le_bytes([data[0], data[1]]);
        let wide = if raw & 0x8000 != 0 { 8 } else { 6 };
        let height = (raw & 0x7fff) as f32;
        let mut count = 0;
        let clips = std::array::from_fn(|i| {
            let start = count;
            let len = if i < wide { data[2 + i] as usize } else { 0 };
            count += len * 8;
            (start, len)
        });
        let mut frames = Vec::with_capacity(count);
        let (directory, mut payload) = data[2 + wide..].split_at(count * 14);
        for row in directory.chunks_exact(14) {
            let field = |n: usize| i16::from_le_bytes([row[2 * n], row[2 * n + 1]]) as f32;
            frames.push(Frame {
                page: field(0) as usize,
                offset: vec2(field(1), field(2)),
                source: Rect::new(field(3), field(4), field(5), field(6)),
            });
        }
        // Decode and upload only one page at a time. CPU pixels are then freed.
        let mut pages = Vec::new();
        while !payload.is_empty() {
            let size = u32::from_le_bytes(payload[..4].try_into().unwrap()) as usize;
            let (png, tail) = payload[4..].split_at(size);
            pages.extend(upload(png));
            payload = tail;
        }
        Self {
            height,
            clips,
            frames,
            pages,
        }
    }
}

// Which clip an action plays and which of its frames a phase shows.
fn pose(
    kind: usize,
    action: usize,
    clips: &[(usize, usize); 8],
    phase: f32,
    exact: bool,
) -> (usize, usize) {
    // Enemies have a single travel cycle: only the mage has sprint and dodge.
    // A guardian's blow whose clip is not on its sheet plays its slam, and
    // never stands idle.
    let action = action.min(7);
    let clip = match (kind, action) {
        (0, _) => action,
        (_, 2 | 3 | 4 | 6 | 7) if clips[action].1 == 0 => {
            if matches!(kind, 3 | 4) {
                // The sheets of 0.9 have a slam, those since then a stomp.
                if clips[3].1 > 0 { 3 } else { 2 }
            } else {
                1
            }
        }
        _ => action,
    };
    let len = clips[clip].1;
    if matches!(kind, 3 | 4) && clip == 2 && len == STOMP_FRAMES.len() {
        return (clip, stomp_frame(phase));
    }
    let travel = clip < 2 || (clip == 2 && kind == 0);
    let index = if travel {
        ((phase.rem_euclid(1.) * len as f32) as usize).min(len - 1)
    } else {
        let at = phase.clamp(0., 1.) * (len - 1) as f32;
        // With all four blows an enemy's blow lands as its clip reaches the
        // middle frame: that frame is first shown on the tick of the blow,
        // never in the wind-up. The phone's two blows keep the timing of 0.7.
        if exact && kind > 0 && clip != 5 && phase < 0.5 {
            at as usize
        } else {
            at.round() as usize
        }
    };
    (clip, index)
}

// Sample alternate frames of the 200-frame desktop loop. Every tenth pose
// already exists in the original mage sheet, so the extra atlas holds 90.
fn idle_pose(phase: f32) -> (bool, usize) {
    let pose = ((phase.rem_euclid(1.) * 100.) as usize).min(99);
    let group = pose / 10;
    match pose % 10 {
        0 => (false, group),
        i => (true, group * 9 + i - 1),
    }
}

impl Actors {
    // Every sheet in the order it is unpacked. The palette pages of the lesser
    // enemies were lit when they were baked, so they are not sharpened.
    fn sheets() -> impl Iterator<Item = (&'static [u8], bool)> {
        let base = DATA.into_iter().enumerate().map(|(body, data)| (data, matches!(body, 0 | 3 | 4)));
        base.chain([(MOVING, true), (IDLE, true)])
    }

    pub fn pictures() -> Vec<Job> {
        let mut jobs: Vec<Job> = Vec::new();
        for (data, crisp) in Self::sheets() {
            Actor::read(data, |png| {
                jobs.push(Box::new(move || {
                    let mut page = Picture::png(png);
                    if crisp {
                        crate::clarity::sharpen(&mut page.bytes, page.width);
                    }
                    page
                }));
                None
            });
        }
        jobs
    }

    pub fn load(queue: &mut Queue) -> Self {
        let mut sheets = Self::sheets();
        let mut next = || Actor::read(sheets.next().unwrap().0, |_| Some(queue.texture()));
        Self { base: std::array::from_fn(|_| next()), moving: next(), idle: next() }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        kind: usize,
        feet: Vec2,
        dir: Vec2,
        height: f32,
        action: usize,
        phase: f32,
        tint: Color,
        gesture: Option<usize>,
    ) {
        if let Some(index) = gesture {
            self.moving.draw(index, feet, height, tint);
            return;
        }
        let actor = &self.base[kind];
        if kind == 0 && action == 0 {
            let (intermediate, pose) = idle_pose(phase);
            let sheet = if intermediate { &self.idle } else { actor };
            sheet.draw(pose * 8 + facing(dir), feet, height, tint);
            return;
        }
        // A caster lets go on the very tick its clip reaches the middle.
        let exact = crate::battle::bosses::FOUR_BLOWS || kind >= 5;
        let (clip, index) = pose(kind, action, &actor.clips, phase, exact);
        actor.draw(actor.clips[clip].0 + index * 8 + facing(dir), feet, height, tint);
    }
}

impl Actor {
    fn draw(&self, index: usize, feet: Vec2, height: f32, tint: Color) {
        let frame = &self.frames[index];
        let scale = height / self.height;
        let p = feet + frame.offset * scale;
        draw_texture_ex(
            &self.pages[frame.page],
            p.x,
            p.y,
            tint,
            DrawTextureParams {
                source: Some(frame.source),
                dest_size: Some(vec2(frame.source.w, frame.source.h) * scale),
                ..Default::default()
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_picture_of_a_walk_or_a_stomp_reaches_past_what_the_battle_reckons_with() {
        for body in [3, 4] {
            let a = Actor::read(DATA[body], |_| None);
            for (start, len) in [a.clips[1], a.clips[2]] {
                for i in 0..len * 8 {
                    let f = &a.frames[start + i];
                    let (o, s) = (f.offset / a.height, vec2(f.source.w, f.source.h) / a.height);
                    let reach = [-o.x, o.x + s.x, -o.y, o.y + s.y];
                    let most = crate::battle::bosses::DRAWN[body - 3][i % 8];
                    assert!(reach.iter().zip(most).all(|(&r, m)| r <= m + 0.001), "body {body} picture {i}: {reach:?}");
                }
            }
        }
    }
    #[test]
    #[ignore = "a report: how far each guardian picture reaches from its feet"]
    fn report_reach() {
        for body in [3, 4] {
            let a = Actor::read(DATA[body], |_| None);
            for (clip, &(start, len)) in a.clips.iter().enumerate().filter(|c| c.1.1 > 0) {
                for face in 0..8 {
                    let mut r = [0f32; 4];
                    for i in 0..len {
                        let f = &a.frames[start + i * 8 + face];
                        let (o, s) = (f.offset / a.height, vec2(f.source.w, f.source.h) / a.height);
                        r = [r[0].max(-o.x), r[1].max(o.x + s.x), r[2].max(-o.y), r[3].max(o.y + s.y)];
                    }
                    eprintln!("LIFE body {body} clip {clip} face {face} left {:.3} right {:.3} top {:.3} below {:.3}", r[0], r[1], r[2], r[3]);
                }
            }
        }
    }
    #[test]
    fn the_stomps_foot_lands_on_the_frame_of_the_blow_and_not_before() {
        let blow = STOMP_FRAMES.iter().position(|&t| t == 0.).unwrap();
        assert_eq!(stomp_frame(0.5), blow);
        assert_eq!(stomp_frame(0.499), blow - 1);
        assert_eq!((stomp_frame(0.), stomp_frame(1.)), (0, STOMP_FRAMES.len() - 1));
        let mut last = 0;
        for i in 0..=1000 {
            let now = stomp_frame(i as f32 / 1000.);
            assert!(now >= last && now <= last + 1);
            last = now;
        }
    }
    #[test]
    fn idle_has_a_distinct_pose_every_two_ticks_in_all_eight_views() {
        let sheets = [DATA[0], IDLE].map(|data| {
            let mut pages = vec![];
            let actor = Actor::read(data, |png| {
                let image = Image::from_file_with_format(png, Some(ImageFormat::Png)).unwrap();
                assert!(image.width <= 2048 && image.height <= 2048);
                pages.push(image);
                None
            });
            assert_eq!(actor.height, 208.);
            (actor, pages)
        });
        assert_eq!(sheets[0].0.clips[0], (0, 10));
        assert_eq!(sheets[1].0.clips[0], (0, 90));
        let mut phase = 0.;
        let mut seen = std::collections::HashSet::new();
        for tick in 0..200 {
            let key = idle_pose(phase);
            assert_eq!(seen.insert(key), tick % 2 == 0);
            phase += 1. / 60. / 3.333;
        }
        assert_eq!(seen.len(), 100);
        assert_eq!(idle_pose(phase), (false, 0));
        for dir in 0..8 {
            let mut last = vec![];
            for tick in 0..=100 {
                let (extra, i) = idle_pose((tick as f32 + 0.25) / 100.);
                let (actor, pages) = &sheets[extra as usize];
                let frame = &actor.frames[i * 8 + dir];
                let page = &pages[frame.page];
                let r = frame.source;
                assert!(r.right() <= page.width as f32 && r.bottom() <= page.height as f32);
                let mut pixels = Vec::new();
                for y in r.y as usize..r.bottom() as usize {
                    let start = 4 * (y * page.width as usize + r.x as usize);
                    pixels.extend_from_slice(&page.bytes[start..start + 4 * r.w as usize]);
                }
                assert!(pixels.chunks_exact(4).any(|p| p[3] > 128));
                assert!(last != pixels, "unchanged pose at {dir}/{tick}");
                last = pixels;
            }
        }
    }

    #[test]
    fn moving_casts_cover_both_gaits_every_heading_and_match_the_palm() {
        use crate::battle::{gesture, Game};
        let mut pages = vec![];
        let actor = Actor::read(MOVING, |png| {
            pages.push(Image::from_file_with_format(png, Some(ImageFormat::Png)).unwrap());
            None
        });
        assert_eq!(actor.height, 208.);
        let mut g = Game::new(7);
        let mut count = 0;
        for action in [1, 2] {
            g.act = action;
            for p in [0.16, 0.32, 0.5, 0.7, 0.85] {
                g.cast_phase = Some(p);
                for step in 0..12 {
                    g.phase = (step as f32 + 0.25) / 12.;
                    for d in 0..8 {
                        let r = d as f32 * std::f32::consts::FRAC_PI_4;
                        g.dir = vec2(r.sin(), -r.cos());
                        let i = gesture::frame(&g).unwrap();
                        assert_eq!(i, count);
                        count += 1;
                        let frame = &actor.frames[i];
                        let page = &pages[frame.page];
                        let palm =
                            gesture::hand(&g) * (actor.height / gesture::HEIGHT) - frame.offset;
                        let rect = frame.source;
                        assert!(
                            rect.right() <= page.width as f32
                                && rect.bottom() <= page.height as f32
                        );
                        assert!(
                            palm.is_finite()
                                && palm.x > -3.
                                && palm.y > -3.
                                && palm.x < rect.w + 3.
                                && palm.y < rect.h + 3.
                        );
                    }
                }
            }
        }
        assert_eq!(count, 960);
    }
    #[test]
    fn all_embedded_poses_decode_and_move() {
        for (kind, data) in DATA.into_iter().enumerate() {
            let mut pages = Vec::new();
            let actor = Actor::read(data, |png| {
                let image = Image::from_file_with_format(png, Some(ImageFormat::Png)).unwrap();
                assert!(image.width <= 2048 && image.height <= 2048);
                pages.push(image);
                None
            });
            for (action, (start, len)) in actor.clips.into_iter().enumerate() {
                // Enemies have no sprint or roll, and only a guardian's wide
                // sheet has the clips of its other blows.
                let guardian = matches!(kind, 3 | 4);
                // A guardian has no arm slam since its foot does that blow.
                if len == 0 && (action >= 6 || (kind != 0 && !guardian && matches!(action, 2 | 4)) || (guardian && action == 3)) {
                    continue;
                }
                assert!(len >= 2);
                for dir in 0..8 {
                    let mut samples = Vec::new();
                    for i in 0..len {
                        let f = &actor.frames[start + i * 8 + dir];
                        let page = &pages[f.page];
                        let r = f.source;
                        assert!(
                            r.x >= 0.
                                && r.y >= 0.
                                && r.right() <= page.width as f32
                                && r.bottom() <= page.height as f32
                        );
                        let mut sample = Vec::new();
                        for y in r.y as usize..r.bottom() as usize {
                            let start = 4 * (y * page.width as usize + r.x as usize);
                            let row = &page.bytes[start..start + 4 * r.w as usize];
                            sample.extend(row.chunks_exact(4).filter(|p| p[3] > 128).map(|p| p[0]));
                        }
                        assert!(sample.len() > 64);
                        samples.push(sample);
                    }
                    assert!(
                        samples.windows(2).any(|s| s[0] != s[1]),
                        "still pose {kind}/{action}/{dir}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_blow_shows_its_middle_frame_on_its_own_tick_and_never_stands_idle() {
        // A guardian's wide sheet: a clip for the stomp, slam, throw and sweep.
        let mut wide = [(0, 0); 8];
        let mut start = 0;
        for (clip, len) in [6, 10, 11, 11, 11, 8, 11, 0].into_iter().enumerate() {
            wide[clip] = (start, len);
            start += len * 8;
        }
        for action in [2, 3, 4, 6] {
            assert_eq!(pose(3, action, &wide, 0., true), (action, 0));
            assert_eq!(pose(3, action, &wide, 0.499, true), (action, 4));
            assert_eq!(pose(3, action, &wide, 0.5, true), (action, 5));
            assert_eq!(pose(3, action, &wide, 1., true), (action, 10));
        }
        // A sheet without those clips plays the slam for every blow.
        let mut old = wide;
        for clip in [2, 4, 6] {
            old[clip].1 = 0;
        }
        for action in [2, 3, 4, 6, 7] {
            assert_eq!(pose(4, action, &old, 0.5, true), (3, 5));
        }
        // Lesser enemies travel through sprint and roll; falls play evenly.
        assert_eq!(pose(1, 2, &old, 0.25, true).0, 1);
        assert_eq!(pose(1, 5, &old, 0.49, true), (5, 3));
        // The mage keeps her own timing.
        assert_eq!(pose(0, 3, &wide, 0.46, true), (3, 5));
        assert_eq!(pose(0, 2, &wide, 0.5, true), (2, 5));
        // The phone's two blows keep the rounding of 0.7 in the wind-up.
        assert_eq!(pose(3, 3, &wide, 0.499, false), (3, 5));
        assert_eq!(pose(1, 3, &wide, 0.26, false), (3, 3));
    }

    #[test]
    fn actor_dir_matches_ground_axes() {
        for (i, dir) in [
            -Vec2::Y,
            vec2(1., -1.),
            Vec2::X,
            Vec2::ONE,
            Vec2::Y,
            vec2(-1., 1.),
            -Vec2::X,
            -Vec2::ONE,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(facing(dir), i);
        }
    }
}
