//! Blocking AAudio calls belong to a single worker. Dropping the sender
//! wakes a parked worker or ends the current short write loop.
use super::{Mixer, State};
use ndk::audio::{
    AudioDirection, AudioError, AudioFormat, AudioPerformanceMode, AudioStream, AudioStreamBuilder,
};
use std::{
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

const RATE: i32 = 48_000;
const FRAMES: usize = 240; // Five milliseconds of interleaved stereo.
const IDLE: Duration = Duration::from_millis(210);
type Message = (Instant, State);

pub(super) struct Output(Sender<Message>);

impl Output {
    pub(super) fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        if let Err(e) = thread::Builder::new()
            .name("vale-audio".into())
            .spawn(move || run(rx))
        {
            eprintln!("Audio worker unavailable: {e}");
        }
        Self(tx)
    }

    pub(super) fn send(&self, state: State) {
        // Timestamp at submission so queued messages cannot extend playback
        // after Android suspends the render loop.
        let _ = self.0.send((Instant::now(), state));
    }
}

fn open() -> Result<AudioStream, AudioError> {
    let stream = AudioStreamBuilder::new()?
        .direction(AudioDirection::Output)
        .format(AudioFormat::PCM_Float)
        .sample_rate(RATE)
        .channel_count(2)
        .performance_mode(AudioPerformanceMode::LowLatency)
        .open_stream()?;
    if stream.format() != AudioFormat::PCM_Float
        || stream.channel_count() != 2
        || stream.sample_rate() != RATE
    {
        return Err(AudioError::InvalidFormat);
    }
    let _ = stream.set_buffer_size_in_frames((stream.frames_per_burst() * 3).clamp(480, 1440));
    // Prime without advancing the mixer, then recheck pause/expiry after opening.
    write(&stream, &[0.; FRAMES * 2], 0)?;
    stream.request_start()?;
    Ok(stream)
}

fn write(stream: &AudioStream, stereo: &[f32], timeout_ns: i64) -> Result<usize, AudioError> {
    let frames = (stereo.len() / 2) as i32;
    // SAFETY: open() verifies stereo f32. The slice contains two initialized
    // samples per requested frame and lives through this synchronous call.
    let frames_written = unsafe { stream.write(stereo.as_ptr().cast(), frames, timeout_ns) };
    // ndk 0.9.0 maps every nonzero AAudio result through AudioError,
    // including successful positive counts. Only negative values are errors.
    let count = match frames_written {
        Ok(n) => n as i32,
        Err(AudioError::Timeout | AudioError::WouldBlock) => 0,
        Err(e) => i32::from(e),
    };
    match count {
        n if n < 0 => Err(AudioError::from(n)),
        n if n > frames => Err(AudioError::OutOfRange),
        n => Ok(n as usize * 2),
    }
}

fn run(rx: Receiver<Message>) {
    let mut mixer = Mixer::new();
    let mut block = [0.; FRAMES * 2];
    let mut offset = block.len();
    let mut stream: Option<AudioStream> = None;
    let mut deadline = Instant::now();
    let mut stalls = 0;
    loop {
        let first = if stream.is_none() {
            let Ok(message) = rx.recv() else { return };
            Some(message)
        } else {
            match rx.try_recv() {
                Ok(message) => Some(message),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        };
        for (sent, state) in first.into_iter().chain(rx.try_iter()) {
            mixer.update(state);
            deadline = if state.active { sent + IDLE } else { sent };
        }
        if Instant::now() >= deadline {
            offset = block.len();
            if let Some(s) = stream.take() {
                let _ = s.request_pause();
                mixer.update(State::default());
            }
            continue;
        }
        let Some(s) = stream.as_ref() else {
            stalls = 0;
            stream = open().ok();
            if stream.is_none() {
                thread::sleep(Duration::from_millis(150));
            }
            continue;
        };
        if offset == block.len() {
            mixer.fill(&mut block);
            offset = 0;
        }
        match write(s, &block[offset..], 12_000_000) {
            Ok(0) if stalls < 8 => {
                stalls += 1;
                thread::sleep(Duration::from_millis(1));
            }
            Ok(n) if n > 0 => {
                offset += n;
                stalls = 0;
            }
            _ => {
                // Lost device or stalled route. Reopen the default output
                // on fresh input, retaining the mixer and any unwritten tail.
                stream = None;
                thread::sleep(Duration::from_millis(80));
            }
        }
    }
}
