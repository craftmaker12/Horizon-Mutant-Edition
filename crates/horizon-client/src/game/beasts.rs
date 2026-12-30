//! The game's side of the Mutant Cat, the Mutant Hound and the Void Core.

use super::mutant::is_mutant_boss;
use super::{Dim, Game, view_vector};
use horizon_client::items::ItemStack;
use horizon_client::mobs::mutant::{self, Kind};
use horizon_client::mobs::{Damage, DamageKind, Species, Who};
use horizon_core::geometry::Vec3;
use horizon_core::random::RandomSource;
use std::sync::Arc;

const PULL_GROUP: &str = "mutant:void_pull";
const REPEL_GROUP: &str = "mutant:void_repel";
const ORB_GROUP: &str = "mutant:void_orb";
const CORE: &str = "mutant:void_core_relic";
const PEARLS: u32 = 3;

/// What a wild mutant beast is tamed with.
fn takes(kind: Kind, item: &str) -> bool {
    match kind {
        Kind::Dog => item == "mutant:mutant_bone",
        Kind::Cat => matches!(
            item,
            "minecraft:cod"
                | "minecraft:salmon"
                | "minecraft:tropical_fish"
                | "minecraft:pufferfish"
        ),
        _ => false,
    }
}

/// What `item` turns a mob of `species` into.
fn mutagen(species: Species, item: &str) -> Option<Kind> {
    match (species, item) {
        (Species::Cat, "mutant:creeper_shard" | "minecraft:rotten_flesh") => Some(Kind::Cat),
        (Species::Wolf, "mutant:mutant_bone" | "mutant:necrotic_core") => Some(Kind::Dog),
        _ => None,
    }
}

