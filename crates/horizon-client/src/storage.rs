//! Where Android keeps game data. With all-files access, worlds, packs and the
//! prepared game files live in `HorizonBackup` on shared storage, which
//! survives an uninstall. Accounts, settings of the launcher, logs and native
//! code stay in the app's private folder. Elsewhere (and without the
//! permission) every path below is the private one.
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

const SHARED: &str = "/storage/emulated/0/HorizonBackup";

/// The shared folder, if this process can write to it. Decided once: the
/// activity restarts itself when the permission is granted.
pub fn shared() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        if !cfg!(target_os = "android") {
            return None;
        }
        let dir = PathBuf::from(SHARED);
        let probe = dir.join(".probe");
        let writable = fs::create_dir_all(&dir)
            .and_then(|()| fs::write(&probe, b"ok"))
            .and_then(|()| fs::remove_file(&probe));
        writable.ok().map(|()| dir)
    })
    .as_deref()
}

/// The root of profile 0: `saves/`, `options.txt`, packs and mods.
pub fn game_root(home: &Path) -> PathBuf {
    shared().unwrap_or(home).to_owned()
}

/// The folder holding one prepared game version per subfolder.
pub fn versions_dir(home: &Path) -> PathBuf {
    match shared() {
        Some(dir) => dir.join("versions"),
        None => home.join(".local/horizon-client"),
    }
}

/// Where overlays made of symlinks go. Shared storage cannot hold links.
pub fn link_cache(beside: &Path) -> PathBuf {
    match shared() {
        Some(_) => crate::logging::private_home().join(".horizon-cache"),
        None => beside.join(".horizon-cache"),
    }
}

/// Moves data an earlier run kept privately into the shared folder. Anything
/// already there wins, and the private copy is then left alone.
pub fn migrate(home: &Path) -> io::Result<()> {
    let Some(shared) = shared() else {
        return Ok(());
    };
    for name in [
        "saves",
        "profiles",
        "resourcepacks",
        "shaderpacks",
        "horizon-mods",
        "screenshots",
        "controlmap",
        "controls",
        "mods",
        "options.txt",
        "horizon-graphics.txt",
        "horizon-touch.json",
        "horizon-keypad.json",
        "horizon-player.txt",
        "horizon-mods.txt",
    ] {
        move_across(&home.join(name), &shared.join(name))?;
    }
    let versions = home.join(".local/horizon-client");
    let version = horizon_core::VANILLA_VERSION;
    move_across(&versions.join(version), &versions_dir(home).join(version))
}

/// A move between filesystems: the target appears only once it is complete.
fn move_across(from: &Path, to: &Path) -> io::Result<()> {
    if !from.exists() || to.exists() {
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut partial = to.as_os_str().to_owned();
    partial.push(".partial");
    let partial = PathBuf::from(partial);
    if partial.is_dir() {
        fs::remove_dir_all(&partial)?;
    }
    copy(from, &partial)?;
    fs::rename(&partial, to)?;
    if from.is_dir() {
        fs::remove_dir_all(from)
    } else {
        fs::remove_file(from)
    }
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let kind = fs::symlink_metadata(from)?.file_type();
    if kind.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else if kind.is_file() {
        fs::copy(from, to)?;
    }
    Ok(())
}
