//! The Mutant Brute, a Horizon-only boss. It is a zombie named [`NAME`]: the
//! wire and the save format keep vanilla's zombie, and both the server and its
//! clients recognise it by that name. Its states, hitbox and cuboid model live
//! here; players are hurt by the game (`game/brute.rs`).

use super::{
    Damage, DamageKind, Mob, MobEvent, MobWorld, Part, Polygon, Species, Who, anim::Poses,
};
use crate::mesher::Vertex;
use horizon_core::geometry::Vec3;
use horizon_core::random::RandomSource;
use std::sync::Arc;

pub const NAME: &str = "Mutant Brute";
pub const MAX_HEALTH: f32 = 150.0;
const REVIVE_HEALTH: f32 = 45.0;
const MAX_REVIVES: u8 = 2;
/// 3.4 blocks a second.
const SPEED: f64 = 0.17;
/// Jumps about 1.25 blocks, for ledges the step-up can't take.
const JUMP: f64 = 0.42;
/// 24 m/s² at 20 ticks a second.
const GRAVITY: f64 = 0.06;
const DETECTION: f64 = 32.0;
/// Two blocks a second while nothing is in sight.
const WANDER_SPEED: f64 = 0.1;
const REPATH: u32 = 20;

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
    /// Where it is strolling to.
    wander: Option<[f64; 3]>,
    /// When the stroll, or the pause after it, ends.
    wander_until: u32,
    /// The tick of the next path search.
    repath: u32,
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