impl Game<'_> {
    /// Feeding a cat or wolf its mutagen. Mutant beasts take no other clicks.
    pub(super) fn interact_beast(&mut self, index: usize, item: &str) -> Option<bool> {
        let m = &self.mobs[index];
        match mutant::kind_of(m) {
            Some(kind @ (Kind::Cat | Kind::Dog)) if takes(kind, item) && !m.extra.tame => {
                return Some(self.tame_beast(index, kind));
            }
            Some(Kind::Cat | Kind::Dog | Kind::TamedDog) => return Some(false),
            Some(_) => return None,
            None => {}
        }
        if !m.alive() || m.is_baby() || m.custom_name.is_some() && !m.extra.tame {
            return None;
        }
        let kind = mutagen(m.species(), item)?;
        let id = m.id;
        if self.ui.difficulty == 0 {
            return Some(false);
        }
        if !self.creative {
            self.consume_held();
        }
        self.swing_arm();
        self.mutate_beast(id, kind);
        Some(true)
    }

    /// One item, hearts, and the beast is the feeder's.
    fn tame_beast(&mut self, index: usize, kind: Kind) -> bool {
        let owner = self.acting_player_uuid();
        let m = &mut self.mobs[index];
        if !m.alive() || m.extra.mutant.state == mutant::State::Spawning {
            return false;
        }
        if kind == Kind::Dog {
            mutant::transform(m, Kind::TamedDog);
            m.extra.mutant.state = mutant::State::Hunting;
        }
        m.extra.tame = true;
        m.extra.owner = Some(owner);
        m.extra.mutant.angry_until = 0;
        m.persistent = true;
        let id = m.id;
        self.consume_held();
        self.swing_arm();
        self.mob_event_particles(id, 7);
        true
    }

    fn mutate_beast(&mut self, id: u32, mut kind: Kind) {
        let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) else {
            return;
        };
        // A tamed wolf stays its owner's.
        if kind == Kind::Dog && m.extra.tame {
            kind = Kind::TamedDog;
        }
        mutant::transform(m, kind);
        m.extra.sitting = false;
        mutant::beasts::start_morph(m);
        let at = m.center();
        self.audio.play(
            "minecraft:entity.zombie_villager.converted",
            Some(at),
            1.0,
            0.8,
        );
    }

    /// Thrown mutagens, the hound's night spawn and running Void Pulls.
    pub(super) fn tick_beasts(&mut self) {
        if self.world.game_time % 5 == 0 {
            self.tick_thrown_mutagens();
        }
        if self.world.game_time % 1200 == 611 {
            self.tick_hound_spawn();
        }
        self.tick_void_pulls();
    }

    fn tick_thrown_mutagens(&mut self) {
        if self.ui.difficulty == 0 {
            return;
        }
        let mut turned = Vec::new();
        for item in &mut self.dropped {
            // Only what a player threw.
            if item.thrower.is_none() || item.stack.count == 0 {
                continue;
            }
            let found = self.mobs.iter().find_map(|m| {
                if !m.alive()
                    || m.is_baby()
                    || mutant::kind_of(m).is_some()
                    || turned.iter().any(|(id, _)| *id == m.id)
                    || m.position.distance_squared(item.position) > 2.25
                {
                    return None;
                }
                mutagen(m.species(), &item.stack.item).map(|k| (m.id, k))
            });
            if let Some(found) = found {
                item.stack.count -= 1;
                item.needs_sync = true;
                turned.push(found);
            }
        }
        self.dropped.retain(|i| i.stack.count > 0);
        for (id, kind) in turned {
            self.mutate_beast(id, kind);
        }
    }

    /// Rarely, at night, a wild hound comes out of a dark forest.
    fn tick_hound_spawn(&mut self) {
        let time = self.world.day_time.rem_euclid(24000);
        if self.dim != Dim::Overworld
            || self.ui.difficulty == 0
            || !(13000..=23000).contains(&time)
            || !self.ui.rules.bool("spawn_monsters")
            || self
                .mobs
                .iter()
                .any(|m| m.alive() && mutant::kind_of(m) == Some(Kind::Dog))
        {
            return;
        }
        let players = self.level_players();
        let Some(origin) = players
            .iter()
            .find(|p| p.alive && !p.creative && !p.spectator)
            .map(|p| p.position)
        else {
            return;
        };
        if self.biome_name_at(origin).as_deref() != Some("minecraft:dark_forest")
            || self.world.random.next_int_bound(10).ok() != Some(0)
        {
            return;
        }
        if let Some(at) = self.hound_spot(origin) {
            self.summon_mutant(Kind::Dog, at);
            self.audio
                .play("minecraft:entity.wolf.howl", Some(at), 3.0, 0.5);
        }
    }

    /// Ground with three blocks of room under the canopy, 18 to 32 away.
    fn hound_spot(&mut self, origin: Vec3) -> Option<[f64; 3]> {
        for _ in 0..24 {
            let angle = self.world.random.next_double() * std::f64::consts::TAU;
            let distance = 18.0 + self.world.random.next_double() * 14.0;
            let x = (origin.x + angle.cos() * distance).floor() as i32;
            let z = (origin.z + angle.sin() * distance).floor() as i32;
            if !self.world.loaded(x, z) {
                continue;
            }
            let facts = self.res.facts();
            let top = origin.y.floor() as i32 + 8;
            let found = (top - 18..=top).rev().find(|&y| {
                facts.get(self.world.block(x, y - 1, z)).solid_render
                    && (0..3).all(|dy| facts.is_air(self.world.block(x, y + dy, z)))
            });
            if let Some(y) = found {
                return Some([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]);
            }
        }
        None
    }

    pub(super) fn beast_maul(&mut self, mob: u32, target: u32, damage: f32, heal: f32) {
        let Some(from) = self
            .mobs
            .iter()
            .find(|m| m.id == mob)
            .map(|m| [m.position.x, m.position.y, m.position.z])
        else {
            return;
        };
        let hit = self.mob_hits_mob(
            target,
            damage,
            Damage {
                kind: DamageKind::MobAttack,
                attacker: Some(Who::Mob(mob)),
                from: Some(from),
            },
        );
        if hit
            && heal > 0.0
            && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mob && m.alive())
        {
            m.health = (m.health + heal).min(m.attrs.max_health);
        }
    }

    pub(super) fn beast_bite(
        &mut self,
        mob: u32,
        at: [f64; 3],
        radius: f64,
        damage: f32,
        bleed: bool,
    ) {
        let bite = move |g: &mut Self| {
            let spared = g.creative || g.spectator();
            let Some(p) = g.player.as_ref() else {
                return;
            };
            let from = Vec3::new(at[0], at[1], at[2]);
            if spared || p.position.distance_squared(from) > radius * radius {
                return;
            }
            let (dx, dz) = (from.x - p.position.x, from.z - p.position.z);
            if g.mob_hits_player_caused(damage, at, "minecraft:mob_attack", Some(mob)) {
                g.knock_back_player(0.6, dx, dz);
                if bleed {
                    g.give_player_effect("minecraft:slowness", 60, 1);
                    g.give_player_effect("minecraft:wither", 60, 0);
                }
            }
        };
        bite(self);
        self.each_guest_hit(bite);
    }

    pub(super) fn beast_howl(&mut self, at: [f64; 3], prey: [f64; 3]) {
        let centre = Vec3::new(at[0], at[1], at[2]);
        for m in self.mobs.iter_mut().filter(|m| is_mutant_boss(m)) {
            if m.distance_sqr(centre) <= 40.0 * 40.0 {
                let age = m.age;
                m.extra.mutant.tactics.hear(prey, age);
            }
        }
    }

    /// Mobs the core may act on: nothing tamed, no orb.
    fn void_targets(&self, centre: Vec3, radius: f64, heavy: bool) -> Vec<u32> {
        self.mobs
            .iter()
            .filter(|m| m.alive() && !m.removed && !m.extra.tame)
            .filter(|m| {
                !matches!(
                    mutant::kind_of(m),
                    Some(Kind::VoidOrb | Kind::TamedMinion | Kind::TamedSpiderPig)
                )
            })
            .filter(|m| {
                heavy
                    || !(is_mutant_boss(m)
                        || matches!(
                            m.species(),
                            Species::Wither | Species::Warden | Species::ElderGuardian
                        ))
            })
            .filter(|m| m.position.distance_squared(centre) <= radius * radius)
            .map(|m| m.id)
            .collect()
    }

    pub(super) fn void_particles(&mut self, at: [f64; 3], radius: f64, kind: &'static str) {
        let Some(ty) = horizon_client::particles::ParticleType::from_name(kind) else {
            return;
        };
        let options = horizon_client::particles::ParticleOptions::simple(ty);
        // Twelve at most, to spare phones.
        for i in 0..12 {
            let angle = f64::from(i) * std::f64::consts::TAU / 12.0;
            let p = [
                at[0] + angle.cos() * radius,
                at[1] + 0.3,
                at[2] + angle.sin() * radius,
            ];
            self.particles
                .send_particles(&options, p, [0.0; 3], 0.01, 1);
            self.lan_level_particles(&options, p, [0.0; 3], 0.01, 1, None);
        }
    }

    /// Use: pull. Sneak and use: the orb.
    pub(super) fn use_void_core(&mut self, _stack: &ItemStack) -> bool {
        if self.spectator() {
            return false;
        }
        self.swing_arm();
        if self.remote.is_some() {
            return true;
        }
        if self.player.as_ref().is_some_and(|p| p.shift_key_down) {
            self.void_orb();
        } else {
            self.void_pull();
        }
        true
    }

    fn void_pull(&mut self) {
        if self.cooldowns.is_on_cooldown(PULL_GROUP) {
            return;
        }
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let target = match self.pick() {
            Some(hit) => [0, 1, 2].map(|i| f64::from(hit.pos[i] + hit.face[i]) + 0.5),
            None => {
                let dir = view_vector(p.yaw, p.pitch);
                let eye = [p.position.x, p.position.y + 1.6, p.position.z];
                [0, 1, 2].map(|i| eye[i] + dir[i] * 8.0)
            }
        };
        self.add_cooldown(Arc::from(PULL_GROUP), 12 * 20);
        self.void_pulls.push((target, self.world.game_time + 20));
        self.void_particles(target, 3.0, "soul_fire_flame");
        self.audio
            .play("minecraft:entity.enderman.teleport", Some(target), 1.0, 0.5);
    }

    fn tick_void_pulls(&mut self) {
        let now = self.world.game_time;
        self.void_pulls.retain(|(_, until)| *until > now);
        for (at, _) in self.void_pulls.clone() {
            let centre = Vec3::new(at[0], at[1], at[2]);
            let caught = self.void_targets(centre, 6.0, false);
            for m in self.mobs.iter_mut().filter(|m| caught.contains(&m.id)) {
                let d = m.position.distance_squared(centre).sqrt();
                if d > 0.5 {
                    let k = 0.35_f64.min(d * 0.2) / d;
                    m.velocity.x = (centre.x - m.position.x) * k;
                    m.velocity.z = (centre.z - m.position.z) * k;
                }
            }
        }
    }

    /// A swing with the core, not sneaking: the red shockwave.
    pub(super) fn void_repel_swing(&mut self) -> bool {
        if self.remote.is_some()
            || self.spectator()
            || !self.held().is_some_and(|s| &*s.item == CORE)
            || self.player.as_ref().is_none_or(|p| p.shift_key_down)
            || self.cooldowns.is_on_cooldown(REPEL_GROUP)
        {
            return false;
        }
        let Some(centre) = self.player.as_ref().map(|p| p.position) else {
            return false;
        };
        self.add_cooldown(Arc::from(REPEL_GROUP), 15 * 20);
        let at = [centre.x, centre.y, centre.z];
        self.void_particles(at, 3.0, "flame");
        self.audio
            .play("minecraft:entity.warden.sonic_boom", Some(at), 0.8, 1.4);
        for id in self.void_targets(centre, 5.0, true) {
            self.mob_hits_mob(
                id,
                16.0,
                Damage {
                    kind: DamageKind::Magic,
                    attacker: Some(Who::Player),
                    from: Some(at),
                },
            );
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                let (dx, dz) = (m.position.x - centre.x, m.position.z - centre.z);
                let d = dx.hypot(dz).max(0.1);
                let k = 1.4 * (1.0 - m.attrs.knockback_resistance.min(0.8)) / d;
                m.velocity.x += dx * k;
                m.velocity.z += dz * k;
                m.velocity.y = 0.35;
            }
        }
        true
    }

    fn void_orb(&mut self) {
        if self.cooldowns.is_on_cooldown(ORB_GROUP) {
            return;
        }
        let Some((position, yaw, pitch)) =
            self.player.as_ref().map(|p| (p.position, p.yaw, p.pitch))
        else {
            return;
        };
        if !self.creative {
            if self.native_count_items("minecraft:ender_pearl") < PEARLS {
                self.system_message(horizon_client::text::Text::literal(
                    "The core needs 3 Ender Pearls.",
                ));
                return;
            }
            self.native_take_items("minecraft:ender_pearl", PEARLS);
        }
        let dir = view_vector(yaw, pitch);
        let from = [
            position.x + dir[0],
            position.y + 1.4 + dir[1],
            position.z + dir[2],
        ];
        // Only a player who may build here lets it break blocks.
        let feet = [position.x, position.y, position.z].map(|v| v.floor() as i32);
        let builds = !self.block_action_restricted(feet);
        let Some(id) = self.summon_mutant(Kind::VoidOrb, from) else {
            return;
        };
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
            m.extra.mutant.flight = dir.map(|v| v * 0.35);
            m.extra.mutant.friendly = builds;
        }
        self.add_cooldown(Arc::from(ORB_GROUP), 45 * 20);
        self.audio
            .play("minecraft:entity.wither.shoot", Some(from), 0.8, 0.5);
    }

    /// Up to 30 damage around the burst and at most three blocks broken.
    pub(super) fn void_burst(&mut self, orb: u32, at: [f64; 3], ahead: [f64; 3]) {
        let builds = self
            .mobs
            .iter()
            .find(|m| m.id == orb)
            .is_some_and(|m| m.extra.mutant.friendly);
        self.void_particles(at, 2.0, "portal");
        let centre = Vec3::new(at[0], at[1], at[2]);
        for id in self.void_targets(centre, 3.5, true) {
            self.mob_hits_mob(
                id,
                30.0,
                Damage {
                    kind: DamageKind::Magic,
                    attacker: Some(Who::Player),
                    from: Some(at),
                },
            );
        }
        if !builds || !self.ui.rules.bool("mob_griefing") {
            return;
        }
        let [x, y, z] = ahead.map(|v| v.floor() as i32);
        let mut broken = 0;
        for pos in [
            [x, y, z],
            [x, y - 1, z],
            [x, y + 1, z],
            [x + 1, y, z],
            [x, y, z + 1],
        ] {
            let state = self.world.block(pos[0], pos[1], pos[2]);
            let facts = self.res.facts();
            let block = facts.get(state);
            if broken == 3
                || facts.is_air(state)
                || !(0.0..=30.0).contains(&block.hardness)
                || block.name.ends_with("_bed")
                || self
                    .world
                    .block_entities
                    .contains_key(&(pos[0], pos[1], pos[2]))
            {
                continue;
            }
            if let Err(error) = self.destroy_block_dropping(pos) {
                log::warn!("Void orb could not break a block: {:?}", error.message);
            } else {
                broken += 1;
            }
        }
    }
}
