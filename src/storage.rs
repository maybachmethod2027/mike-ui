use serde::de::DeserializeOwned;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

const LOG_LIMIT: u64 = 2 << 20;

static SEALED: AtomicBool = AtomicBool::new(false);
static PENDING: Mutex<Vec<(PathBuf, Vec<u8>)>> = Mutex::new(Vec::new());
static WRITING: Mutex<()> = Mutex::new(());
static WRITER: OnceLock<Sender<()>> = OnceLock::new();

pub fn seal() {
    SEALED.store(true, Ordering::Relaxed);
}

pub fn sealed() -> bool {
    SEALED.load(Ordering::Relaxed)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    if sealed() {
        return None;
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    read_json(path).unwrap_or_default()
}

pub fn write_json_soon<T: Serialize>(path: &Path, value: &T) {
    if sealed() {
        return;
    }
    let Ok(bytes) = serde_json::to_vec_pretty(value) else { return };
    {
        let mut pending = PENDING.lock().unwrap();
        pending.retain(|(queued, _)| queued != path);
        pending.push((path.to_path_buf(), bytes));
    }
    let writer = WRITER.get_or_init(|| {
        let (wake, signal) = channel::<()>();
        let _ = std::thread::Builder::new().name("writer".into()).spawn(move || {
            while signal.recv().is_ok() {
                flush();
            }
        });
        wake
    });
    let _ = writer.send(());
}

pub fn flush() {
    let _writing = WRITING.lock().unwrap();
    let jobs = std::mem::take(&mut *PENDING.lock().unwrap());
    for (path, bytes) in jobs {
        let _ = write_atomically(&path, &bytes);
    }
}

pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, path)
}

pub fn unix_seconds() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

pub fn log(folder: &Path, line: &str) {
    use std::io::Write;
    if sealed() {
        return;
    }
    let path = folder.join("log.txt");
    if std::fs::metadata(&path).is_ok_and(|file| file.len() > LOG_LIMIT) {
        let _ = std::fs::remove_file(&path);
    }
    let _ = std::fs::create_dir_all(folder);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{} {line}", unix_seconds());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queued_write_lands_after_flush() {
        let path = std::env::temp_dir().join("mike-ui-storage-test").join("value.json");
        let _ = std::fs::remove_file(&path);
        write_json_soon(&path, &vec![1, 2, 3]);
        flush();
        assert_eq!(read_json::<Vec<i32>>(&path), Some(vec![1, 2, 3]));
        let _ = std::fs::remove_file(&path);
    }
}
