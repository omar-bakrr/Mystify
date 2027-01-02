//! Animated covers from extensions: kept on disk, and decoded while they play so that
//! they run in full length and size without holding every frame in memory.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Arc;
use std::time::SystemTime;

/// Largest side a frame is shown with.
pub const MAX_EDGE: usize = 1080;
/// Largest file that is downloaded.
pub const MAX_FILE: usize = 48 * 1024 * 1024;
const BUDGET: u64 = 512 * 1024 * 1024;
/// Frames decoded ahead of the one on screen.
const AHEAD: usize = 4;

pub struct Frame {
    /// Seconds since the video started, counting every repetition.
    pub at: f64,
    pub width: u32,
    pub height: u32,
    pub data: Arc<Vec<u8>>,
}

/// Decodes `mp4` over and over on a thread of its own, until the receiver is dropped.
pub fn play(mp4: Vec<u8>) -> Option<(Frame, Receiver<Frame>)> {
    let (tx, rx) = sync_channel(AHEAD);
    std::thread::Builder::new()
        .name("cover-video".into())
        .spawn(move || {
            let mut base = 0.;
            loop {
                let (mut last, mut step, mut sent, mut stopped) = (0., 1. / 30., 0, false);
                let whole = crate::native::walk_video(&mp4, &mut |at, width, height, frame| {
                    if at > last {
                        step = at - last;
                        last = at;
                    }
                    stopped = tx.send(Frame { at: base + at, width, height, data: Arc::new(frame) }).is_err();
                    sent += 1;
                    !stopped
                });
                if whole.is_none() || stopped || sent == 0 {
                    break;
                }
                base += last + step;
            }
        })
        .ok()?;
    let first = rx.recv().ok()?;
    Some((first, rx))
}

/// The square a `w` by `h` video is shown in.
pub fn edge(w: usize, h: usize) -> usize {
    w.min(h).min(MAX_EDGE).max(2) & !1
}

fn dir() -> PathBuf {
    crate::cover_cache::cache_root().join("animated-covers")
}

fn file(dir: &Path, url: &str) -> PathBuf {
    let hash = url.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3));
    dir.join(format!("{hash:016x}.mp4"))
}

fn load_at(dir: &Path, url: &str) -> Option<Vec<u8>> {
    let path = file(dir, url);
    let bytes = fs::read(&path).ok().filter(|b| !b.is_empty() && b.len() <= MAX_FILE)?;
    // Videos that are played stay the longest.
    let _ = fs::File::options().write(true).open(path).and_then(|f| f.set_modified(SystemTime::now()));
    Some(bytes)
}

fn store_at(dir: &Path, url: &str, bytes: &[u8], budget: u64) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let path = file(dir, url);
    let part = path.with_extension(format!("part-{}", std::process::id()));
    if fs::write(&part, bytes).and_then(|()| fs::rename(&part, &path)).is_err() {
        let _ = fs::remove_file(&part);
        return;
    }
    let Ok(read) = fs::read_dir(dir) else { return };
    let mut list: Vec<_> = read
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            (e.path().extension()? == "mp4").then(|| (meta.modified().ok(), meta.len(), e.path()))
        })
        .collect();
    list.sort();
    let mut total: u64 = list.iter().map(|x| x.1).sum();
    for (_, len, old) in list {
        if total <= budget {
            break;
        }
        if old != path && fs::remove_file(old).is_ok() {
            total -= len;
        }
    }
}

/// Plays the video at `url`, from disk when it was downloaded before.
pub fn open(url: &str) -> Option<(Frame, Receiver<Frame>)> {
    if let Some(found) = load_at(&dir(), url).and_then(play) {
        return Some(found);
    }
    let bytes = crate::extensions::fetch_remote_bytes(url, MAX_FILE).ok()?;
    let found = play(bytes.clone())?;
    store_at(&dir(), url, &bytes, BUDGET);
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_keeps_the_newest_within_its_budget() {
        let dir = std::env::temp_dir().join(format!("mystify-animated-{}", std::process::id()));
        store_at(&dir, "a", &[1; 10], 25);
        store_at(&dir, "b", &[2; 10], 25);
        assert_eq!(load_at(&dir, "a"), Some(vec![1; 10]));
        store_at(&dir, "c", &[3; 10], 25);
        assert!(load_at(&dir, "c").is_some());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(not(windows))]
    #[test]
    fn a_video_repeats_with_rising_times() {
        let (first, rest) = play(include_bytes!("../tests/fixtures/canvas_tiny.mp4").to_vec()).unwrap();
        assert_eq!(first.data.len(), first.width as usize * first.height as usize * 3 / 2);
        let times: Vec<f64> = rest.iter().take(60).map(|f| f.at).collect();
        assert_eq!(times.len(), 60);
        assert!(times.windows(2).all(|w| w[1] > w[0]));
    }
}
