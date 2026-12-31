//! The ViraBand: a wrist blade, a crimson wave and dash, and the ViraBot.exe
//! swarm. It works from either hand. What it kills breaks into red and black
//! squares instead of falling over.

use super::{Game, view_vector};
use horizon_client::mobs::mutant::{self, Kind};
use horizon_client::mobs::{Damage, DamageKind, Mob};
use horizon_client::particles::ParticleOptions;
use horizon_core::geometry::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

pub(super) const ITEM: &str = "mutant:viraband";
/// One in ten Mutant Withers leaves it.
pub(super) const DROP_CHANCE: f32 = 0.1;
const BLADE: &str = "mutant:viraband_blade";
const WAVE: &str = "mutant:viraband_wave";
const DASH: &str = "mutant:viraband_dash";
const SWARM: &str = "mutant:viraband_swarm";
/// Ticks of holding Use that call the swarm.
const CHARGE: u32 = 24;
const BOTS: usize = 3;
const BOT_LIFE: i64 = 500;
const RED: [f32; 3] = [1.0, 0.05, 0.19];
const BLACK: [f32; 3] = [0.07, 0.02, 0.03];

#[derive(Default)]
pub(super) struct Vira {
    /// Corrupted mobs: the tick it began and whose it is.
    corrupted: HashMap<u32, (i64, Option<u32>)>,
    /// Living ViraBots: mob id, owner and when each expires.
    bots: Vec<(u32, Option<u32>, i64)>,
    /// Dead by the blade or a bot: their bodies go on the next tick.
    dissolve: Vec<u32>,
}

