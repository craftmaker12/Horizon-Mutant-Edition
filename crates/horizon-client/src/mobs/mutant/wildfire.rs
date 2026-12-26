//! The Wildfire, the mutant blaze of the nether fortresses: a hovering core
//! behind four circling shield plates.

use super::*;

pub const PLATES: u8 = 4;
/// The damage one plate soaks up before it breaks.
pub const PLATE_HEALTH: f32 = 20.0;
/// The entity event for "no plate broken"; the next four count the broken.
const PLATE_EVENT: i8 = 105;
/// How long the plates stay down once all four are broken.
pub(super) const STAGGER_TICKS: u32 = 100;
/// Closer than this and the ground slam answers.
const SLAM_REACH: f64 = 4.5;

pub fn broken_plates(m: &Mob) -> u8 {
    (m.extra.mutant.shield_wear / PLATE_HEALTH)
        .floor()
        .clamp(0.0, f32::from(PLATES)) as u8
}

fn plates_event(m: &Mob) -> MobEvent {
    MobEvent::EntityEvent {
        mob: m.id,
        event: PLATE_EVENT + broken_plates(m) as i8,
        at: feet(m),
    }
}

/// A client's copy of the plate count. Returns whether the event was one.
pub(super) fn client_plates(m: &mut Mob, event: i8) -> bool {
    let broken = i32::from(event) - i32::from(PLATE_EVENT);
    if kind_of(m) != Some(Kind::Wildfire) || !(0..=i32::from(PLATES)).contains(&broken) {
        return false;
    }
    m.extra.mutant.shield_wear = broken as f32 * PLATE_HEALTH;
    true
}

/// Whether `from` lies in the half circle the wildfire faces.
fn in_front(m: &Mob, from: [f64; 3]) -> bool {
    let (sin, cos) = f64::from(m.yaw).to_radians().sin_cos();
    let (dx, dz) = (from[0] - m.position.x, from[2] - m.position.z);
    dz * cos - dx * sin >= 0.0
}

/// Wears the plates down, and tells the clients when one goes.
fn wear(m: &mut Mob, amount: f32) {
    let before = broken_plates(m);
    m.extra.mutant.shield_wear += amount;
    if broken_plates(m) == before {
        return;
    }
    let event = plates_event(m);
    m.outbox.push(event);
    m.outbox
        .push(MobEvent::Sound("item.shield.break", feet(m), 1.5, 0.7));
    if broken_plates(m) == PLATES {
        let mut events = Vec::new();
        enter(m, State::Staggered, &mut events);
        m.outbox.append(&mut events);
        m.outbox
            .push(MobEvent::Sound("entity.blaze.hurt", feet(m), 2.0, 0.5));
    }
}

/// Before a blow lands. Projectiles from the front break on the plates;
/// blades and blasts get through but chip them.
pub(super) fn accepts(m: &mut Mob, amount: f32, source: &Damage) -> bool {
    // Its own burst, and anything that burns, is nothing to it.
    if matches!(source.kind, DamageKind::Fireball)
        && source.attacker == Some(super::super::Who::Mob(m.id))
    {
        return false;
    }
    if broken_plates(m) >= PLATES {
        return true;
    }
    let projectile = matches!(
        source.kind,
        DamageKind::Arrow
            | DamageKind::Thrown
            | DamageKind::Fireball
            | DamageKind::Fireworks
            | DamageKind::WindCharge
            | DamageKind::WitherSkull
            | DamageKind::Spit
    );
    if projectile {
        // With no origin to judge by, the plates take it.
        if source.from.is_none_or(|from| in_front(m, from)) {
            if let Some(from) = source.from {
                let age = m.age;
                m.extra.mutant.tactics.hear(from, age);
            }
            m.outbox
                .push(MobEvent::Sound("item.shield.block", feet(m), 1.5, 0.8));
            wear(m, amount.max(3.0));
            return false;
        }
        return true;
    }
    let chip = match source.kind {
        DamageKind::PlayerAttack | DamageKind::MaceSmash | DamageKind::Spear => 0.5,
        DamageKind::Explosion => 2.0,
        _ => 0.0,
    };
    // Once per flinch, so that spam clicks do not strip it.
    if chip > 0.0 && m.age >= m.extra.mutant.reflect_ready {
        m.extra.mutant.reflect_ready = m.age + 10;
        wear(m, amount * chip);
    }
    true
}

