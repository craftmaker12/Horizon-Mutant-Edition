//! The game's side of the Mutant Brute (`mobs/brute.rs`): summoning it, its
//! minions and what its blows do to every player.
use super::Game;
use horizon_client::items::ItemStack;
use horizon_client::mobs::Damage;
use horizon_client::mobs::brute::is_brute;
use horizon_client::mobs::mutant::{self, Kind};
use horizon_client::text::Text;
use horizon_core::geometry::Vec3;
use horizon_core::random::RandomSource;

const TRACKER_RANGE: f64 = 256.0;
const BAR_RANGE: f64 = 24.0;
const SLAM_RADIUS: f64 = 6.0;
const SLAM_DAMAGE: f32 = 8.0;
const SLAM_LIFT: f64 = 0.85;

/// The eight-point compass direction of an offset; north is -z.
fn compass(dx: f64, dz: f64) -> &'static str {
    const NAMES: [&str; 8] = [
        "North",
        "North-East",
        "East",
        "South-East",
        "South",
        "South-West",
        "West",
        "North-West",
    ];
    let turn = dx.atan2(-dz).to_degrees().rem_euclid(360.0);
    NAMES[((turn + 22.5) / 45.0) as usize % 8]
}

/// The name of a boss mutant, the brute among them.
fn boss_name(m: &horizon_client::mobs::Mob) -> Option<&'static str> {
    if is_brute(m) {
        return Some(horizon_client::mobs::brute::NAME);
    }
    mutant::kind_of(m).filter(|k| k.is_boss()).map(Kind::name)
}

