//! Ruined Mutant Labs: small outposts set into freshly generated chunks of
//! the Overworld's plains and forests. One 9 by 9 ruin fits inside its chunk,
//! so building it loads and generates nothing else.

use super::{Dim, Game};
use horizon_client::containers::BlockEntity;
use horizon_client::items::ItemStack;
use horizon_client::mobs::mutant::Kind;
use horizon_core::geometry::Vec3;

/// One lab at most in each square of this many chunks.
const REGION: i32 = 24;
const BIOMES: [&str; 7] = [
    "plains",
    "sunflower_plains",
    "forest",
    "flower_forest",
    "birch_forest",
    "dark_forest",
    "meadow",
];

/// A well mixed number for a place in a world.
fn mix(seed: i64, x: i32, z: i32, salt: u64) -> u64 {
    let mut h = (seed as u64)
        ^ (x as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (z as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ salt;
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Whether the chunk is its region's chosen one.
fn chosen(seed: i64, cx: i32, cz: i32) -> bool {
    let (rx, rz) = (cx.div_euclid(REGION), cz.div_euclid(REGION));
    let h = mix(seed, rx, rz, 0x1AB5);
    let span = REGION as u64 - 4;
    cx.rem_euclid(REGION) as u64 == h % span && cz.rem_euclid(REGION) as u64 == (h >> 20) % span
}

/// The closest chunk a lab may stand in, for a world with none seen yet.
pub(super) fn nearest_site(seed: i64, from: [i32; 3]) -> [i32; 3] {
    let (cx, cz) = (from[0] >> 4, from[2] >> 4);
    let found = (-REGION * 2..=REGION * 2)
        .flat_map(|x| (-REGION * 2..=REGION * 2).map(move |z| (cx + x, cz + z)))
        .filter(|(x, z)| chosen(seed, *x, *z))
        .min_by_key(|(x, z)| (x - cx).pow(2) + (z - cz).pow(2))
        .unwrap_or((cx, cz));
    [found.0 * 16 + 7, from[1], found.1 * 16 + 7]
}

impl Game<'_> {
    /// Called once for each newly generated chunk.
    pub(super) fn maybe_build_mutant_lab(&mut self, cx: i32, cz: i32) {
        if self.remote.is_some()
            || self.dim != Dim::Overworld
            || !chosen(self.level.seed, cx, cz)
            || horizon_client::save::WorldGen::read(&self.world_root).is_some_and(|g| !g.structures)
        {
            return;
        }
        let (x, z) = (cx * 16 + 7, cz * 16 + 7);
        let Some(y) = self.lab_floor(x, z) else {
            return;
        };
        // Level enough ground, in a biome a lab belongs to.
        if [(-4, -4), (4, -4), (-4, 4), (4, 4)].iter().any(|(dx, dz)| {
            self.lab_floor(x + dx, z + dz)
                .is_none_or(|h| h.abs_diff(y) > 3)
        }) {
            return;
        }
        let at = Vec3::new(f64::from(x), f64::from(y), f64::from(z));
        let biome = self.biome_name_at(at).unwrap_or_default();
        if !BIOMES.contains(&biome.strip_prefix("minecraft:").unwrap_or(&biome)) {
            return;
        }
        self.build_mutant_lab([x, y, z]);
        self.record_lab([x, y, z]);
    }

    /// The height a floor would lie at: the first open block over the ground,
    /// looking through leaves, trunks and plants. None on water.
    fn lab_floor(&self, x: i32, z: i32) -> Option<i32> {
        let facts = self.res.facts();
        (40..200).rev().find_map(|y| {
            let block = facts.get(self.world.block(x, y, z));
            let name = &*block.name;
            if matches!(name, "minecraft:water" | "minecraft:lava") {
                return Some(None);
            }
            let tree = name.ends_with("_leaves") || name.ends_with("_log");
            (block.solid_render && !tree).then_some(Some(y + 1))
        })?
    }

    /// The ruin around `centre`, whose y is the first block above ground.
    pub(super) fn build_mutant_lab(&mut self, centre: [i32; 3]) {
        let [x, y, z] = centre;
        let seed = self.level.seed;
        let roll = |dx: i32, dy: i32, dz: i32| mix(seed, x + dx, z + dz, dy as u64 + 77) % 100;
        for dx in -4..=4_i32 {
            for dz in -4..=4_i32 {
                let wall = dx.abs() == 4 || dz.abs() == 4;
                let floor = match roll(dx, -1, dz) {
                    0..45 => "minecraft:cracked_stone_bricks",
                    45..70 => "minecraft:stone_bricks",
                    70..82 => "minecraft:mossy_stone_bricks",
                    82..92 => "minecraft:sculk",
                    _ => "minecraft:obsidian",
                };
                self.lab_block([x + dx, y - 1, z + dz], floor);
                // Footing, so that a slope leaves no gap underneath.
                for dy in 2..=3 {
                    self.lab_block([x + dx, y - dy, z + dz], "minecraft:cobblestone");
                }
                let corner = dx.abs() == 4 && dz.abs() == 4;
                let door = dz == -4 && dx.abs() <= 1;
                // How high this part of the wall still stands.
                let height = if corner {
                    4
                } else if wall && !door {
                    (roll(dx, 0, dz) % 4) as i32
                } else {
                    0
                };
                for dy in 0..5 {
                    let block = if dy >= height {
                        "minecraft:air"
                    } else if corner {
                        "minecraft:obsidian"
                    } else if dy == 1 && (dx + dz).rem_euclid(3) == 0 {
                        "minecraft:iron_bars"
                    } else if roll(dx, dy, dz) < 55 {
                        "minecraft:cracked_stone_bricks"
                    } else {
                        "minecraft:stone_bricks"
                    };
                    self.lab_block([x + dx, y + dy, z + dz], block);
                }
            }
        }
        // A broken containment cell and the bench by it.
        for dx in [-1, 1] {
            for dy in 0..3 {
                self.lab_block([x + dx, y + dy, z + 1], "minecraft:iron_bars");
            }
        }
        self.lab_block([x, y - 1, z + 1], "minecraft:crying_obsidian");
        self.lab_block([x - 3, y, z + 3], "minecraft:brewing_stand");
        self.lab_block([x - 2, y, z + 3], "minecraft:cauldron");
        self.lab_chest([x + 3, y, z + 3], 0);
        if roll(0, 9, 0) < 40 {
            self.lab_chest([x - 3, y, z - 3], 1);
        }
        // One guardian, sometimes two, out by the door.
        let at = |dx: i32| [f64::from(x + dx) + 0.5, f64::from(y), f64::from(z) - 1.5];
        if roll(1, 9, 1) < 50 {
            self.summon_brute(at(0));
        } else {
            self.summon_mutant(Kind::Skeleton, at(0));
        }
        if roll(2, 9, 2) < 25 {
            self.summon_mutant(Kind::Skeleton, at(2));
        }
    }

    fn lab_block(&mut self, pos: [i32; 3], name: &str) {
        if let Err(error) = self.set_state_named(pos, name, &[]) {
            log::warn!("Lab block failed: {error}");
        }
    }

    fn lab_chest(&mut self, pos: [i32; 3], which: u64) {
        self.lab_block(pos, "minecraft:chest");
        let seed = self.level.seed;
        let roll = |salt: u64| mix(seed, pos[0], pos[2], salt + which);
        let mut slots: Vec<Option<ItemStack>> = vec![None; 27];
        let mut put = |slot: u64, item: &str, count: u64, potion: Option<&str>| {
            if self.items().get(item).is_none() {
                return;
            }
            let mut stack = ItemStack::new(item, count as _);
            if let Some(potion) = potion {
                stack.extra = Some(Box::new(horizon_client::item_data::StackData {
                    potion: Some(potion.into()),
                    ..Default::default()
                }));
            }
            // Scatter, without one stack covering another.
            let mut at = (slot % 27) as usize;
            while slots[at].is_some() {
                at = (at + 1) % 27;
            }
            slots[at] = Some(stack);
        };
        put(roll(1), "minecraft:emerald", 4 + roll(2) % 9, None);
        const POTIONS: [&str; 4] = [
            "minecraft:strong_healing",
            "minecraft:strength",
            "minecraft:swiftness",
            "minecraft:fire_resistance",
        ];
        for n in 0..2 {
            let potion = POTIONS[(roll(3 + n) % 4) as usize];
            put(roll(5 + n), "minecraft:potion", 1, Some(potion));
        }
        const NOTES: [&str; 3] = [
            "mutant:lab_note_1",
            "mutant:lab_note_2",
            "mutant:lab_note_3",
        ];
        put(roll(7), NOTES[(roll(8) % 3) as usize], 1, None);
        // The locator that finds the bosses.
        put(roll(9), "mutant:mutant_tracker", 1, None);
        put(roll(10), "minecraft:map", 1, None);
        put(roll(11), "minecraft:iron_ingot", 2 + roll(12) % 5, None);
        if roll(13) % 100 < 35 {
            put(roll(14), "mutant:mutant_bone", 1 + roll(15) % 3, None);
        }
        if roll(16) % 100 < 25 {
            put(roll(17), "mutant:brute_remains", 1 + roll(18) % 2, None);
        }
        let key = (pos[0], pos[1], pos[2]);
        self.world
            .block_entities
            .insert(key, BlockEntity::Chest(slots));
        self.world.modified.insert((pos[0] >> 4, pos[2] >> 4));
    }
}

#[cfg(test)]
mod tests {
    use super::{REGION, chosen};

    #[test]
    fn each_region_has_exactly_one_lab_chunk() {
        for (rx, rz) in [(0, 0), (-3, 5), (7, -2)] {
            let count = (0..REGION)
                .flat_map(|x| (0..REGION).map(move |z| (x, z)))
                .filter(|(x, z)| chosen(42, rx * REGION + x, rz * REGION + z))
                .count();
            assert_eq!(count, 1);
        }
    }
}
