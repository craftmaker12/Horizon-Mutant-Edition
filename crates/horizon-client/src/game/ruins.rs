//! The secret ending: the tutorial ruins raised in the sky (`DIM_RUINS`, a
//! place in the Overworld rather than a dimension of its own), Herobrine's
//! speech and fight, the cursed emerald and a creative-only joke.

use super::commands::Target;
use super::{Dim, Game};
use horizon_client::items::ItemStack;
use horizon_client::mobs::mutant::{self, Kind};
use horizon_client::text::Text;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

pub(super) const RELIC: &str = "mutant:mutant_relic";
pub(super) const GEM: &str = "mutant:cursed_emerald";
const FILE: &str = "horizon-ruins.json";
const HEIGHT: i32 = 200;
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

/// What must survive a restart: what was built and where players came from.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    blocks: Vec<([i32; 3], String)>,
    #[serde(default)]
    returns: BTreeMap<String, [f64; 3]>,
    #[serde(default)]
    centre: [f64; 3],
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
    /// The player who raised the relic, until the next tick.
    summoner: Option<String>,
    /// Players saved from death, to be sent home.
    cast_out: Vec<String>,
    /// When each player's emerald is ready again.
    gem_ready: HashMap<String, i64>,
}

/// A player as the trial sees them.
struct Seen {
    to: Target,
    name: String,
    at: [f64; 3],
    health: f32,
    playing: bool,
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
    /// Right-click with the relic: the trial starts on the next tick.
    pub(super) fn use_relic_portal(&mut self) -> bool {
        if !self.may_build() {
            return false;
        }
        self.swing_arm();
        if self.remote.is_some() {
            return true;
        }
        if self.dim != Dim::Overworld || self.ui.difficulty == 0 || self.ruins.trial.is_some() {
            self.system_message(Text::literal("The relic stays silent.".to_owned()));
            return true;
        }
        self.ruins.summoner = Some(self.acting_player_name().to_owned());
        true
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
        if self.ruins.trial.is_none() {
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

    fn ruins_players(&mut self) -> Vec<Seen> {
        let mut seen = Vec::new();
        let mut look = |g: &mut Self| {
            let Some(p) = g.player.as_ref() else {
                return;
            };
            seen.push(Seen {
                to: g.lan_acting.map_or(Target::Player, Target::Guest),
                name: g.acting_player_name().to_owned(),
                at: [p.position.x, p.position.y, p.position.z],
                health: p.health.health(),
                playing: !g.spectator() && p.health.health() > 0.0,
            });
        };
        look(self);
        self.each_guest_hit(&mut look);
        seen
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

    /// Takes the ruins down and removes Herobrine.
    fn clear_ruins(&mut self) {
        let [x, y, z] = self.ruins.saved.centre;
        for m in &mut self.mobs {
            if mutant::kind_of(m) == Some(Kind::Herobrine)
                && (m.position.x - x).abs() < 40.0
                && (m.position.y - y).abs() < 40.0
                && (m.position.z - z).abs() < 40.0
            {
                m.removed = true;
            }
        }
        // Top down, so torches and lanterns go before their supports.
        let mut blocks = std::mem::take(&mut self.ruins.saved.blocks);
        blocks.sort_by_key(|(pos, _)| std::cmp::Reverse(pos[1]));
        for (pos, name) in blocks {
            let state = self.world.block(pos[0], pos[1], pos[2]);
            if *self.res.facts().get(state).name == *name
                && let Err(error) = self.set_state_named(pos, "minecraft:air", &[])
            {
                log::debug!("Ruins block stayed: {error}");
            }
        }
        self.ruins.trial = None;
        self.save_ruins();
    }

    fn send_home(&mut self, player: &Seen) {
        if let Some(home) = self.ruins.saved.returns.remove(&player.name) {
            self.teleport_to(player.to, home, None);
            self.save_ruins();
        }
    }

    fn begin_trial(&mut self, summoner: &str, players: &[Seen]) {
        let Some(from) = players.iter().find(|p| p.name == summoner).map(|p| p.at) else {
            return;
        };
        let origin = [from[0].floor() as i32, HEIGHT, from[2].floor() as i32];
        for (offset, block) in blueprint() {
            let pos = [0, 1, 2].map(|i| origin[i] + offset[i]);
            let state = self.world.block(pos[0], pos[1], pos[2]);
            let name = format!("minecraft:{block}");
            if self.res.facts().is_air(state)
                && matches!(self.set_state_named(pos, &name, &[]), Ok(true))
            {
                self.ruins.saved.blocks.push((pos, name));
            }
        }
        let at = |x: f64, z: f64| {
            [
                f64::from(origin[0]) + x,
                f64::from(origin[1]),
                f64::from(origin[2]) + z,
            ]
        };
        self.ruins.saved.centre = at(0.5, 30.5);
        let Some(boss) = self.summon_mutant(Kind::Herobrine, self.ruins.saved.centre) else {
            self.clear_ruins();
            return;
        };
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == boss) {
            mutant::empower(m, BOSS_HEALTH);
        }
        let near = |p: &&Seen| {
            p.playing && (0..3).map(|i| (p.at[i] - from[i]).powi(2)).sum::<f64>() <= 256.0
        };
        for (n, player) in players.iter().filter(near).enumerate() {
            self.ruins
                .saved
                .returns
                .insert(player.name.clone(), player.at);
            let x = 0.5 + (n % 5) as f64 - 2.0;
            self.teleport_to(player.to, at(x, 0.5), Some([0.0, -10.0]));
        }
        self.save_ruins();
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
        let at = self.ruins.saved.centre;
        let pitch = 0.5 + (step * 7 % 5) as f32 * 0.06;
        self.audio
            .play(VOICES[(step % 3) as usize], Some(at), 3.0, pitch);
    }

    /// The server's side of the trial, every tick.
    pub(super) fn tick_ruins(&mut self) {
        if self.dim != Dim::Overworld {
            return;
        }
        if self.ruins.root != self.world_root {
            self.ruins = super::ruins::Ruins {
                root: self.world_root.clone(),
                saved: std::fs::read(self.world_root.join(FILE))
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or_default(),
                ..Default::default()
            };
        }
        let idle = self.ruins.trial.is_none() && self.ruins.summoner.is_none();
        if idle && self.ruins.saved.returns.is_empty() && self.ruins.saved.blocks.is_empty() {
            return;
        }
        let players = self.ruins_players();
        if let Some(summoner) = self.ruins.summoner.take() {
            self.begin_trial(&summoner, &players);
            return;
        }
        let Some(mut trial) = self.ruins.trial.take() else {
            // Left over from a restart or a disconnect.
            if !players.is_empty() && !self.ruins.saved.blocks.is_empty() {
                self.clear_ruins();
            }
            for player in &players {
                self.send_home(player);
            }
            return;
        };
        let now = self.world.game_time;
        let floor = f64::from(HEIGHT);
        let cast_out = std::mem::take(&mut self.ruins.cast_out);
        let mut fighting = Vec::new();
        for player in players {
            if !self.ruins.saved.returns.contains_key(&player.name) {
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
                fighting.push(player);
            }
        }
        if let Some(won) = trial.won {
            if now - won >= LEAVE_AFTER {
                for player in &fighting {
                    self.send_home(player);
                }
                self.clear_ruins();
            } else {
                self.ruins.trial = Some(trial);
            }
            return;
        }
        if fighting.is_empty() {
            self.clear_ruins();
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
            let centre = self.ruins.saved.centre;
            mutant::hold(boss);
            boss.health = BOSS_HEALTH;
            boss.position.x = centre[0];
            boss.position.z = centre[2];
            if t % 60 == 1 || t % 140 == 1 {
                let (english, arabic) = SPEECH[(t / 140).clamp(0, 2) as usize];
                for player in &fighting {
                    self.show_story_lines(
                        player.to,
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
                seize(self);
                self.each_guest_hit(&mut seize);
            }
        }
        self.ruins.trial = Some(trial);
    }
}
