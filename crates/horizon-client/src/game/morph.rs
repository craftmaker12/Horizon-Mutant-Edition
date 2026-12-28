//! Mutant Morph Serums and the Dragon Sovereign Wings.
//!
//! A morph is kept on the player's own body: a `minecraft:scale` modifier names
//! which one (synced to its client, dropped with a new body and never saved) and
//! a cooldown counts its minute, so every way of losing either reverts it.
use super::{Game, view_vector};
use horizon_client::mobs::Damage;
use horizon_client::mobs::Who;
use horizon_client::motion::PlayerMotion;
use horizon_client::projectiles::{Projectile, ProjectileKind};
use horizon_core::geometry::Vec3;
use std::sync::Arc;

const BRUTE_SERUM: &str = "mutant:brute_serum";
const WITHER_SERUM: &str = "mutant:wither_serum";
pub(super) const WINGS: &str = "mutant:dragon_sovereign_wings";
const SCALE: &str = "minecraft:scale";
const BRUTE_ID: &str = "mutant:brute_morph";
const WITHER_ID: &str = "mutant:wither_morph";
const ACTIVE: &str = "mutant:morph_active";
const LOCK: &str = "mutant:morph_lock";
const SLAM: &str = "mutant:morph_slam";
const SKULL: &str = "mutant:morph_skull";
/// An attribute modifier of no effect that marks granted flight on a body.
const FLIGHT_MARK: (&str, &str) = ("minecraft:luck", "mutant:flight");
const DURATION: i32 = 60 * 20;
const LOCKOUT: i32 = DURATION + 3 * 60 * 20;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Morph {
    Brute,
    Wither,
}

pub(super) fn morph_of(p: &PlayerMotion) -> Option<Morph> {
    if p.has_modifier(SCALE, BRUTE_ID) {
        Some(Morph::Brute)
    } else if p.has_modifier(SCALE, WITHER_ID) {
        Some(Morph::Wither)
    } else {
        None
    }
}

pub(super) fn flight_granted(p: &PlayerMotion) -> bool {
    p.has_modifier(FLIGHT_MARK.0, FLIGHT_MARK.1)
}

