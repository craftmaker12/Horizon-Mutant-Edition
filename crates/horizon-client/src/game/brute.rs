//! The game's side of the Mutant Brute (`mobs/brute.rs`): summoning it, its
//! minions and what its blows do to every player.
use super::{Dim, Game};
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

    /// One brute on the night of every fifth day, 24 to 48 blocks from a player.
    pub(super) fn tick_mutant_night(&mut self) {
        let day = self.world.day_time.div_euclid(24000);
        let time = self.world.day_time.rem_euclid(24000);
        if self.dim != Dim::Overworld
            || self.ui.difficulty == 0
            || day <= 0
            || day % 5 != 0
            || !(13000..=23000).contains(&time)
            || self.mutant_night == day
            || self.world.game_time % 20 != 0
            || !self.ui.rules.bool("spawn_monsters")
        {
            return;
        }
        if self
            .mobs
            .iter()
            .any(|m| boss_name(m).is_some() && m.alive())
        {
            return;
        }
        let players = self.level_players();
        let Some(player) = players.iter().find(|p| !p.spectator) else {
            return;
        };
        let origin = player.position;
        let Some(at) = self.mutant_night_spot(origin) else {
            // Try again in a second.
            return;
        };
        let turn = match (day / 5 - 1).rem_euclid(4) {
            1 => Some(Kind::Skeleton),
            2 => Some(Kind::Creeper),
            3 => Some(Kind::Enderman),
            _ => None,
        };
        let spawned = match turn {
            Some(kind) => self.summon_mutant(kind, at).is_some(),
            None => self.summon_brute(at),
        };
        if spawned {
            self.mutant_night = day;
            let line = Text::literal(format!(
                "A {} has emerged in the night!",
                turn.map_or("Mutant Brute", Kind::name)
            ));
            if self.lan.is_some() {
                self.native_broadcast(line);
            } else {
                self.system_message(line);
            }
        }
    }

    /// Solid ground with room for the brute somewhere on the ring around `origin`.
    fn mutant_night_spot(&mut self, origin: Vec3) -> Option<[f64; 3]> {
        for _ in 0..16 {
            let angle = self.world.random.next_double() * std::f64::consts::TAU;
            let distance = 25.0 + self.world.random.next_double() * 22.0;
            let x = (origin.x + angle.cos() * distance).floor() as i32;
            let z = (origin.z + angle.sin() * distance).floor() as i32;
            if !self.world.loaded(x, z) {
                continue;
            }
            let facts = self.res.facts();
            let top = origin.y.floor() as i32 + 16;
            let found = (top - 40..=top).rev().find(|&y| {
                let ground = self.world.block(x, y - 1, z);
                // Grounded on a full block, with air over the whole hitbox.
                facts.get(ground).solid_render
                    && (-1..=1).all(|dx| {
                        (-1..=1).all(|dz| {
                            (0..4).all(|dy| facts.is_air(self.world.block(x + dx, y + dy, z + dz)))
                        })
                    })
            });
            if let Some(y) = found {
                return Some([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]);
            }
        }
        None
    }
}
