//! Endgame: the Mutant Guide and Bestiary, the tracker's modes, village Bounty
//! Boards, the Blood Moon and boss trophies. The world's side runs where the
//! mobs do; the window reads what it shows from `SHARED`.

use super::{Dim, Game, Screen};
use horizon_client::environment::Sky;
use horizon_client::hud::{HudBatch, rgba};
use horizon_client::items::ItemStack;
use horizon_client::mobs::mutant::{self, Kind};
use horizon_client::mobs::{Mob, brute};
use horizon_client::particles::{ParticleOptions, ParticleType};
use horizon_client::text::Text;
use horizon_core::geometry::Vec3;
use horizon_core::random::RandomSource;
use horizon_world::nbt::Tag;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};

const STATE_FILE: &str = "horizon_endgame.json";
pub(super) const TOTEM: &str = "mutant:cursed_totem";
const BLOOD_TICKS: i64 = 8000;
const WAVE_TICKS: i64 = 600;
/// No wave adds to this many hostile mobs around a player.
const MOB_CAP: usize = 12;

static BLOOD: AtomicBool = AtomicBool::new(false);
static BESTIARY: AtomicU16 = AtomicU16::new(0);
static GUIDE: Mutex<Guide> = Mutex::new(Guide {
    open: false,
    bestiary: false,
    page: 0,
});

#[derive(Clone, Copy)]
struct Guide {
    open: bool,
    bestiary: bool,
    page: usize,
}

fn guide() -> Guide {
    *GUIDE.lock().unwrap_or_else(|e| e.into_inner())
}

fn set_guide(g: Guide) {
    *GUIDE.lock().unwrap_or_else(|e| e.into_inner()) = g;
}

/// What the world remembers, beside its `level.dat`.
#[derive(Default)]
pub(super) struct State {
    root: PathBuf,
    bestiary: u16,
    tokens: u32,
    /// The contract on offer: 0 brute, 1 lab, 2 Blood Moon.
    contract: u8,
    done: bool,
    /// 0 off, else the colour of the glow trail.
    trail: u8,
    blood_until: i64,
    rolled_night: i64,
    waves: u32,
    boards: Vec<[i32; 3]>,
    labs: Vec<[i32; 3]>,
    /// The tracker's mode (0 lab, 1 village, 2 boss) and fixed target.
    mode: u8,
    target: Option<[i32; 3]>,
}

struct Entry {
    name: &'static str,
    hp: u32,
    lore: &'static str,
    weak: &'static str,
    drops: &'static str,
    head: &'static str,
}

const fn entry(
    name: &'static str,
    hp: u32,
    lore: &'static str,
    weak: &'static str,
    drops: &'static str,
    head: &'static str,
) -> Entry {
    Entry {
        name,
        hp,
        lore,
        weak,
        drops,
        head,
    }
}

const BOOK: [Entry; 8] = [
    entry(
        "Mutant Brute",
        150,
        "The first failed test subject.",
        "Arrows and kiting",
        "Brute Remains, Hulk Hammer",
        "minecraft:zombie_head",
    ),
    entry(
        "Mutant Skeleton",
        120,
        "Bones grown past all reason.",
        "Close combat",
        "Ribcage Bow, bone armour",
        "minecraft:skeleton_skull",
    ),
    entry(
        "Mutant Creeper",
        140,
        "A walking unstable core.",
        "Ranged attacks",
        "Creeper Shard, Minion Egg",
        "minecraft:creeper_head",
    ),
    entry(
        "Mutant Enderman",
        160,
        "It tore its own way between worlds.",
        "Keep moving",
        "Endersoul Hand",
        "minecraft:dragon_head",
    ),
    entry(
        "Mutant Warden",
        420,
        "What the Ancient City remembers.",
        "Sneak, strike from range",
        "Echo Core, Sculk Hearts",
        "minecraft:piglin_head",
    ),
    entry(
        "Mutant Wither",
        320,
        "Decay given a will.",
        "Smite weapons",
        "Nether Star, Necrotic Core",
        "minecraft:wither_skeleton_skull",
    ),
    entry(
        "Wildfire",
        200,
        "The fortress furnace, awake.",
        "Fire Resistance, shields",
        "Wildfire Crown, Blazing Core",
        "minecraft:player_head",
    ),
    entry(
        "ViraBot.exe",
        12,
        "A friendly virus spider from the ViraBand.",
        "Expires after 25 seconds",
        "Nothing",
        "minecraft:creeper_head",
    ),
];

