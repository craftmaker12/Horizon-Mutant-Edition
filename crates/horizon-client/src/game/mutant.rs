//! The game's side of the mutants (`mobs/mutant.rs`): summoning them, carrying
//! out their attacks, the noise they hear, their loot and their items.

use super::explosion::BlockInteraction;
use super::{Game, dispenser, view_vector};
use horizon_client::items::ItemStack;
use horizon_client::mobs::mutant::{self, Action, Kind};
use horizon_client::mobs::{Damage, DamageKind, Species, Who, brute};
use horizon_client::projectiles::{Projectile, ProjectileKind};
use horizon_core::geometry::Vec3;
use horizon_core::random::RandomSource;

/// Read from `horizon-mutants.json` in the game folder.
#[derive(Clone, Copy, Debug)]
pub(super) struct Config {
    noise_radius: f64,
    terrain_damage: bool,
}

fn config() -> Config {
    static CONFIG: std::sync::OnceLock<Config> = std::sync::OnceLock::new();
    *CONFIG.get_or_init(|| {
        let json: serde_json::Value = std::fs::read("horizon-mutants.json")
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Config {
            noise_radius: json["noise_radius"].as_f64().unwrap_or(24.0),
            terrain_damage: json["creeper_terrain_damage"].as_bool().unwrap_or(true),
        }
    })
}

pub(super) fn is_mutant_boss(m: &horizon_client::mobs::Mob) -> bool {
    brute::is_brute(m) || mutant::kind_of(m).is_some_and(Kind::is_boss)
}