fn face(m: &mut Mob, dx: f64, dz: f64) {
    let yaw = (-dx).atan2(dz).to_degrees() as f32;
    m.yaw = yaw;
    m.body_yaw = yaw;
    m.head_yaw = yaw;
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

/// Sets the horizontal velocity towards `goal`, around obstacles when the
/// pathfinder knows a way and straight at it when it does not.
fn walk(m: &mut Mob, w: &MobWorld, goal: Vec3, speed: f64, velocity: &mut Vec3) {
    if m.age >= m.extra.brute.repath {
        // A search needs ground under the feet; try again next tick without it.
        if m.on_ground || m.fluids.in_water {
            m.extra.brute.repath = m.age + REPATH;
            m.ai.nav.stop();
            m.update_max_visited_nodes();
            m.ai.nav.path = m.create_path_to_entity(w, [goal.x, goal.y, goal.z], 1);
        }
    }
    let width = m.width();
    let position = m.position;
    let mut next = goal;
    if let Some(path) = m.ai.nav.path.as_mut() {
        while !path.is_done() {
            let node = path.entity_pos_at(path.next, width);
            if (node.x - position.x).hypot(node.z - position.z) > 0.5 {
                next = node;
                break;
            }
            path.advance();
        }
    }
    let (dx, dz) = (next.x - position.x, next.z - position.z);
    let distance = dx.hypot(dz);
    if distance < 1.0e-4 {
        return;
    }
    face(m, dx, dz);
    velocity.x = dx / distance * speed;
    velocity.z = dz / distance * speed;
    if m.horizontal_collision && m.on_ground {
        velocity.y = JUMP;
    }
}

/// Strolls to random spots, pausing to look around between them.
fn wander(m: &mut Mob, w: &MobWorld, velocity: &mut Vec3) {
    if let Some([x, y, z]) = m.extra.brute.wander {
        let arrived = (x - m.position.x).hypot(z - m.position.z) < 1.5;
        if arrived || m.age >= m.extra.brute.wander_until {
            m.extra.brute.wander = None;
            m.extra.brute.wander_until = m.age + 40 + (m.random.next_float() * 40.0) as u32;
            m.ai.nav.stop();
        } else {
            walk(m, w, Vec3::new(x, y, z), WANDER_SPEED, velocity);
        }
    } else if m.age >= m.extra.brute.wander_until {
        let x = m.position.x + (m.random.next_double() - 0.5) * 20.0;
        let z = m.position.z + (m.random.next_double() - 0.5) * 20.0;
        m.extra.brute.wander = Some([x, m.position.y, z]);
        m.extra.brute.wander_until = m.age + 160;
        m.extra.brute.repath = m.age;
    } else if m.age % 20 == 0 {
        m.head_yaw = m.body_yaw + (m.random.next_float() - 0.5) * 100.0;
    }
}

/// The brute's whole AI step, in place of the zombie's.
pub fn ai_step(m: &mut Mob, w: &MobWorld, events: &mut Vec<MobEvent>) {
    let near = |p: Vec3| m.distance_sqr(p) <= DETECTION * DETECTION;
    let player = w
        .player
        .as_ref()
        .filter(|p| p.alive && !p.creative)
        .map(|p| p.position);
    // Creative players are ignored; villagers and iron golems never are.
    let target = w
        .others
        .iter()
        .filter(|s| s.alive && is_prey(s.species))
        .map(|s| s.position)
        .chain(player)
        .filter(|p| near(*p))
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
                } else if distance > 1.6 {
                    walk(m, w, target, SPEED, &mut velocity);
                }
            } else {
                wander(m, w, &mut velocity);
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
fn model(m: &Mob, alpha: f32) -> Vec<(Part, u32)> {
    use std::f32::consts::PI;
    let b = &m.extra.brute;
    let t = m.age.saturating_sub(b.since) as f32 + alpha;
    let swing = m.limb_speed.min(1.0);
    let stride = (m.limb_position * 0.6662).cos() * swing;
    let mut arms = [stride * 0.9, -stride * 0.9];
    let mut head = 0.1;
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
    const SKIN: u32 = 0x4E_7A34;
    const SHIRT: u32 = 0x00_8B8B;
    const PANTS: u32 = 0x3B_2E7E;
    const EYES: u32 = 0x11_1111;
    // About 15 degrees forward.
    const LEAN: f32 = 0.262;
    const TEAL: u32 = 0x00_A3A3;
    const DARK_TEAL: u32 = 0x00_6B6B;
    const MOSS: u32 = 0x3C_5E28;
    const DARK_PANTS: u32 = 0x2C_2260;
    let mut parts = Vec::new();
    let mut add = |pivot, from, size, x_rot, rgb| {
        parts.push((cuboid("brute", pivot, from, size, x_rot), rgb));
    };
    // The broad torso, 1.625 x 1.25 x 0.95 blocks, and the skin showing through it.
    let chest = [0.0, 1.0, 0.0];
    add(chest, [-13.0, -20.0, -7.6], [26.0, 20.0, 15.2], LEAN, SHIRT);
    for (from, size) in [
        // Shoulders.
        ([-13.2, -20.2, -7.8], [8.0, 5.0, 15.6]),
        ([8.2, -20.2, -7.8], [5.0, 3.0, 15.6]),
        // Tears in the front and back.
        ([1.0, -10.0, -7.75], [6.0, 5.0, 0.2]),
        ([4.0, -5.0, -7.75], [3.0, 3.0, 0.2]),
        ([-9.0, -6.0, -7.75], [4.0, 6.0, 0.2]),
        ([-13.0, -15.0, -7.75], [3.0, 2.0, 0.2]),
        ([9.0, -13.0, -7.75], [2.0, 2.0, 0.2]),
        ([-3.0, -15.0, 7.55], [8.0, 7.0, 0.2]),
        ([6.0, -7.0, 7.55], [5.0, 4.0, 0.2]),
        ([-11.0, -5.0, 7.55], [4.0, 3.0, 0.2]),
    ] {
        add(chest, from, size, LEAN, SKIN);
    }
    // Lighter and darker threads around the tears.
    for (from, size, rgb) in [
        ([-6.0, -18.0, -7.72], [4.0, 2.0, 0.2], TEAL),
        ([7.0, -10.0, -7.72], [2.0, 3.0, 0.2], TEAL),
        ([-9.0, -8.0, -7.72], [2.0, 2.0, 0.2], DARK_TEAL),
        ([-1.0, -5.0, -7.72], [3.0, 2.0, 0.2], DARK_TEAL),
        ([-4.0, -18.0, -7.78], [2.0, 2.0, 0.2], MOSS),
        ([3.0, -8.0, -7.8], [2.0, 2.0, 0.2], MOSS),
        ([-9.0, -13.0, 7.52], [4.0, 3.0, 0.2], TEAL),
        ([5.0, -17.0, 7.52], [5.0, 3.0, 0.2], DARK_TEAL),
        ([-1.0, -13.0, 7.62], [3.0, 3.0, 0.2], MOSS),
    ] {
        add(chest, from, size, LEAN, rgb);
    }
    add(
        [0.0, 1.0, 0.0],
        [-8.0, -1.0, -5.0],
        [16.0, 7.0, 10.0],
        0.0,
        PANTS,
    );
    // Stocky legs: torn purple trousers over bare shins.
    for (x, rot) in [(-4.4, stride * 1.1), (4.4, -stride * 1.1)] {
        let hip = [x, 6.0, 0.0];
        add(hip, [-4.0, 0.0, -4.0], [8.0, 12.0, 8.0], rot, PANTS);
        add(hip, [-3.8, 12.0, -3.8], [7.6, 6.0, 7.6], rot, SKIN);
        add(hip, [-4.0, 12.0, -4.0], [3.0, 3.0, 8.0], rot, PANTS);
        // Rips and stains, front and back.
        add(hip, [0.5, 6.0, -4.15], [2.0, 2.0, 0.2], rot, SKIN);
        add(hip, [-3.0, 2.0, -4.12], [3.0, 2.0, 0.2], rot, DARK_PANTS);
        add(hip, [-2.0, 8.0, 3.95], [3.0, 3.0, 0.2], rot, SKIN);
        add(hip, [1.0, 3.0, 3.92], [2.0, 3.0, 0.2], rot, DARK_PANTS);
    }
    // Extra-long arms, 0.46 x 1.75 x 0.46 blocks, with teal cuffs.
    for (x, rot) in [(-16.7, arms[0]), (16.7, arms[1])] {
        let shoulder = [x, -14.0, -4.0];
        add(
            shoulder,
            [-3.68, -3.0, -3.68],
            [7.36, 28.0, 7.36],
            rot,
            SKIN,
        );
        add(shoulder, [-4.0, -3.2, -4.0], [8.0, 9.0, 8.0], rot, SHIRT);
        add(shoulder, [-4.0, 5.8, -4.0], [8.0, 2.0, 4.0], rot, SHIRT);
    }
    // The head, low and forward between the shoulders, with hollow eyes.
    let neck = [0.0, -16.0, -9.0];
    add(neck, [-5.2, -6.0, -7.5], [10.4, 9.6, 10.4], head, SKIN);
    for x in [-3.6, 1.2] {
        add(neck, [x, -2.6, -7.65], [2.4, 2.0, 0.2], head, EYES);
    }
    parts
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
    for (part, rgb) in &model(m, alpha) {
        let color = super::render::abgr(*rgb);
        super::render::draw(part, base, &poses, uv, color, light, overlay, out);
    }
}