impl Game<'_> {
    pub(super) fn morph(&self) -> Option<Morph> {
        self.player.as_ref().and_then(morph_of)
    }

    /// A serum has been drunk to the bottom.
    pub(super) fn drink_serum(&mut self, item: &str) {
        let morph = match item {
            BRUTE_SERUM => Morph::Brute,
            WITHER_SERUM => Morph::Wither,
            _ => return,
        };
        if self.cooldowns.is_on_cooldown(LOCK) || self.morph().is_some() {
            self.morph_says("Your body has not recovered yet.");
            return;
        }
        let Some(at) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        // Room for the bigger body.
        let [x, y, z] = [at.x, at.y, at.z].map(|v| v.floor() as i32);
        if !self.res.facts().is_air(self.world.block(x, y + 2, z)) {
            self.morph_says("There is no room to transform here.");
            return;
        }
        let id = if morph == Morph::Brute {
            BRUTE_ID
        } else {
            WITHER_ID
        };
        if let Some(p) = self.player.as_mut() {
            let _ = p.set_modifier(SCALE, id, 0.5, "add_value", true);
        }
        self.add_cooldown(Arc::from(ACTIVE), DURATION);
        self.add_cooldown(Arc::from(LOCK), LOCKOUT);
        self.give_player_effect("minecraft:jump_boost", DURATION, 1);
        self.audio.play(
            "minecraft:entity.zombie_villager.converted",
            Some([at.x, at.y, at.z]),
            1.0,
            0.7,
        );
    }

    /// Once a tick for the player in place, on the side that runs the world.
    pub(super) fn tick_morph(&mut self) {
        if let Some(morph) = self.morph() {
            let dead = self
                .player
                .as_ref()
                .is_some_and(|p| p.health.dead_or_dying());
            if dead || self.spectator() || !self.cooldowns.is_on_cooldown(ACTIVE) {
                if let Some(p) = self.player.as_mut() {
                    let _ = p.set_modifier(SCALE, BRUTE_ID, 0.0, "add_value", false);
                    let _ = p.set_modifier(SCALE, WITHER_ID, 0.0, "add_value", false);
                }
                if !dead {
                    self.give_player_effect("minecraft:nausea", 8 * 20, 0);
                    self.give_player_effect("minecraft:weakness", 20 * 20, 0);
                }
            } else if morph == Morph::Wither && self.potions.effects.get("wither").is_some() {
                self.potions.effects.list.retain(|e| e.id != "wither");
                self.apply_effect_status();
            }
        }
        self.tick_granted_flight();
    }

    /// Creative-style flight from the wings or the wither body.
    fn tick_granted_flight(&mut self) {
        let granted = self.armor[1].as_ref().is_some_and(|s| &*s.item == WINGS)
            || self.morph() == Some(Morph::Wither);
        let free = self.creative || self.spectator();
        let Some(p) = self.player.as_mut() else {
            return;
        };
        let marked = p.has_modifier(FLIGHT_MARK.0, FLIGHT_MARK.1);
        if granted {
            if !marked {
                let _ = p.set_modifier(FLIGHT_MARK.0, FLIGHT_MARK.1, 0.0, "add_value", true);
            }
            p.may_fly = true;
        } else if marked {
            let _ = p.set_modifier(FLIGHT_MARK.0, FLIGHT_MARK.1, 0.0, "add_value", false);
            if !free {
                p.may_fly = false;
                p.flying = false;
                // Landing gently when the flight runs out in the air.
                self.give_player_effect("minecraft:slow_falling", 10 * 20, 0);
            }
        }
    }

    /// The brute's ground slam, on a sneaking strike.
    pub(super) fn morph_slam(&mut self) {
        if self.morph() != Some(Morph::Brute)
            || !self.player.as_ref().is_some_and(|p| p.shift_key_down)
            || self.cooldowns.is_on_cooldown(SLAM)
        {
            return;
        }
        let Some(from) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        self.add_cooldown(Arc::from(SLAM), 10 * 20);
        let at = [from.x, from.y, from.z];
        let targets: Vec<u32> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.extra.tame && m.position.distance_squared(from) <= 25.0)
            .map(|m| m.id)
            .collect();
        for id in targets {
            self.mob_hits_mob(id, 7.0, Damage::player(at));
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                let (dx, dz) = (m.position.x - from.x, m.position.z - from.z);
                let d = dx.hypot(dz).max(0.1);
                m.velocity.x += dx / d;
                m.velocity.y += 0.6;
                m.velocity.z += dz / d;
                m.on_ground = false;
            }
        }
        self.audio
            .play("minecraft:entity.generic.explode", Some(at), 1.0, 0.6);
        self.death_poof(at, 2.5, 0.5);
    }

    /// Use with an empty hand as the wither: one skull, vanilla's blast.
    pub(super) fn morph_skull(&mut self) {
        if self.morph() != Some(Morph::Wither)
            || self.held().is_some()
            || self.cooldowns.is_on_cooldown(SKULL)
        {
            return;
        }
        let Some((at, eye)) = self
            .player
            .as_ref()
            .map(|p| (p.position, f64::from(p.dimensions.eye_height)))
        else {
            return;
        };
        self.add_cooldown(Arc::from(SKULL), 5 * 20);
        let dir = view_vector(self.yaw, self.pitch);
        let from = Vec3::new(at.x + dir[0], at.y + eye + dir[1], at.z + dir[2]);
        let mut skull = Projectile::new(
            ProjectileKind::WitherSkull { dangerous: false },
            from,
            Some(Who::Player),
        );
        skull.shoot(&mut self.world.random, dir, 1.0, 0.0);
        self.add_projectile(skull);
        self.audio.play(
            "minecraft:entity.wither.shoot",
            Some([at.x, at.y, at.z]),
            0.8,
            1.0,
        );
    }

    fn morph_says(&mut self, line: &str) {
        self.system_message(horizon_client::text::Text::literal(line));
    }
}
