//! The game's side of the Mutant Brute (`mobs/brute.rs`): summoning it, its
//! minions and what its blows do to every player.
use super::Game;
use horizon_core::geometry::Vec3;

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
}
