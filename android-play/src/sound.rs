//! The user's stereo MP3 stays compressed. Only the audio worker reads it.
//! Effects are edited, pre-recorded mono samples at the same 48 kHz rate.
use crate::{battle::Game, pad::Pad};
use nanomp3::SliceReader;
#[cfg(target_os = "android")]
mod output;

const MUSIC: &[u8] = include_bytes!("../assets/audio/valley.mp3");
const SAMPLES: [&[u8]; 8] = [
    include_bytes!("../assets/audio/frost.pcm"),
    include_bytes!("../assets/audio/storm.pcm"),
    include_bytes!("../assets/audio/ward.pcm"),
    include_bytes!("../assets/audio/loot.pcm"),
    include_bytes!("../assets/audio/ready.pcm"),
    include_bytes!("../assets/audio/ice.pcm"),
    include_bytes!("../assets/audio/dodge.pcm"),
    include_bytes!("../assets/audio/ember.pcm"),
];
const LEVEL: [f32; SAMPLES.len()] = [0.57, 0.66, 0.60, 0.72, 0.38, 0.82, 0.56, 0.62];

#[derive(Copy, Clone, Default)]
struct State {
    active: bool,
    volumes: [u8; 2],
    cues: [bool; SAMPLES.len()],
}
#[derive(Default)]
struct Listener {
    last: f32,
    started: bool,
    rolling: bool,
}
impl Listener {
    fn frame(&mut self, g: &Game, pad: &Pad, ended: bool) -> State {
        if self.last > g.t {
            *self = Self::default();
        }
        let since = self.last;
        self.last = g.t;
        let launched = g.released_at.map(|at| at > since);
        let frost = launched[3];
        let lightning = launched[1] || launched[4] || launched[5];
        let ember = launched[2]
            || g.fx
                .iter()
                .any(|f| f.kind == 14 && f.age + 0.0001 < g.t - since);
        let dodge = g.act == 4 && !self.rolling;
        self.rolling = g.act == 4;
        self.started |= pad.moved || dodge || frost || lightning || ember || launched[0];
        // Rapid attacks only light the rim. Longer spells share one ready
        // cue, even if several charges finish on the same simulation tick.
        let ready = [0, 2, 4, 5]
            .into_iter()
            .any(|i| g.ready_at[i] > since && g.cd[i] == 0.);
        let impact =
            g.fx.iter()
                .any(|f| f.kind == 6 && f.age + 0.0001 < g.t - since);
        State {
            active: self.started && !pad.paused && !pad.map && !ended && pad.volumes != [0, 0],
            volumes: pad.volumes,
            cues: [
                frost,
                lightning,
                launched[0],
                g.pickup_at > since,
                ready,
                impact,
                dodge,
                ember,
            ],
        }
    }
}

