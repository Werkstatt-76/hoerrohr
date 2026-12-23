//! `hoerrohr install` and `uninstall`: the server side, for the current user only.

use std::path::{Path, PathBuf};
use std::{env, fs, io, os::unix::fs::symlink};

fn bin() -> Result<PathBuf, String> {
    let home = env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(Path::new(&home).join(".local/bin"))
}

fn remove(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
        _ => Ok(()),
    }
}

/// Our own stand-in is a link; anything else named arecord belongs to somebody else.
fn is_foreign(arecord: &Path) -> bool {
    fs::symlink_metadata(arecord).is_ok_and(|m| !m.is_symlink())
}

pub fn install() -> Result<(), String> {
    let bin = bin()?;
    let (program, arecord) = (bin.join("hoerrohr"), bin.join("arecord"));
    if is_foreign(&arecord) {
        return Err(format!("{} is not ours; move it away first", arecord.display()));
    }
    let me = env::current_exe().and_then(fs::canonicalize).map_err(|e| format!("cannot find myself: {e}"))?;
    fs::create_dir_all(&bin).map_err(|e| format!("{}: {e}", bin.display()))?;
    if fs::canonicalize(&program).ok().as_ref() != Some(&me) {
        // Copy, then rename: a sink that is still running keeps its old file.
        let fresh = bin.join(".hoerrohr.new");
        fs::copy(&me, &fresh)
            .and_then(|_| fs::rename(&fresh, &program))
            .map_err(|e| format!("{}: {e}", program.display()))?;
    }
    remove(&arecord)?;
    symlink("hoerrohr", &arecord).map_err(|e| format!("{}: {e}", arecord.display()))?;
    remove(&bin.join("hoerrohr-sink"))?; // from version 0.1
    println!("Installed: {} and {}", program.display(), arecord.display());

    let found = env::var_os("PATH")
        .and_then(|path| env::split_paths(&path).map(|dir| dir.join("arecord")).find(|file| file.exists()));
    if found.as_ref() != Some(&arecord) {
        println!("One more step: put {} first in your PATH, then restart claude.", bin.display());
    }
    Ok(())
}

pub fn uninstall() -> Result<(), String> {
    let bin = bin()?;
    if !is_foreign(&bin.join("arecord")) {
        remove(&bin.join("arecord"))?;
    }
    remove(&bin.join("hoerrohr"))?;
    println!("Removed hoerrohr and its arecord from {}", bin.display());
    Ok(())
}
