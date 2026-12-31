//! Bone Shatter and the ViraBand energy finisher.
//!
//! The server side moves and hurts the grabbed skeleton. The window side only
//! watches the mobs it is shown, and adds the sounds, shakes and hit-stops.
//! The button's press travels like the scepter's command line.

use super::{Game, view_vector};
use horizon_client::mobs::mutant::Kind;
use horizon_client::mobs::{Damage, Mob, Who, species::Species};
use horizon_core::geometry::Vec3;
use horizon_protocol::packets::play;

/// Starts the command line that means "the finisher button was pressed".
pub(super) const PRESS: &str = "vira:finisher ";
const COOLDOWN: &str = "mutant:viraband_finisher";
const COOLDOWN_TICKS: i32 = 8 * 20;
/// The lift ends by itself after 2.5 seconds.
const LIFT_TICKS: i64 = 50;
const REACH: f64 = 12.0;
const GOLEM_REACH: f64 = 24.0;
const SPEED: f64 = 1.6;
const CRIMSON: [f32; 3] = [0.86, 0.08, 0.24];
const RATE: f32 = 48_000.0;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Lifted,
    Thrown,
    /// The golem has been told to swing; the crash damage follows.
    Struck,
}

struct Grab {
    id: u32,
    owner: Option<u32>,
    phase: Phase,
    since: i64,
    /// Where the beam starts, where the skeleton hangs, how it flies.
    from: Vec3,
    hang: Vec3,
    velocity: Vec3,
    golem: Option<u32>,
}

/// What the window follows for its own player.
struct Watch {
    id: u32,
    ticks: u32,
    thrown: bool,
    flown: u32,
    last: Vec3,
}

#[derive(Default)]
pub(super) struct Finisher {
    grabs: Vec<Grab>,
    /// Skeletons just struck in melee: id, ticks left, last place.
    struck: Vec<(u32, u32, Vec3)>,
    watch: Option<Watch>,
    target: Option<u32>,
    ready_in: u32,
}

fn is_skeleton(m: &Mob) -> bool {
    matches!(
        m.species(),
        Species::Skeleton | Species::Stray | Species::Bogged | Species::Parched
    )
}

fn weak(m: &Mob) -> bool {
    is_skeleton(m) && m.alive() && m.health < m.kind.max_health * 0.3
}