fn book_index(m: &Mob) -> Option<usize> {
    if brute::is_brute(m) {
        return Some(0);
    }
    match mutant::kind_of(m)? {
        Kind::Skeleton => Some(1),
        Kind::Creeper => Some(2),
        Kind::Enderman => Some(3),
        Kind::Warden => Some(4),
        Kind::Wither => Some(5),
        Kind::Wildfire => Some(6),
        _ => None,
    }
}

macro_rules! recipes {
    ($(($id:literal, $name:literal, $stats:literal)),* $(,)?) => {
        [$(($name, $stats, include_str!(concat!("../../mutant-content/data/mutant/recipe/", $id, ".json")))),*]
    };
}

const RECIPES: [(&str, &str, &str); 21] = recipes![
    ("viraband", "ViraBand", "Vira-Blade, wave, dash, bots"),
    ("emerald_helmet", "Emerald Helmet", "Emerald armour"),
    ("emerald_chestplate", "Emerald Chestplate", "Emerald armour"),
    ("emerald_leggings", "Emerald Leggings", "Emerald armour"),
    ("emerald_boots", "Emerald Boots", "Emerald armour"),
    ("emerald_sword", "Emerald Sword", "Emerald weapon"),
    ("emerald_pickaxe", "Emerald Pickaxe", "Emerald tool"),
    ("emerald_axe", "Emerald Axe", "Emerald tool"),
    ("emerald_shovel", "Emerald Shovel", "Emerald tool"),
    (
        "hulk_hammer",
        "Mutant Brute Hammer",
        "Use: 8 dmg slam, 6 blocks"
    ),
    ("ribcage_bow", "Ribcage Bow", "Fast 3-arrow volley"),
    (
        "sculk_titan_helmet",
        "Sculk Titan Helmet",
        "Set: -20% damage per piece"
    ),
    (
        "sculk_titan_chestplate",
        "Sculk Titan Chestplate",
        "Set: -20% damage per piece"
    ),
    (
        "sculk_titan_leggings",
        "Sculk Titan Leggings",
        "Set: -20% damage per piece"
    ),
    (
        "sculk_titan_boots",
        "Sculk Titan Boots",
        "Set: -20% damage per piece"
    ),
    ("brute_serum", "Brute Serum", "Brute morph for 60s"),
    ("void_core_relic", "Void Core Relic", "Void powers"),
    ("dragon_sovereign_wings", "Dragon Sovereign Wings", "Flight"),
    (
        "mutant_tracker",
        "Tracker Compass",
        "Sneak+Use: change mode"
    ),
    ("cursed_totem", "Cursed Totem", "Use: summon a Blood Moon"),
    ("mutant_tnt_launcher", "Mutant TNT Launcher", "TNT shot, 2.5s recharge"),
];

/// The wither serum's page, kept apart so the list above stays in item order.
const WITHER: (&str, &str, &str) = (
    "Wither Serum",
    "Wither morph, flight for 60s",
    include_str!("../../mutant-content/data/mutant/recipe/wither_serum.json"),
);

