//! World progression of the mutants: the night milestones, the warden's
//! ritual in an ancient city, and cave spiders turning pigs into spider pigs.

use super::{Dim, Game};
use horizon_client::items::ItemStack;
use horizon_client::mobs::mutant::{self, Kind, due};
use horizon_client::mobs::{Species, brute};
use horizon_client::text::Text;
use horizon_core::geometry::Vec3;
use horizon_core::random::RandomSource;
use std::path::PathBuf;

const STATE_FILE: &str = "horizon_mutants.json";
/// Game ticks between two Wildfires: one Minecraft day.
const WILDFIRE_REST: i64 = 24_000;
/// What the world remembers, kept beside its `level.dat`.
#[derive(Default)]
pub(super) struct Progress {
    root: PathBuf,
    /// The last night a mutant came.
    night: i64,
    /// A bit for each milestone already met.
    met: u8,
    /// The game time from which a fortress may raise another Wildfire.
    wildfire_after: i64,
}

impl Game<'_> {
    pub(super) fn tick_mutant_progression(&mut self) {
        if self.remote.is_some() {
            return;
        }
        if self.world.game_time % 4 == 0 {
            self.tick_spider_bites();
        }
        self.tick_beasts();
        self.tick_genes();
        self.tick_awakening();
        self.tick_ruins();
        if self.world.game_time % 20 == 7 {
            self.tick_mutant_night();
            self.tick_horror_traces();
        }
        if self.world.game_time % 100 == 53 {
            self.tick_wildfire();
        }
    }

    fn announce(&mut self, line: String) {
        let line = Text::literal(line);
        if self.lan.is_some() {
            self.native_broadcast(line);
        } else {
            self.system_message(line);
        }
    }

    fn load_progress(&mut self) {
        if self.mutant_progress.root == self.world_root {
            return;
        }
        let json: serde_json::Value = std::fs::read(self.world_root.join(STATE_FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        self.mutant_progress = Progress {
            root: self.world_root.clone(),
            night: json["night"].as_i64().unwrap_or(0),
            met: json["met"].as_u64().unwrap_or(0) as u8,
            wildfire_after: json["wildfire_after"].as_i64().unwrap_or(0),
        };
    }

    fn save_progress(&self) {
        let saved = serde_json::json!({
            "night": self.mutant_progress.night,
            "met": self.mutant_progress.met,
            "wildfire_after": self.mutant_progress.wildfire_after,
        });
        if let Err(e) = std::fs::write(self.world_root.join(STATE_FILE), saved.to_string()) {
            log::warn!("Mutant progress was not saved: {e}");
        }
    }

    /// A player inside a nether fortress may wake its Wildfire: one at a
    /// time, and no more than one a day.
    fn tick_wildfire(&mut self) {
        if self.dim != Dim::Nether
            || self.ui.difficulty == 0
            || !self.ui.rules.bool("spawn_monsters")
        {
            return;
        }
        self.load_progress();
        let now = self.world.game_time;
        if now < self.mutant_progress.wildfire_after
            || self
                .mobs
                .iter()
                .any(|m| m.alive() && mutant::kind_of(m) == Some(Kind::Wildfire))
        {
            return;
        }
        let inside = self.level_players().iter().find_map(|p| {
            let block = [p.position.x, p.position.y, p.position.z].map(|v| v.floor() as i32);
            (p.alive && !p.creative && !p.spectator && self.in_structure(block, "fortress"))
                .then_some(p.position)
        });
        let Some(origin) = inside else {
            return;
        };
        // One look in three, so that it does not greet at the door.
        if self.world.random.next_int_bound(3).ok() != Some(0) {
            return;
        }
        let Some(at) = self.fortress_spot(origin) else {
            return;
        };
        if self.summon_mutant(Kind::Wildfire, at).is_none() {
            return;
        }
        self.mutant_progress.wildfire_after = now + WILDFIRE_REST;
        self.save_progress();
        self.audio
            .play("minecraft:entity.blaze.ambient", Some(at), 3.0, 0.4);
        self.death_poof(at, 1.5, 2.5);
        self.announce("The fortress burns hotter: a Wildfire has awakened!".into());
    }

    /// Nether brick floor with room to hover, inside the fortress, 8 to 24
    /// blocks from `origin`. Narrower than `mutant_spot`, for the corridors.
    fn fortress_spot(&mut self, origin: Vec3) -> Option<[f64; 3]> {
        for _ in 0..48 {
            let angle = self.world.random.next_double() * std::f64::consts::TAU;
            let distance = 8.0 + self.world.random.next_double() * 16.0;
            let x = (origin.x + angle.cos() * distance).floor() as i32;
            let z = (origin.z + angle.sin() * distance).floor() as i32;
            if !self.world.loaded(x, z) {
                continue;
            }
            let facts = self.res.facts();
            let top = origin.y.floor() as i32 + 6;
            let found = (top - 14..=top).rev().find(|&y| {
                let ground = self.world.block(x, y - 1, z);
                &*facts.get(ground).name == "minecraft:nether_bricks"
                    && (-1..=1).all(|dx| {
                        (-1..=1).all(|dz| {
                            (0..3).all(|dy| facts.is_air(self.world.block(x + dx, y + dy, z + dz)))
                        })
                    })
            });
            if let Some(y) = found
                && self.in_structure([x, y, z], "fortress")
            {
                return Some([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]);
            }
        }
        None
    }

    /// One mutant at most per night, 25 to 47 blocks from a player on the
    /// surface, and never while another boss is loaded.
    fn tick_mutant_night(&mut self) {
        let day = self.world.day_time.div_euclid(24000);
        let time = self.world.day_time.rem_euclid(24000);
        if self.dim != Dim::Overworld
            || self.ui.difficulty == 0
            || !(13000..=23000).contains(&time)
            || !self.ui.rules.bool("spawn_monsters")
        {
            return;
        }
        self.load_progress();
        // The first night of a world is night 1.
        let night = day + 1;
        if self.mutant_progress.night == night {
            return;
        }
        let Some((kind, bit)) = due(night, self.mutant_progress.met) else {
            return;
        };
        if self.mobs.iter().any(|m| {
            m.alive() && (brute::is_brute(m) || mutant::kind_of(m).is_some_and(Kind::is_boss))
        }) {
            return;
        }
        let players = self.level_players();
        let Some(player) = players.iter().find(|p| p.alive && !p.spectator) else {
            return;
        };
        // Surface only: a player under a roof of rock is left alone.
        let origin = player.position;
        let Some(at) = self.mutant_spot(origin, 25.0, 22.0, true) else {
            return;
        };
        let spawned = match kind {
            Some(kind) => self.summon_mutant(kind, at).is_some(),
            None => self.summon_brute(at),
        };
        if !spawned {
            return;
        }
        self.mutant_progress.night = night;
        self.mutant_progress.met |= bit;
        self.save_progress();
        let name = kind.map_or(brute::NAME, Kind::name);
        self.announce(format!("Night {night}: a {name} has emerged!"));
    }

    /// Solid ground with five blocks of room on a ring around `origin`.
    /// `surface` also asks for open sky. Sixteen tries, then none.
    pub(super) fn mutant_spot(
        &mut self,
        origin: Vec3,
        near: f64,
        spread: f64,
        surface: bool,
    ) -> Option<[f64; 3]> {
        for _ in 0..16 {
            let angle = self.world.random.next_double() * std::f64::consts::TAU;
            let distance = near + self.world.random.next_double() * spread;
            let x = (origin.x + angle.cos() * distance).floor() as i32;
            let z = (origin.z + angle.sin() * distance).floor() as i32;
            if !self.world.loaded(x, z) {
                continue;
            }
            let facts = self.res.facts();
            let top = origin.y.floor() as i32 + if surface { 24 } else { 4 };
            let found = (top - if surface { 48 } else { 10 }..=top)
                .rev()
                .find(|&y| {
                    let ground = self.world.block(x, y - 1, z);
                    facts.get(ground).solid_render
                        && (-1..=1).all(|dx| {
                            (-1..=1).all(|dz| {
                                (0..5).all(|dy| {
                                    facts.is_air(self.world.block(x + dx, y + dy, z + dz))
                                })
                            })
                        })
                });
            if let Some(y) = found
                && (!surface || (y + 5..y + 48).all(|h| facts.is_air(self.world.block(x, h, z))))
            {
                return Some([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]);
            }
        }
        None
    }

    pub(super) fn milestones_cleared(&mut self) -> bool {
        self.load_progress();
        let all = (1..=25)
            .filter_map(|n| due(n, 0))
            .fold(0, |m, (_, b)| m | b);
        self.mutant_progress.met & all == all
    }

    pub(super) fn in_structure(&self, pos: [i32; 3], name: &str) -> bool {
        self.structures_reaching_where(pos, &|id| id.contains(name))
            .into_iter()
            .any(|(_, inside)| inside)
    }

    /// An echo shard (or echo core) on a sculk shrieker in an ancient city
    /// wakes the Mutant Warden. Returns whether the click was the ritual's.
    pub(super) fn use_warden_ritual(&mut self, pos: [i32; 3], held: Option<&ItemStack>) -> bool {
        let Some(held) = held else {
            return false;
        };
        if !matches!(&*held.item, "minecraft:echo_shard" | "mutant:echo_core") {
            return false;
        }
        let state = self.world.block(pos[0], pos[1], pos[2]);
        if &*self.res.facts().get(state).name != "minecraft:sculk_shrieker" {
            return false;
        }
        // A LAN client only swings; the server decides.
        if self.remote.is_some() {
            return true;
        }
        if self.dim != Dim::Overworld || !self.in_structure(pos, "ancient_city") {
            self.announce("The shrieker stays silent. Only an Ancient City remembers.".into());
            return true;
        }
        if self.ui.difficulty == 0 {
            self.announce("Nothing stirs on Peaceful.".into());
            return true;
        }
        if self
            .mobs
            .iter()
            .any(|m| m.alive() && mutant::kind_of(m) == Some(Kind::Warden))
        {
            self.announce("The Mutant Warden is already awake.".into());
            return true;
        }
        let centre = Vec3::new(
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]),
            f64::from(pos[2]) + 0.5,
        );
        let Some(at) = self.mutant_spot(centre, 4.0, 8.0, false) else {
            self.announce("There is no room here for what would answer.".into());
            return true;
        };
        if self.summon_mutant(Kind::Warden, at).is_none() {
            return true;
        }
        if !self.creative {
            self.consume_held();
        }
        let sound_at = [centre.x, centre.y, centre.z];
        self.audio.play(
            "minecraft:block.sculk_shrieker.shriek",
            Some(sound_at),
            2.0,
            0.6,
        );
        self.audio
            .play("minecraft:entity.warden.emerge", Some(at), 2.0, 0.8);
        self.death_poof(at, 2.0, 4.0);
        self.announce("The deep answers: the Mutant Warden has awakened!".into());
        true
    }

    /// Cave spiders go for pigs, and a bite turns one into a spider pig. In a
    /// mineshaft the air itself may do it.
    fn tick_spider_bites(&mut self) {
        let spiders: Vec<Vec3> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && m.species() == Species::CaveSpider)
            .map(|m| m.position)
            .collect();
        let pig = |m: &horizon_client::mobs::Mob| {
            m.alive()
                && m.species() == Species::Pig
                && !m.is_baby()
                && m.custom_name.is_none()
                && m.extra.rider.is_none()
        };
        let mut turned = Vec::new();
        for m in self
            .mobs
            .iter()
            .filter(|m| pig(m) && Some(m.id) != self.riding)
        {
            let bitten = spiders
                .iter()
                .any(|s| m.position.distance_squared(*s) <= 2.6);
            // About once in ten minutes for a pig down in a mineshaft.
            let infected = self.world.game_time % 200 == 0
                && self.world.random.clone().next_int_bound(60).ok() == Some(0)
                && m.position.y < 50.0
                && self.in_structure(
                    [
                        m.position.x.floor() as i32,
                        m.position.y.floor() as i32,
                        m.position.z.floor() as i32,
                    ],
                    "mineshaft",
                );
            if bitten || infected {
                turned.push(m.id);
            }
        }
        // A cave spider close to a pig scuttles at it.
        if !spiders.is_empty() {
            let pigs: Vec<Vec3> = self
                .mobs
                .iter()
                .filter(|m| pig(m))
                .map(|m| m.position)
                .collect();
            for s in self
                .mobs
                .iter_mut()
                .filter(|m| m.alive() && m.species() == Species::CaveSpider && m.on_ground)
            {
                let near = pigs
                    .iter()
                    .map(|p| (s.position.distance_squared(*p), *p))
                    .filter(|(d, _)| *d < 100.0)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((d, p)) = near {
                    let d = d.sqrt().max(0.1);
                    s.velocity.x += (p.x - s.position.x) / d * 0.12;
                    s.velocity.z += (p.z - s.position.z) / d * 0.12;
                }
            }
        }
        for id in turned {
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                mutant::transform(m, Kind::SpiderPig);
                let at = m.center();
                self.audio.play(
                    "minecraft:entity.zombie_villager.converted",
                    Some(at),
                    1.0,
                    1.4,
                );
                self.death_poof(at, 1.3, 1.0);
            }
        }
    }

    /// Feeding and saddling a spider pig. `None` leaves the click to the
    /// pig's own rules (saddling and riding a tamed one).
    pub(super) fn interact_spider_pig(&mut self, index: usize, item: &str) -> Option<bool> {
        let m = &self.mobs[index];
        if mutant::kind_of(m) != Some(Kind::SpiderPig) {
            return None;
        }
        let food = matches!(
            item,
            "minecraft:carrot" | "minecraft:potato" | "minecraft:beetroot"
        );
        if !food || m.age < m.extra.mutant.angry_until {
            return Some(false);
        }
        let at = m.center();
        if !self.creative {
            self.consume_held();
        }
        self.audio
            .play("minecraft:entity.pig.ambient", Some(at), 1.0, 1.2);
        // One feed in three wins it over.
        if self.world.random.next_int_bound(3).ok() == Some(0) {
            let m = &mut self.mobs[index];
            mutant::transform(m, Kind::TamedSpiderPig);
            self.audio
                .play("minecraft:entity.player.levelup", Some(at), 0.6, 1.6);
            self.announce("The Spider Pig trusts you. Saddle it to ride.".into());
        }
        Some(true)
    }
}
