//! The Ancient Mutant Scepter: using it opens the command block screen, whose
//! line runs as its holder; a sneaking strike breaks a few blocks.
//!
//! The screen speaks vanilla's `SetCommandBlock` with a position no block can
//! have, so the server (the only side that runs anything) needs no new packet.

use super::{Game, view_vector};
use std::sync::Arc;

pub(super) const ITEM: &str = "mutant:ancient_scepter";
/// Below any world: the screen edits the scepter, not a block.
pub(super) const POS: (i32, i32, i32) = (0, -2048, 0);
const COMMAND_COOLDOWN: i32 = 30 * 20;
const STRIKE_COOLDOWN: i32 = 20;
const STRIKE_GROUP: &str = "mutant:scepter_strike";
/// One in five Mutant Withers leaves it.
pub(super) const DROP_CHANCE: f32 = 0.2;

/// Cheats refused in survival: the named ones, and every other way to the same
/// effect (running another command, making items, moving or removing things).
const SURVIVAL_BLOCKED: &[&str] = &[
    "kill",
    "gamemode",
    "give",
    "op",
    "deop",
    "fill",
    "setblock",
    "tp",
    "teleport",
    "execute",
    "function",
    "return",
    "schedule",
    "summon",
    "item",
    "loot",
    "clone",
    "place",
    "data",
    "damage",
    "spreadplayers",
    "defaultgamemode",
    "fillbiome",
];

/// Whether a survival holder may not run `line`.
pub(super) fn blocked_in_survival(line: &str) -> bool {
    let name = line
        .trim_start()
        .trim_start_matches('/')
        .split_whitespace()
        .next()
        .unwrap_or("");
    SURVIVAL_BLOCKED.contains(&name.strip_prefix("minecraft:").unwrap_or(name))
}

impl Game<'_> {
    fn holds_scepter(&self) -> bool {
        self.held().is_some_and(|s| &*s.item == ITEM)
            || self.offhand.as_ref().is_some_and(|s| &*s.item == ITEM)
    }

    /// A swing or tap with the scepter opens its screen too, so that touch
    /// screens need no Use button. Sneaking keeps the strike, and a swing at
    /// an entity stays a blow.
    pub(super) fn scepter_tap(&mut self) -> bool {
        let sneaking = self.keys.contains(&winit::keyboard::KeyCode::ShiftLeft)
            || self.player.as_ref().is_some_and(|p| p.shift_key_down);
        if self.screen != super::Screen::Playing
            || self.lan_acting.is_some()
            || self.spectator()
            || sneaking
            || !self.held().is_some_and(|s| &*s.item == ITEM)
            || self.entity_targeted()
        {
            return false;
        }
        self.swing_arm();
        self.open_scepter_screen();
        true
    }

    /// Right-click: the window shows the screen; a server's side only agrees.
    pub(super) fn use_scepter(&mut self) -> bool {
        if self.spectator() {
            return false;
        }
        self.swing_arm();
        if self.lan_acting.is_none() {
            self.open_scepter_screen();
        }
        true
    }

    /// Runs the screen's line for its holder, checked here whatever the client
    /// sent.
    pub(super) fn scepter_command(&mut self, line: &str) {
        let line = line.trim().trim_start_matches('/').to_owned();
        if !self.holds_scepter() || self.spectator() || line.is_empty() {
            return;
        }
        if !self.creative {
            if blocked_in_survival(&line) {
                self.scepter_says("The scepter refuses that command in Survival.");
                return;
            }
            if self.cooldowns.is_on_cooldown(ITEM) {
                self.scepter_says("The scepter is still recharging.");
                return;
            }
            self.add_cooldown(Arc::from(ITEM), COMMAND_COOLDOWN);
        }
        // Game masters in survival; everything in creative.
        let permission = self.ui.registries.permission;
        self.ui.registries.permission = if self.creative { 4 } else { 2 };
        self.run_command(&line);
        self.ui.registries.permission = permission;
    }

    fn scepter_says(&mut self, line: &str) {
        self.system_message(horizon_client::text::Text::literal(line));
    }

    /// A sneaking strike at a block: it and up to three neighbours give way.
    /// Containers, beds and very hard blocks never do. Returns whether the
    /// strike was the scepter's.
    pub(super) fn scepter_strike(&mut self, pos: [i32; 3]) -> bool {
        let sneaking = self.player.as_ref().is_some_and(|p| p.shift_key_down);
        if !sneaking || !self.held().is_some_and(|s| &*s.item == ITEM) || self.spectator() {
            return false;
        }
        if self.cooldowns.is_on_cooldown(STRIKE_GROUP) || self.block_action_restricted(pos) {
            return true;
        }
        self.add_cooldown(Arc::from(STRIKE_GROUP), STRIKE_COOLDOWN);
        self.swing_arm();
        // One deeper along the look, then the blocks above and below.
        let look = view_vector(self.yaw, self.pitch);
        let axis = (0..3)
            .max_by(|&a, &b| look[a].abs().total_cmp(&look[b].abs()))
            .unwrap_or(2);
        let mut deeper = pos;
        deeper[axis] += if look[axis] < 0.0 { -1 } else { 1 };
        let around = [
            pos,
            deeper,
            [pos[0], pos[1] + 1, pos[2]],
            [pos[0], pos[1] - 1, pos[2]],
        ];
        for at in around {
            let state = self.world.block(at[0], at[1], at[2]);
            let facts = self.res.facts();
            let block = facts.get(state);
            if facts.is_air(state)
                || !(0.0..=30.0).contains(&block.hardness)
                || block.name.ends_with("_bed")
                || self
                    .world
                    .block_entities
                    .contains_key(&(at[0], at[1], at[2]))
            {
                continue;
            }
            if let Err(error) = self.destroy_block_dropping(at) {
                log::warn!("Scepter strike failed: {:?}", error.message);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::blocked_in_survival;

    #[test]
    fn survival_refuses_cheats_in_any_spelling() {
        for line in [
            "kill @e",
            "/minecraft:give @s diamond",
            "  tp 0 0 0",
            "execute run kill",
            "setblock ~ ~ ~ tnt",
        ] {
            assert!(blocked_in_survival(line), "{line}");
        }
        for line in ["time set day", "weather clear", "say give me a minute"] {
            assert!(!blocked_in_survival(line), "{line}");
        }
    }
}
