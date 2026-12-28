//! Opt-in ETS2 development loader. File I/O and DLL lifetime changes stay off the frame thread.
#[path = "../hot/abi.rs"]
mod abi;
use crate::{log, logic};
use libloading::Library;
use std::path::Path;
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::Duration;
use westplay_shared::Telemetry;

type Process = extern "C" fn(&mut abi::Frame) -> bool;
struct Core {
    _library: Library,
    process: Process,
    failed: bool,
}

impl Core {
    fn load(path: &Path) -> Result<Self, String> {
        // SAFETY: only developer-built modules from the fixed local workspace are trusted.
        // Both symbols follow hot/core.rs; the owner keeps code mapped through every call.
        unsafe {
            let library = Library::new(path).map_err(|e| e.to_string())?;
            let version = library.get::<extern "C" fn() -> u64>(b"reuzplay_abi").map_err(|e| e.to_string())?;
            if version() != abi::abi() {
                return Err("ABI changed; restart ETS2 with a rebuilt loader".into());
            }
            let process = *library.get::<Process>(b"reuzplay_frame").map_err(|e| e.to_string())?;
            let mut probe =
                abi::Frame { data: Telemetry::default(), head: [0.; 3], cabin: [0.; 3], camera: [0.; 3], known: false };
            if !process(&mut probe) {
                return Err("frame self-test failed".into());
            }
            Ok(Self { _library: library, process, failed: false })
        }
    }
}

static ACTIVE: Mutex<Option<Core>> = Mutex::new(None);
static WORKER: Mutex<Option<(mpsc::Sender<()>, thread::JoinHandle<()>)>> = Mutex::new(None);

pub fn publish(data: Telemetry, head: [f32; 3], cabin: [f32; 3], camera: Option<[f32; 3]>) -> Telemetry {
    // Keep the lock across the callback so the worker cannot unload executing code.
    if let Some(core) = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).as_mut()
        && !core.failed
    {
        let mut frame = abi::Frame { data, head, cabin, camera: camera.unwrap_or_default(), known: camera.is_some() };
        if (core.process)(&mut frame) {
            return frame.data;
        }
        core.failed = true;
        log!("hot: frame failed, reverting to built-in logic");
    }
    logic::publish(data, head, cabin, camera)
}

fn activate(dir: &Path, id: &str) -> Result<(), String> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid build ID".into());
    }
    let next = Core::load(&dir.join(format!("core-{id}.dll")))?;
    let old = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).replace(next);
    drop(old);
    Ok(())
}

pub fn start() {
    watch(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/hot/live"));
}

fn watch(dir: std::path::PathBuf) {
    let mut slot = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_some() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let result = thread::Builder::new().name("reuzplay-hot".into()).spawn(move || {
        let mut last = String::new();
        loop {
            if let Ok(id) = std::fs::read_to_string(dir.join("current"))
                && id != last
            {
                match activate(&dir, id.trim()) {
                    Ok(()) => log!("hot: activated {}", id.trim()),
                    Err(e) => log!("hot: rejected {}: {e}", id.trim()),
                }
                last = id;
            }
            if !matches!(rx.recv_timeout(Duration::from_millis(400)), Err(mpsc::RecvTimeoutError::Timeout)) {
                break;
            }
        }
        let old = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop(old);
    });
    match result {
        Ok(handle) => *slot = Some((tx, handle)),
        Err(e) => log!("hot: worker failed: {e}"),
    }
}

pub fn stop() {
    if let Some((tx, handle)) = WORKER.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = tx.send(());
        let _ = handle.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires cargo build --profile hot -p westplay-plugin --example reuzplay_core"]
    fn swap_live_dll() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/hot");
        let dir = root.join(format!("test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut previous = None;
        for i in 1..=2 {
            let id = format!("{i:032x}");
            let path = dir.join(format!("core-{id}.dll"));
            std::fs::copy(root.join("examples/reuzplay_core.dll"), &path).unwrap();
            activate(&dir, &id).unwrap();
            if let Some(old) = previous {
                std::fs::remove_file(old).unwrap();
            }
            previous = Some(path);
            let bad = "0".repeat(32);
            std::fs::write(dir.join(format!("core-{bad}.dll")), b"broken").unwrap();
            assert!(activate(&dir, &bad).is_err());
            assert!(ACTIVE.lock().unwrap().is_some());
            let frame = publish(Telemetry::default(), [1., 2., 3.], [4., 5., 6.], Some([7., 8., 9.]));
            assert_eq!((frame.head_x, frame.cabin_y, frame.camera_z), (1., 5., 9.));
        }
        drop(ACTIVE.lock().unwrap().take());
        let current = dir.join("current");
        watch(dir.clone());
        std::fs::write(&current, format!("{:032x}", 2)).unwrap();
        for _ in 0..100 {
            if ACTIVE.lock().unwrap().is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(30));
        }
        let loaded = ACTIVE.lock().unwrap().is_some();
        stop();
        assert!(loaded);
        assert!(ACTIVE.lock().unwrap().is_none());
        std::fs::remove_file(current).unwrap();
        std::fs::remove_file(previous.unwrap()).unwrap();
        std::fs::remove_file(dir.join(format!("core-{}.dll", "0".repeat(32)))).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