/// A lick of flame now and then: two particles every eighth tick at most.
fn flames(m: &Mob, events: &mut Vec<MobEvent>) {
    if (m.age + m.id) % 8 != 0 {
        return;
    }
    events.push(MobEvent::LevelParticles {
        kind: "flame",
        at: [m.position.x, m.position.y + 1.3, m.position.z],
        spread: [0.6, 0.8, 0.6],
        speed: 0.01,
        count: 2,
    });
}

pub(super) fn ai_step(
    m: &mut Mob,
    tactics: &mut Tactics,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let elapsed = pose_time(m);
    let speed = Kind::Wildfire.body().4;
    m.fall_distance = 0.0;
    flames(m, events);
    if (m.age + m.id) % 50 == 0 {
        sound(m, "entity.blaze.ambient", 0.6, events);
    }
    // It hovers, bobbing gently.
    velocity.x = 0.0;
    velocity.z = 0.0;
    velocity.y = (f64::from(m.age) * 0.1).sin() * 0.02;
    if m.extra.mutant.state == State::Staggered {
        velocity.y = -0.08;
        if elapsed % 10 == 0 {
            warn(feet(m), 1.2, "large_smoke", events);
        }
        if elapsed >= STAGGER_TICKS {
            m.extra.mutant.shield_wear = 0.0;
            events.push(plates_event(m));
            sound(m, "item.armor.equip_netherite", 0.6, events);
            enter(m, State::Hunting, events);
        }
        return;
    }
    let Some(target) = target else {
        if m.extra.mutant.state != State::Hunting {
            enter(m, State::Hunting, events);
        }
        if !m.on_ground {
            velocity.y -= 0.03;
        }
        return;
    };
    let distance = flat(m, target);
    face(m, target.x - m.position.x, target.z - m.position.z);
    match m.extra.mutant.state {
        // The ground slam: a marked ring, a dive, then the shockwave.
        State::Slam => {
            velocity.y = -0.25;
            if elapsed % 4 == 0 && elapsed < 16 {
                warn(feet(m), 5.5, "flame", events);
            }
            if elapsed == 16 {
                sound(m, "entity.generic.explode", 0.7, events);
                sound(m, "item.firecharge.use", 0.6, events);
                for radius in [2.0, 4.0] {
                    warn(feet(m), radius, "flame", events);
                }
                let shock = Action::FireShock {
                    radius: 5.5,
                    damage: 10.0,
                };
                act(m, shock, events);
            }
            if elapsed >= 30 {
                enter(m, State::Hunting, events);
            }
        }
        // Three fireballs, four ticks apart.
        State::Volley => {
            if elapsed < 16 && elapsed % 4 == 0 {
                warn(feet(m), 1.2, "flame", events);
            }
            if matches!(elapsed, 16 | 20 | 24) {
                sound(m, "entity.blaze.shoot", 1.0, events);
                // From beyond the plates, level with the core.
                let reach = 1.1 / distance.max(0.1);
                let from = [
                    m.position.x + (target.x - m.position.x) * reach,
                    m.position.y + 1.5,
                    m.position.z + (target.z - m.position.z) * reach,
                ];
                let target = [target.x, target.y + 0.9, target.z];
                act(m, Action::Fireball { from, target }, events);
            }
            if elapsed >= 34 {
                enter(m, State::Hunting, events);
            }
        }
        _ => {
            velocity.y = (target.y + 0.8 - m.position.y).clamp(-0.12, 0.16);
            let near = distance < SLAM_REACH && (target.y - m.position.y).abs() < 4.0;
            if near && m.age >= m.extra.mutant.heavy_ready {
                m.extra.mutant.heavy_ready = m.age + 100;
                sound(m, "entity.blaze.ambient", 0.4, events);
                enter(m, State::Slam, events);
                return;
            }
            if tactics.sees && distance < 28.0 && m.age >= m.extra.mutant.special_ready {
                m.extra.mutant.special_ready = m.age + 70;
                enter(m, State::Volley, events);
                return;
            }
            // Keep a firing distance; close in when the player is hidden.
            if distance > 8.0 || (!tactics.sees && distance > 1.5) {
                let goal = flank(m.id, m.position, target);
                let (dx, dz) = (goal.x - m.position.x, goal.z - m.position.z);
                let length = dx.hypot(dz).max(0.1);
                velocity.x = dx / length * speed;
                velocity.z = dz / length * speed;
            }
            // Over whatever is in the way.
            if m.horizontal_collision {
                velocity.y = 0.2;
            }
        }
    }
}
