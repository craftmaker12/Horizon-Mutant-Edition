//! Camera jolts for heavy blows, and what the survival furniture does.

use super::{Dim, Game, respawn_anchor::RespawnConfig};
use horizon_client::mobs::brute::{self, BossState, SMASH_WINDUP};
use horizon_client::text::Text;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

/// Jolts are felt within this many blocks.
const FEEL_RANGE: f64 = 24.0;
/// No monster spawns this close to a ward light.
const WARD_RANGE: f64 = 24.0;
/// Ticks a cube's ward lights are remembered.
const WARD_MEMORY: u64 = 200;
const WARDS: [&str; 4] = [
    "mutant:gothic_candelabra",
    "mutant:wall_sconce",
    "mutant:soul_brazier",
    "mutant:crimson_brazier",
];
/// Ticks between two rests on a bench.
const REST_TICKS: u64 = 100;

#[derive(Default)]
pub(super) struct Juice {
    /// Start, degrees and seconds of each fading jolt.
    jolts: Vec<(Instant, f32, f32)>,
    /// Brutes whose current blow has already been felt.
    felt: HashMap<u32, BossState>,
    rested: Option<u64>,
    /// Frames the hand still holds its impact pose.
    stop: u8,
    clock: Option<Instant>,
    drawing: bool,
    released: Option<Instant>,
    /// Ward lights in each 16 block cube looked at, and when.
    wards: RefCell<HashMap<(u64, [i32; 3]), (u64, Vec<[i32; 3]>)>>,
}

