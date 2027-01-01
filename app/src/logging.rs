//! A small log file in the local data folder: this start's, and the one before it
//! (`cargoframe.log.old`), so a problem when quitting can still be read after the next start (#183).

use cargoframe_config::Dirs;
use std::fs::{self, OpenOptions};
use std::path::Path;
use std::sync::Mutex;
use tracing_subscriber::EnvFilter;

pub fn init(dirs: &Dirs, may_trim: bool) {
    let filter =
        EnvFilter::try_from_env("CARGOFRAME_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let to_stderr = cfg!(debug_assertions) || std::env::var_os("CARGOFRAME_LOG_STDERR").is_some();

    let file = open_log(&dirs.logs().join("cargoframe.log"), may_trim);
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false);
    match (file, to_stderr) {
        (Some(f), false) => builder.with_writer(Mutex::new(f)).init(),
        _ => builder.with_writer(std::io::stderr).init(),
    }

    // A panic is written with its thread and where it came from: the log is what a bug report
    // attaches (debug mode), and a crash on someone's PC is read from it.
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let backtrace = std::backtrace::Backtrace::force_capture();
        tracing::error!(
            thread = thread.name().unwrap_or("unnamed"),
            "panic: {info}\n{backtrace}"
        );
    }));
}

/// The log of this start. `new_start`: CargoFrame itself is starting (not a second copy that only
/// passes a command on), so the last start's log becomes the one before, and older ones go.
fn open_log(path: &Path, new_start: bool) -> Option<fs::File> {
    fs::create_dir_all(path.parent()?).ok()?;
    if new_start && fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false) {
        // replaces the older one in one step on every system
        let _ = fs::rename(path, path.with_extension("log.old"));
    }
    OpenOptions::new().create(true).append(true).open(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_start_keeps_its_log_and_the_one_before() {
        let dir = tempdir();
        let log = dir.join("cargoframe.log");
        let old = dir.join("cargoframe.log.old");
        fs::write(&log, "last year").unwrap();
        fs::write(&old, "the year before").unwrap();
        open_log(&log, true).unwrap();
        assert_eq!(fs::read_to_string(&old).unwrap(), "last year");
        assert_eq!(fs::metadata(&log).unwrap().len(), 0);
        // a second copy passing a command on adds to this start's log, moves nothing
        fs::write(&log, "this start").unwrap();
        open_log(&log, false).unwrap();
        assert_eq!(fs::read_to_string(&log).unwrap(), "this start");
        assert_eq!(fs::read_to_string(&old).unwrap(), "last year");
    }

    fn tempdir() -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "cf-log-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }
}