impl Game<'_> {
    /// Summons a mutant. False in peaceful or without its base mob.
    pub(super) fn summon_mutant(&mut self, kind: Kind, at: [f64; 3]) -> Option<u32> {
        if self.ui.difficulty == 0 && !matches!(kind, Kind::TamedMinion | Kind::VoidOrb) {
            return None;
        }
        let id = self.spawn_mob(kind.base(), at, true)?;
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
            mutant::transform(m, kind);
        }
        Some(id)
    }

    fn count_kind(&self, kind: Kind) -> usize {
        self.mobs
            .iter()
            .filter(|m| m.alive() && !m.removed && mutant::kind_of(m) == Some(kind))
            .count()
    }

    pub(super) fn mutant_action(&mut self, mob: u32, at: [f64; 3], action: Action) {
        match action {
            Action::Strike {
                radius,
                damage,
                push,
                lift,
            } => self.brute_strike(mob, at, radius, damage, push, lift),
            Action::Volley { from, target } => self.mutant_volley(mob, from, target),
            Action::Blast { radius } => self.mutant_blast(at, radius),
            Action::Minions => {
                for [dx, dz] in [[1.5, 0.0], [-1.0, 1.3], [-1.0, -1.3]] {
                    if self.count_kind(Kind::Minion) < 6 {
                        self.summon_mutant(Kind::Minion, [at[0] + dx, at[1] + 0.5, at[2] + dz]);
                    }
                }
            }
            Action::Shadows => {
                for [dx, dz] in [[3.0, 1.0], [-3.0, -1.0]] {
                    if self.count_kind(Kind::Shadow) < 2 {
                        self.summon_mutant(Kind::Shadow, [at[0] + dx, at[1], at[2] + dz]);
                    }
                }
            }
            Action::Throw { from, target } => {
                // Torn from the soft ground underfoot, where that is allowed.
                self.mutant_break(
                    [
                        at[0].floor() as i32,
                        at[1].floor() as i32 - 1,
                        at[2].floor() as i32,
                    ],
                    0.8,
                );
                if let Some(id) = self.summon_mutant(Kind::Boulder, from)
                    && let Some(m) = self.mobs.iter_mut().find(|m| m.id == id)
                {
                    m.extra.mutant.flight = mutant::throw_velocity(from, target);
                }
            }
            Action::Scream { radius } => self.mutant_scream(at, radius),
            Action::Smash { pos } => {
                for dy in 0..4 {
                    self.mutant_break([pos[0], pos[1] + dy, pos[2]], 2.0);
                }
            }
            Action::Pull { radius, strength } => self.mutant_pull(at, radius, strength),
            Action::SonicBeam { from, target } => self.mutant_beam(mob, from, target),
            Action::Skulls {
                from,
                target,
                count,
            } => self.mutant_skulls(mob, from, target, count),
            Action::Guards => self.mutant_guards(at),
            Action::Spit {
                from,
                target,
                friendly,
            } => {
                if let Some(id) = self.summon_mutant(Kind::Web, from)
                    && let Some(m) = self.mobs.iter_mut().find(|m| m.id == id)
                {
                    m.extra.mutant.flight = mutant::throw_velocity(from, target);
                    m.extra.mutant.friendly = friendly;
                }
            }
            Action::Web { pos, friendly } => self.mutant_web(pos, friendly),
            Action::Fireball { from, target } => self.wildfire_fireball(mob, from, target),
            Action::FireShock { radius, damage } => {
                self.wildfire_shock(mob, at, radius, damage);
            }
            Action::Maul {
                target,
                damage,
                heal,
            } => self.beast_maul(mob, target, damage, heal),
            Action::Bite {
                radius,
                damage,
                bleed,
            } => self.beast_bite(mob, at, radius, damage, bleed),
            Action::Howl { at: prey } => self.beast_howl(at, prey),
            Action::VoidBurst { pos, ahead } => self.void_burst(mob, pos, ahead),
            Action::Potion { target } => self.mutant_potion(target),
            Action::Finish => {
                self.mob_hits_mob(
                    mob,
                    10_000.0,
                    Damage {
                        kind: DamageKind::GenericKill,
                        attacker: None,
                        from: None,
                    },
                );
            }
        }
    }

    /// The warden's beam: everyone near the line, through walls and armour.
    fn mutant_beam(&mut self, mob: u32, from: [f64; 3], target: [f64; 3]) {
        let a = Vec3::new(from[0], from[1], from[2]);
        let d = [0, 1, 2].map(|i| target[i] - from[i]);
        let length = d.iter().map(|v| v * v).sum::<f64>().max(0.01);
        let beam = move |g: &mut Self| {
            let spared = g.creative || g.spectator();
            let Some(p) = g.player.as_ref() else {
                return;
            };
            let to = [
                p.position.x - a.x,
                p.position.y + 1.0 - a.y,
                p.position.z - a.z,
            ];
            let t = ((to[0] * d[0] + to[1] * d[1] + to[2] * d[2]) / length).clamp(0.0, 1.0);
            let off: f64 = (0..3).map(|i| (to[i] - d[i] * t).powi(2)).sum();
            if spared || off > 1.8 * 1.8 {
                return;
            }
            if g.mob_hits_player_caused(14.0, from, "minecraft:sonic_boom", Some(mob)) {
                g.knock_back_player(2.0, -d[0], -d[2]);
            }
        };
        beam(self);
        self.each_guest_hit(beam);
    }

    /// Explosive skulls fanned around the line to the target.
    fn mutant_skulls(&mut self, mob: u32, from: [f64; 3], target: [f64; 3], count: u8) {
        let [dx, dy, dz] = [0, 1, 2].map(|i| target[i] - from[i]);
        for n in 0..count {
            let turn = (f64::from(n) - f64::from(count - 1) / 2.0) * 0.2;
            let (sin, cos) = turn.sin_cos();
            let dir = [dx * cos - dz * sin, dy, dx * sin + dz * cos];
            let mut skull = Projectile::new(
                ProjectileKind::WitherSkull { dangerous: false },
                Vec3::new(from[0], from[1], from[2]),
                Some(Who::Mob(mob)),
            );
            skull.shoot(&mut self.world.random, dir, 1.0, 0.0);
            self.add_projectile(skull);
        }
    }

    /// One small fireball of the wildfire's burst.
    fn wildfire_fireball(&mut self, mob: u32, from: [f64; 3], target: [f64; 3]) {
        let dir = [0, 1, 2].map(|i| target[i] - from[i]);
        let ball = Projectile::fireball(
            ProjectileKind::SmallFireball,
            Vec3::new(from[0], from[1], from[2]),
            Some(Who::Mob(mob)),
            dir,
        );
        self.add_projectile(ball);
    }

    /// The wildfire's slam: every player it hurts is thrown back and set
    /// alight. A raised shield turns both away.
    fn wildfire_shock(&mut self, mob: u32, at: [f64; 3], radius: f64, damage: f32) {
        let shock = move |g: &mut Self| {
            let spared = g.creative || g.spectator();
            let Some(p) = g.player.as_ref() else {
                return;
            };
            let from = Vec3::new(at[0], at[1], at[2]);
            if spared || p.position.distance_squared(from) > radius * radius {
                return;
            }
            let (dx, dz) = (from.x - p.position.x, from.z - p.position.z);
            if !g.mob_hits_player_caused(damage, at, "minecraft:mob_attack", Some(mob)) {
                return;
            }
            g.knock_back_player(1.6, dx, dz);
            if let Some(p) = g.player.as_mut() {
                p.velocity.y = 0.5;
                if let Err(e) = p.ignite_for_ticks(100) {
                    log::warn!("Wildfire shockwave: {e}");
                }
            }
        };
        shock(self);
        self.each_guest_hit(shock);
    }

    /// Two wither skeletons, never more than four around.
    fn mutant_guards(&mut self, at: [f64; 3]) {
        let centre = Vec3::new(at[0], at[1], at[2]);
        let mut near = self
            .mobs
            .iter()
            .filter(|m| {
                m.alive()
                    && m.species() == Species::WitherSkeleton
                    && mutant::kind_of(m).is_none()
                    && m.position.distance_squared(centre) < 400.0
            })
            .count();
        for dx in [2.0, -2.0] {
            if near < 4 && self.ui.difficulty != 0 {
                self.spawn_mob_spawned("wither_skeleton", [at[0] + dx, at[1], at[2]]);
                near += 1;
            }
        }
    }

    /// The witch's potion: poison and slowness around where it lands.
    fn mutant_potion(&mut self, at: [f64; 3]) {
        let centre = Vec3::new(at[0], at[1], at[2]);
        self.death_poof(at, 1.5, 0.5);
        self.audio
            .play("minecraft:entity.splash_potion.break", Some(at), 1.0, 0.8);
        let splash = move |g: &mut Self| {
            let near = g
                .player
                .as_ref()
                .is_some_and(|p| p.position.distance_squared(centre) <= 9.0);
            if near && !g.creative && !g.spectator() {
                g.give_player_effect("minecraft:poison", 100, 0);
                g.give_player_effect("minecraft:slowness", 80, 1);
            }
        };
        splash(self);
        self.each_guest_hit(splash);
    }

    /// Slows whoever the web meant, and leaves a cobweb where mobs may.
    fn mutant_web(&mut self, pos: [f64; 3], friendly: bool) {
        let centre = Vec3::new(pos[0], pos[1], pos[2]);
        if friendly {
            let caught: Vec<u32> = self
                .mobs
                .iter()
                .filter(|m| m.alive() && m.hostile() && mutant::kind_of(m).is_none())
                .filter(|m| m.position.distance_squared(centre) < 6.0)
                .map(|m| m.id)
                .collect();
            for id in caught {
                if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                    m.add_effect("minecraft:slowness", 100, 2);
                }
                self.mob_hits_mob(id, 4.0, Damage::of(DamageKind::MobAttack));
            }
        } else {
            let web = move |g: &mut Self| {
                let near = g
                    .player
                    .as_ref()
                    .is_some_and(|p| p.position.distance_squared(centre) < 6.0);
                if near && !g.creative && !g.spectator() {
                    g.give_player_effect("minecraft:slowness", 60, 2);
                }
            };
            web(self);
            self.each_guest_hit(web);
        }
        let at = [0, 1, 2].map(|i| pos[i].floor() as i32);
        let state = self.world.block(at[0], at[1], at[2]);
        if !friendly && self.ui.rules.bool("mob_griefing") && self.res.facts().is_air(state) {
            if let Err(error) = self.set_state_named(at, "minecraft:cobweb", &[]) {
                log::warn!("Web failed: {error}");
            }
        }
    }

    /// Breaks a weak block (hardness up to `limit`) if mobs may grief.
    fn mutant_break(&mut self, pos: [i32; 3], limit: f32) {
        if !self.ui.rules.bool("mob_griefing") {
            return;
        }
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let facts = self.res.facts();
        let hardness = facts.get(state).hardness;
        if facts.is_air(state) || !(0.0..=limit).contains(&hardness) {
            return;
        }
        let _ = self.destroy_block_dropping(pos);
    }

    fn mutant_arrow(
        &mut self,
        from: [f64; 3],
        dir: [f64; 3],
        owner: Who,
        damage: f64,
        speed: f32,
    ) {
        let mut arrow = Projectile::new(
            ProjectileKind::Arrow {
                base_damage: damage,
                critical: false,
                effect: None,
            },
            Vec3::new(from[0], from[1], from[2]),
            Some(owner),
        );
        if owner == Who::Player {
            arrow.guest = self.lan_acting;
        }
        arrow.shoot(&mut self.world.random, dir, speed.into(), 1.0);
        self.add_projectile(arrow);
    }

    /// Five arrows fanned around the line to the target.
    fn fan(&mut self, from: [f64; 3], dir: [f64; 3], owner: Who, damage: f64) {
        for step in -2..=2 {
            let (sin, cos) = (f64::from(step) * 0.11).sin_cos();
            let turned = [
                dir[0] * cos - dir[2] * sin,
                dir[1],
                dir[0] * sin + dir[2] * cos,
            ];
            self.mutant_arrow(from, turned, owner, damage, 2.2);
        }
    }

    fn mutant_volley(&mut self, mob: u32, from: [f64; 3], target: [f64; 3]) {
        let [dx, dy, dz] = [0, 1, 2].map(|i| target[i] - from[i]);
        // Aimed a little high for the drop.
        let dir = [dx, dy + dx.hypot(dz) * 0.08, dz];
        self.fan(from, dir, Who::Mob(mob), 1.6);
    }

    fn mutant_blast(&mut self, at: [f64; 3], radius: f32) {
        if radius <= 0.0 {
            self.death_poof(at, 0.6, 0.8);
            self.audio
                .play("minecraft:entity.generic.explode", Some(at), 0.8, 1.6);
            return;
        }
        let breaks = config().terrain_damage && self.ui.rules.bool("mob_griefing");
        let interaction = if breaks {
            BlockInteraction::DestroyWithDecay
        } else {
            BlockInteraction::Keep
        };
        let centre = [at[0], at[1] + 0.8, at[2]];
        if let Err(error) = self.server_explode(centre, radius, interaction, false) {
            log::warn!("Mutant blast failed: {error}");
        }
    }

    fn mutant_scream(&mut self, at: [f64; 3], radius: f64) {
        let scream = move |g: &mut Self| {
            let near = g.player.as_ref().is_some_and(|p| {
                p.position.distance_squared(Vec3::new(at[0], at[1], at[2])) <= radius * radius
            });
            if near {
                g.give_player_effect("minecraft:darkness", 100, 0);
                g.give_player_effect("minecraft:slowness", 80, 1);
            }
        };
        scream(self);
        self.each_guest_hit(scream);
    }

    /// Drags players and lesser mobs inwards, a tug every fourth tick.
    fn mutant_pull(&mut self, at: [f64; 3], radius: f64, strength: f64) {
        if self.world.game_time % 4 != 0 {
            return;
        }
        let centre = Vec3::new(at[0], at[1], at[2]);
        let pull = move |g: &mut Self| {
            let spared = g.creative || g.spectator();
            let Some(p) = g.player.as_ref() else {
                return;
            };
            if spared || p.position.distance_squared(centre) > radius * radius {
                return;
            }
            let (dx, dz) = (p.position.x - centre.x, p.position.z - centre.z);
            g.knock_back_player(strength * 3.0, dx, dz);
        };
        pull(self);
        self.each_guest_hit(pull);
        for m in &mut self.mobs {
            let d = m.position.distance_squared(centre);
            if d > 0.5 && d <= radius * radius && !is_mutant_boss(m) {
                let k = strength * 3.0 / d.sqrt();
                m.velocity.x += (centre.x - m.position.x) * k;
                m.velocity.z += (centre.z - m.position.z) * k;
            }
        }
    }

    /// Sprinting, mining and fighting are heard by mutants within reach.
    pub(super) fn tick_mutant_noise(&mut self) {
        if self.world.game_time % 5 != 0 || !self.mobs.iter().any(is_mutant_boss) {
            return;
        }
        let mut noises = Vec::new();
        // The warden also feels every footfall that is not sneaked.
        let mut steps = Vec::new();
        let mut listen = |g: &mut Self| {
            let now = g.world.game_time;
            let fought = g.combat.last_hurt_mob.is_some_and(|(_, at)| now - at < 10);
            if g.creative || g.spectator() {
                return;
            }
            if let Some(p) = g.player.as_ref()
                && (p.sprinting || g.mining.is_some() || fought)
            {
                noises.push([p.position.x, p.position.y, p.position.z]);
            } else if let Some(p) = g.player.as_ref()
                && !p.shift_key_down
                && p.velocity.x.hypot(p.velocity.z) > 0.02
            {
                steps.push([p.position.x, p.position.y, p.position.z]);
            }
        };
        listen(self);
        self.each_guest_hit(&mut listen);
        let radius = config().noise_radius;
        for m in self.mobs.iter_mut().filter(|m| is_mutant_boss(m)) {
            let warden = mutant::kind_of(m) == Some(Kind::Warden);
            let (reach, steps) = if warden {
                (radius * 1.7, steps.as_slice())
            } else {
                (radius, &[][..])
            };
            for at in noises.iter().chain(steps) {
                if m.distance_sqr(Vec3::new(at[0], at[1], at[2])) <= reach * reach {
                    let age = m.age;
                    m.extra.mutant.tactics.hear(*at, age);
                }
            }
        }
    }

    /// The Mutant Warden feels the same vibrations a sculk sensor does.
    /// Those at its own feet are its own.
    pub(super) fn mutant_vibration(&mut self, index: usize, pos: impl Into<[f64; 3]>) {
        let at = pos.into();
        let m = &mut self.mobs[index];
        let d = m.distance_sqr(Vec3::new(at[0], at[1], at[2]));
        if (16.0..=40.0 * 40.0).contains(&d) {
            let age = m.age;
            m.extra.mutant.tactics.hear(at, age);
        }
    }

    /// Right-click with a spawn egg on a block.
    pub(super) fn use_mutant_egg(&mut self, stack: &ItemStack, kind: Kind) -> bool {
        let Some(hit) = self.pick() else {
            return false;
        };
        let at = [0, 1, 2].map(|i| f64::from(hit.pos[i] + hit.face[i]));
        if self
            .summon_mutant(kind, [at[0] + 0.5, at[1], at[2] + 0.5])
            .is_none()
        {
            return true;
        }
        self.swing_arm();
        self.stats.add("used", &stack.item, 1);
        if !self.creative {
            self.consume_held();
        }
        true
    }

    /// The Ribcage Bow looses a fan of arrows; the Endersoul Hand throws a
    /// swift void pearl that carries its owner along.
    pub(super) fn use_mutant_relic(&mut self, stack: &ItemStack, pearl: bool) -> bool {
        if self.spectator() {
            return false;
        }
        let Some((position, yaw, pitch)) =
            self.player.as_ref().map(|p| (p.position, p.yaw, p.pitch))
        else {
            return false;
        };
        self.apply_use_cooldown(stack);
        self.swing_arm();
        self.stats.add("used", &stack.item, 1);
        if self.remote.is_some() {
            return true;
        }
        let from = [position.x, position.y + 1.5, position.z];
        let dir = view_vector(yaw, pitch);
        if pearl {
            let mut p = Projectile::new(
                ProjectileKind::EnderPearl,
                Vec3::new(from[0], from[1], from[2]),
                Some(Who::Player),
            );
            p.guest = self.lan_acting;
            p.shoot(&mut self.world.random, dir, 2.6, 0.0);
            self.add_projectile(p);
            self.audio
                .play("minecraft:entity.enderman.teleport", Some(from), 1.0, 0.8);
        } else {
            // Three arrows, tight and fast.
            for step in -1..=1 {
                let (sin, cos) = (f64::from(step) * 0.09).sin_cos();
                let turned = [
                    dir[0] * cos - dir[2] * sin,
                    dir[1],
                    dir[0] * sin + dir[2] * cos,
                ];
                self.mutant_arrow(from, turned, Who::Player, 3.0, 3.4);
            }
            self.audio
                .play("minecraft:entity.arrow.shoot", Some(from), 1.0, 0.7);
        }
        true
    }

    /// What a mutant leaves when it dies for good.
    pub(super) fn mutant_loot(&mut self, kind: Kind, pos: [f64; 3], xp_taken: bool) {
        let drops: &[(&str, u32)] = match kind {
            Kind::Skeleton => {
                self.audio
                    .play("minecraft:entity.skeleton.death", Some(pos), 1.5, 0.4);
                self.death_poof(pos, 1.5, 3.0);
                // Bone fragments flung in every direction.
                for _ in 0..10 {
                    let fling = [0.0, 0.0, 0.0].map(|_: f64| 0.0);
                    let mut velocity = fling;
                    velocity[0] = (self.world.random.next_double() - 0.5) * 0.8;
                    velocity[1] = 0.3 + self.world.random.next_double() * 0.4;
                    velocity[2] = (self.world.random.next_double() - 0.5) * 0.8;
                    let above = [pos[0], pos[1] + 2.0, pos[2]];
                    self.spawn_item(ItemStack::new("minecraft:bone", 1), above, velocity, 20);
                }
                &[("mutant:ribcage_bow", 1), ("mutant:mutant_bone", 4)]
            }
            Kind::Creeper => &[
                ("mutant:creeper_shard", 1),
                ("mutant:creeper_minion_egg", 1),
            ],
            Kind::Enderman => &[("mutant:endersoul_hand", 1)],
            Kind::Warden => &[
                ("mutant:echo_core", 1),
                ("mutant:sculk_heart", 3),
                ("minecraft:echo_shard", 3),
                ("minecraft:sculk_catalyst", 1),
            ],
            Kind::Wither => &[
                ("mutant:mutant_nether_star", 1),
                ("mutant:necrotic_core", 1),
            ],
            Kind::SpiderPig | Kind::TamedSpiderPig => &[("minecraft:string", 3)],
            Kind::Cat => &[("minecraft:string", 2), ("minecraft:rotten_flesh", 2)],
            Kind::Dog => &[("minecraft:bone", 3), ("minecraft:rotten_flesh", 2)],
            Kind::Wildfire => {
                self.audio
                    .play("minecraft:entity.blaze.death", Some(pos), 2.0, 0.5);
                self.death_poof(pos, 1.5, 2.5);
                &[("mutant:wildfire_crown", 1), ("mutant:blazing_core", 1)]
            }
            Kind::Witch => &[
                ("minecraft:fermented_spider_eye", 2),
                ("minecraft:glowstone_dust", 4),
                ("minecraft:redstone", 4),
                ("minecraft:ghast_tear", 1),
            ],
            Kind::Spider => &[("minecraft:string", 6), ("minecraft:spider_eye", 3)],
            Kind::Golem => &[("minecraft:iron_ingot", 8)],
            Kind::Villager => &[("minecraft:emerald", 6)],
            Kind::Herobrine => &[("minecraft:golden_apple", 2)],
            _ => return,
        };
        if !self.ui.rules.bool("mob_drops") {
            return;
        }
        let mut drops = drops.to_vec();
        if kind == Kind::Skeleton {
            // One or two pieces of its armour.
            const ARMOUR: [&str; 4] = [
                "mutant:mutant_skull",
                "mutant:mutant_ribcage",
                "mutant:mutant_greaves",
                "mutant:mutant_boots",
            ];
            let first = self.world.random.next_int_bound(4).unwrap_or(0) as usize;
            drops.push((ARMOUR[first % 4], 1));
            if self.world.random.next_float() < 0.5 {
                drops.push((ARMOUR[(first + 1) % 4], 1));
            }
        }
        if kind == Kind::Wildfire {
            // On top of what any blaze leaves.
            let rods = 3 + self.world.random.next_int_bound(4).unwrap_or(0) as u32;
            drops.push(("minecraft:blaze_rod", rods));
        }
        let dna = match kind {
            Kind::Warden => Some("mutant:dna_warden"),
            Kind::Wither => Some("mutant:dna_wither"),
            Kind::Enderman => Some("mutant:dna_enderman"),
            Kind::Creeper => Some("mutant:dna_creeper"),
            _ => None,
        };
        drops.extend(dna.map(|item| (item, 1)));
        for (item, count) in drops {
            if self.items().get(item).is_some() {
                let stack = ItemStack::new(item, count as _);
                self.spawn_item(stack, pos, dispenser::new_item_motion(), 10);
            }
        }
        if kind == Kind::Wither
            && self.world.random.next_float() < super::scepter::DROP_CHANCE
            && self.items().get(super::scepter::ITEM).is_some()
        {
            let stack = ItemStack::new(super::scepter::ITEM, 1);
            self.spawn_item(stack, pos, dispenser::new_item_motion(), 10);
        }
        if kind == Kind::Wither
            && self.world.random.next_float() < super::viraband::DROP_CHANCE
            && self.items().get(super::viraband::ITEM).is_some()
        {
            let stack = ItemStack::new(super::viraband::ITEM, 1);
            self.spawn_item(stack, pos, dispenser::new_item_motion(), 10);
        }
        if !xp_taken && kind.is_boss() {
            self.spawn_orbs(pos, 100);
        }
    }
}