/// The recipe's cells, row by row in a 3 by 3 grid.
fn cells(json: &str) -> [Option<String>; 9] {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let mut out: [Option<String>; 9] = Default::default();
    if let Some(rows) = v["pattern"].as_array() {
        for (y, row) in rows.iter().enumerate().take(3) {
            for (x, c) in row.as_str().unwrap_or("").chars().enumerate().take(3) {
                let key = &v["key"][c.to_string()];
                // A choice of items shows its first.
                out[y * 3 + x] = key.as_str().or_else(|| key[0].as_str()).map(str::to_owned);
            }
        }
    } else if let Some(list) = v["ingredients"].as_array() {
        for (slot, item) in out.iter_mut().zip(list) {
            *slot = item.as_str().map(str::to_owned);
        }
    }
    out
}

const PANEL: (f32, f32) = (176.0, 166.0);

fn panel_origin(batch: &HudBatch) -> (f32, f32) {
    batch.centered_origin(PANEL.0, PANEL.1)
}

/// The open button, along the top edge of the screen.
fn button(batch: &HudBatch) -> [f32; 4] {
    [(batch.width - 76.0) / 2.0, 2.0, 76.0, 18.0]
}

/// Guide buttons inside the panel: Recipes, Bestiary, close, previous, next.
const BUTTONS: [(&str, [f32; 4]); 5] = [
    ("Recipes", [4.0, 4.0, 70.0, 18.0]),
    ("Bestiary", [78.0, 4.0, 70.0, 18.0]),
    ("X", [154.0, 4.0, 18.0, 18.0]),
    ("< Prev", [4.0, 144.0, 60.0, 18.0]),
    ("Next >", [112.0, 144.0, 60.0, 18.0]),
];

