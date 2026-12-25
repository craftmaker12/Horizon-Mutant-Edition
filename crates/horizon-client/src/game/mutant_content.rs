//! The built-in content mod (`mutant-content/`): the Mutant Brute's spawn egg,
//! the tracker, the Hulk Hammer, recipes, names and icons. Written out at startup so it
//! loads like any other content mod, on every platform.
use std::{fs, path::Path, path::PathBuf};

macro_rules! files {
    ($($path:literal),* $(,)?) => {
        [$(($path, include_bytes!(concat!("../../mutant-content/", $path)) as &[u8])),*]
    };
}

/// The mod's folder under `here`, rewriting only files that changed.
pub(super) fn install(here: &Path) -> std::io::Result<PathBuf> {
    let root = here.join(".mutant-content");
    for (path, bytes) in files![
        "assets/mutant/items/hulk_hammer.json",
        "assets/mutant/items/mutant_brute_spawn_egg.json",
        "assets/mutant/items/mutant_tracker.json",
        "assets/mutant/lang/en_us.json",
        "assets/mutant/models/item/hulk_hammer.json",
        "assets/mutant/models/item/mutant_brute_spawn_egg.json",
        "assets/mutant/models/item/mutant_tracker.json",
        "assets/mutant/textures/item/hulk_hammer.png",
        "assets/mutant/textures/item/mutant_brute_spawn_egg.png",
        "assets/mutant/textures/item/mutant_tracker.png",
        "data/mutant/horizon/creative_tab/mutant.json",
        "data/mutant/horizon/item/hulk_hammer.json",
        "data/mutant/horizon/item/mutant_brute_spawn_egg.json",
        "data/mutant/horizon/item/mutant_tracker.json",
        "data/mutant/recipe/mutant_brute_spawn_egg.json",
        "data/mutant/recipe/mutant_tracker.json",
        "horizon-mod.toml",
    ] {
        let file = root.join(path);
        if fs::read(&file).is_ok_and(|old| old == bytes) {
            continue;
        }
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(file, bytes)?;
    }
    Ok(root)
}
