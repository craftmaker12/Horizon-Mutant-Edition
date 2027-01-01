//! The secret boss hunt and its Mutant Relic, the heartbeat near monsters and
//! the Limitless Awakening at half a heart.

use super::Game;
use horizon_client::items::ItemStack;
use horizon_client::mobs::mutant::{self, Kind};
use horizon_client::mobs::{Mob, Species, brute};
use horizon_client::text::Text;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

const FILE: &str = "horizon-hunt.json";
const RELIC: &str = "mutant:mutant_relic";
const BRUTES: u8 = 3;
/// One of each of these completes the hunt, beside the brutes.
const PREY: [Kind; 13] = [
    Kind::Skeleton,
    Kind::Creeper,
    Kind::Enderman,
    Kind::Warden,
    Kind::Wither,
    Kind::Wildfire,
    Kind::SpiderPig,
    Kind::Cat,
    Kind::Dog,
    Kind::Witch,
    Kind::Spider,
    Kind::Golem,
    Kind::Villager,
];
const HEART_RANGE: f64 = 15.0;
/// Health points (one heart) that wake the player.
const WAKE_AT: f32 = 2.0;
const WAKE_TICKS: i64 = 80;
const WAKE_COOLDOWN: i64 = 6 * 60 * 20;
const WAKE_RADIUS: f64 = 8.0;

/// The world's progress through the hunt.
#[derive(Default, Serialize, Deserialize)]
struct Hunt {
    #[serde(default)]
    brutes: u8,
    #[serde(default)]
    slain: BTreeSet<String>,
    #[serde(default)]
    rewarded: bool,
}

impl Hunt {
    fn complete(&self) -> bool {
        self.brutes >= BRUTES && PREY.iter().all(|k| self.slain.contains(k.name()))
    }
}

#[derive(Default)]
pub(super) struct Secret {
    root: PathBuf,
    hunt: Hunt,
    /// When each player last woke.
    woke: HashMap<String, i64>,
    next_beat: i64,
}

/// What makes the heart race: mutants and bosses, Herobrine among them.
fn dreadful(m: &Mob) -> bool {
    brute::is_brute(m)
        || mutant::kind_of(m).is_some_and(Kind::is_boss)
        || matches!(mutant::kind_of(m), Some(Kind::Cat | Kind::Dog))
        || matches!(
            m.species(),
            Species::Wither | Species::Warden
        )
}

impl Game<'_> {
    pub(super) fn secret_hunt_kill(&mut self, m: &Mob, pos: [f64; 3]) {
        let prey = mutant::kind_of(m).filter(|k| PREY.contains(k));
        if prey.is_none() && !brute::is_brute(m) {
            return;
        }
        if self.secret.root != self.world_root {
            self.secret.root = self.world_root.clone();
            self.secret.hunt = std::fs::read(self.world_root.join(FILE))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
        }
        let hunt = &mut self.secret.hunt;
        match prey {
            Some(kind) => {
                hunt.slain.insert(kind.name().to_owned());
            }
            None => hunt.brutes = hunt.brutes.saturating_add(1),
        }
        let reward = !hunt.rewarded && hunt.complete() && self.items().get(RELIC).is_some();
        if reward {
            self.secret.hunt.rewarded = true;
            let stack = ItemStack::new(RELIC, 1);
            self.spawn_item(stack, pos, super::dispenser::new_item_motion(), 10);
            self.system_message(Text::literal(
                "The hunt is over: the Mutant Relic is yours.".to_owned(),
            ));
        }
        let written = serde_json::to_vec(&self.secret.hunt)
            .map_err(std::io::Error::other)
            .and_then(|b| std::fs::write(self.world_root.join(FILE), b));
        if let Err(error) = written {
            log::warn!("The hunt was not saved: {error}");
        }
    }

    fn has_relic(&self) -> bool {
        self.inventory
            .iter()
            .chain(std::iter::once(&self.offhand))
            .flatten()
            .any(|s| &*s.item == RELIC)
    }

    /// The Mutant Relic's 15% faster attacks.
    pub(super) fn relic_haste(&self) -> f64 {
        if self.has_relic() { 1.15 } else { 1.0 }
    }

    /// A fifth off blasts, and off the magic damage of poison.
    pub(super) fn relic_resist(&self, amount: f32, damage_type: &str) -> f32 {
        let poisoned = damage_type == "minecraft:magic"
            && self.potions.effects.get("minecraft:poison").is_some();
        if (damage_type.contains("explosion") || poisoned) && self.has_relic() {
            amount * 0.8
        } else {
            amount
        }
    }

    /// The window's side: a heartbeat that quickens as a monster nears.
    pub(super) fn tick_heartbeat(&mut self) {
        let now = self.world.game_time;
        if now < self.secret.next_beat && self.secret.next_beat - now <= 40 {
            return;
        }
        let Some(from) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        if self.creative || self.spectator() {
            return;
        }
        // The Ender Dragon lives outside the mob list.
        let dragon = self
            .dragon
            .as_ref()
            .filter(|d| d.health > 0.0)
            .map(|d| d.position);
        let nearest = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.removed && dreadful(m))
            .map(|m| m.position)
            .chain(dragon)
            .map(|p| p.distance_squared(from).sqrt())
            .filter(|d| *d <= HEART_RANGE)
            .min_by(f64::total_cmp);
        if let Some(distance) = nearest {
            // From 8 ticks point blank to 30 at the edge of hearing.
            self.secret.next_beat = now + 8 + (distance / HEART_RANGE * 22.0) as i64;
            let at = [from.x, from.y, from.z];
            self.audio
                .play("minecraft:entity.warden.heartbeat", Some(at), 1.0, 1.0);
        }
    }

    /// The server's side: at one heart, monsters are thrown back for four
    /// seconds, once every six minutes.
    pub(super) fn tick_awakening(&mut self) {
        let mut woke = std::mem::take(&mut self.secret.woke);
        let mut wake = |g: &mut Self| {
            if g.creative || g.spectator() {
                return;
            }
            let Some((at, health)) = g.player.as_ref().map(|p| (p.position, p.health.health()))
            else {
                return;
            };
            if health <= 0.0 {
                return;
            }
            let now = g.world.game_time;
            let name = g.acting_player_name().to_owned();
            let since = woke.get(&name).map(|t| now - t);
            if health <= WAKE_AT && since.is_none_or(|s| !(0..WAKE_COOLDOWN).contains(&s)) {
                woke.insert(name.clone(), now);
                g.give_player_effect("minecraft:glowing", WAKE_TICKS as _, 0);
                g.audio.play(
                    "minecraft:item.totem.use",
                    Some([at.x, at.y, at.z]),
                    0.6,
                    1.4,
                );
                g.system_message(Text::literal("Limitless Awakening!".to_owned()));
            }
            if woke.get(&name).is_none_or(|t| !(0..WAKE_TICKS).contains(&(now - t))) {
                return;
            }
            for m in &mut g.mobs {
                let d = m.position.distance_squared(at).sqrt();
                if m.alive() && (m.hostile() || dreadful(m)) && d < WAKE_RADIUS {
                    let (dx, dz) = (m.position.x - at.x, m.position.z - at.z);
                    let length = dx.hypot(dz).max(0.1);
                    m.velocity.x = dx / length * 0.6;
                    m.velocity.z = dz / length * 0.6;
                }
            }
        };
        wake(self);
        self.each_guest_hit(&mut wake);
        self.secret.woke = woke;
    }
}