impl Game<'_> {
    pub(super) fn wears_viraband(&self) -> bool {
        self.held().is_some_and(|s| &*s.item == ITEM)
            || self.offhand.as_ref().is_some_and(|s| &*s.item == ITEM)
    }

    pub(super) fn vira_dust(&mut self, at: [f64; 3], colour: [f32; 3], spread: f32, count: u32) {
        let options = ParticleOptions::dust(colour, 1.0);
        let spread = [f64::from(spread); 3];
        self.particles
            .send_particles(&options, at, spread, 0.02, count);
        self.lan_send_particles(super::lan_particles::QueuedParticle {
            dimension: self.dim.id(),
            options,
            state: None,
            at,
            spread,
            speed: 0.02,
            count: count as i32,
            randomization: 0,
        });
    }

    /// A melee hit: when the blade is ready it deals at least 14 with a red
    /// arc, then recharges for 1.2 seconds.
    pub(super) fn viraband_strike(&mut self, index: usize, amount: &mut f32) -> bool {
        if !self.wears_viraband() || self.cooldowns.is_on_cooldown(BLADE) {
            return false;
        }
        self.add_cooldown(Arc::from(BLADE), CHARGE as i32);
        *amount = amount.max(14.0);
        let m = &self.mobs[index];
        let (id, at, height) = (m.id, m.position, f64::from(m.height()));
        // Marked first, so a killing blow dissolves.
        self.mark_corrupted(id);
        let yaw = self.player.as_ref().map_or(0.0, |p| f64::from(p.yaw));
        let (sin, cos) = yaw.to_radians().sin_cos();
        for step in -3..=3 {
            let side = f64::from(step) * 0.25;
            let point = [
                at.x + cos * side,
                at.y + height * 0.6 - side.abs() * 0.3,
                at.z + sin * side,
            ];
            self.vira_dust(point, RED, 0.02, 1);
        }
        true
    }

    pub(super) fn mark_corrupted(&mut self, id: u32) {
        let mark = (self.world.game_time, self.lan_acting);
        self.vira.corrupted.insert(id, mark);
    }

    /// Vira-Corruption: 2 a second for 4 seconds past armour, 3 on mutants.
    pub(super) fn viraband_death(&mut self, m: &Mob) {
        if self.vira.corrupted.remove(&m.id).is_none() {
            return;
        }
        let at = [
            m.position.x,
            m.position.y + f64::from(m.height()) * 0.5,
            m.position.z,
        ];
        self.vira_dust(at, RED, 0.35, 16);
        self.vira_dust(at, BLACK, 0.35, 16);
        self.vira.dissolve.push(m.id);
    }

    /// Sneaking: the wave. Otherwise the hold begins.
    pub(super) fn use_viraband(&mut self) -> bool {
        if self.spectator() {
            return false;
        }
        if self.player.as_ref().is_some_and(|p| p.shift_key_down) {
            self.vira_wave();
        } else {
            self.start_using_item();
        }
        true
    }

    /// Still held: at 1.2 seconds the swarm comes, once.
    pub(super) fn hold_viraband(&mut self, slot: usize, ticks: u32) {
        let ticks = ticks + 1;
        self.using = Some((slot, ticks));
        if ticks == CHARGE && self.remote.is_none() {
            self.vira_swarm();
        }
    }

    /// Let go early: the crimson dash.
    pub(super) fn release_viraband(&mut self, ticks: u32) {
        if ticks >= CHARGE || self.cooldowns.is_on_cooldown(DASH) {
            return;
        }
        let Some((yaw, from)) = self.player.as_ref().map(|p| (p.yaw, p.position)) else {
            return;
        };
        self.add_cooldown(Arc::from(DASH), 10 * 20);
        let dir = view_vector(yaw, 0.0);
        self.knock_back_player(1.8, -dir[0], -dir[2]);
        if let Some(p) = self.player.as_mut() {
            p.velocity.y = 0.3;
        }
        // Brief invulnerability.
        self.give_player_effect("minecraft:resistance", 12, 4);
        self.vira_dust([from.x, from.y + 1.0, from.z], RED, 0.4, 12);
        self.audio.play(
            "minecraft:entity.breeze.jump",
            Some([from.x, from.y, from.z]),
            1.0,
            0.8,
        );
    }

    fn vira_wave(&mut self) {
        if self.cooldowns.is_on_cooldown(WAVE) {
            return;
        }
        let Some((yaw, from)) = self.player.as_ref().map(|p| (p.yaw, p.position)) else {
            return;
        };
        self.add_cooldown(Arc::from(WAVE), 6 * 20);
        self.swing_arm();
        if self.remote.is_some() {
            return;
        }
        let dir = view_vector(yaw, 0.0);
        for step in 1..=8 {
            let d = f64::from(step) * 2.0;
            for side in [-1.0, 0.0, 1.0] {
                let point = [
                    from.x + dir[0] * d - dir[2] * side,
                    from.y + 1.0,
                    from.z + dir[2] * d + dir[0] * side,
                ];
                self.vira_dust(point, RED, 0.05, 1);
            }
        }
        let targets: Vec<u32> = self
            .mobs
            .iter()
            .filter(|m| is_prey(m))
            .filter(|m| {
                let (dx, dz) = (m.position.x - from.x, m.position.z - from.z);
                let along = dx * dir[0] + dz * dir[2];
                let across = (dz * dir[0] - dx * dir[2]).abs();
                (0.0..=16.0).contains(&along)
                    && across <= 1.5 + f64::from(m.width()) * 0.5
                    && (m.position.y - from.y).abs() <= 2.5
            })
            .map(|m| m.id)
            .collect();
        for id in targets {
            self.vira_hurt(id, 12.0, Damage::player([from.x, from.y, from.z]));
            // The wave's kills break apart too.
            if self.mobs.iter().any(|m| m.id == id && !m.alive()) {
                self.mark_corrupted(id);
            }
        }
        self.audio.play(
            "minecraft:entity.player.attack.sweep",
            Some([from.x, from.y, from.z]),
            1.0,
            0.6,
        );
    }

    pub(super) fn vira_hurt(&mut self, id: u32, amount: f32, source: Damage) {
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
            m.ai.last_hurt_by_player = 100;
            self.last_hurt_by_player.insert(id, self.lan_acting);
        }
        self.mob_hits_mob(id, amount, source);
    }

    fn vira_swarm(&mut self) {
        if self.cooldowns.is_on_cooldown(SWARM) || self.ui.difficulty == 0 {
            return;
        }
        let Some(from) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        self.add_cooldown(Arc::from(SWARM), 20 * 20);
        let owner = self.lan_acting;
        for [dx, dz] in [[1.0, 0.0], [-0.8, 0.8], [-0.8, -0.8]] {
            let mine: Vec<u32> = self
                .vira
                .bots
                .iter()
                .filter(|b| b.1 == owner)
                .map(|b| b.0)
                .collect();
            // The oldest makes room.
            if mine.len() >= BOTS {
                self.despawn_bot(mine[0]);
            }
            let at = [from.x + dx, from.y + 0.2, from.z + dz];
            if let Some(id) = self.summon_mutant(Kind::ViraBot, at) {
                let until = self.world.game_time + BOT_LIFE;
                self.vira.bots.push((id, owner, until));
                self.vira_dust(at, RED, 0.2, 4);
            }
        }
        self.unlock_virabot();
    }

    fn despawn_bot(&mut self, id: u32) {
        self.vira.bots.retain(|b| b.0 != id);
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
            m.removed = true;
            let at = [m.position.x, m.position.y + 0.2, m.position.z];
            self.vira_dust(at, RED, 0.2, 8);
        }
    }

    /// The server's part, every tick.
    pub(super) fn tick_viraband(&mut self) {
        let now = self.world.game_time;
        for id in std::mem::take(&mut self.vira.dissolve) {
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                m.removed = true;
            }
        }
        if now % 10 == 0 {
            self.each_player_viraband();
        }
        self.tick_corruption(now);
        self.tick_bots(now);
        self.tick_finisher_server(now);
    }

    /// Speed I and a few red sparks for whoever wears it.
    fn each_player_viraband(&mut self) {
        let passive = |g: &mut Self| {
            if g.spectator() || !g.wears_viraband() {
                return;
            }
            let Some(at) = g.player.as_ref().map(|p| p.position) else {
                return;
            };
            g.give_player_effect("minecraft:speed", 30, 0);
            g.vira_dust([at.x, at.y + 0.8, at.z], RED, 0.3, 1);
        };
        passive(self);
        self.each_guest_hit(passive);
    }

    fn tick_corruption(&mut self, now: i64) {
        self.vira
            .corrupted
            .retain(|_, (since, _)| now - *since <= 80);
        let due: Vec<(u32, Option<u32>)> = self
            .vira
            .corrupted
            .iter()
            .filter(|(_, (since, _))| now > *since && (now - *since) % 20 == 0)
            .map(|(&id, &(_, owner))| (id, owner))
            .collect();
        for (id, owner) in due {
            let Some(m) = self.mobs.iter_mut().find(|m| m.id == id && m.alive()) else {
                continue;
            };
            let amount = if mutant::kind_of(m).is_some() || horizon_client::mobs::brute::is_brute(m)
            {
                3.0
            } else {
                2.0
            };
            m.ai.last_hurt_by_player = 100;
            self.last_hurt_by_player.insert(id, owner);
            self.mob_hits_mob(id, amount, Damage::of(DamageKind::Magic));
        }
    }

    fn tick_bots(&mut self, now: i64) {
        // Expired, dead, or left over from a saved world.
        let stale: Vec<u32> = self
            .mobs
            .iter()
            .filter(|m| !m.removed && mutant::kind_of(m) == Some(Kind::ViraBot))
            .filter(|m| {
                !self
                    .vira
                    .bots
                    .iter()
                    .any(|b| b.0 == m.id && b.2 > now && m.alive())
            })
            .map(|m| m.id)
            .collect();
        for id in stale {
            self.despawn_bot(id);
        }
        let mobs = &self.mobs;
        self.vira
            .bots
            .retain(|b| mobs.iter().any(|m| m.id == b.0 && !m.removed));
        if now % 5 != 0 {
            return;
        }
        for (id, owner, _) in self.vira.bots.clone() {
            let Some(from) = self.mobs.iter().find(|m| m.id == id).map(|m| m.position) else {
                continue;
            };
            let prey = self
                .mobs
                .iter()
                .filter(|m| is_prey(m) && m.position.distance_squared(from) < 256.0)
                .min_by(|a, b| {
                    a.position
                        .distance_squared(from)
                        .total_cmp(&b.position.distance_squared(from))
                })
                .map(|m| (m.id, m.position, f64::from(m.width())));
            if let Some(bot) = self.mobs.iter_mut().find(|m| m.id == id) {
                bot.extra.mutant.mark = prey.map_or([0.0; 3], |(_, p, _)| [p.x, p.y, p.z]);
            }
            let Some((target, at, width)) = prey else {
                continue;
            };
            let reach = 1.0 + width * 0.5;
            if now % 10 != 0 || from.distance_squared(at) > reach * reach {
                continue;
            }
            self.vira.corrupted.entry(target).or_insert((now, owner));
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == target) {
                m.ai.last_hurt_by_player = 100;
                self.last_hurt_by_player.insert(target, owner);
                // Distracted: it stops and turns on the spider.
                mutant::face(m, from.x - at.x, from.z - at.z);
                m.velocity = Vec3::new(0.0, m.velocity.y, 0.0);
            }
            self.mob_hits_mob(target, 5.0, Damage::player([from.x, from.y, from.z]));
        }
    }
}

/// What the wave cuts and the bots hunt.
fn is_prey(m: &Mob) -> bool {
    let kind = mutant::kind_of(m);
    m.alive()
        && !matches!(
            kind,
            Some(Kind::ViraBot | Kind::TamedMinion | Kind::TamedSpiderPig | Kind::TamedDog)
        )
        && (m.hostile() || super::mutant::is_mutant_boss(m))
}
