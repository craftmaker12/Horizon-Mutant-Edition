//! Mutant DNA and gene splicing: vials from bosses, injected at the Alchemy
//! Lab Table into up to three mutations, kept in `horizon-genes.json` beside
//! the world. Abilities are fired by tapping sneak twice.

use super::{Game, view_vector};
use horizon_client::items::ItemStack;
use horizon_client::mobs::Damage;
use horizon_client::text::Text;
use horizon_core::geometry::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

const FILE: &str = "horizon-genes.json";
const MAX_MUTATIONS: u32 = 3;
const DOUBLE_TAP: u64 = 8;
const BLINK_RANGE: f64 = 12.0;
pub(super) const WARDEN: u8 = 1;
pub(super) const BRUTE: u8 = 2;
pub(super) const ENDERMAN: u8 = 4;
pub(super) const CREEPER: u8 = 8;
const WITHER: u8 = 16;
/// Enderman + Creeper.
const VOID_DETONATION: u8 = 1;
/// Warden + Brute.
const ABYSSAL_TREMOR: u8 = 2;

const SAMPLES: [(&str, u8, &str); 5] = [
    ("mutant:dna_warden", WARDEN, "Warden Vocal Core"),
    ("mutant:dna_brute", BRUTE, "Brute Seismic Tendons"),
    ("mutant:dna_enderman", ENDERMAN, "Enderman Void Blood"),
    ("mutant:dna_creeper", CREEPER, "Creeper Volatile Heart"),
    ("mutant:dna_wither", WITHER, "Wither Marrow"),
];

fn sample(item: &str) -> Option<(u8, &'static str)> {
    SAMPLES.iter().find(|s| s.0 == item).map(|s| (s.1, s.2))
}

