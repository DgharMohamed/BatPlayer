//! Small shared helper for writing app-state documents safely.

use std::fs;
use std::path::Path;

/// Writes `body` to `temp`, then atomically swaps it over `target`.
/// `fs::rename` replaces existing files on Windows (via
/// `MOVEFILE_REPLACE_EXISTING`) as well as POSIX, so we avoid deleting
/// `target` first — eliminating the crash/lock window where data could be
/// lost. Failures are logged with `label` and swallowed on purpose: a save
/// that cannot land must never take the player down.
pub fn write_and_swap(label: &str, temp: &Path, target: &Path, body: String) {
    if let Err(err) = fs::write(temp, body) {
        eprintln!("failed to save {label}: {err}");
        return;
    }
    if let Err(err) = fs::rename(temp, target) {
        eprintln!("failed to save {label}: {err}");
    }
}