impl Game<'_> {
    /// A sword, axe, hammer or mace hit on a skeleton, from this window.
    pub(super) fn note_melee(&mut self, index: usize) {
        if self.lan_acting.is_some() {
            return;
        }
        let armed = self.held().is_some_and(|s| {
            let name: &str = &s.item;
            name.ends_with("_sword")
                || name.ends_with("_axe")
                || name.contains("hammer")
                || name.ends_with(":mace")
                || name == super::viraband::ITEM
        });
        let m = &self.mobs[index];
        if !armed || !is_skeleton(m) {
            return;
        }
        let entry = (m.id, 12, m.position);
        self.finisher.struck.retain(|s| s.0 != entry.0);
        self.finisher.struck.push(entry);
    }

    fn sound(&mut self, samples: Vec<f32>, volume: f32) {
        let master = self.settings.file.double("soundCategory_master") as f32;
        self.audio
            .play_pcm(samples, volume * master.clamp(0.0, 1.0));
    }

    fn shatter(&mut self, at: Vec3) {
        let bone = self.item_particle(&horizon_client::items::ItemStack::new("minecraft:bone", 1));
        self.particles
            .send_particles(&bone, [at.x, at.y + 1.0, at.z], [0.25, 0.5, 0.25], 0.25, 28);
        self.jolt(1.2, 0.25);
        self.sound(shatter_pcm(), 0.8);
    }

    fn tick_shatter(&mut self) {
        let mut broken = Vec::new();
        let hide = self.remote.is_some();
        let mobs = &mut self.mobs;
        self.finisher.struck.retain_mut(|(id, left, last)| {
            let found = mobs.iter_mut().find(|m| m.id == *id);
            match found {
                Some(m) if m.alive() => {
                    *last = m.position;
                    *left -= 1;
                    *left > 0
                }
                found => {
                    // Only a client may hide the body: a server still has its loot to drop.
                    if let Some(m) = found {
                        *last = m.position;
                        if hide {
                            m.removed = true;
                        }
                    }
                    broken.push(*last);
                    false
                }
            }
        });
        for at in broken {
            self.shatter(at);
        }
    }

    /// The window's part, every tick: glow, button target, sounds and impact.
    pub(super) fn tick_finisher_window(&mut self) {
        self.tick_shatter();
        self.finisher.ready_in = self.finisher.ready_in.saturating_sub(1);
        self.finisher.target = None;
        let Some(from) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        self.tick_watch();
        if !self.wears_viraband() || self.spectator() {
            return;
        }
        let weak_near: Vec<(u32, Vec3)> = self
            .mobs
            .iter()
            .filter(|m| weak(m) && m.position.distance_squared(from) <= REACH * REACH)
            .map(|m| (m.id, m.position))
            .collect();
        if self.world.game_time % 4 == 0 {
            for &(_, at) in &weak_near {
                let options =
                    horizon_client::particles::ParticleOptions::dust([1.0, 0.1, 0.1], 0.7);
                self.particles.send_particles(
                    &options,
                    [at.x, at.y + 1.0, at.z],
                    [0.25, 0.5, 0.25],
                    0.0,
                    3,
                );
            }
        }
        if self.finisher.ready_in == 0 {
            self.finisher.target = weak_near
                .iter()
                .min_by(|a, b| {
                    a.1.distance_squared(from)
                        .total_cmp(&b.1.distance_squared(from))
                })
                .map(|t| t.0);
        }
    }

    fn tick_watch(&mut self) {
        let Some(mut w) = self.finisher.watch.take() else {
            return;
        };
        w.ticks += 1;
        let found = self
            .mobs
            .iter()
            .find(|m| m.id == w.id && m.alive() && !m.removed)
            .map(|m| m.position);
        if !w.thrown {
            let Some(at) = found else {
                return;
            };
            w.last = at;
            if i64::from(w.ticks) >= LIFT_TICKS {
                w.thrown = true;
                self.sound(whoosh_pcm(), 0.9);
            } else if w.ticks % 8 == 1 {
                self.sound(hum_pcm(), 0.5);
            }
            self.finisher.watch = Some(w);
            return;
        }
        w.flown += 1;
        let moved = found.map_or(0.0, |at| at.distance_squared(w.last).sqrt());
        if let Some(at) = found {
            w.last = at;
        }
        // Gone, or stopped after its flight: it has hit something.
        if found.is_some() && w.flown < 70 && (w.flown < 6 || moved > 0.2) {
            self.finisher.watch = Some(w);
            return;
        }
        let golem = self.mobs.iter().any(|m| {
            m.species() == Species::IronGolem && m.position.distance_squared(w.last) < 9.0
        });
        if golem {
            self.sound(clang_pcm(), 1.0);
        } else {
            self.sound(boom_pcm(), 0.8);
        }
        self.hitstop(6, 2.5);
    }

    /// The button: the first press grabs, the second throws.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) fn press_finisher(&mut self) {
        let id = match &mut self.finisher.watch {
            Some(w) if !w.thrown => {
                w.thrown = true;
                let id = w.id;
                self.sound(whoosh_pcm(), 0.9);
                id
            }
            Some(_) => return,
            None => {
                let Some(id) = self.finisher.target.take() else {
                    return;
                };
                let last = self
                    .mobs
                    .iter()
                    .find(|m| m.id == id)
                    .map_or(Vec3::new(0.0, 0.0, 0.0), |m| m.position);
                self.finisher.watch = Some(Watch {
                    id,
                    ticks: 0,
                    thrown: false,
                    flown: 0,
                    last,
                });
                self.finisher.ready_in = COOLDOWN_TICKS as u32;
                id
            }
        };
        let line = format!("{PRESS}{id}");
        if self.remote.is_some() {
            let (x, y, z) = super::scepter::POS;
            self.send(play::Serverbound::SetCommandBlock(play::SetCommandBlock {
                pos: [x, y, z],
                command: line,
                mode: 0,
                flags: 0,
            }));
        } else {
            self.scepter_command(&line);
        }
    }

    /// The server's side of a press, as the pressing player.
    pub(super) fn finisher_press(&mut self, id: Option<u32>) {
        if self.spectator() {
            return;
        }
        let Some((yaw, pitch, at)) = self.player.as_ref().map(|p| (p.yaw, p.pitch, p.position))
        else {
            return;
        };
        let look = view_vector(yaw, pitch);
        let owner = self.lan_acting;
        if let Some(i) = self
            .finisher
            .grabs
            .iter()
            .position(|g| g.owner == owner && g.phase == Phase::Lifted)
        {
            self.finisher.grabs[i].velocity = Vec3::new(look[0], look[1], look[2]);
            self.throw_grab(i);
            return;
        }
        if !self.wears_viraband() || self.cooldowns.is_on_cooldown(COOLDOWN) {
            return;
        }
        let Some(id) = id else {
            return;
        };
        if self.finisher.grabs.iter().any(|g| g.id == id) {
            return;
        }
        let now = self.world.game_time;
        let Some(m) = self.mobs.iter_mut().find(|m| m.id == id && weak(m)) else {
            return;
        };
        if m.position.distance_squared(at) > (REACH + 2.0) * (REACH + 2.0) {
            return;
        }
        m.no_ai = true;
        m.ai.target = None;
        let ahead = view_vector(yaw, 0.0);
        let hang = Vec3::new(at.x + ahead[0] * 3.5, at.y + 2.0, at.z + ahead[2] * 3.5);
        self.finisher.grabs.push(Grab {
            id,
            owner,
            phase: Phase::Lifted,
            since: now,
            from: Vec3::new(at.x, at.y + 1.1, at.z),
            hang,
            velocity: Vec3::new(look[0], look[1], look[2]),
            golem: None,
        });
        self.add_cooldown(std::sync::Arc::from(COOLDOWN), COOLDOWN_TICKS);
    }

    /// Aims at the nearest iron golem, else along the holder's look and down.
    fn throw_grab(&mut self, i: usize) {
        let Some(at) = self
            .mobs
            .iter()
            .find(|m| m.id == self.finisher.grabs[i].id)
            .map(|m| m.position)
        else {
            return;
        };
        let golem = self
            .mobs
            .iter()
            .filter(|m| m.alive() && m.species() == Species::IronGolem)
            .filter(|m| m.position.distance_squared(at) <= GOLEM_REACH * GOLEM_REACH)
            .min_by(|a, b| {
                a.position
                    .distance_squared(at)
                    .total_cmp(&b.position.distance_squared(at))
            })
            .map(|m| m.id);
        let now = self.world.game_time;
        let grab = &mut self.finisher.grabs[i];
        let look = grab.velocity;
        grab.velocity = Vec3::new(
            look.x * SPEED,
            look.y.min(0.0) * SPEED - 0.35,
            look.z * SPEED,
        );
        grab.golem = golem;
        grab.phase = Phase::Thrown;
        grab.since = now;
    }

    fn solid_at(&self, at: Vec3) -> bool {
        let state = self.world.block(
            at.x.floor() as i32,
            at.y.floor() as i32,
            at.z.floor() as i32,
        );
        let facts = self.res.facts();
        !facts.is_air(state) && !facts.get(state).replaceable
    }

    pub(super) fn tick_finisher_server(&mut self, now: i64) {
        let mut i = 0;
        while i < self.finisher.grabs.len() {
            let g = &self.finisher.grabs[i];
            let (id, phase, since) = (g.id, g.phase, g.since);
            let (from, hang, velocity, golem) = (g.from, g.hang, g.velocity, g.golem);
            let Some(at) = self
                .mobs
                .iter()
                .find(|m| m.id == id && m.alive() && !m.removed)
                .map(|m| m.position)
            else {
                self.finisher.grabs.swap_remove(i);
                continue;
            };
            match phase {
                Phase::Lifted => {
                    let next = Vec3::new(
                        at.x + (hang.x - at.x) * 0.2,
                        at.y + (hang.y - at.y) * 0.2,
                        at.z + (hang.z - at.z) * 0.2,
                    );
                    if !self.solid_at(next) {
                        self.place_grabbed(id, next);
                    }
                    for step in 1..8 {
                        let t = f64::from(step) / 8.0;
                        let point = [
                            from.x + (next.x - from.x) * t,
                            from.y + (next.y + 1.0 - from.y) * t,
                            from.z + (next.z - from.z) * t,
                        ];
                        self.vira_dust(point, CRIMSON, 0.03, 1);
                    }
                    if now - since >= LIFT_TICKS {
                        self.throw_grab(i);
                    }
                }
                Phase::Thrown => {
                    let aim = golem.and_then(|gid| {
                        self.mobs
                            .iter()
                            .find(|m| m.id == gid && m.alive())
                            .map(|m| Vec3::new(m.position.x, m.position.y + 1.2, m.position.z))
                    });
                    let step = match aim {
                        Some(to) => {
                            let d = Vec3::new(to.x - at.x, to.y - at.y, to.z - at.z);
                            let len = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt().max(0.001);
                            let pace = SPEED.min(len) / len;
                            Vec3::new(d.x * pace, d.y * pace, d.z * pace)
                        }
                        None => velocity,
                    };
                    let next = Vec3::new(at.x + step.x, at.y + step.y, at.z + step.z);
                    let met = aim.filter(|to| next.distance_squared(*to) < 2.5);
                    let wall = self.solid_at(next);
                    self.vira_dust([at.x, at.y + 1.0, at.z], CRIMSON, 0.15, 6);
                    if let Some(gm) = golem.filter(|_| met.is_some()) {
                        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == gm) {
                            m.ai.target = Some(Who::Mob(id));
                        }
                        let grab = &mut self.finisher.grabs[i];
                        grab.phase = Phase::Struck;
                        grab.since = now;
                    } else if wall || now - since > 50 {
                        if !wall {
                            self.place_grabbed(id, next);
                        }
                        self.crash(i);
                        continue;
                    } else {
                        self.place_grabbed(id, next);
                        self.finisher.grabs[i].velocity.y -= 0.08;
                    }
                }
                Phase::Struck => {
                    if now - since >= 10 {
                        self.crash(i);
                        continue;
                    }
                }
            }
            i += 1;
        }
    }

    fn place_grabbed(&mut self, id: u32, to: Vec3) {
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
            m.position = to;
            m.velocity = Vec3::new(0.0, 0.0, 0.0);
        }
    }

    /// The energy burst: heavy damage to the thrown one, less to those by it.
    fn crash(&mut self, i: usize) {
        let grab = self.finisher.grabs.swap_remove(i);
        let Some(at) = self.mobs.iter_mut().find(|m| m.id == grab.id).map(|m| {
            m.no_ai = false;
            m.position
        }) else {
            return;
        };
        self.vira_dust([at.x, at.y + 0.6, at.z], CRIMSON, 0.9, 40);
        let near: Vec<(u32, f32)> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && m.position.distance_squared(at) < 9.0)
            .filter(|m| {
                m.id == grab.id
                    || (m.hostile()
                        && !matches!(
                            horizon_client::mobs::mutant::kind_of(m),
                            Some(Kind::ViraBot)
                        ))
            })
            .map(|m| (m.id, if m.id == grab.id { 30.0 } else { 8.0 }))
            .collect();
        let acting = std::mem::replace(&mut self.lan_acting, grab.owner);
        for (id, amount) in near {
            self.mark_corrupted(id);
            self.vira_hurt(id, amount, Damage::player([at.x, at.y, at.z]));
        }
        self.lan_acting = acting;
    }

    /// The crimson round button, over the combat buttons.
    #[cfg(target_os = "android")]
    pub(super) fn draw_finisher_button(&mut self, hud: &mut horizon_client::hud::HudBatch) {
        if !self.finisher_shown() {
            return;
        }
        let (cx, cy, r) = finisher_circle(hud.width, hud.height);
        let pulse = 3.0 + 2.0 * (self.world.game_time as f32 * 0.4).sin();
        for (radius, color) in [
            (r + pulse, 0x40DC_143C),
            (r, 0xD0DC_143C),
            (r * 0.45, 0xFFFF_6070),
        ] {
            let mut y = -radius;
            while y < radius {
                let half = (radius * radius - (y + 0.5) * (y + 0.5)).max(0.0).sqrt();
                hud.fill(&self.gui.atlas, cx - half, cy + y, half * 2.0, 1.0, color);
                y += 1.0;
            }
        }
    }

    #[cfg(target_os = "android")]
    fn finisher_shown(&self) -> bool {
        self.screen == super::Screen::Playing
            && !self.ui.hide_gui
            && (self.finisher.target.is_some()
                || self.finisher.watch.as_ref().is_some_and(|w| !w.thrown))
    }

    /// Whether the point (in HUD units) pressed the button.
    #[cfg(target_os = "android")]
    pub(super) fn tap_finisher(&mut self, p: [f32; 2], width: f32, height: f32) -> bool {
        let (cx, cy, r) = finisher_circle(width, height);
        if !self.finisher_shown() || (p[0] - cx).powi(2) + (p[1] - cy).powi(2) > r * r * 1.4 {
            return false;
        }
        self.press_finisher();
        true
    }
}

