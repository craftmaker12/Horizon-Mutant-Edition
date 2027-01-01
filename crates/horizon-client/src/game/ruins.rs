//! The secret ending: `DIM_RUINS`, a void dimension holding the tutorial
//! ruins, the portal there and back, Herobrine's speech and fight, the cursed
//! emerald and a creative-only joke.

use super::commands::Target;
use super::server_travel::LevelTeleport;
use super::{Dim, Game};
use horizon_client::items::ItemStack;
use horizon_client::mobs::mutant::{self, Kind};
use horizon_client::text::Text;
use horizon_world::nbt::Tag;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

pub(super) const RELIC: &str = "mutant:mutant_relic";
pub(super) const GEM: &str = "mutant:cursed_emerald";
const FILE: &str = "horizon-ruins.json";
pub(super) const DIMENSION: &str = "horizon:ruins";
const PORTAL: &str = "mutant:ruins_portal";
const FRAME: &str = "minecraft:obsidian";
/// The floor's height; the plaza's middle is at x 0, z 0.
const HEIGHT: i32 = 100;
const ARRIVAL: [f64; 3] = [0.5, HEIGHT as f64, 0.5];
const BOSS_AT: [f64; 3] = [0.5, HEIGHT as f64, 30.5];
const BOSS_HEALTH: f32 = 700.0;
const CINEMATIC: i64 = 21 * 20;
const LEAVE_AFTER: i64 = 10 * 20;
const POSSESS_TICKS: i64 = 6 * 20;
const GEM_TICKS: i64 = 41 * 20;
const GEM_COOLDOWN: i64 = 31 * 20;
const RED: u32 = 0xFF_2020;

const SPEECH: [(&str, &str); 3] = [
    (
        "Did you think these mutations were an accident?",
        "هل ظننت أن هذه الطفرات مجرد صدفة؟",
    ),
    (
        "I corrupted this world and forged this army...",
        "أنا من لوّث هذا العالم وصنع هذا الجيش...",
    ),
    (
        "and now, you will be my final experiment!",
        "والآن ستكون تجربتي الأخيرة!",
    ),
];

/// What must survive a restart: where each player goes back to.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    returns: BTreeMap<String, [f64; 3]>,
}

struct Trial {
    started: i64,
    boss: u32,
    won: Option<i64>,
    possessed: Option<(String, i64)>,
    split: bool,
}

#[derive(Default)]
pub(super) struct Ruins {
    root: PathBuf,
    saved: Saved,
    trial: Option<Trial>,
    built: bool,
    /// Players saved from death, to be sent home.
    cast_out: Vec<String>,
    /// Where each player last stood outside a portal.
    outside: HashMap<String, [f64; 3]>,
    /// Players still in the portal that brought them.
    in_portal: HashSet<String>,
    /// When each player's emerald is ready again.
    gem_ready: HashMap<String, i64>,
}

/// A player of the level in place.
struct Seen {
    conn: u32,
    name: String,
    at: [f64; 3],
    health: f32,
    survival: bool,
    creative: bool,
}

/// The generator settings of a level with no blocks at all.
pub(super) fn void_settings() -> Tag {
    let compound = |key: &str, value: Tag| Tag::Compound([(key.into(), value)].into());
    let settings = Tag::Compound(
        [
            ("biome".into(), Tag::String("minecraft:deep_dark".into())),
            ("layers".into(), Tag::List(Vec::new())),
        ]
        .into(),
    );
    let generator = Tag::Compound(
        [
            ("type".into(), Tag::String("minecraft:flat".into())),
            ("settings".into(), settings),
        ]
        .into(),
    );
    compound(
        "dimensions",
        compound("minecraft:overworld", compound("generator", generator)),
    )
}

/// 3x5 letters, a row in the low three bits, top first.
fn glyph(c: char) -> [u8; 5] {
    match c {
        'H' => [5, 5, 7, 5, 5],
        'E' => [7, 4, 6, 4, 7],
        'R' => [6, 5, 6, 5, 5],
        'O' => [7, 5, 5, 5, 7],
        'B' => [6, 5, 6, 5, 6],
        'I' => [7, 2, 2, 2, 7],
        'N' => [5, 7, 7, 5, 5],
        _ => [0; 5],
    }
}

