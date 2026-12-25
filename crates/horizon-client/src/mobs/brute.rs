//! The Mutant Brute, a Horizon-only boss. It is a zombie named [`NAME`]: the
//! wire and the save format keep vanilla's zombie, and both the server and its
//! clients recognise it by that name. Its states, hitbox and cuboid model live
//! here; players are hurt by the game (`game/brute.rs`).

use super::{Damage, DamageKind, Mob, MobEvent, MobWorld, Part, Polygon, Species, anim::Poses};
use crate::mesher::Vertex;
use horizon_core::geometry::Vec3;
use std::sync::Arc;

pub const NAME: &str = "Mutant Brute";
pub const MAX_HEALTH: f32 = 150.0;
const REVIVE_HEALTH: f32 = 45.0;
const MAX_REVIVES: u8 = 2;
/// 3.2 blocks a second.
const SPEED: f64 = 0.16;
/// 24 m/s² at 20 ticks a second.
const GRAVITY: f64 = 0.06;
const DETECTION: f64 = 32.0;

const SMASH_WINDUP: u32 = 8;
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

#[derive(Clone, Copy, Debug, Default)]
pub struct Brute {
    pub state: BossState,
    /// `Mob::age` when the state began.
    since: u32,
    smash_ready: u32,
    slam_ready: u32,
    roar_ready: u32,
    /// The tick the slam hit the ground.
    landed: Option<u32>,
    revives: u8,
    /// Smashes started; its parity picks the swinging arm.
    swings: u8,
    /// Set by the game for the critical hit it is about to deal.
    pub critical: bool,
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

/// The brute's whole AI step, in place of the zombie's.
pub fn ai_step(m: &mut Mob, w: &MobWorld, events: &mut Vec<MobEvent>) {
    let target = w
        .player
        .as_ref()
        .filter(|p| p.alive && !p.creative)
        .map(|p| p.position)
        .filter(|p| m.distance_sqr(*p) <= DETECTION * DETECTION);
    let elapsed = m.age.saturating_sub(m.extra.brute.since);
    let mut velocity = Vec3::new(0.0, m.velocity.y, 0.0);
    match m.extra.brute.state {
        BossState::Chasing => {
            if let Some(target) = target {
                let (dx, dz) = (target.x - m.position.x, target.z - m.position.z);
                let distance = dx.hypot(dz);
                let yaw = (-dx).atan2(dz).to_degrees() as f32;
                m.yaw = yaw;
                m.body_yaw = yaw;
                m.head_yaw = yaw;
                let level = (target.y - m.position.y).abs() < 3.0;
                if m.age >= m.extra.brute.roar_ready {
                    m.extra.brute.roar_ready = m.age + ROAR_COOLDOWN;
                    sound(m, "entity.warden.roar", 0.8, events);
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
                } else if distance > 1.6 {
                    velocity.x = dx / distance * SPEED;
                    velocity.z = dz / distance * SPEED;
                }
            }
        }
        BossState::MeleeSmash => {
            if elapsed == SMASH_WINDUP {
                sound(m, "entity.zombie.attack_iron_door", 0.6, events);
                events.push(MobEvent::BruteStrike {
                    at: feet(m),
                    radius: 2.8,
                    damage: 12.0,
                    push: 1.2,
                    lift: 0.5,
                });
            }
            if elapsed >= SMASH_END {
                enter(m, BossState::Chasing, events);
            }
        }
        BossState::GroundSlam => match m.extra.brute.landed {
            None if elapsed > 2 && m.on_ground => {
                m.extra.brute.landed = Some(m.age);
                sound(m, "entity.generic.explode", 0.7, events);
                for radius in [2.0, 4.0, 6.0] {
                    ring(m, radius, events);
                }
                events.push(MobEvent::BruteStrike {
                    at: feet(m),
                    radius: 6.0,
                    damage: 8.0,
                    push: 0.0,
                    // 11 blocks a second.
                    lift: 0.55,
                });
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

/// A box in model pixels (y down, the feet at y 24), relative to its pivot.
fn cuboid(name: &str, pivot: [f32; 3], from: [f32; 3], size: [f32; 3], x_rot: f32) -> Part {
    let [x0, y0, z0] = from;
    let [x1, y1, z1] = [x0 + size[0], y0 + size[1], z0 + size[2]];
    let c = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    let faces = [
        ([5, 4, 0, 1], [0.0, -1.0, 0.0]),
        ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
        ([0, 4, 7, 3], [-1.0, 0.0, 0.0]),
        ([1, 0, 3, 2], [0.0, 0.0, -1.0]),
        ([5, 1, 2, 6], [1.0, 0.0, 0.0]),
        ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
    ];
    Part {
        name: name.to_owned(),
        pose: [pivot[0], pivot[1], pivot[2], x_rot, 0.0, 0.0, 1.0, 1.0, 1.0],
        polygons: faces
            .iter()
            .map(|(corners, normal)| Polygon {
                normal: *normal,
                vertices: std::array::from_fn(|k| {
                    let p: [f32; 3] = c[corners[k]];
                    [p[0], p[1], p[2], 0.5, 0.5]
                }),
            })
            .collect(),
        children: Vec::new(),
    }
}

/// The parts with their colours (RGB), posed for this frame.
fn model(m: &Mob, alpha: f32) -> (Vec<(Part, u32)>, [Part; 2]) {
    use std::f32::consts::PI;
    let b = &m.extra.brute;
    let t = m.age.saturating_sub(b.since) as f32 + alpha;
    let swing = m.limb_speed.min(1.0);
    let stride = (m.limb_position * 0.6662).cos() * swing;
    let mut arms = [stride * 0.9, -stride * 0.9];
    let mut head = 0.25;
    match b.state {
        BossState::MeleeSmash => {
            let arm = usize::from(b.swings & 1);
            arms[arm] = if t < SMASH_WINDUP as f32 {
                -2.6 * t / SMASH_WINDUP as f32
            } else {
                -0.4
            };
        }
        BossState::GroundSlam => {
            // Overhead in the air, down once it lands.
            arms = [if m.on_ground && t > 3.0 {
                -0.5
            } else {
                -PI + 0.2
            }; 2];
        }
        BossState::RoarSummon => {
            head = -0.8;
            arms = [-0.5; 2];
        }
        BossState::Chasing | BossState::DownedReviving => {}
    }
    const SKIN: u32 = 0x5E_7D4A;
    const DARK: u32 = 0x47_6038;
    const PANTS: u32 = 0x39_3447;
    let parts = vec![
        (
            cuboid(
                "torso",
                [0.0, -1.6, 0.0],
                [-10.4, -19.2, -6.4],
                [20.8, 19.2, 12.8],
                0.12,
            ),
            SKIN,
        ),
        (
            cuboid(
                "waist",
                [0.0, -1.6, 0.0],
                [-7.2, 0.0, -4.8],
                [14.4, 8.0, 9.6],
                0.0,
            ),
            PANTS,
        ),
        (
            cuboid(
                "right_leg",
                [-4.0, 6.4, 0.0],
                [-3.6, 0.0, -3.6],
                [7.2, 17.6, 7.2],
                stride * 1.1,
            ),
            PANTS,
        ),
        (
            cuboid(
                "left_leg",
                [4.0, 6.4, 0.0],
                [-3.6, 0.0, -3.6],
                [7.2, 17.6, 7.2],
                -stride * 1.1,
            ),
            PANTS,
        ),
        (
            cuboid(
                "right_arm",
                [-14.6, -17.0, -1.0],
                [-4.2, -3.0, -4.2],
                [8.4, 28.0, 8.4],
                arms[0],
            ),
            DARK,
        ),
        (
            cuboid(
                "left_arm",
                [14.0, -17.0, -1.0],
                [-3.6, -2.0, -3.6],
                [7.2, 25.6, 7.2],
                arms[1],
            ),
            SKIN,
        ),
        (
            cuboid(
                "head",
                [0.0, -19.0, -6.0],
                [-5.2, -8.0, -7.0],
                [10.4, 10.4, 10.4],
                head,
            ),
            DARK,
        ),
    ];
    // Eyes turn with the head: the same pivot, just in front of its face.
    let eyes = [-3.4, 1.4].map(|x| {
        cuboid(
            "eye",
            [0.0, -19.0, -6.0],
            [x, -4.5, -7.1],
            [2.0, 1.4, 0.1],
            head,
        )
    });
    (parts, eyes)
}

/// Draws the brute in place of the zombie's model, untextured but tinted.
pub fn draw(
    m: &Mob,
    alpha: f32,
    base: glam::Mat4,
    uv: [f32; 4],
    light: u32,
    overlay: u32,
    out: &mut Vec<Vertex>,
) {
    let base = if m.extra.brute.state == BossState::DownedReviving {
        // Flat on its back, pivoting at the feet.
        base * glam::Mat4::from_translation(glam::Vec3::new(0.0, 1.5 - 0.4, 0.0))
            * glam::Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2)
            * glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.5, 0.0))
    } else {
        base
    };
    let poses = Poses::default();
    let (parts, eyes) = model(m, alpha);
    for (part, rgb) in &parts {
        let color = super::render::abgr(*rgb);
        super::render::draw(part, base, &poses, uv, color, light, overlay, out);
    }
    let start = out.len();
    for eye in &eyes {
        let color = super::render::abgr(0xFF_1A1A);
        super::render::draw(eye, base, &poses, uv, color, 240 | 240 << 8, 0, out);
    }
    for vertex in &mut out[start..] {
        vertex.normal = [0; 4];
    }
}
