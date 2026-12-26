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
        "assets/mutant/items/mutant_skeleton_spawn_egg.json",
        "assets/mutant/models/item/mutant_skeleton_spawn_egg.json",
        "assets/mutant/textures/item/mutant_skeleton_spawn_egg.png",
        "data/mutant/horizon/item/mutant_skeleton_spawn_egg.json",
        "assets/mutant/items/mutant_creeper_spawn_egg.json",
        "assets/mutant/models/item/mutant_creeper_spawn_egg.json",
        "assets/mutant/textures/item/mutant_creeper_spawn_egg.png",
        "data/mutant/horizon/item/mutant_creeper_spawn_egg.json",
        "assets/mutant/items/mutant_enderman_spawn_egg.json",
        "assets/mutant/models/item/mutant_enderman_spawn_egg.json",
        "assets/mutant/textures/item/mutant_enderman_spawn_egg.png",
        "data/mutant/horizon/item/mutant_enderman_spawn_egg.json",
        "assets/mutant/items/creeper_minion_egg.json",
        "assets/mutant/models/item/creeper_minion_egg.json",
        "assets/mutant/textures/item/creeper_minion_egg.png",
        "data/mutant/horizon/item/creeper_minion_egg.json",
        "assets/mutant/items/creeper_shard.json",
        "assets/mutant/models/item/creeper_shard.json",
        "assets/mutant/textures/item/creeper_shard.png",
        "data/mutant/horizon/item/creeper_shard.json",
        "assets/mutant/items/ribcage_bow.json",
        "assets/mutant/models/item/ribcage_bow.json",
        "assets/mutant/textures/item/ribcage_bow.png",
        "data/mutant/horizon/item/ribcage_bow.json",
        "assets/mutant/items/endersoul_hand.json",
        "assets/mutant/models/item/endersoul_hand.json",
        "assets/mutant/textures/item/endersoul_hand.png",
        "data/mutant/horizon/item/endersoul_hand.json",
        "assets/mutant/items/mutant_skull.json",
        "assets/mutant/models/item/mutant_skull.json",
        "assets/mutant/textures/item/mutant_skull.png",
        "data/mutant/horizon/item/mutant_skull.json",
        "assets/mutant/items/mutant_ribcage.json",
        "assets/mutant/models/item/mutant_ribcage.json",
        "assets/mutant/textures/item/mutant_ribcage.png",
        "data/mutant/horizon/item/mutant_ribcage.json",
        "assets/mutant/items/mutant_greaves.json",
        "assets/mutant/models/item/mutant_greaves.json",
        "assets/mutant/textures/item/mutant_greaves.png",
        "data/mutant/horizon/item/mutant_greaves.json",
        "assets/mutant/items/mutant_boots.json",
        "assets/mutant/models/item/mutant_boots.json",
        "assets/mutant/textures/item/mutant_boots.png",
        "data/mutant/horizon/item/mutant_boots.json",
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
        "data/mutant/recipe/mutant_skeleton_spawn_egg.json",
        "data/mutant/recipe/mutant_creeper_spawn_egg.json",
        "data/mutant/recipe/mutant_enderman_spawn_egg.json",
        "data/mutant/recipe/mutant_tracker.json",
        "assets/mutant/items/mutant_warden_spawn_egg.json",
        "assets/mutant/models/item/mutant_warden_spawn_egg.json",
        "assets/mutant/textures/item/mutant_warden_spawn_egg.png",
        "data/mutant/horizon/item/mutant_warden_spawn_egg.json",
        "assets/mutant/items/mutant_wither_spawn_egg.json",
        "assets/mutant/models/item/mutant_wither_spawn_egg.json",
        "assets/mutant/textures/item/mutant_wither_spawn_egg.png",
        "data/mutant/horizon/item/mutant_wither_spawn_egg.json",
        "assets/mutant/items/spider_pig_spawn_egg.json",
        "assets/mutant/models/item/spider_pig_spawn_egg.json",
        "assets/mutant/textures/item/spider_pig_spawn_egg.png",
        "data/mutant/horizon/item/spider_pig_spawn_egg.json",
        "assets/mutant/items/echo_core.json",
        "assets/mutant/models/item/echo_core.json",
        "assets/mutant/textures/item/echo_core.png",
        "data/mutant/horizon/item/echo_core.json",
        "assets/mutant/items/necrotic_core.json",
        "assets/mutant/models/item/necrotic_core.json",
        "assets/mutant/textures/item/necrotic_core.png",
        "data/mutant/horizon/item/necrotic_core.json",
        "assets/mutant/items/mutant_nether_star.json",
        "assets/mutant/models/item/mutant_nether_star.json",
        "assets/mutant/textures/item/mutant_nether_star.png",
        "data/mutant/horizon/item/mutant_nether_star.json",
        "data/mutant/recipe/mutant_wither_spawn_egg.json",
        "data/mutant/recipe/spider_pig_spawn_egg.json",
        "assets/mutant/textures/item/mat_skin.png",
        "assets/mutant/textures/item/mat_bone.png",
        "assets/mutant/textures/item/mat_cloth.png",
        "assets/mutant/textures/item/mat_plate.png",
        "assets/mutant/textures/item/mat_scale.png",
        "assets/mutant/textures/item/mat_void.png",
        "assets/mutant/textures/item/mat_glow.png",
        "assets/mutant/items/ancient_scepter.json",
        "assets/mutant/models/item/ancient_scepter.json",
        "assets/mutant/models/item/ancient_scepter_3d.json",
        "assets/mutant/textures/item/ancient_scepter.png",
        "assets/mutant/textures/item/ancient_scepter_3d.png",
        "data/mutant/horizon/item/ancient_scepter.json",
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