/// The start plaza, the stone bridge, the castle ruins and the sky sign, as
/// offsets from the plaza's middle.
fn blueprint() -> Vec<([i32; 3], &'static str)> {
    let mut out = Vec::new();
    for x in -4..=4_i32 {
        for z in -4..=4 {
            let edge = x.abs() == 4 || z == -4;
            let path = if x == 0 { "dirt_path" } else { "grass_block" };
            out.push(([x, -1, z], path));
            if edge {
                out.push(([x, 0, z], "oak_fence"));
            }
        }
    }
    for x in [-4, 4] {
        out.push(([x, 1, -4], "torch"));
    }
    for x in [-2, -1, 1, 2] {
        out.push(([x, 0, 4], "mossy_cobblestone_wall"));
    }
    for z in 5..=17 {
        for x in -2..=2 {
            out.push(([x, -1, z], "stone_bricks"));
        }
        for x in [-2, 2] {
            out.push(([x, 0, z], "stone_brick_wall"));
        }
    }
    for x in -12..=12_i32 {
        for z in 18..=42_i32 {
            let floor = match (x * 7 + z * 13).rem_euclid(9) {
                0 => "mossy_stone_bricks",
                1 => "cracked_stone_bricks",
                2 => "cobblestone",
                _ => "stone_bricks",
            };
            out.push(([x, -1, z], floor));
            let edge = x.abs() == 12 || z == 42 || (z == 18 && x.abs() > 1);
            if edge {
                for y in 0..2 + (x * 5 + z * 3).rem_euclid(4) {
                    let wall = if (x + y + z) % 5 == 0 {
                        "mossy_cobblestone"
                    } else {
                        "cobblestone"
                    };
                    out.push(([x, y, z], wall));
                }
            }
        }
    }
    for x in [-7, 7] {
        for z in [24, 36] {
            for y in 0..6 {
                out.push(([x, y, z], "chiseled_stone_bricks"));
            }
            out.push(([x, 6, z], "soul_lantern"));
        }
    }
    // The way back, behind the arrival.
    for x in -2..=1_i32 {
        for y in -1..=3_i32 {
            let frame = x == -2 || x == 1 || y == -1 || y == 3;
            out.push(([x, y, -3], if frame { FRAME } else { PORTAL }));
        }
    }
    // Read from the plaza, +x is on the left.
    for (i, c) in "HEROBRINE".chars().enumerate() {
        for (row, bits) in glyph(c).into_iter().enumerate() {
            for col in 0..3 {
                if bits & (4 >> col) != 0 {
                    let x = 17 - (i as i32 * 4 + col);
                    out.push(([x, 16 - row as i32, 44], "glowstone"));
                }
            }
        }
    }
    out
}

