//! Camera jolts for heavy blows, and what the survival furniture does.

use super::{Dim, Game, respawn_anchor::RespawnConfig};
use horizon_client::mobs::brute::{self, BossState, SMASH_WINDUP};
use horizon_client::text::Text;
use std::collections::HashMap;
use std::time::Instant;

/// Jolts are felt within this many blocks.
const FEEL_RANGE: f64 = 24.0;
/// Ticks between two rests on a bench.
const REST_TICKS: u64 = 100;

#[derive(Default)]
pub(super) struct Juice {
    /// Start, degrees and seconds of each fading jolt.
    jolts: Vec<(Instant, f32, f32)>,
    /// Brutes whose current blow has already been felt.
    felt: HashMap<u32, BossState>,
    rested: Option<u64>,
}

impl Game<'_> {
    pub(super) fn jolt(&mut self, degrees: f32, seconds: f32) {
        self.juice.jolts.push((Instant::now(), degrees, seconds));
    }

    /// Jolts the view when a brute's smash or slam lands nearby.
    pub(super) fn tick_juice(&mut self) {
        let Some(from) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let mut hit = false;
        for m in &self.mobs {
            if !brute::is_brute(m) {
                continue;
            }
            let b = &m.extra.brute;
            let t = b.ticks_in_state(m.age);
            let landed = m.alive()
                && match b.state {
                    BossState::MeleeSmash => t >= SMASH_WINDUP,
                    BossState::GroundSlam => m.on_ground && t > 3,
                    _ => false,
                };
            if !landed {
                self.juice.felt.remove(&m.id);
            } else if self.juice.felt.insert(m.id, b.state) != Some(b.state) {
                hit |= m.position.distance_squared(from) <= FEEL_RANGE * FEEL_RANGE;
            }
        }
        if hit {
            self.jolt(2.5, 0.45);
        }
    }

    /// The view's yaw and pitch with the fading jolts, scaled (and switched
    /// off at zero) by Distortion Effects.
    pub(super) fn juiced_view(&mut self, yaw: f32, pitch: f32) -> (f32, f32) {
        if self.juice.jolts.is_empty() {
            return (yaw, pitch);
        }
        let now = Instant::now();
        self.juice
            .jolts
            .retain(|j| now.duration_since(j.0).as_secs_f32() < j.2);
        let (mut dy, mut dp) = (0.0, 0.0);
        for &(start, degrees, seconds) in &self.juice.jolts {
            let t = now.duration_since(start).as_secs_f32();
            let left = 1.0 - t / seconds;
            dy += degrees * left * left * (t * 37.0).sin();
            dp += degrees * left * left * (t * 53.0).cos();
        }
        let scale = (self.settings.file.double("screenEffectScale") as f32).clamp(0.0, 1.0);
        (
            yaw + dy.clamp(-3.0, 3.0) * scale,
            (pitch + dp.clamp(-2.0, 2.0) * scale).clamp(-90.0, 90.0),
        )
    }

    /// Right-click on the war map table or the camp bench.
    pub(super) fn use_furniture(&mut self, pos: [i32; 3]) -> bool {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let bench = match &*self.res.facts().get(state).name {
            "mutant:camp_bench" => true,
            "mutant:war_map_table" => false,
            _ => return false,
        };
        // A client only swings; the server decides.
        if self.remote.is_some() {
            return true;
        }
        if !bench {
            let line = if self.dim == Dim::Overworld {
                let site = super::labs::nearest_site(self.level.seed, pos);
                let far = f64::from(site[0] - pos[0]).hypot(f64::from(site[2] - pos[2]));
                format!(
                    "War map: possible Mutant Lab site at x {} z {} ({far:.0} blocks).",
                    site[0], site[2]
                )
            } else {
                "The war map only charts the Overworld.".into()
            };
            self.system_message(Text::literal(line));
            return true;
        }
        let now = self.world.game_time as u64;
        if self
            .juice
            .rested
            .is_some_and(|t| now.saturating_sub(t) < REST_TICKS)
        {
            return true;
        }
        self.juice.rested = Some(now);
        if let Some(p) = self.player.as_mut() {
            let health = p.health.health();
            if health > 0.0
                && let Err(error) = p.set_health(health + 2.0, false)
            {
                log::warn!("Resting did not heal: {error}");
            }
        }
        let above = [pos[0], pos[1] + 1, pos[2]];
        self.respawn_config = Some(RespawnConfig::wrapped(self.dim, above, self.yaw, true));
        self.system_message(Text::literal("You rest. Forward camp set."));
        true
    }
}
