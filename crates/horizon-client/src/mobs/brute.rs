//! The Mutant Brute, a Horizon-only boss. It is a zombie named [`NAME`]: the
//! wire and the save format keep vanilla's zombie, and both the server and its
//! clients recognise it by that name. Its states, hitbox and cuboid model live
//! here; players are hurt by the game (`game/brute.rs`).

use super::mutant::{Action, Tactics, anti_cheese, face, flank, walk};
use super::{
    Damage, DamageKind, Mob, MobEvent, MobWorld, Species, Who,
};
use horizon_core::geometry::Vec3;
use horizon_core::random::RandomSource;
use std::sync::Arc;

pub const NAME: &str = "Mutant Brute";
pub const MAX_HEALTH: f32 = 150.0;
const REVIVE_HEALTH: f32 = 45.0;
const MAX_REVIVES: u8 = 2;
/// 3.4 blocks a second.
const SPEED: f64 = 0.17;
/// 24 m/s² at 20 ticks a second.
const GRAVITY: f64 = 0.06;
const DETECTION: f64 = 32.0;
/// Two blocks a second while nothing is in sight.
const WANDER_SPEED: f64 = 0.1;

pub const SMASH_WINDUP: u32 = 8;
const SMASH_END: u32 = 12;
const SMASH_COOLDOWN: u32 = 36;
const SLAM_COOLDOWN: u32 = 140;
const SLAM_RECOVER: u32 = 10;
const ROAR_END: u32 = 24;
const ROAR_COOLDOWN: u32 = 280;
const DOWNED_END: u32 = 100;

/// Entity events telling clients which pose to play. Vanilla uses none of them.
pub const EVENT_CHASE: i8 = 110;
const EVENT_SMASH: i8 = 111;
const EVENT_SLAM: i8 = 112;
const EVENT_ROAR: i8 = 113;
pub const EVENT_DOWNED: i8 = 114;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BossState {
    #[default]
    Chasing,
    MeleeSmash,
    GroundSlam,
    RoarSummon,
    DownedReviving,
}

