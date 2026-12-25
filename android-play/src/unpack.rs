//! Pictures are unpacked on the other cores while the game starts. Only the
//! drawing thread may hand them to the graphics chip, and it does so in the
//! order in which they were asked for.
use macroquad::miniquad::{TextureFormat, TextureParams};
use macroquad::prelude::*;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

/// So many pictures at most lie unpacked at once: a large one takes 16 MB.
const AHEAD: usize = 4;

pub type Job = Box<dyn FnOnce() -> Picture + Send>;

/// A picture as the graphics chip takes it.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Four bytes a point, or one for a page of brightness alone.
    pub bytes: Vec<u8>,
}

impl Picture {
    pub fn png(png: &[u8]) -> Self {
        // Macroquad would copy the whole picture once more.
        let image = ::image::load_from_memory_with_format(png, ::image::ImageFormat::Png).unwrap().into_rgba8();
        Self { width: image.width() as usize, height: image.height() as usize, bytes: image.into_raw() }
    }

    fn upload(self) -> Texture2D {
        let texture = if self.bytes.len() == self.width * self.height {
            let params = TextureParams {
                format: TextureFormat::Alpha,
                width: self.width as u32,
                height: self.height as u32,
                ..Default::default()
            };
            // SAFETY: called on the drawing thread, after the window has opened.
            let chip = unsafe { get_internal_gl() }.quad_context;
            Texture2D::from_miniquad_texture(chip.new_texture_from_data_and_format(&self.bytes, params))
        } else {
            Texture2D::from_rgba8(self.width as u16, self.height as u16, &self.bytes)
        };
        texture.set_filter(FilterMode::Linear);
        texture
    }
}

struct Work {
    jobs: VecDeque<Job>,
    /// Every picture that is unpacked and not yet taken, at its own place.
    done: Vec<Option<Picture>>,
    taken: usize,
}

struct Shared {
    work: Mutex<Work>,
    change: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap()
    }

    // Unpack the next picture, unless enough of them wait already.
    fn one<'a>(&'a self, mut work: MutexGuard<'a, Work>) -> Result<(), MutexGuard<'a, Work>> {
        let place = work.done.len() - work.jobs.len();
        if place >= work.taken + AHEAD {
            return Err(work);
        }
        let Some(job) = work.jobs.pop_front() else {
            return Err(work);
        };
        drop(work);
        let picture = job();
        self.lock().done[place] = Some(picture);
        self.change.notify_all();
        Ok(())
    }

    fn help(&self) {
        loop {
            if let Err(work) = self.one(self.lock()) {
                if work.jobs.is_empty() {
                    return;
                }
                drop(self.change.wait(work).unwrap());
            }
        }
    }
}

pub struct Queue {
    shared: Arc<Shared>,
    helpers: Vec<JoinHandle<()>>,
}

impl Queue {
    pub fn start(jobs: Vec<Job>) -> Self {
        let done = jobs.iter().map(|_| None).collect();
        let work = Mutex::new(Work { jobs: jobs.into(), done, taken: 0 });
        let shared = Arc::new(Shared { work, change: Condvar::new() });
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        // Without helpers the drawing thread unpacks everything itself.
        let helper = |_| {
            let shared = shared.clone();
            std::thread::Builder::new().name("unpack".into()).spawn(move || shared.help()).ok()
        };
        let helpers = (0..cores.saturating_sub(1).min(4)).filter_map(helper).collect();
        Self { shared, helpers }
    }

    fn next(&mut self) -> Picture {
        let mut work = self.shared.lock();
        loop {
            let place = work.taken;
            if let Some(picture) = work.done[place].take() {
                work.taken += 1;
                drop(work);
                self.shared.change.notify_all();
                return picture;
            }
            // Rather than wait, lend a hand.
            work = match self.shared.one(work) {
                Ok(()) => self.shared.lock(),
                Err(work) => self.shared.change.wait(work).unwrap(),
            };
        }
    }

    /// The next picture, on the graphics chip.
    pub fn texture(&mut self) -> Texture2D {
        self.next().upload()
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        // Helpers with nothing left to do go home.
        self.shared.lock().jobs.clear();
        self.shared.change.notify_all();
        self.helpers.drain(..).for_each(|helper| helper.join().unwrap());
        // The phone keeps freed memory for a while. Give it back before the
        // game starts to need its own.
        #[cfg(target_os = "android")]
        {
            extern "C" {
                fn mallopt(option: i32, value: i32) -> i32;
            }
            const M_PURGE: i32 = -101;
            // SAFETY: a plain call; phones that do not know the option ignore it.
            unsafe { mallopt(M_PURGE, 0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    #[test]
    fn pictures_come_in_order_and_few_wait_at_once() {
        for round in 0..50 {
            let out = Arc::new(AtomicUsize::new(0));
            let most = Arc::new(AtomicUsize::new(0));
            let jobs = (0..60)
                .map(|i| {
                    let (out, most) = (out.clone(), most.clone());
                    Box::new(move || {
                        most.fetch_max(out.fetch_add(1, SeqCst) + 1, SeqCst);
                        // Some take much longer than others.
                        (0..(i * 7 + round) % 13 * 400).for_each(|n| _ = std::hint::black_box(n));
                        Picture { width: i, height: 1, bytes: vec![i as u8; i] }
                    }) as Job
                })
                .collect();
            let mut queue = Queue::start(jobs);
            for i in 0..60 {
                let picture = queue.next();
                out.fetch_sub(1, SeqCst);
                assert_eq!((picture.width, picture.bytes), (i, vec![i as u8; i]));
            }
            // One more may begin between a picture leaving and its being counted.
            assert!(most.load(SeqCst) <= AHEAD + 1, "{most:?}");
        }
    }

    #[test]
    fn a_queue_nobody_empties_lets_its_helpers_go() {
        let jobs = (0..40).map(|_| Box::new(|| Picture { width: 0, height: 0, bytes: vec![] }) as Job).collect();
        let queue = Queue::start(jobs);
        let shared = queue.shared.clone();
        drop(queue);
        assert_eq!(Arc::strong_count(&shared), 1);
        assert!(shared.lock().jobs.is_empty());
    }
}
