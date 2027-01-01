//! Milestone-night dread: the window darkens its sky and closes its fog on
//! those nights and near the Mutant Warden or Wither, and the server leaves
//! distant roars and small traces beforehand. Nothing built is ever touched.

use super::{Dim, Game};
use horizon_client::environment::Sky;
use horizon_client::mobs::mutant::{self, Kind};
use horizon_client::particles::{ParticleOptions, ParticleType};
use horizon_core::random::RandomSource;

/// A boss this close darkens the world.
const NEAR: f64 = 48.0;
/// The change in darkness per tick: five seconds from none to full.
const FADE: f32 = 0.01;

impl Game<'_> {
    /// Night number if it is one of the milestones and at least dusk.
    fn dread_night(&self, from: i64) -> bool {
        let night = self.world.day_time.div_euclid(24000) + 1;
        let time = self.world.day_time.rem_euclid(24000);
        self.dim == Dim::Overworld
            && (from..=23000).contains(&time)
            && mutant::is_milestone_night(night)
    }

    /// The window's side: eases the darkness in and out.
    pub(super) fn tick_horror(&mut self) {
        let boss_near = self.player.as_ref().is_some_and(|p| {
            self.mobs.iter().any(|m| {
                m.alive()
                    && matches!(mutant::kind_of(m), Some(Kind::Warden | Kind::Wither))
                    && m.position.distance_squared(p.position) < NEAR * NEAR
            })
        });
        let target: f32 = if boss_near || self.dread_night(13000) {
            1.0
        } else {
            0.0
        };
        self.horror += (target - self.horror).clamp(-FADE, FADE);
        self.tick_night_dread();
        self.tick_heartbeat();
    }

    /// Any survival night in the Overworld: now and then, something is heard
    /// close by. About once a minute, quiet and low.
    fn tick_night_dread(&mut self) {
        const CUES: [(&str, f32); 6] = [
            ("minecraft:ambient.cave", 0.8),
            ("minecraft:entity.warden.nearby_close", 0.6),
            ("minecraft:entity.enderman.stare", 0.5),
            ("minecraft:entity.zombie.ambient", 0.5),
            ("minecraft:entity.wither.ambient", 0.5),
            ("minecraft:block.sculk_shrieker.shriek", 0.6),
        ];
        let time = self.world.day_time.rem_euclid(24000);
        if self.dim != Dim::Overworld
            || self.creative
            || self.ui.difficulty == 0
            || !(13500..=22500).contains(&time)
            || self.world.random.next_int_bound(1200).unwrap_or(1) != 0
        {
            return;
        }
        let Some(p) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let angle = self.world.random.next_double() * std::f64::consts::TAU;
        let at = [p.x + angle.cos() * 9.0, p.y + 1.0, p.z + angle.sin() * 9.0];
        let cue = self.world.random.next_int_bound(6).unwrap_or(0) as usize;
        let (name, pitch) = CUES[cue % 6];
        self.audio.play(name, Some(at), 0.6, pitch);
    }

    /// Darkens the sky and pulls the fog in; costs nothing on the GPU.
    pub(super) fn horror_sky(&self, sky: &mut Sky) {
        if self.dim == Dim::Ruins {
            // A starless violet night with the fog close in.
            sky.sky_color = sky.sky_color.map(|c| c * 0.12);
            sky.fog_color = [0.09, 0.02, 0.11];
            sky.fog_start = 14.0;
            sky.fog_end = 80.0;
            sky.star_brightness = 0.0;
            return;
        }
        let h = self.horror;
        if h <= 0.0 {
            return;
        }
        let toward = |c: f32, to: f32| c + (to - c) * h;
        sky.sky_color = sky.sky_color.map(|c| toward(c, c * 0.35));
        sky.fog_color = [
            toward(sky.fog_color[0], sky.fog_color[0] * 0.55),
            toward(sky.fog_color[1], sky.fog_color[1] * 0.35),
            toward(sky.fog_color[2], sky.fog_color[2] * 0.4),
        ];
        sky.fog_start = toward(sky.fog_start, sky.fog_start.min(6.0));
        sky.fog_end = toward(sky.fog_end, sky.fog_end.min(72.0));
        sky.star_brightness = toward(sky.star_brightness, sky.star_brightness * 0.3);
    }

    /// The server's side, once a second: a roar and a trace 25 to 40 blocks
    /// away, about every half minute from dusk of a milestone night.
    pub(super) fn tick_horror_traces(&mut self) {
        if self.ui.difficulty == 0
            || !self.dread_night(11500)
            || self.world.random.next_int_bound(30).unwrap_or(1) != 0
        {
            return;
        }
        let Some(origin) = self
            .level_players()
            .iter()
            .find(|p| p.alive && !p.spectator)
            .map(|p| p.position)
        else {
            return;
        };
        let Some(at) = self.mutant_spot(origin, 25.0, 15.0, true) else {
            return;
        };
        const ROARS: [&str; 4] = [
            "minecraft:entity.ravager.roar",
            "minecraft:entity.warden.roar",
            "minecraft:entity.zombie.ambient",
            "minecraft:ambient.cave",
        ];
        let roar = self.world.random.next_int_bound(4).unwrap_or(0) as usize;
        self.audio.play(ROARS[roar % 4], Some(at), 3.0, 0.6);
        for (kind, spread, count) in [
            (ParticleType::LargeSmoke, [1.2, 0.4, 1.2], 30),
            (ParticleType::Poof, [2.0, 0.1, 2.0], 12),
        ] {
            let options = ParticleOptions::simple(kind);
            let spot = [at[0], at[1] + 0.3, at[2]];
            self.particles
                .send_particles(&options, spot, spread, 0.01, count);
            self.lan_level_particles(&options, spot, spread, 0.01, count, None);
        }
        // Something trampled the wild grass there. Only plants that grew by
        // themselves and drop nothing of worth: never a build.
        if !self.ui.rules.bool("mob_griefing") {
            return;
        }
        let [x, y, z] = at.map(|c| c.floor() as i32);
        for dx in -1..=1 {
            for dz in -1..=1 {
                let pos = [x + dx, y, z + dz];
                let state = self.world.block(pos[0], pos[1], pos[2]);
                if matches!(
                    &*self.res.facts().get(state).name,
                    "minecraft:short_grass" | "minecraft:fern"
                ) && let Err(error) = self.destroy_block_dropping(pos)
                {
                    log::debug!("Trace failed: {:?}", error.message);
                }
            }
        }
    }
}