impl Brute {
    /// Ticks since the current state began, for a mob `age` ticks old.
    pub fn ticks_in_state(&self, age: u32) -> u32 {
        age.saturating_sub(self.since)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Brute {
    pub state: BossState,
    /// `Mob::age` when the state began.
    pub(super) since: u32,
    smash_ready: u32,
    slam_ready: u32,
    roar_ready: u32,
    /// The tick the slam hit the ground.
    landed: Option<u32>,
    revives: u8,
    /// Smashes started; its parity picks the swinging arm.
    pub(super) swings: u8,
    /// Set by the game for the critical hit it is about to deal.
    pub critical: bool,
    /// Where it is strolling to.
    wander: Option<[f64; 3]>,
    /// When the stroll, or the pause after it, ends.
    wander_until: u32,
}

pub fn is_brute(m: &Mob) -> bool {
    m.species() == Species::Zombie && m.custom_name.as_deref() == Some(NAME)
}

/// Gives a brute its own type values (hitbox, health, step, gravity). Safe to
/// call every tick; it does the work once.
pub fn ensure(m: &mut Mob) {
    if !is_brute(m) || m.kind.width == 1.4 {
        return;
    }
    let mut kind = (*m.kind).clone();
    kind.width = 1.4;
    kind.height = 3.2;
    kind.eye_height = 2.8;
    kind.max_health = MAX_HEALTH;
    kind.step_height = 1.0;
    kind.gravity = GRAVITY;
    kind.follow_range = DETECTION;
    kind.knockback_resistance = 1.0;
    kind.flags.burns_in_day = false;
    m.kind = Arc::new(kind);
    m.attrs.max_health = MAX_HEALTH;
    m.attrs.knockback_resistance = 1.0;
    m.attrs.follow_range = DETECTION;
    m.attrs.spawn_reinforcements = 0.0;
    m.persistent = true;
}

/// Turns a freshly summoned zombie into the boss.
pub fn transform(m: &mut Mob) {
    m.custom_name = Some(NAME.to_owned());
    m.custom_name_text = None;
    m.name_visible = true;
    m.extra.age = 0;
    m.extra.head = None;
    m.extra.chest = None;
    m.extra.legs = None;
    m.extra.feet = None;
    m.extra.main_hand = None;
    ensure(m);
    m.health = MAX_HEALTH;
    m.extra.brute.roar_ready = m.age + 100;
}

fn enter(m: &mut Mob, state: BossState, events: &mut Vec<MobEvent>) {
    m.extra.brute.state = state;
    m.extra.brute.since = m.age;
    let event = match state {
        BossState::Chasing => EVENT_CHASE,
        BossState::MeleeSmash => EVENT_SMASH,
        BossState::GroundSlam => EVENT_SLAM,
        BossState::RoarSummon => EVENT_ROAR,
        BossState::DownedReviving => EVENT_DOWNED,
    };
    events.push(MobEvent::EntityEvent {
        mob: m.id,
        event,
        at: feet(m),
    });
}

/// A client's copy of the pose the server entered.
pub fn client_event(m: &mut Mob, event: i8) {
    if !is_brute(m) {
        return;
    }
    let state = match event {
        EVENT_CHASE => BossState::Chasing,
        EVENT_SMASH => BossState::MeleeSmash,
        EVENT_SLAM => BossState::GroundSlam,
        EVENT_ROAR => BossState::RoarSummon,
        EVENT_DOWNED => BossState::DownedReviving,
        _ => return,
    };
    if state == BossState::MeleeSmash {
        m.extra.brute.swings = m.extra.brute.swings.wrapping_add(1);
    }
    m.extra.brute.state = state;
    m.extra.brute.since = m.age;
}

fn feet(m: &Mob) -> [f64; 3] {
    [m.position.x, m.position.y, m.position.z]
}

fn sound(m: &Mob, name: &'static str, pitch: f32, events: &mut Vec<MobEvent>) {
    events.push(MobEvent::Sound(name, feet(m), 1.5, pitch));
}

/// A ring of dust `radius` blocks around the brute.
fn ring(m: &Mob, radius: f64, events: &mut Vec<MobEvent>) {
    for i in 0..24 {
        let angle = f64::from(i) * std::f64::consts::TAU / 24.0;
        events.push(MobEvent::LevelParticles {
            kind: "poof",
            at: [
                m.position.x + angle.cos() * radius,
                m.position.y + 0.2,
                m.position.z + angle.sin() * radius,
            ],
            spread: [0.2, 0.1, 0.2],
            speed: 0.02,
            count: 3,
        });
    }
}

fn is_prey(species: Species) -> bool {
    matches!(species, Species::Villager | Species::IronGolem)
}

/// Hurts the villagers and iron golems within `radius`.
fn strike_prey(m: &Mob, w: &MobWorld, radius: f64, amount: f32, events: &mut Vec<MobEvent>) {
    let source = Damage {
        kind: DamageKind::MobAttack,
        attacker: Some(Who::Mob(m.id)),
        from: Some(feet(m)),
    };
    for prey in w.others {
        if prey.alive && is_prey(prey.species) && m.distance_sqr(prey.position) <= radius * radius {
            events.push(MobEvent::AttackMob {
                target: prey.id,
                amount,
                source,
            });
        }
    }
}

/// Strolls to random spots, pausing to look around between them.
fn wander(m: &mut Mob, tactics: &mut Tactics, w: &MobWorld, velocity: &mut Vec3) {
    if let Some([x, y, z]) = m.extra.brute.wander {
        let arrived = (x - m.position.x).hypot(z - m.position.z) < 1.5;
        if arrived || m.age >= m.extra.brute.wander_until {
            m.extra.brute.wander = None;
            m.extra.brute.wander_until = m.age + 40 + (m.random.next_float() * 40.0) as u32;
            m.ai.nav.stop();
        } else {
            walk(m, tactics, w, Vec3::new(x, y, z), WANDER_SPEED, velocity);
        }
    } else if m.age >= m.extra.brute.wander_until {
        let x = m.position.x + (m.random.next_double() - 0.5) * 20.0;
        let z = m.position.z + (m.random.next_double() - 0.5) * 20.0;
        m.extra.brute.wander = Some([x, m.position.y, z]);
        m.extra.brute.wander_until = m.age + 160;
    } else if m.age % 20 == 0 {
        m.head_yaw = m.body_yaw + (m.random.next_float() - 0.5) * 100.0;
    }
}

/// The brute's whole AI step, in place of the zombie's.
pub fn ai_step(m: &mut Mob, w: &MobWorld, events: &mut Vec<MobEvent>) {
    let mut tactics = m.extra.mutant.tactics;
    // Creative players are ignored; villagers and iron golems never are.
    let prey = w
        .others
        .iter()
        .filter(|s| s.alive && is_prey(s.species))
        .map(|s| s.position)
        .filter(|p| m.distance_sqr(*p) <= DETECTION * DETECTION)
        .min_by(|a, b| m.distance_sqr(*a).total_cmp(&m.distance_sqr(*b)));
    let target = super::mutant::sense(m, &mut tactics, w)
        .into_iter()
        .chain(prey)
        .min_by(|a, b| m.distance_sqr(*a).total_cmp(&m.distance_sqr(*b)));
    // Nobody to fight: drop the attack in progress and go back to strolling.
    if target.is_none()
        && !matches!(
            m.extra.brute.state,
            BossState::Chasing | BossState::DownedReviving
        )
    {
        enter(m, BossState::Chasing, events);
    }
    let elapsed = m.age.saturating_sub(m.extra.brute.since);
    let mut velocity = Vec3::new(0.0, m.velocity.y, 0.0);
    if !m.on_ground {
        velocity.x = m.velocity.x;
        velocity.z = m.velocity.z;
    }
    match m.extra.brute.state {
        BossState::Chasing => {
            if let Some(target) = target {
                m.extra.brute.wander = None;
                let (dx, dz) = (target.x - m.position.x, target.z - m.position.z);
                let distance = dx.hypot(dz);
                face(m, dx, dz);
                let level = (target.y - m.position.y).abs() < 3.0;
                if m.age >= m.extra.brute.roar_ready {
                    m.extra.brute.roar_ready = m.age + ROAR_COOLDOWN;
                    sound(m, "entity.warden.roar", 0.8, events);
                    sound(m, "entity.ender_dragon.growl", 0.5, events);
                    enter(m, BossState::RoarSummon, events);
                } else if level && distance < 2.8 && m.age >= m.extra.brute.smash_ready {
                    m.extra.brute.smash_ready = m.age + SMASH_COOLDOWN;
                    m.extra.brute.swings = m.extra.brute.swings.wrapping_add(1);
                    enter(m, BossState::MeleeSmash, events);
                } else if level
                    && distance < 5.5
                    && m.on_ground
                    && m.age >= m.extra.brute.slam_ready
                {
                    m.extra.brute.slam_ready = m.age + SLAM_COOLDOWN;
                    m.extra.brute.landed = None;
                    // 6.5 blocks a second.
                    velocity.y = 0.325;
                    enter(m, BossState::GroundSlam, events);
                } else {
                    if distance > 1.6 {
                        let goal = flank(m.id, m.position, target);
                        walk(m, &mut tactics, w, goal, SPEED, &mut velocity);
                    }
                    let (leap, smash) = anti_cheese(m, &mut tactics, target);
                    if let Some(leap) = leap {
                        velocity = leap;
                    }
                    if let Some(pos) = smash {
                        events.push(MobEvent::Mutant {
                            mob: m.id,
                            at: feet(m),
                            action: Action::Smash { pos },
                        });
                    }
                }
            } else {
                wander(m, &mut tactics, w, &mut velocity);
            }
        }
        BossState::MeleeSmash => {
            if elapsed == SMASH_WINDUP {
                sound(m, "entity.zombie.attack_iron_door", 0.6, events);
                events.push(MobEvent::BruteStrike {
                    mob: m.id,
                    at: feet(m),
                    radius: 2.8,
                    damage: 12.0,
                    push: 1.2,
                    lift: 0.5,
                });
                strike_prey(m, w, 2.8, 12.0, events);
            }
            if elapsed >= SMASH_END {
                enter(m, BossState::Chasing, events);
            }
        }
        BossState::GroundSlam => match m.extra.brute.landed {
            None if elapsed > 2 && m.on_ground => {
                m.extra.brute.landed = Some(m.age);
                sound(m, "entity.generic.explode", 0.7, events);
                sound(m, "entity.lightning_bolt.thunder", 0.5, events);
                for radius in [2.0, 4.0, 6.0] {
                    ring(m, radius, events);
                }
                events.push(MobEvent::BruteStrike {
                    mob: m.id,
                    at: feet(m),
                    radius: 6.0,
                    damage: 8.0,
                    push: 0.0,
                    // 11 blocks a second.
                    lift: 0.55,
                });
                strike_prey(m, w, 6.0, 8.0, events);
            }
            Some(landed) if m.age - landed >= SLAM_RECOVER => {
                enter(m, BossState::Chasing, events);
            }
            _ => {}
        },
        BossState::RoarSummon => {
            if elapsed == ROAR_END / 2 {
                ring(m, 3.0, events);
            }
            if elapsed >= ROAR_END {
                events.push(MobEvent::BruteMinions { at: feet(m) });
                enter(m, BossState::Chasing, events);
            }
        }
        BossState::DownedReviving => {
            if elapsed >= DOWNED_END {
                m.health = REVIVE_HEALTH;
                sound(m, "entity.zombie_villager.cure", 0.7, events);
                ring(m, 3.0, events);
                events.push(MobEvent::BruteStrike {
                    mob: m.id,
                    at: feet(m),
                    radius: 4.0,
                    damage: 0.0,
                    push: 1.0,
                    lift: 0.4,
                });
                enter(m, BossState::Chasing, events);
            }
        }
    }
    if m.fluids.in_water {
        velocity.y = 0.1;
    }
    m.extra.mutant.tactics = tactics;
    m.velocity = velocity;
    m.travel(w, Vec3::ZERO, events);
}

/// Before a blow lands. A downed brute only takes fire, a critical hit or a
/// kill command, any of which finishes it: `false` turns the blow away.
pub fn accept_damage(m: &mut Mob, amount: &mut f32, source: &Damage) -> bool {
    let critical = std::mem::take(&mut m.extra.brute.critical);
    if !is_brute(m) || m.extra.brute.state != BossState::DownedReviving {
        return true;
    }
    if !(critical || source.is_fire() || source.kind.bypasses_invulnerability()) {
        return false;
    }
    m.extra.brute.revives = MAX_REVIVES;
    m.invulnerable = 0;
    *amount = 10_000.0;
    true
}

/// After a blow lands: a lethal one knocks the brute down instead, twice.
pub fn after_damage(m: &mut Mob, source: &Damage) {
    if m.health > 0.0
        || !is_brute(m)
        || m.extra.brute.revives >= MAX_REVIVES
        || matches!(source.kind, DamageKind::OutOfWorld)
        || source.kind.bypasses_invulnerability()
    {
        return;
    }
    m.extra.brute.revives += 1;
    m.health = 1.0;
    let mut events = Vec::new();
    enter(m, BossState::DownedReviving, &mut events);
    m.outbox.append(&mut events);
}
