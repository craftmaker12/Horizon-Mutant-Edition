//! The Mutant TNT Launcher: a fast, glowing TNT shot that wrecks mutant
//! bosses, breaks only a few blocks and mostly spares players.

use super::explosion::BlockInteraction;
use super::{Game, view_vector};
use horizon_client::mobs::mutant::{self, Kind};
use horizon_client::mobs::{Damage, Mob};
use std::sync::Arc;

pub(super) const ITEM: &str = "mutant:mutant_tnt_launcher";
/// 2.5 seconds.
const COOLDOWN: i32 = 50;
/// Blocks a tick.
const SPEED: f64 = 2.0;
/// Collision checks a tick, so nothing is jumped over.
const STEPS: u32 = 4;
const LIFE: u32 = 60;
/// Explosion power: breaks blocks about 3 to 4 away at most.
const POWER: f32 = 2.5;
const BOSS_DAMAGE: f32 = 80.0;
const BOSS_REACH: f64 = 4.0;
/// Players take a fifth of the blast.
const PLAYER_SCALE: f32 = 0.2;
/// Shots in flight at once, for the frame rate.
const MAX_SHOTS: usize = 8;
const GLOW: [f32; 3] = [1.0, 0.45, 0.05];
const CORE: [f32; 3] = [1.0, 0.95, 0.5];

struct Shot {
    at: [f64; 3],
    step: [f64; 3],
    owner: Option<u32>,
    dimension: String,
    age: u32,
}

#[derive(Default)]
pub(super) struct Launcher {
    shots: Vec<Shot>,
    /// Set only while one of its own shots is bursting.
    bursting: bool,
}

impl Launcher {
    pub(super) fn player_damage_scale(&self) -> f32 {
        if self.bursting { PLAYER_SCALE } else { 1.0 }
    }
}

impl Game<'_> {
    pub(super) fn use_tnt_launcher(&mut self) -> bool {
        if self.spectator() || self.cooldowns.is_on_cooldown(ITEM) {
            return false;
        }
        let Some((from, yaw, pitch)) = self.player.as_ref().map(|p| (p.position, p.yaw, p.pitch))
        else {
            return false;
        };
        self.add_cooldown(Arc::from(ITEM), COOLDOWN);
        self.swing_arm();
        if self.remote.is_some() {
            return true;
        }
        if self.launcher.shots.len() >= MAX_SHOTS {
            self.launcher.shots.remove(0);
        }
        let dir = view_vector(yaw, pitch);
        let at = [from.x, from.y + 1.5, from.z];
        self.launcher.shots.push(Shot {
            at,
            step: dir.map(|d| d * SPEED / f64::from(STEPS)),
            owner: self.lan_acting,
            dimension: self.dim.id().to_string(),
            age: 0,
        });
        self.audio.play(
            "minecraft:entity.firework_rocket.launch",
            Some(at),
            1.5,
            0.6,
        );
        true
    }

    /// The server's part, every tick.
    pub(super) fn tick_tnt_launcher(&mut self) {
        if self.launcher.shots.is_empty() {
            return;
        }
        let dimension = self.dim.id().to_string();
        for mut shot in std::mem::take(&mut self.launcher.shots) {
            if shot.dimension != dimension {
                self.launcher.shots.push(shot);
                continue;
            }
            shot.age += 1;
            let mut hit = shot.age > LIFE;
            for _ in 0..STEPS {
                if hit {
                    break;
                }
                let next: [f64; 3] = std::array::from_fn(|i| shot.at[i] + shot.step[i]);
                if self.tnt_shot_blocked(next) {
                    // Bursts just short of the wall.
                    hit = true;
                } else {
                    shot.at = next;
                    hit = self.mobs.iter().any(|m| shot_target(m) && touches(m, next));
                }
            }
            if hit {
                self.tnt_shot_burst(&shot);
            } else {
                self.vira_dust(shot.at, GLOW, 0.2, 4);
                self.vira_dust(shot.at, CORE, 0.05, 2);
                self.launcher.shots.push(shot);
            }
        }
    }

    fn tnt_shot_blocked(&self, at: [f64; 3]) -> bool {
        let [x, y, z] = at.map(|v| v.floor() as i32);
        let state = self.world.block(x, y, z);
        let block = self.res.facts().get(state);
        block.full_collision || block.legacy_solid
    }

    fn tnt_shot_burst(&mut self, shot: &Shot) {
        let center = shot.at;
        // Where its thrower may not build, nothing breaks.
        let block = center.map(|v| v.floor() as i32);
        let interaction = if self.block_action_restricted(block) {
            BlockInteraction::Keep
        } else {
            BlockInteraction::DestroyWithDecay
        };
        self.launcher.bursting = true;
        let burst = self.server_explode(center, POWER, interaction, false);
        self.launcher.bursting = false;
        if let Err(error) = burst {
            log::warn!("TNT launcher burst failed: {error}");
        }
        let bosses: Vec<u32> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && super::mutant::is_mutant_boss(m))
            .filter(|m| {
                let reach = BOSS_REACH + f64::from(m.width()) * 0.5;
                let y = m.position.y + f64::from(m.height()) * 0.5;
                (m.position.x - center[0]).powi(2)
                    + (y - center[1]).powi(2)
                    + (m.position.z - center[2]).powi(2)
                    <= reach * reach
            })
            .map(|m| m.id)
            .collect();
        for id in bosses {
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                m.ai.last_hurt_by_player = 100;
                self.last_hurt_by_player.insert(id, shot.owner);
            }
            self.mob_hits_mob(id, BOSS_DAMAGE, Damage::player(center));
        }
    }
}

fn shot_target(m: &Mob) -> bool {
    m.alive()
        && !matches!(
            mutant::kind_of(m),
            Some(Kind::ViraBot | Kind::TamedMinion | Kind::TamedSpiderPig | Kind::TamedDog)
        )
}

fn touches(m: &Mob, at: [f64; 3]) -> bool {
    let half = f64::from(m.width()) * 0.5 + 0.3;
    (at[0] - m.position.x).abs() <= half
        && (at[2] - m.position.z).abs() <= half
        && at[1] >= m.position.y - 0.3
        && at[1] <= m.position.y + f64::from(m.height()) + 0.3
}