/// Film builds only: the game's own effect cues, by sample name and level,
/// exactly when the phone would start them (nothing is played).
#[cfg(feature = "film")]
#[derive(Default)]
pub(crate) struct Cues(Listener);
#[cfg(feature = "film")]
impl Cues {
    pub(crate) const NAMES: [&'static str; SAMPLES.len()] =
        ["frost", "storm", "ward", "loot", "ready", "ice", "dodge", "ember"];
    pub(crate) fn frame(&mut self, g: &Game, pad: &Pad) -> Vec<(&'static str, f32)> {
        let state = self.0.frame(g, pad, false);
        (0..SAMPLES.len())
            .filter(|&i| state.active && state.cues[i])
            .map(|i| (Self::NAMES[i], LEVEL[i]))
            .collect()
    }
}

#[cfg(target_os = "android")]
pub struct Audio(Listener, output::Output);
#[cfg(target_os = "android")]
impl Audio {
    pub fn new() -> Self {
        Self(Listener::default(), output::Output::new())
    }
    pub fn update(&mut self, g: &Game, pad: &Pad, ended: bool) {
        self.1.send(self.0.frame(g, pad, ended));
    }
}

struct Mixer {
    track: SliceReader<'static>,
    // At most one voice per effect. A crowded shatter cannot multiply
    // its volume by the number of enemies in the area.
    position: [usize; SAMPLES.len()],
    levels: [f32; 2],
    duck: usize,
    gain: f32,
}
impl Mixer {
    fn new() -> Self {
        Self {
            track: SliceReader::new(MUSIC),
            position: [usize::MAX; SAMPLES.len()],
            levels: [0.; 2],
            duck: 0,
            gain: 0.,
        }
    }
    fn update(&mut self, state: State) {
        if !state.active {
            self.position.fill(usize::MAX);
            self.duck = 0;
            self.gain = 0.;
            return;
        }
        self.levels = state.volumes.map(|v| v.min(100) as f32 / 100.);
        if self.levels[1] == 0. {
            self.position.fill(usize::MAX);
            return;
        }
        for (i, fire) in state.cues.into_iter().enumerate() {
            if fire && self.position[i] > 4800 {
                self.position[i] = 0;
                if i != 4 {
                    self.duck = 19_200;
                }
            }
        }
    }
    fn fill(&mut self, stereo: &mut [f32]) {
        let mut done = 0;
        // Rewind at EOF even when the loop boundary splits a block.
        for _ in 0..2 {
            done += self.track.read(&mut stereo[done..]).unwrap_or(0);
            if done == stereo.len() || self.track.seek(0).is_err() {
                break;
            }
        }
        stereo[done..].fill(0.);
        for pair in stereo.chunks_exact_mut(2) {
            // Hold through a train of bolts, then recover gradually.
            let target = self.levels[0]
                * if self.duck > 0 {
                    1. - 0.48 * self.levels[1]
                } else {
                    1.
                };
            self.duck = self.duck.saturating_sub(1);
            self.gain += (target - self.gain) * if self.gain > target { 0.004 } else { 0.00012 };
            let mut fx = 0.;
            for (i, offset) in self.position.iter_mut().enumerate() {
                let data = SAMPLES[i];
                if *offset < data.len() {
                    let n = i16::from_le_bytes([data[*offset], data[*offset + 1]]);
                    fx += n as f32 * (LEVEL[i] / 32768.);
                    *offset += 2;
                }
            }
            for channel in pair {
                let sample = *channel * self.gain + fx * self.levels[1];
                // Soft knee leaves the usual mix untouched on loud overlaps.
                *channel = if sample.abs() > 0.82 {
                    let delta = sample.abs() - 0.82;
                    sample.signum() * (0.82 + 0.17 * delta / (delta + 0.17))
                } else {
                    sample
                };
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn second_upload_plays_at_native_rate_and_loops() {
        let mut mix = Mixer::new();
        assert_eq!(mix.track.sample_rate(), 48_000);
        assert_eq!(mix.track.channels(), Some(nanomp3::Channels::Stereo));
        let samples = mix.track.total_samples().unwrap();
        assert!((samples as f32 / 48000. - 164.52).abs() < 0.06);
        mix.update(State {
            active: true,
            volumes: [30, 85],
            ..Default::default()
        });
        mix.track.seek(samples - 60).unwrap();
        let mut block = [0.; 960];
        let mut peak = 0f32;
        for _ in 0..100 {
            mix.fill(&mut block);
            for &v in &block {
                peak = peak.max(v.abs());
            }
        }
        assert!(peak > 0.003 && peak < 0.4);
    }
    #[test]
    fn combat_cues_stand_out_over_the_chorus_and_stay_bounded() {
        let mut mix = Mixer::new();
        let mut song = Mixer::new();
        let mut state = State {
            active: true,
            volumes: [30, 85],
            ..Default::default()
        };
        for m in [&mut mix, &mut song] {
            m.track.seek(50 * 48_000).unwrap();
        }
        let mut out = [0.; 960];
        let mut bed = [0.; 960];
        let mut loudest = [0f32; SAMPLES.len()];
        let all = loudest.len() * 100;
        for i in 0..all + 130 {
            state.cues.fill(false);
            if i % 100 == 40 && i < all {
                state.cues[i / 100] = true;
            } else if i == all + 40 {
                state.cues.fill(true);
            }
            mix.update(state);
            song.update(state);
            song.position.fill(usize::MAX);
            mix.fill(&mut out);
            song.fill(&mut bed);
            assert!(out.iter().all(|v| v.abs() < 1.));
            if i < all && (40..80).contains(&(i % 100)) {
                let mut signal = 0.;
                let mut backing = 0.;
                for (a, b) in out.iter().zip(bed) {
                    signal += (a - b).powi(2);
                    backing += b * b;
                }
                loudest[i / 100] = loudest[i / 100].max(signal / backing.max(0.001));
            }
        }
        assert!(loudest.iter().all(|&power| power > 1.), "{loudest:?}");
    }
    #[test]
    fn once_per_cast_pause_and_recovery() {
        let mut g = Game::new(7);
        let mut p = Pad::new();
        let mut a = Listener::default();
        assert!(!a.frame(&g, &p, false).active);
        g.step(
            1. / 60.,
            macroquad::prelude::Vec2::ZERO,
            false,
            Some(0),
            None,
            false,
        );
        let activation = a.frame(&g, &p, false);
        assert!(activation.active && activation.cues[2]);
        assert!(!a.frame(&g, &p, false).cues[2]);
        let mut m = Mixer::new();
        m.update(activation);
        let mut b = [0.; 960];
        for _ in 0..30 {
            m.fill(&mut b);
        }
        assert!(m.gain < 0.19);
        for _ in 0..90 {
            m.fill(&mut b);
        }
        assert!(m.gain > 0.28);
        p.paused = true;
        let state = a.frame(&g, &p, false);
        assert!(!state.active);
        m.update(state);
        assert_eq!(m.gain, 0.);
    }
}