fn chimera_of(a: u8, b: u8) -> Option<(u8, &'static str)> {
    match a | b {
        x if x == ENDERMAN | CREEPER => Some((VOID_DETONATION, "Void Detonation")),
        x if x == WARDEN | BRUTE => Some((ABYSSAL_TREMOR, "Abyssal Tremor")),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(super) struct Carrier {
    pub mutations: u8,
    pub chimeras: u8,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    players: BTreeMap<String, Carrier>,
    /// "dimension x y z" of a specimen jar to the vial in it.
    #[serde(default)]
    jars: BTreeMap<String, String>,
}

#[derive(Default)]
struct Reflex {
    sneaking: bool,
    tapped: Option<u64>,
    peak: f64,
    airborne: bool,
    active_ready: u64,
    heart_ready: u64,
}

#[derive(Default)]
pub(super) struct Genes {
    root: PathBuf,
    saved: Saved,
    reflexes: HashMap<String, Reflex>,
}

impl Game<'_> {
    fn load_genes(&mut self) {
        if self.genes.root == self.world_root {
            return;
        }
        self.genes = Genes {
            root: self.world_root.clone(),
            saved: std::fs::read(self.world_root.join(FILE))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            reflexes: HashMap::new(),
        };
    }

    fn save_genes(&self) {
        let written = serde_json::to_vec(&self.genes.saved)
            .map_err(std::io::Error::other)
            .and_then(|b| std::fs::write(self.world_root.join(FILE), b));
        if let Err(error) = written {
            log::warn!("Mutations were not saved: {error}");
        }
    }

    /// What the acting player carries.
    pub(super) fn carrier(&self) -> Carrier {
        self.genes
            .saved
            .players
            .get(self.acting_player_name())
            .copied()
            .unwrap_or_default()
    }

    fn gene_say(&mut self, line: impl Into<String>) {
        self.system_message(Text::literal(line.into()));
    }

    /// Right-click on the lab table or a specimen jar.
    pub(super) fn use_gene_block(&mut self, pos: [i32; 3]) -> bool {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let jar = match &*self.res.facts().get(state).name {
            "mutant:specimen_jar" => true,
            "mutant:alchemy_table" => false,
            _ => return false,
        };
        // A client only swings; the server decides.
        if self.remote.is_some() {
            return true;
        }
        self.load_genes();
        let held = self.held().map(|s| s.item.to_string());
        if jar {
            self.use_jar(pos, held.as_deref());
        } else {
            self.use_table(held.as_deref());
        }
        true
    }

    fn use_jar(&mut self, pos: [i32; 3], held: Option<&str>) {
        let key = format!("{} {} {} {}", self.dim.id(), pos[0], pos[1], pos[2]);
        let stored = self.genes.saved.jars.get(&key).cloned();
        match (held, stored) {
            (Some(item), None) if sample(item).is_some() => {
                self.genes.saved.jars.insert(key, item.to_owned());
                if !self.creative {
                    self.consume_held();
                }
                self.gene_say("The sample floats in the jar.");
            }
            (None, Some(item)) => {
                self.genes.saved.jars.remove(&key);
                let at = [0, 1, 2].map(|i| f64::from(pos[i]) + 0.5);
                self.spawn_item(
                    ItemStack::new(item.as_str(), 1),
                    at,
                    super::dispenser::new_item_motion(),
                    0,
                );
            }
            (_, Some(item)) => {
                let name = sample(&item).map_or("something", |s| s.1);
                self.gene_say(format!(
                    "The jar holds: {name}. Use an empty hand to take it."
                ));
            }
            _ => self.gene_say("An empty specimen jar."),
        }
        self.save_genes();
    }

    fn use_table(&mut self, held: Option<&str>) {
        let name = self.acting_player_name().to_owned();
        let mut carrier = self.carrier();
        let Some((bit, title)) = held.and_then(sample) else {
            let active: Vec<&str> = SAMPLES
                .iter()
                .filter(|s| carrier.mutations & s.1 != 0)
                .map(|s| s.2)
                .collect();
            let list = if active.is_empty() {
                "none".into()
            } else {
                active.join(", ")
            };
            self.gene_say(format!(
                "Gene bench. Mutations: {list}. Hold a DNA vial to inject; hold a second in the off hand to fuse. Tap sneak twice to strike."
            ));
            return;
        };
        let other = self
            .offhand
            .as_ref()
            .and_then(|s| sample(&s.item))
            .filter(|(b, _)| *b != bit);
        let fusion = other.and_then(|(b, _)| chimera_of(bit, b).map(|c| (b, c)));
        if other.is_some() && fusion.is_none() {
            self.gene_say("Those two strands reject each other.");
            return;
        }
        let wanted = carrier.mutations | bit | fusion.map_or(0, |f| f.0);
        if wanted.count_ones() > MAX_MUTATIONS {
            self.gene_say("Your body cannot hold more than three mutations.");
            return;
        }
        if wanted == carrier.mutations && fusion.is_none_or(|f| carrier.chimeras & f.1.0 != 0) {
            self.gene_say("That strand is already part of you.");
            return;
        }
        carrier.mutations = wanted;
        let line = if let Some((_, (flag, chimera))) = fusion {
            carrier.chimeras |= flag;
            format!("Chimera trait awakened: {chimera}.")
        } else {
            format!("Mutation awakened: {title}.")
        };
        if !self.creative {
            self.consume_held();
            if fusion.is_some()
                && let Some(stack) = self.offhand.as_mut()
            {
                stack.count = stack.count.saturating_sub(1);
                if stack.count == 0 {
                    self.offhand = None;
                }
            }
        }
        self.genes.saved.players.insert(name, carrier);
        self.save_genes();
        self.gene_say(line);
        self.audio.play(
            "minecraft:entity.warden.heartbeat",
            self.player_at(),
            1.0,
            0.8,
        );
    }

    fn player_at(&self) -> Option<[f64; 3]> {
        self.player
            .as_ref()
            .map(|p| [p.position.x, p.position.y, p.position.z])
    }

    /// Once a tick on the simulating side: reflexes of every player.
    pub(super) fn tick_genes(&mut self) {
        self.load_genes();
        if self.genes.saved.players.is_empty() {
            return;
        }
        if self.serving.is_none() && self.options.dedicated.is_none() {
            self.tick_carrier();
        }
        self.each_guest_hit(Self::tick_carrier);
    }

    fn tick_carrier(&mut self) {
        let carrier = self.carrier();
        if carrier.mutations == 0 || self.spectator() {
            return;
        }
        let Some((y, on_ground, sneaking, health, max)) = self.player.as_mut().map(|p| {
            (
                p.position.y,
                p.ground.on_ground,
                p.shift_key_down,
                p.health.health(),
                p.attribute("minecraft:max_health").unwrap_or(20.0),
            )
        }) else {
            return;
        };
        let now = self.world.game_time as u64;
        let name = self.acting_player_name().to_owned();
        let reflex = self.genes.reflexes.entry(name).or_default();
        let pressed = sneaking && !reflex.sneaking;
        reflex.sneaking = sneaking;
        let mut active = false;
        if pressed {
            if reflex.tapped.is_some_and(|t| now - t <= DOUBLE_TAP) && now >= reflex.active_ready {
                active = true;
                reflex.tapped = None;
            } else {
                reflex.tapped = Some(now);
            }
        }
        // A landing from at least a block up, while sneaking.
        let landed = on_ground && reflex.airborne && reflex.peak - y >= 1.0;
        reflex.peak = if on_ground { y } else { reflex.peak.max(y) };
        reflex.airborne = !on_ground;
        let burst = carrier.mutations & CREEPER != 0
            && health > 0.0
            && f64::from(health) < max * 0.2
            && now >= reflex.heart_ready;
        if burst {
            reflex.heart_ready = now + 1200;
        }
        let blink = carrier.mutations & ENDERMAN != 0;
        let sonic = carrier.mutations & WARDEN != 0;
        // With both, an empty hand screams and a full one blinks.
        let scream = active && sonic && (!blink || self.held().is_none());
        let step = active && blink && !scream;
        if scream || step {
            let name = self.acting_player_name().to_owned();
            if let Some(r) = self.genes.reflexes.get_mut(&name) {
                r.active_ready = now + if scream { 200 } else { 100 };
            }
        }
        if burst {
            self.gene_wave(5.0, 10.0, false);
        }
        if landed && sneaking && carrier.mutations & BRUTE != 0 {
            self.gene_wave(4.5, 7.0, false);
        }
        if scream {
            self.gene_sonic(carrier.chimeras & ABYSSAL_TREMOR != 0);
        }
        if step {
            self.gene_blink(carrier.chimeras & VOID_DETONATION != 0);
        }
    }

    fn hostile_ids(&self, keep: impl Fn(Vec3) -> bool) -> Vec<u32> {
        self.mobs
            .iter()
            .filter(|m| m.alive() && m.hostile() && keep(m.position))
            .map(|m| m.id)
            .collect()
    }

    fn gene_hit(&mut self, id: u32, damage: f32, from: [f64; 3], push: f64) {
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
            m.ai.last_hurt_by_player = 100;
            self.last_hurt_by_player.insert(id, self.lan_acting);
        }
        self.mob_hits_mob(id, damage, Damage::player(from));
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
            let (dx, dz) = (m.position.x - from[0], m.position.z - from[2]);
            let length = dx.hypot(dz).max(0.1);
            m.velocity.x += dx / length * push;
            m.velocity.z += dz / length * push;
            m.velocity.y += push * 0.4;
        }
    }

    /// A shockwave around the acting player.
    fn gene_wave(&mut self, radius: f64, damage: f32, stun: bool) {
        let Some(at) = self.player_at() else {
            return;
        };
        let centre = Vec3::new(at[0], at[1], at[2]);
        for id in self.hostile_ids(|p| p.distance_squared(centre) <= radius * radius) {
            self.gene_hit(id, damage, at, if stun { 0.2 } else { 0.9 });
        }
        self.void_particles(at, radius / 2.0, "minecraft:large_smoke");
        self.audio
            .play("minecraft:entity.generic.explode", Some(at), 0.8, 0.6);
    }

    fn gene_sonic(&mut self, tremor: bool) {
        let Some(at) = self.player_at() else {
            return;
        };
        let look = view_vector(self.yaw, self.pitch);
        let from = [at[0], at[1] + 1.2, at[2]];
        let width = if tremor { 3.5 } else { 1.8 };
        let hit = self.hostile_ids(|p| {
            let to = [p.x - from[0], p.y + 1.0 - from[1], p.z - from[2]];
            let t: f64 = (0..3).map(|i| to[i] * look[i]).sum();
            let off: f64 = (0..3).map(|i| (to[i] - look[i] * t).powi(2)).sum();
            (0.0..=10.0).contains(&t) && off <= width * width
        });
        for id in hit {
            self.gene_hit(id, 12.0, at, if tremor { 0.2 } else { 1.2 });
            if tremor && let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                m.velocity.x = 0.0;
                m.velocity.z = 0.0;
                m.velocity.y = 0.55;
            }
        }
        for i in 1..=5 {
            let d = f64::from(i) * 2.0;
            let p = [0, 1, 2].map(|k| from[k] + look[k] * d);
            self.void_particles(p, 0.2, "minecraft:sculk_soul");
        }
        self.audio
            .play("minecraft:entity.warden.sonic_boom", Some(at), 1.0, 1.0);
    }

    /// Up to twelve blocks along the look, stopping short of walls.
    fn gene_blink(&mut self, detonate: bool) {
        let Some(from) = self.player_at() else {
            return;
        };
        let look = view_vector(self.yaw, 0.0);
        let facts = self.res.facts();
        let open = |p: [f64; 3]| {
            [0.1, 1.5].iter().all(|h| {
                let state = self.world.block(
                    p[0].floor() as i32,
                    (p[1] + h).floor() as i32,
                    p[2].floor() as i32,
                );
                !facts.get(state).full_collision
            })
        };
        let mut to = from;
        for i in 1..=(BLINK_RANGE * 2.0) as u32 {
            let d = f64::from(i) * 0.5;
            let next = [from[0] + look[0] * d, from[1], from[2] + look[2] * d];
            if !open(next) {
                break;
            }
            to = next;
        }
        if to == from {
            return;
        }
        self.void_particles(from, 0.6, "minecraft:portal");
        let permission = self.ui.registries.permission;
        self.ui.registries.permission = 2;
        let outer = self.chat_capture.replace(Vec::new());
        self.run_command(&format!("tp @s {:.3} {:.3} {:.3}", to[0], to[1], to[2]));
        self.chat_capture = outer;
        self.ui.registries.permission = permission;
        self.void_particles(to, 0.6, "minecraft:portal");
        self.audio
            .play("minecraft:entity.enderman.teleport", Some(to), 1.0, 0.7);
        if detonate {
            self.gene_wave(4.0, 8.0, false);
        }
    }
}
