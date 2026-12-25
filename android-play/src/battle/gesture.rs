//! Whole poses from the skinned mage. Each animation sample has a full
//! stride at all eight headings and a matching projected casting palm.
use super::Game;
use macroquad::prelude::{vec2, Vec2};

pub const HEIGHT: f32 = 1.88;
const PALMS: &[u8; 960 * 8] = include_bytes!("../../assets/actors/Mage Moving Hand.bin");

pub fn facing(dir: Vec2) -> usize {
    let angle = dir.x.atan2(-dir.y);
    ((angle / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize
}

pub fn frame(g: &Game) -> Option<usize> {
    let p = g.cast_phase?;
    if !matches!(g.act, 1 | 2) || !(0.08..0.925).contains(&p) {
        return None;
    }
    // Nearest pose of 0.16, 0.32, 0.50, 0.70 and 0.85. Outside that
    // window the normal travel frame already has the correct arm pose.
    let sample = [0.24, 0.41, 0.60, 0.775].partition_point(|&end| p >= end);
    let step = (g.phase * 12.) as usize % 12;
    Some((((g.act - 1) * 5 + sample) * 12 + step) * 8 + facing(g.dir))
}

pub fn hand(g: &Game) -> Vec2 {
    if let Some(i) = frame(g) {
        let b = &PALMS[i * 8..][..8];
        let float = |s: &[u8]| f32::from_le_bytes(s.try_into().unwrap());
        vec2(float(&b[..4]), float(&b[4..])) * HEIGHT
    } else {
        crate::project(g.dir) * 0.42 - Vec2::Y * 0.96
    }
}