#[cfg(target_os = "android")]
fn finisher_circle(width: f32, height: f32) -> (f32, f32, f32) {
    (width - 46.0, height * 0.34, 19.0)
}

/// `seconds` of mono PCM from `wave(time, noise)`.
fn synth(seconds: f32, mut wave: impl FnMut(f32, f32) -> f32) -> Vec<f32> {
    let mut seed = 0x9E37_79B9u32;
    (0..(seconds * RATE) as usize)
        .map(|i| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            wave(i as f32 / RATE, noise).clamp(-1.0, 1.0)
        })
        .collect()
}

fn tone(hz: f32, t: f32) -> f32 {
    (std::f32::consts::TAU * hz * t).sin()
}

/// Dry cracks in quick succession.
fn shatter_pcm() -> Vec<f32> {
    synth(0.35, |t, n| {
        [0.0f32, 0.035, 0.08, 0.14, 0.21]
            .iter()
            .filter(|&&at| t >= at)
            .map(|&at| (n * 0.55 + tone(900.0 + at * 4000.0, t) * 0.3) * (-(t - at) * 70.0).exp())
            .sum()
    })
}

fn hum_pcm() -> Vec<f32> {
    synth(0.45, |t, _| {
        let fade = (t * 20.0).min((0.45 - t) * 20.0).min(1.0);
        (tone(72.0, t) * 0.55 + tone(109.0, t) * 0.3) * (0.8 + 0.2 * tone(9.0, t)) * fade
    })
}