impl Game<'_> {
    pub(super) fn draw_guide(&mut self, batch: &mut HudBatch) {
        let g = guide();
        let atlas = &self.gui.atlas;
        let label = |batch: &mut HudBatch, [x, y, w, h]: [f32; 4], text: &str| {
            batch.fill(atlas, x, y, w, h, rgba(90, 40, 40, 255));
            let tw = HudBatch::text_width(atlas, text);
            batch.text(
                atlas,
                text,
                x + (w - tw) / 2.0,
                y + 5.0,
                rgba(255, 255, 255, 255),
                true,
            );
        };
        if !g.open {
            label(batch, button(batch), "Mutant Guide");
            return;
        }
        let (ox, oy) = panel_origin(batch);
        batch.fill(
            atlas,
            0.0,
            0.0,
            batch.width,
            batch.height,
            rgba(0, 0, 0, 200),
        );
        batch.fill(atlas, ox, oy, PANEL.0, PANEL.1, rgba(32, 28, 36, 255));
        for (text, [x, y, w, h]) in BUTTONS {
            label(batch, [ox + x, oy + y, w, h], text);
        }
        let line = |batch: &mut HudBatch, text: &str, y: f32, color: u32| {
            batch.text(atlas, text, ox + 6.0, oy + y, color, true);
        };
        let white = rgba(255, 255, 255, 255);
        let grey = rgba(170, 170, 170, 255);
        if g.bestiary {
            let e = &BOOK[g.page % BOOK.len()];
            if BESTIARY.load(Ordering::Relaxed) & (1 << (g.page % BOOK.len())) == 0 {
                line(batch, "???", 30.0, white);
                line(batch, "Defeat this boss to unlock.", 46.0, grey);
                return;
            }
            line(batch, e.name, 30.0, white);
            line(
                batch,
                &format!("HP: {}", e.hp),
                46.0,
                rgba(255, 90, 90, 255),
            );
            line(batch, e.lore, 62.0, grey);
            line(batch, "Weakness:", 80.0, white);
            line(batch, e.weak, 92.0, grey);
            line(batch, "Drops:", 108.0, white);
            line(batch, e.drops, 120.0, grey);
            return;
        }
        let page = g.page % (RECIPES.len() + 1);
        let &(name, stats, json) = RECIPES.get(page).unwrap_or(&WITHER);
        line(batch, name, 28.0, white);
        line(batch, stats, 40.0, grey);
        let result: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
        let mut icons = Vec::new();
        for (i, item) in cells(json).into_iter().enumerate() {
            let x = ox + 24.0 + (i % 3) as f32 * 20.0;
            let y = oy + 70.0 + (i / 3) as f32 * 20.0;
            batch.fill(atlas, x, y, 18.0, 18.0, rgba(140, 140, 140, 255));
            if let Some(item) = item {
                icons.push((item, x + 1.0, y + 1.0));
            }
        }
        line(batch, "=>", 94.0, grey);
        batch.fill(
            atlas,
            ox + 126.0,
            oy + 90.0,
            18.0,
            18.0,
            rgba(140, 140, 140, 255),
        );
        if let Some(id) = result["result"]["id"].as_str() {
            icons.push((id.to_owned(), ox + 127.0, oy + 91.0));
        }
        // Ingredient names under the grid, for icons that look alike.
        let mut names: Vec<String> = cells(json)
            .into_iter()
            .flatten()
            .map(|i| i.rsplit(':').next().unwrap_or("").replace('_', " "))
            .collect();
        names.sort();
        names.dedup();
        let names = names.join(", ");
        let split = names.len().min(28);
        let split = names[..split]
            .rfind(' ')
            .filter(|_| names.len() > 28)
            .unwrap_or(split);
        line(batch, &names[..split], 128.0, grey);
        line(batch, names[split..].trim(), 136.0, grey);
        for (item, x, y) in icons {
            if self.items().get(&item).is_some() {
                self.draw_item_model(batch, &ItemStack::new(item.as_str(), 1), x, y);
            }
        }
    }

    /// A click or tap on the inventory screen. True if the guide took it.
    pub(super) fn guide_press(&mut self) -> bool {
        if self.screen != Screen::Inventory {
            return false;
        }
        let Some(size) = self
            .renderer
            .as_ref()
            .map(|r| [r.config.width, r.config.height])
        else {
            return false;
        };
        let batch = HudBatch::new(size);
        let (cx, cy) = self.cursor;
        let inside = |[x, y, w, h]: [f32; 4]| cx >= x && cx < x + w && cy >= y && cy < y + h;
        let mut g = guide();
        if !g.open {
            if !inside(button(&batch)) {
                return false;
            }
            g.open = true;
        } else {
            let (ox, oy) = panel_origin(&batch);
            let hit = BUTTONS
                .iter()
                .position(|(_, [x, y, w, h])| inside([ox + x, oy + y, *w, *h]));
            let pages = if g.bestiary {
                BOOK.len()
            } else {
                RECIPES.len() + 1
            };
            match hit {
                Some(0) => (g.bestiary, g.page) = (false, 0),
                Some(1) => (g.bestiary, g.page) = (true, 0),
                Some(2) => g.open = false,
                Some(3) => g.page = (g.page + pages - 1) % pages,
                Some(4) => g.page = (g.page + 1) % pages,
                _ => {}
            }
        }
        set_guide(g);
        self.audio.play_button_click();
        true
    }

    fn load_endgame(&mut self) {
        if self.endgame.root == self.world_root {
            return;
        }
        let j: serde_json::Value = std::fs::read(self.world_root.join(STATE_FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let num = |k: &str| j[k].as_i64().unwrap_or(0);
        let spots = |k: &str| serde_json::from_value(j[k].clone()).unwrap_or_default();
        self.endgame = State {
            root: self.world_root.clone(),
            bestiary: num("bestiary") as u16,
            tokens: num("tokens") as u32,
            contract: num("contract") as u8,
            done: num("done") != 0,
            trail: num("trail") as u8,
            blood_until: num("blood_until"),
            rolled_night: num("rolled_night"),
            waves: 0,
            boards: spots("boards"),
            labs: spots("labs"),
            mode: 0,
            target: None,
        };
        BESTIARY.store(self.endgame.bestiary, Ordering::Relaxed);
        BLOOD.store(
            self.endgame.blood_until > self.world.game_time,
            Ordering::Relaxed,
        );
    }

    fn save_endgame(&self) {
        let s = &self.endgame;
        let j = serde_json::json!({
            "bestiary": s.bestiary, "tokens": s.tokens, "contract": s.contract,
            "done": u8::from(s.done), "trail": s.trail, "blood_until": s.blood_until,
            "rolled_night": s.rolled_night, "boards": s.boards, "labs": s.labs,
        });
        if let Err(e) = std::fs::write(self.world_root.join(STATE_FILE), j.to_string()) {
            log::warn!("Endgame progress was not saved: {e}");
        }
    }

    /// Runs `f` for the player in place and every guest.
    fn each_player(&mut self, mut f: impl FnMut(&mut Self)) {
        f(self);
        self.each_guest_hit(f);
    }

    fn tell(&mut self, line: String) {
        let line = Text::literal(line);
        match self.lan_acting_uuid {
            Some(uuid) => {
                self.native_action_bar(uuid, line);
            }
            None => self.titles.set_overlay(line, false),
        }
    }

    fn tell_all(&mut self, line: &str) {
        let line = Text::literal(line);
        if self.lan.is_some() {
            self.native_broadcast(line);
        } else {
            self.system_message(line);
        }
    }

    pub(super) fn tick_endgame(&mut self) {
        if self.remote.is_some() {
            return;
        }
        self.load_endgame();
        self.tick_viraband();
        self.tick_tnt_launcher();
        let now = self.world.game_time;
        if now % 10 == 0 {
            self.each_player(Self::tick_tracker);
        }
        if now % 4 == 0 && self.endgame.trail != 0 {
            self.each_player(Self::tick_trail);
        }
        if now % 100 == 31 && self.dim == Dim::Overworld {
            self.tick_boards_and_labs();
        }
        if now % 20 == 3 {
            self.tick_blood_moon();
        }
    }

    fn start_blood_moon(&mut self, ticks: i64) {
        self.endgame.blood_until = self.world.game_time + ticks;
        self.endgame.waves = 0;
        BLOOD.store(true, Ordering::Relaxed);
        self.save_endgame();
        self.tell_all("The Blood Moon rises! Double XP and loot.");
    }

    fn tick_blood_moon(&mut self) {
        let now = self.world.game_time;
        if self.endgame.blood_until == 0 {
            // Naturally only after night 25, with every milestone met.
            let night = self.world.day_time.div_euclid(24000) + 1;
            let time = self.world.day_time.rem_euclid(24000);
            if self.dim != Dim::Overworld
                || self.ui.difficulty == 0
                || night <= 25
                || !(13000..14000).contains(&time)
                || self.endgame.rolled_night == night
                || !self.milestones_cleared()
            {
                return;
            }
            self.endgame.rolled_night = night;
            if self.world.random.next_int_bound(10).ok() == Some(0) {
                self.start_blood_moon(23000 - time);
            } else {
                self.save_endgame();
            }
            return;
        }
        if now >= self.endgame.blood_until || self.ui.difficulty == 0 {
            self.endgame.blood_until = 0;
            BLOOD.store(false, Ordering::Relaxed);
            self.complete_contract(2);
            self.save_endgame();
            self.tell_all("The Blood Moon sets.");
            return;
        }
        BLOOD.store(true, Ordering::Relaxed);
        if (self.endgame.blood_until - now) % WAVE_TICKS >= 20 {
            return;
        }
        self.endgame.waves += 1;
        let players: Vec<Vec3> = self
            .level_players()
            .iter()
            .filter(|p| p.alive && !p.creative && !p.spectator)
            .map(|p| p.position)
            .collect();
        for origin in players {
            let near = self
                .mobs
                .iter()
                .filter(|m| {
                    m.alive() && m.hostile() && m.position.distance_squared(origin) < 48.0 * 48.0
                })
                .count();
            for n in 0..MOB_CAP.saturating_sub(near).min(3) {
                let Some(at) = self.mutant_spot(origin, 10.0, 12.0, false) else {
                    continue;
                };
                if n == 0 && self.endgame.waves % 4 == 0 {
                    self.summon_mutant(Kind::Skeleton, at);
                } else if n == 1 {
                    self.summon_mutant(Kind::Minion, at);
                } else {
                    let kind = if self.endgame.waves % 2 == 0 {
                        "zombie"
                    } else {
                        "skeleton"
                    };
                    self.spawn_mob_spawned(kind, at);
                }
            }
        }
    }

    /// Right-click with the Cursed Totem.
    pub(super) fn use_cursed_totem(&mut self) -> bool {
        self.swing_arm();
        if self.remote.is_some() {
            return true;
        }
        self.load_endgame();
        if self.ui.difficulty == 0 || self.dim != Dim::Overworld {
            self.tell("The totem stays cold here.".into());
        } else if self.endgame.blood_until != 0 {
            self.tell("The Blood Moon is already up.".into());
        } else {
            if !self.creative {
                self.consume_held();
            }
            self.start_blood_moon(BLOOD_TICKS);
        }
        true
    }

    pub(super) fn blood_sky(&self, sky: &mut Sky) {
        if !BLOOD.load(Ordering::Relaxed) || self.dim != Dim::Overworld {
            return;
        }
        sky.sky_color = [0.28, 0.02, 0.03];
        sky.fog_color = [0.35, 0.04, 0.04];
        sky.fog_end = sky.fog_end.min(96.0);
    }

    fn complete_contract(&mut self, which: u8) {
        if self.endgame.contract % 3 == which && !self.endgame.done {
            self.endgame.done = true;
            self.save_endgame();
            self.tell_all("Bounty complete! Claim it at a Bounty Board.");
        }
    }

    /// A mutant or hostile mob has died to a player. True under a Blood Moon,
    /// when the caller drops its loot a second time.
    pub(super) fn endgame_kill(&mut self, m: &Mob, pos: [f64; 3]) -> bool {
        self.load_endgame();
        let blood = self.endgame.blood_until != 0 && m.hostile();
        if blood {
            self.spawn_orbs(pos, 5);
        }
        let Some(i) = book_index(m) else {
            return blood;
        };
        if self.endgame.bestiary & (1 << i) == 0 {
            self.tell_all(&format!("Bestiary unlocked: {}", BOOK[i].name));
        }
        self.endgame.bestiary |= 1 << i;
        BESTIARY.store(self.endgame.bestiary, Ordering::Relaxed);
        if i == 0 {
            self.complete_contract(0);
        }
        // One trophy head in four kills.
        if self.world.random.next_int_bound(4).ok() == Some(0) {
            let mut head = ItemStack::new(BOOK[i].head, 1);
            head.data_mut().set_other(
                "minecraft:custom_name",
                Some(Tag::String(
                    format!("{} Trophy", BOOK[i].name).as_str().into(),
                )),
            );
            self.spawn_item(head, pos, super::dispenser::new_item_motion(), 10);
        }
        self.save_endgame();
        blood
    }

    /// The first ViraBot swarm writes its Bestiary page.
    pub(super) fn unlock_virabot(&mut self) {
        self.load_endgame();
        if self.endgame.bestiary & (1 << 7) == 0 {
            self.endgame.bestiary |= 1 << 7;
            BESTIARY.store(self.endgame.bestiary, Ordering::Relaxed);
            self.save_endgame();
            self.tell_all("Bestiary unlocked: ViraBot.exe");
        }
    }

    /// Where this world's labs were built.
    pub(super) fn discovered_labs(&mut self) -> Vec<[i32; 3]> {
        self.load_endgame();
        self.endgame.labs.clone()
    }

    pub(super) fn record_lab(&mut self, at: [i32; 3]) {
        self.load_endgame();
        self.endgame.labs.push(at);
        self.save_endgame();
    }

    /// Places a board in a village that has none, and notices a cleared lab.
    fn tick_boards_and_labs(&mut self) {
        let players: Vec<Vec3> = self
            .level_players()
            .iter()
            .filter(|p| p.alive && !p.spectator)
            .map(|p| p.position)
            .collect();
        for origin in players {
            let block = [origin.x, origin.y, origin.z].map(|v| v.floor() as i32);
            let close =
                |p: &[i32; 3], r: i32| (p[0] - block[0]).abs() < r && (p[2] - block[2]).abs() < r;
            if self.endgame.labs.iter().any(|p| close(p, 6))
                && !self.mobs.iter().any(|m| {
                    m.alive()
                        && (brute::is_brute(m) || mutant::kind_of(m).is_some())
                        && m.position.distance_squared(origin) < 24.0 * 24.0
                })
            {
                self.complete_contract(1);
            }
            if !self.endgame.boards.iter().any(|p| close(p, 96))
                && self.in_structure(block, "village")
                && let Some(at) = self.mutant_spot(origin, 3.0, 8.0, true)
            {
                let at = at.map(|v| v.floor() as i32);
                if self.set_state_named(at, "minecraft:lodestone", &[]).is_ok() {
                    self.endgame.boards.push(at);
                    self.save_endgame();
                    self.tell_all("A Mutant Bounty Board (lodestone) stands in this village.");
                }
            }
        }
    }

    /// Empty hand or anything else: the contract. Emerald, gold ingot or
    /// glowstone dust in hand: buy the reward.
    pub(super) fn use_bounty_board(&mut self, pos: [i32; 3], held: Option<&ItemStack>) -> bool {
        if self.remote.is_some() {
            return false;
        }
        self.load_endgame();
        if !self.endgame.boards.contains(&pos) {
            return false;
        }
        let item = held.map_or("", |s| &*s.item);
        let cost = match item {
            "minecraft:emerald" => 5,
            "minecraft:gold_ingot" => 8,
            "minecraft:glowstone_dust" => 12,
            "minecraft:compass" => return false,
            _ => 0,
        };
        if cost == 0 {
            const NAMES: [&str; 3] = [
                "Slay 1 Mutant Brute",
                "Clear a Ruined Lab",
                "Survive a Blood Moon",
            ];
            if self.endgame.done {
                self.endgame.done = false;
                self.endgame.contract = (self.endgame.contract + 1) % 3;
                self.endgame.tokens += 5;
                self.save_endgame();
            }
            let line = format!(
                "Bounty: {} | Tokens: {} | Hold emerald(5) book, gold(8) totem, glowstone(12) trail",
                NAMES[usize::from(self.endgame.contract % 3)],
                self.endgame.tokens
            );
            self.tell(line);
            return true;
        }
        if self.endgame.tokens < cost {
            let line = format!("Needs {cost} tokens, you have {}.", self.endgame.tokens);
            self.tell(line);
            return true;
        }
        self.endgame.tokens -= cost;
        match cost {
            5 => {
                const BOOKS: [(&str, u32); 5] = [
                    ("minecraft:mending", 1),
                    ("minecraft:sharpness", 5),
                    ("minecraft:protection", 4),
                    ("mutant:siphon_strike", 1),
                    ("mutant:void_ward", 1),
                ];
                let n = self.world.random.next_int_bound(5).unwrap_or(0) as usize;
                let (name, level) = BOOKS[n % 5];
                let mut book = ItemStack::new("minecraft:enchanted_book", 1);
                book.data_mut()
                    .stored_enchantments
                    .push((name.into(), level));
                self.give_or_drop_stack(book);
            }
            8 => self.give_or_drop_stack(ItemStack::new("minecraft:totem_of_undying", 1)),
            _ => {
                self.endgame.trail = self.endgame.trail % 3 + 1;
                self.tell("Glow trail changed.".into());
            }
        }
        self.save_endgame();
        true
    }

    /// Cosmetic sparks behind a player holding a weapon or wearing the wings.
    fn tick_trail(&mut self) {
        let armed = self.held().is_some_and(|s| {
            ["_sword", "_axe", "hammer", "_bow", "scepter"]
                .iter()
                .any(|k| s.item.ends_with(k))
        }) || self.armor[1]
            .as_ref()
            .is_some_and(|s| &*s.item == super::morph::WINGS);
        let Some(p) = self.player.as_ref().map(|p| p.position).filter(|_| armed) else {
            return;
        };
        let kind = match self.endgame.trail {
            1 => ParticleType::Flame,
            2 => ParticleType::SoulFireFlame,
            _ => ParticleType::EndRod,
        };
        let options = ParticleOptions::simple(kind);
        let at = [p.x, p.y + 0.9, p.z];
        self.particles
            .send_particles(&options, at, [0.25, 0.3, 0.25], 0.0, 2);
        self.lan_level_particles(&options, at, [0.25, 0.3, 0.25], 0.0, 2, None);
    }

    /// Sneak and use: the next mode. Finds the fixed targets once, here.
    pub(super) fn use_mutant_tracker(&mut self) -> bool {
        self.swing_arm();
        if self.remote.is_some() {
            return true;
        }
        self.load_endgame();
        if self.player.as_ref().is_some_and(|p| p.shift_key_down) {
            self.endgame.mode = (self.endgame.mode + 1) % 3;
        }
        let Some(from) = self.player.as_ref().map(|p| p.position) else {
            return true;
        };
        let block = [from.x, from.y, from.z].map(|v| v.floor() as i32);
        let flat =
            |p: &[i32; 3]| i64::from(p[0] - block[0]).pow(2) + i64::from(p[2] - block[2]).pow(2);
        self.endgame.target = match self.endgame.mode {
            _ if self.dim != Dim::Overworld => None,
            0 => self
                .endgame
                .labs
                .iter()
                .copied()
                .min_by_key(flat)
                .or_else(|| Some(super::labs::nearest_site(self.level.seed, block))),
            1 => {
                let names = self.structure_tag("minecraft:village");
                self.end
                    .locator()
                    .and_then(|t| t.locate(&names, block, 100))
                    .map(|(_, p)| p)
            }
            _ => None,
        };
        self.tick_tracker();
        true
    }

    /// Points the held compass and keeps the distance on the action bar.
    fn tick_tracker(&mut self) {
        if self
            .held()
            .is_none_or(|s| &*s.item != "mutant:mutant_tracker")
        {
            return;
        }
        let Some(from) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let (label, target) = match self.endgame.mode {
            0 => ("Ruined Lab", self.endgame.target),
            1 => ("Village", self.endgame.target),
            _ => (
                "Mutant Boss",
                self.mobs
                    .iter()
                    .filter(|m| m.alive() && book_index(m).is_some())
                    .min_by(|a, b| {
                        a.position
                            .distance_squared(from)
                            .total_cmp(&b.position.distance_squared(from))
                    })
                    .map(|m| [m.position.x, m.position.y, m.position.z].map(|v| v.floor() as i32)),
            ),
        };
        let Some(at) = target else {
            self.tell(format!("{label}: none found (Sneak+Use: mode)"));
            return;
        };
        let dist = (f64::from(at[0]) - from.x).hypot(f64::from(at[2]) - from.z);
        self.tell(format!("{label}: {}m", dist.round()));
        let tag = Tag::compound([
            ("tracked", Tag::Byte(0)),
            (
                "target",
                Tag::compound([
                    ("dimension", Tag::String(self.dimension_id().into())),
                    ("pos", Tag::IntArray(at.to_vec())),
                ]),
            ),
        ]);
        let same = self
            .held()
            .and_then(|s| s.data())
            .and_then(|d| d.other("minecraft:lodestone_tracker"))
            == Some(&tag);
        if !same && let Some(held) = self.held_mut() {
            held.data_mut()
                .set_other("minecraft:lodestone_tracker", Some(tag));
        }
    }
}