impl Game<'_> {
    /// `/summon mutant_brute`. False in peaceful or without a zombie type.
    pub(super) fn summon_brute(&mut self, at: [f64; 3]) -> bool {
        if self.ui.difficulty == 0 {
            return false;
        }
        let Some(id) = self.spawn_mob("zombie", at, true) else {
            return false;
        };
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
            horizon_client::mobs::brute::transform(m);
        }
        true
    }

    pub(super) fn brute_minions(&mut self, at: [f64; 3]) {
        for [dx, dz] in [[2.0, 0.0], [-1.0, 1.7], [-1.0, -1.7]] {
            self.spawn_mob_spawned("zombie", [at[0] + dx, at[1], at[2] + dz]);
        }
    }

    /// Hurts and throws the host's player and every guest within `radius`.
    pub(super) fn brute_strike(
        &mut self,
        mob: u32,
        at: [f64; 3],
        radius: f64,
        damage: f32,
        push: f64,
        lift: f64,
    ) {
        let strike = |g: &mut Self| {
            let spared = g.creative || g.spectator();
            let Some(p) = g.player.as_ref() else {
                return;
            };
            let from = Vec3::new(at[0], at[1], at[2]);
            if spared || p.position.distance_squared(from) > radius * radius {
                return;
            }
            let (dx, dz) = (from.x - p.position.x, from.z - p.position.z);
            if damage > 0.0
                && !g.mob_hits_player_caused(damage, at, "minecraft:mob_attack", Some(mob))
            {
                return;
            }
            if push > 0.0 {
                g.knock_back_player(push, dx, dz);
            }
            if let Some(p) = g.player.as_mut() {
                p.velocity.y = lift;
            }
        };
        strike(self);
        self.each_guest_hit(strike);
    }

    /// Right-click on a block with the brute's egg.
    pub(super) fn use_brute_egg(&mut self, stack: &ItemStack) -> bool {
        let Some(hit) = self.pick() else {
            return false;
        };
        let at = [0, 1, 2].map(|i| f64::from(hit.pos[i] + hit.face[i]));
        if !self.summon_brute([at[0] + 0.5, at[1], at[2] + 0.5]) {
            return true;
        }
        self.swing_arm();
        self.stats.add("used", &stack.item, 1);
        if !self.creative {
            self.consume_held();
        }
        true
    }

    /// Pings the nearest loaded brute and names where it is on the action bar.
    pub(super) fn use_mutant_tracker(&mut self) -> bool {
        let Some(from) = self.player.as_ref().map(|p| p.position) else {
            return false;
        };
        let nearest = self
            .mobs
            .iter()
            .filter(|m| m.alive())
            .filter_map(|m| Some((boss_name(m)?, m)))
            .map(|(name, m)| (m.position.distance_squared(from).sqrt(), m.position, name))
            .filter(|(d, ..)| *d <= TRACKER_RANGE)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (line, pitch) = match nearest {
            Some((distance, at, name)) => (
                format!(
                    "{name} detected: {}m {}",
                    distance.round(),
                    compass(at.x - from.x, at.z - from.z)
                ),
                1.8,
            ),
            None => ("No mutant nearby".to_owned(), 0.6),
        };
        let line = Text::literal(line);
        match self.lan_acting_uuid {
            Some(uuid) => {
                self.native_action_bar(uuid, line);
            }
            None => self.titles.set_overlay(line, false),
        }
        self.audio.play(
            "minecraft:block.note_block.pling",
            Some([from.x, from.y, from.z]),
            1.0,
            pitch,
        );
        self.swing_arm();
        true
    }

    /// Right-click with the Hulk Hammer: hostile mobs nearby are hurt and
    /// thrown upwards, then the hammer cools down.
    pub(super) fn use_hulk_hammer(&mut self, stack: &ItemStack) -> bool {
        let Some(from) = self.player.as_ref().map(|p| p.position) else {
            return false;
        };
        if self.spectator() {
            return false;
        }
        self.apply_use_cooldown(stack);
        self.swing_arm();
        self.stats.add("used", &stack.item, 1);
        let at = [from.x, from.y, from.z];
        // A client only predicts the swing and cooldown.
        if self.remote.is_some() {
            return true;
        }
        let targets: Vec<u32> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && m.hostile())
            .filter(|m| m.position.distance_squared(from) <= SLAM_RADIUS * SLAM_RADIUS)
            .map(|m| m.id)
            .collect();
        for id in targets {
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                m.ai.last_hurt_by_player = 100;
                self.last_hurt_by_player.insert(id, self.lan_acting);
            }
            self.mob_hits_mob(id, SLAM_DAMAGE, Damage::player(at));
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                m.velocity.y += SLAM_LIFT;
                let (dx, dz) = (m.position.x - from.x, m.position.z - from.z);
                let length = dx.hypot(dz).max(0.1);
                m.velocity.x += dx / length * 1.1;
                m.velocity.z += dz / length * 1.1;
                m.on_ground = false;
            }
        }
        self.audio
            .play("minecraft:entity.generic.explode", Some(at), 1.0, 0.6);
        self.death_poof(at, SLAM_RADIUS / 2.0, 0.5);
        true
    }

    /// What a brute leaves when it dies for good, beside its zombie loot.
    pub(super) fn brute_loot(&mut self, pos: [f64; 3], xp_taken: bool) {
        if !self.ui.rules.bool("mob_drops") {
            return;
        }
        let flesh = 4 + self.world.random.next_int_bound(5).unwrap_or(0) as u32;
        let mut stacks = vec![ItemStack::new("minecraft:rotten_flesh", flesh as _)];
        if self.items().get("mutant:brute_remains").is_some() {
            stacks.push(ItemStack::new("mutant:brute_remains", 3));
        }
        if self.items().get("mutant:hulk_hammer").is_some() {
            stacks.push(ItemStack::new("mutant:hulk_hammer", 1));
        }
        for stack in stacks {
            self.spawn_item(stack, pos, super::dispenser::new_item_motion(), 10);
        }
        if !xp_taken {
            self.spawn_orbs(pos, 100);
        }
    }

    /// The nearest mutant's health bar for a survival player at `at`.
    pub(super) fn brute_boss_bar(&self, at: [f64; 3]) -> Option<(u32, f32, &'static str)> {
        let from = Vec3::new(at[0], at[1], at[2]);
        let survival = self
            .level_players()
            .iter()
            .any(|p| !p.creative && !p.spectator && p.position.distance_squared(from) < 1.0);
        if !survival {
            return None;
        }
        self.mobs
            .iter()
            .filter(|m| m.alive() && !m.removed && boss_name(m).is_some())
            .map(|m| (m.position.distance_squared(from), m))
            .filter(|(d, _)| *d <= BAR_RANGE * BAR_RANGE)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .and_then(|(_, m)| {
                let health = (m.health / m.attrs.max_health).clamp(0.0, 1.0);
                Some((m.id, health, boss_name(m)?))
            })
    }
}