impl Game<'_> {
    /// Right-click with the relic on a 4x5 obsidian frame lights it.
    pub(super) fn use_relic_portal(&mut self) -> bool {
        if !self.may_build() {
            return false;
        }
        self.swing_arm();
        if self.remote.is_some() {
            return true;
        }
        let Some(hit) = self.pick() else {
            return true;
        };
        let cell = [0, 1, 2].map(|i| hit.pos[i] + hit.face[i]);
        let Some(inside) = self.portal_frame(cell) else {
            self.system_message(Text::literal(
                "The relic wants a 4x5 obsidian frame.".to_owned(),
            ));
            return true;
        };
        for pos in inside {
            if let Err(error) = self.set_state_named(pos, PORTAL, &[]) {
                log::warn!("Ruins portal failed: {error}");
            }
        }
        if let Some(p) = self.player.as_ref().map(|p| p.position) {
            self.audio.play(
                "minecraft:block.end_portal.spawn",
                Some([p.x, p.y, p.z]),
                1.0,
                0.8,
            );
        }
        true
    }

    fn block_is(&self, pos: [i32; 3], name: &str) -> bool {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        &*self.res.facts().get(state).name == name
    }

    /// The six empty cells of an upright frame that holds `cell`, if the
    /// frame is whole (corners aside).
    fn portal_frame(&self, cell: [i32; 3]) -> Option<[[i32; 3]; 6]> {
        for axis in [0, 2] {
            for dx in 0..2 {
                for dy in 0..3 {
                    let at = |x: i32, y: i32| {
                        let mut p = [cell[0], cell[1] - dy + y, cell[2]];
                        p[axis] += x - dx;
                        p
                    };
                    let inside = [at(0, 0), at(1, 0), at(0, 1), at(1, 1), at(0, 2), at(1, 2)];
                    let empty = inside.iter().all(|p| {
                        let state = self.world.block(p[0], p[1], p[2]);
                        self.res.facts().is_air(state)
                    });
                    let sides = (0..3).all(|y| {
                        self.block_is(at(-1, y), FRAME) && self.block_is(at(2, y), FRAME)
                    });
                    let ends = (0..2).all(|x| {
                        self.block_is(at(x, -1), FRAME) && self.block_is(at(x, 3), FRAME)
                    });
                    if empty && sides && ends {
                        return Some(inside);
                    }
                }
            }
        }
        None
    }

    /// `/dimension ruins|overworld`, for creative and survival players.
    pub(super) fn dimension_command(&mut self, target: &str) -> bool {
        let dim = match target {
            "ruins" => Dim::Ruins,
            "overworld" => Dim::Overworld,
            _ => return false,
        };
        let (Some(conn), true) = (self.lan_acting, self.may_build()) else {
            self.system_message(Text::literal(
                "Only creative and survival players may travel.".to_owned(),
            ));
            return true;
        };
        if dim == self.dim {
            return true;
        }
        let name = self.acting_player_name().to_owned();
        self.load_ruins();
        let at = if dim == Dim::Ruins {
            if self.dim == Dim::Overworld
                && let Some(p) = self.player.as_ref().map(|p| p.position)
            {
                self.ruins.saved.returns.insert(name, [p.x, p.y, p.z]);
                self.save_ruins();
            }
            ARRIVAL
        } else {
            self.way_home(&name)
        };
        self.level_teleports.push(LevelTeleport {
            conn,
            dim,
            at,
            rotation: None,
        });
        true
    }

    /// Where `name` came from, else the world spawn.
    fn way_home(&self, name: &str) -> [f64; 3] {
        self.ruins.saved.returns.get(name).copied().unwrap_or_else(|| {
            self.spawn.map_or([0.5, 80.0, 0.5], |s| [s.x, s.y, s.z])
        })
    }

    /// Right-click with the cursed emerald: 41 seconds of a mutant's body.
    pub(super) fn use_cursed_emerald(&mut self) -> bool {
        if self.spectator() {
            return false;
        }
        self.swing_arm();
        if self.remote.is_some() {
            return true;
        }
        let name = self.acting_player_name().to_owned();
        let now = self.world.game_time;
        if let Some(ready) = self.ruins.gem_ready.get(&name)
            && (1..=GEM_TICKS + GEM_COOLDOWN).contains(&(ready - now))
        {
            let seconds = (ready - now + 19) / 20;
            self.system_message(Text::literal(format!("The emerald sleeps: {seconds}s")));
            return true;
        }
        // The cooldown starts once the form has worn off.
        self.ruins
            .gem_ready
            .insert(name, now + GEM_TICKS + GEM_COOLDOWN);
        for (effect, level) in [
            ("minecraft:strength", 1),
            ("minecraft:speed", 1),
            ("minecraft:resistance", 1),
            ("minecraft:jump_boost", 1),
            ("minecraft:glowing", 0),
        ] {
            self.give_player_effect(effect, GEM_TICKS as i32, level);
        }
        let at = self.player.as_ref().map(|p| p.position);
        if let Some(p) = at {
            self.audio.play(
                "minecraft:entity.ravager.roar",
                Some([p.x, p.y, p.z]),
                1.0,
                0.6,
            );
        }
        true
    }

    /// `/herobrine_meme`: only in creative, never in hardcore. False leaves
    /// the line to the parser, which knows no such command.
    pub(super) fn herobrine_meme(&mut self) -> bool {
        if !self.creative || self.level.hardcore {
            return false;
        }
        self.show_story_lines(
            Target::Player,
            Text::colored("يرحمك الله... شلون دخلت بيتي وليش النافذة مكسورة؟", 0xFF_FF55),
            Text::literal("- Herobrine".to_owned()),
        );
        if let Some(p) = self.player.as_ref().map(|p| p.position) {
            let at = [p.x, p.y, p.z];
            for (sound, pitch) in [
                ("minecraft:entity.villager.no", 1.8),
                ("minecraft:entity.chicken.hurt", 0.6),
                ("minecraft:block.note_block.didgeridoo", 0.5),
            ] {
                self.audio.play(sound, Some(at), 1.0, pitch);
            }
        }
        true
    }

    /// Whether this blow would kill a player in the trial; they are cast out
    /// instead, so a hardcore life is never lost here.
    pub(super) fn ruins_spare(&mut self, amount: f32) -> bool {
        if self.ruins.trial.is_none() || self.dim != Dim::Ruins {
            return false;
        }
        let name = self.acting_player_name();
        if !self.ruins.saved.returns.contains_key(name) {
            return false;
        }
        let name = name.to_owned();
        let dying = self
            .player
            .as_ref()
            .is_some_and(|p| amount >= p.health.health() - 1.0);
        if dying {
            self.ruins.cast_out.push(name);
        }
        dying
    }

    /// The players of the level in place.
    fn ruins_players(&mut self) -> Vec<Seen> {
        let mut seen = Vec::new();
        self.each_guest_hit(|g| {
            let (Some(conn), Some(p)) = (g.lan_acting, g.player.as_ref()) else {
                return;
            };
            seen.push(Seen {
                conn,
                name: g.acting_player_name().to_owned(),
                at: [p.position.x, p.position.y, p.position.z],
                health: p.health.health(),
                survival: !g.creative && !g.spectator() && p.health.health() > 0.0,
                creative: g.creative,
            });
        });
        seen
    }

    fn load_ruins(&mut self) {
        if self.ruins.root == self.world_root {
            return;
        }
        self.ruins = Ruins {
            root: self.world_root.clone(),
            saved: std::fs::read(self.world_root.join(FILE))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            ..Default::default()
        };
    }

    fn save_ruins(&self) {
        let path = self.world_root.join(FILE);
        let written = serde_json::to_vec(&self.ruins.saved)
            .map_err(std::io::Error::other)
            .and_then(|b| std::fs::write(path, b));
        if let Err(error) = written {
            log::warn!("The ruins were not saved: {error}");
        }
    }

    fn travel(&mut self, conn: u32, dim: Dim, at: [f64; 3]) {
        self.level_teleports.push(LevelTeleport {
            conn,
            dim,
            at,
            rotation: Some([0.0, 0.0]),
        });
    }

    fn send_home(&mut self, player: &Seen) {
        let home = self.way_home(&player.name);
        self.travel(player.conn, Dim::Overworld, home);
    }

    /// Anyone standing in a portal block goes through it, once.
    fn tick_portals(&mut self, players: &[Seen]) {
        for player in players {
            let cell = player.at.map(|c| c.floor() as i32);
            if !self.block_is(cell, PORTAL) {
                self.ruins.in_portal.remove(&player.name);
                self.ruins.outside.insert(player.name.clone(), player.at);
                continue;
            }
            if !(player.survival || player.creative)
                || !self.ruins.in_portal.insert(player.name.clone())
            {
                continue;
            }
            if self.dim == Dim::Overworld {
                let home = self
                    .ruins
                    .outside
                    .get(&player.name)
                    .copied()
                    .unwrap_or(player.at);
                self.ruins.saved.returns.insert(player.name.clone(), home);
                self.save_ruins();
                self.travel(player.conn, Dim::Ruins, ARRIVAL);
            } else if self.dim == Dim::Ruins {
                self.send_home(player);
            }
        }
    }

    /// Raises the ruins once their chunks are there.
    fn build_ruins(&mut self) {
        let loaded = (-2..=1).all(|x| (-1..=2).all(|z| self.world.chunks.contains_key(&(x, z))));
        if self.ruins.built || !loaded {
            return;
        }
        for (offset, block) in blueprint() {
            let pos = [offset[0], HEIGHT + offset[1], offset[2]];
            let name = if block.contains(':') {
                block.to_owned()
            } else {
                format!("minecraft:{block}")
            };
            let state = self.world.block(pos[0], pos[1], pos[2]);
            if self.res.facts().is_air(state)
                && let Err(error) = self.set_state_named(pos, &name, &[])
            {
                log::warn!("Ruins block failed: {error}");
            }
        }
        self.ruins.built = true;
    }

    fn remove_herobrine(&mut self) {
        for m in &mut self.mobs {
            if mutant::kind_of(m) == Some(Kind::Herobrine) {
                m.removed = true;
            }
        }
    }

    fn begin_trial(&mut self) {
        self.remove_herobrine();
        let Some(boss) = self.summon_mutant(Kind::Herobrine, BOSS_AT) else {
            return;
        };
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == boss) {
            mutant::empower(m, BOSS_HEALTH);
        }
        self.ruins.trial = Some(Trial {
            started: self.world.game_time,
            boss,
            won: None,
            possessed: None,
            split: false,
        });
    }

    /// A deep, broken roar layered from pitched-down voices.
    fn glitch_roar(&mut self, step: i64) {
        const VOICES: [&str; 3] = [
            "minecraft:entity.warden.roar",
            "minecraft:entity.wither.spawn",
            "minecraft:entity.enderman.scream",
        ];
        let at = BOSS_AT;
        let pitch = 0.5 + (step * 7 % 5) as f32 * 0.06;
        self.audio
            .play(VOICES[(step % 3) as usize], Some(at), 3.0, pitch);
    }

    /// The server's side, for the level in place, every tick.
    pub(super) fn tick_ruins(&mut self) {
        if !matches!(self.dim, Dim::Overworld | Dim::Ruins) {
            return;
        }
        self.load_ruins();
        let players = self.ruins_players();
        self.tick_portals(&players);
        if self.dim != Dim::Ruins {
            return;
        }
        if players.is_empty() {
            self.ruins.trial = None;
            return;
        }
        self.build_ruins();
        if !self.ruins.built {
            return;
        }
        let floor = f64::from(HEIGHT);
        let Some(mut trial) = self.ruins.trial.take() else {
            for player in &players {
                if player.at[1] < floor - 6.0 {
                    self.teleport_to(Target::Guest(player.conn), ARRIVAL, None);
                }
            }
            if self.ui.difficulty != 0 && players.iter().any(|p| p.survival) {
                self.begin_trial();
            }
            return;
        };
        let now = self.world.game_time;
        let cast_out = std::mem::take(&mut self.ruins.cast_out);
        let mut fighting = Vec::new();
        for player in players {
            if !player.survival {
                continue;
            }
            let lost = cast_out.contains(&player.name)
                || player.health <= 4.0
                || player.at[1] < floor - 6.0;
            if lost && trial.won.is_none() {
                self.send_home(&player);
                self.system_message(Text::literal(format!(
                    "{} was cast out of the ruins.",
                    player.name
                )));
            } else {
                // Only these are spared a killing blow.
                if !self.ruins.saved.returns.contains_key(&player.name) {
                    let home = self.way_home(&player.name);
                    self.ruins.saved.returns.insert(player.name.clone(), home);
                    self.save_ruins();
                }
                fighting.push(player);
            }
        }
        if let Some(won) = trial.won {
            if now - won >= LEAVE_AFTER {
                for player in &fighting {
                    self.send_home(player);
                }
            }
            self.ruins.trial = Some(trial);
            return;
        }
        if fighting.is_empty() {
            self.remove_herobrine();
            return;
        }
        let t = now - trial.started;
        let boss = self
            .mobs
            .iter_mut()
            .find(|m| m.id == trial.boss && m.alive() && !m.removed);
        let Some(boss) = boss else {
            for player in &fighting {
                if self.items().get(GEM).is_some() {
                    let stack = ItemStack::new(GEM, 1);
                    self.spawn_item(stack, player.at, [0.0; 3], 0);
                }
            }
            self.system_message(Text::literal("Herobrine has fallen.".to_owned()));
            trial.won = Some(now);
            self.ruins.trial = Some(trial);
            return;
        };
        if t < CINEMATIC {
            mutant::hold(boss);
            boss.health = BOSS_HEALTH;
            boss.position.x = BOSS_AT[0];
            boss.position.z = BOSS_AT[2];
            if t % 60 == 1 || t % 140 == 1 {
                let (english, arabic) = SPEECH[(t / 140).clamp(0, 2) as usize];
                for player in &fighting {
                    self.show_story_lines(
                        Target::Guest(player.conn),
                        Text::colored(arabic, RED),
                        Text::colored(english, RED),
                    );
                }
            }
            if t % 140 < 18 && t % 3 == 0 {
                self.glitch_roar(t / 3);
            }
        } else if !trial.split && boss.health <= BOSS_HEALTH * 0.51 {
            // At 51% he takes hold of one of the party.
            trial.split = true;
            let pick = (now as usize) % fighting.len();
            trial.possessed = Some((fighting[pick].name.clone(), now + POSSESS_TICKS));
            self.glitch_roar(1);
        }
        if let Some((name, until)) = trial.possessed.clone() {
            if now >= until {
                trial.possessed = None;
            } else if (until - now) % 20 == 0
                && let Some(at) = fighting.iter().find(|p| p.name == name).map(|p| p.at)
            {
                // The possessed glow and stagger, and hurt whoever is near.
                let mut seize = |g: &mut Self| {
                    let Some(p) = g.player.as_ref().map(|p| p.position) else {
                        return;
                    };
                    let d = (p.x - at[0]).powi(2) + (p.y - at[1]).powi(2) + (p.z - at[2]).powi(2);
                    if g.acting_player_name() == name {
                        g.give_player_effect("minecraft:glowing", 30, 0);
                        g.give_player_effect("minecraft:nausea", 60, 0);
                        g.give_player_effect("minecraft:weakness", 30, 0);
                    } else if d <= 25.0 {
                        g.mob_hits_player(3.0, at, "minecraft:magic");
                    }
                };
                self.each_guest_hit(&mut seize);
            }
        }
        self.ruins.trial = Some(trial);
    }
}