fn whoosh_pcm() -> Vec<f32> {
    let mut low = 0.0;
    synth(0.4, move |t, n| {
        // A one-pole low-pass that opens as the sound goes by.
        low += (n - low) * (0.03 + t * 0.9).min(0.6);
        low * (std::f32::consts::PI * t / 0.4).sin() * 1.4
    })
}

/// Inharmonic partials ringing out, with a hard strike at the start.
fn clang_pcm() -> Vec<f32> {
    synth(0.9, |t, n| {
        let ring: f32 = [180.0, 437.0, 911.0, 1487.0]
            .iter()
            .map(|&hz| tone(hz, t) * 0.22)
            .sum();
        ring * (-t * 4.5).exp() + n * 0.6 * (-t * 60.0).exp()
    })
}

fn boom_pcm() -> Vec<f32> {
    synth(0.45, |t, n| {
        (tone(95.0 - t * 110.0, t) * 0.8 + n * 0.3) * (-t * 9.0).exp()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_is_audible_and_in_range() {
        for pcm in [
            shatter_pcm(),
            hum_pcm(),
            whoosh_pcm(),
            clang_pcm(),
            boom_pcm(),
        ] {
            assert!(pcm.iter().all(|s| s.abs() <= 1.0));
            assert!(pcm.iter().any(|s| s.abs() > 0.2));
        }
    }
}