impl Game<'_> {
    /// Whether a candelabra, sconce or brazier keeps monsters from `at`.
    pub(super) fn warded(&self, at: [f64; 3]) -> bool {
        let mut hasher = DefaultHasher::new();
        self.dim.id().hash(&mut hasher);
        let dim = hasher.finish();
        let now = self.world.game_time as u64;
        let low = at.map(|v| ((v - WARD_RANGE).floor() as i32) >> 4);
        let high = at.map(|v| ((v + WARD_RANGE).floor() as i32) >> 4);
        let facts = self.res.facts();
        let mut wards = self.juice.wards.borrow_mut();
        for cx in low[0]..=high[0] {
            for cy in low[1]..=high[1] {
                for cz in low[2]..=high[2] {
                    let key = (dim, [cx, cy, cz]);
                    let stale = wards
                        .get(&key)
                        .is_none_or(|w| now.saturating_sub(w.0) > WARD_MEMORY);
                    if stale {
                        let mut found = Vec::new();
                        for i in 0..4096 {
                            let p = [
                                (cx << 4) + (i & 15),
                                (cy << 4) + (i >> 8),
                                (cz << 4) + ((i >> 4) & 15),
                            ];
                            let state = self.world.block(p[0], p[1], p[2]);
                            if !facts.is_air(state) && WARDS.contains(&&*facts.get(state).name) {
                                found.push(p);
                            }
                        }
                        wards.insert(key, (now, found));
                    }
                    let near = wards[&key].1.iter().any(|p| {
                        (0..3)
                            .map(|i| (f64::from(p[i]) + 0.5 - at[i]).powi(2))
                            .sum::<f64>()
                            <= WARD_RANGE * WARD_RANGE
                    });
                    if near {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// A heavy blow lands: the view jolts and the hand stops for two frames.
    pub(super) fn impact(&mut self, degrees: f32) {
        self.juice.stop = 2;
        self.jolt(degrees, 0.45);
    }

    /// The acting window's blow with a heavy weapon connected.
    pub(super) fn weapon_impact(&mut self) {
        if self
            .held()
            .is_some_and(|s| matches!(&*s.item, "mutant:hulk_hammer" | "mutant:ancient_scepter"))
        {
            self.impact(2.0);
        }
    }

    /// The swing a frame draws, held at its impact point during a hit-stop.
    pub(super) fn stopped_swing(&mut self, attack: f32) -> f32 {
        if self.juice.stop == 0 {
            return attack;
        }
        self.juice.stop -= 1;
        0.35
    }

    /// Extra first-person motion of `item` over its vanilla pose.
    pub(super) fn hand_motion(&mut self, item: &str, attack: f32, using: bool) -> glam::Mat4 {
        use glam::{Mat4, Vec3};
        if !item.starts_with("mutant:") {
            return Mat4::IDENTITY;
        }
        let now = Instant::now();
        let t = now
            .duration_since(*self.juice.clock.get_or_insert(now))
            .as_secs_f32();
        let sway = Vec3::new((t * 0.9).cos() * 0.006, (t * 1.8).sin() * 0.008, 0.0);
        let mut m = Mat4::from_translation(sway);
        match item {
            "mutant:hulk_hammer" => {
                // A wider, heavier arc.
                let arc = (attack * std::f32::consts::PI).sin();
                m *= Mat4::from_translation(Vec3::new(0.0, arc * 0.12, -arc * 0.1))
                    * Mat4::from_rotation_x(-arc * 0.45);
            }
            "mutant:ribcage_bow" => {
                if self.juice.drawing && !using {
                    self.juice.released = Some(now);
                }
                self.juice.drawing = using;
                let kick = self.juice.released.map_or(0.0, |at| {
                    (1.0 - now.duration_since(at).as_secs_f32() / 0.2).max(0.0)
                });
                m *= Mat4::from_translation(Vec3::new(0.0, 0.0, kick * 0.18))
                    * Mat4::from_rotation_x(kick * 0.2);
            }
            "mutant:ancient_scepter" | "mutant:void_core_relic" => {
                // Charge pulses, faster and higher while in use.
                let (rate, size) = if using { (14.0, 0.025) } else { (3.0, 0.01) };
                let pulse = (t * rate).sin();
                m *= Mat4::from_translation(Vec3::new(0.0, pulse * size, 0.0))
                    * Mat4::from_rotation_z(pulse * size);
            }
            _ => {}
        }
        m
    }

    /// A longer hit-stop than `impact`'s, with its jolt.
    pub(super) fn hitstop(&mut self, frames: u8, degrees: f32) {
        self.impact(degrees);
        self.juice.stop = frames;
    }

    pub(super) fn jolt(&mut self, degrees: f32, seconds: f32) {
        self.juice.jolts.push((Instant::now(), degrees, seconds));
    }

    /// Jolts the view when a brute's smash or slam lands nearby.
    pub(super) fn tick_juice(&mut self) {
        self.tick_finisher_window();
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
            self.impact(2.5);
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
            "mutant:camp_bench" | "mutant:field_tent" => true,
            "mutant:war_map_table" => false,
            _ => return false,
        };
        // A client only swings; the server decides.
        if self.remote.is_some() {
            return true;
        }
        if !bench {
            self.read_war_map(pos);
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
        self.give_player_effect("minecraft:regeneration", 200, 0);
        let above = [pos[0], pos[1] + 1, pos[2]];
        self.respawn_config = Some(RespawnConfig::wrapped(self.dim, above, self.yaw, true));
        self.system_message(Text::literal("You rest. Forward camp set."));
        true
    }

    /// Discovered labs and the nearest village, as a chart around the table.
    fn read_war_map(&mut self, pos: [i32; 3]) {
        if self.dim != Dim::Overworld {
            self.system_message(Text::literal("The war map only charts the Overworld."));
            return;
        }
        let labs = self.discovered_labs();
        let villages = self.structure_tag("minecraft:village");
        let village = self
            .end
            .locator()
            .and_then(|t| t.locate(&villages, pos, 100))
            .map(|(_, p)| [p[0], p[2]]);
        let mut marks: Vec<(char, [i32; 2])> = labs.iter().map(|p| ('L', [p[0], p[2]])).collect();
        marks.extend(village.map(|v| ('V', v)));
        // North is up; one cell is 128 blocks, the table is +.
        const HALF: i32 = 4;
        let mut lines = vec!["War map (L lab, V village, + you; 1 cell = 128 blocks)".to_owned()];
        for row in -HALF..=HALF {
            let line: String = (-HALF..=HALF)
                .map(|col| {
                    if (row, col) == (0, 0) {
                        return '+';
                    }
                    marks
                        .iter()
                        .find(|(_, m)| {
                            ((m[0] - pos[0]) as f32 / 128.0).round() as i32 == col
                                && ((m[1] - pos[2]) as f32 / 128.0).round() as i32 == row
                        })
                        .map_or('.', |m| m.0)
                })
                .flat_map(|c| [c, ' '])
                .collect();
            lines.push(line);
        }
        for (kind, at) in marks {
            let name = if kind == 'L' { "Lab" } else { "Village" };
            lines.push(format!("{name}: x {} z {}", at[0], at[1]));
        }
        for line in lines {
            self.system_message(Text::literal(line));
        }
    }
}
