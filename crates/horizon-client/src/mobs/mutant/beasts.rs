//! The Mutant Cat, the Mutant Hound (wild and loyal) and the Void Core's orb.

use super::*;

/// How long a cat or wolf takes to change: three seconds.
pub const MORPH_TICKS: u32 = 60;

/// Starts the change and tells the clients.
pub fn start_morph(m: &mut Mob) {
    let mut events = Vec::new();
    enter(m, State::Spawning, &mut events);
    m.outbox.append(&mut events);
}

/// The nearest entity passing `wanted` within `reach`.
fn nearest<'a>(
    m: &Mob,
    w: &'a MobWorld,
    reach: f64,
    wanted: impl Fn(&super::super::Seen) -> bool,
) -> Option<&'a super::super::Seen> {
    w.others
        .iter()
        .filter(|s| s.alive && s.id != m.id && wanted(s))
        .filter(|s| m.distance_sqr(s.position) <= reach * reach)
        .min_by(|a, b| {
            m.distance_sqr(a.position)
                .total_cmp(&m.distance_sqr(b.position))
        })
}

/// The change from a pet: smoke and sculk, and nothing else.
fn morphing(m: &mut Mob, events: &mut Vec<MobEvent>) -> bool {
    if m.extra.mutant.state != State::Spawning {
        return false;
    }
    let t = pose_time(m);
    if t >= MORPH_TICKS {
        enter(m, State::Hunting, events);
        return false;
    }
    // Sent again once the client knows the new name.
    if t == 2 {
        events.push(MobEvent::EntityEvent {
            mob: m.id,
            event: EVENT_BASE + 6,
            at: feet(m),
        });
    }
    if t % 5 == 0 {
        warn(feet(m), 0.6, "large_smoke", events);
        warn(feet(m), 1.0, "sculk_soul", events);
    }
    true
}

fn pounce(m: &mut Mob, target: Vec3, name: &'static str, events: &mut Vec<MobEvent>) -> Vec3 {
    sound(m, name, 0.7, events);
    enter(m, State::Airborne, events);
    leap_velocity(m.position, target)
}

fn land(m: &mut Mob, events: &mut Vec<MobEvent>) {
    if m.extra.mutant.state == State::Airborne && pose_time(m) > 4 && (m.on_ground || pose_time(m) > 40)
    {
        enter(m, State::Hunting, events);
    }
}

/// Hunts creepers first; players only when crowded or provoked.
pub(super) fn cat(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    if morphing(m, events) {
        return;
    }
    land(m, events);
    let speed = Kind::Cat.body().4;
    let tame = m.extra.tame;
    let owner = w
        .player
        .as_ref()
        .filter(|p| tame && !p.spectator && Some(p.uuid) == m.extra.owner)
        .map(|p| p.position);
    // A half-block wide creeper is a player's tamed minion.
    // A tamed one also defends against monsters.
    let prey = nearest(m, w, 24.0, |s| {
        (s.species == Species::Creeper && s.bounds.size().x > 0.55)
            || (tame && !s.tame && s.hostile && s.species != Species::Creeper)
    })
    .map(|s| (s.id, s.position));
    if let Some((id, at)) = prey {
        face(m, at.x - m.position.x, at.z - m.position.z);
        let distance = flat(m, at);
        if distance < 2.2 && m.age >= m.extra.mutant.special_ready {
            m.extra.mutant.special_ready = m.age + 15;
            sound(m, "entity.cat.hiss", 0.5, events);
            let maul = Action::Maul {
                target: id,
                damage: 9.0,
                heal: 6.0,
            };
            act(m, maul, events);
        } else if distance > 3.0 && distance < 9.0 && m.on_ground && m.age >= m.extra.mutant.heavy_ready
        {
            m.extra.mutant.heavy_ready = m.age + 60;
            *velocity = pounce(m, at, "entity.cat.hiss", events);
        } else if distance > 1.5 && m.on_ground {
            walk(m, tactics, w, at, speed, velocity);
        }
        return;
    }
    if tame {
        if let Some(p) = owner {
            if flat(m, p) > 24.0 {
                m.position = p;
            } else if flat(m, p) > 4.0 {
                walk(m, tactics, w, p, speed, velocity);
            }
        }
        return;
    }
    let player = w
        .player
        .as_ref()
        .filter(|p| p.alive && !p.creative && !p.spectator);
    if let Some(p) = player
        && !p.sneaking
        && m.distance_sqr(p.position) <= 9.0
    {
        m.extra.mutant.angry_until = m.age + 200;
    }
    if m.age >= m.extra.mutant.angry_until {
        return;
    }
    let Some(target) = sense(m, tactics, w) else {
        return;
    };
    face(m, target.x - m.position.x, target.z - m.position.z);
    let distance = flat(m, target);
    if distance < 2.2 && m.age >= m.extra.mutant.special_ready {
        m.extra.mutant.special_ready = m.age + 25;
        sound(m, "entity.cat.hiss", 0.5, events);
        let bite = Action::Bite {
            radius: 2.4,
            damage: 6.0,
            bleed: false,
        };
        act(m, bite, events);
    } else if distance < 6.0 && distance > 1.8 && m.on_ground && m.age >= m.extra.mutant.heavy_ready
    {
        m.extra.mutant.heavy_ready = m.age + 70;
        *velocity = pounce(m, target, "entity.cat.hiss", events);
    } else if distance > 1.5 && m.on_ground {
        walk(m, tactics, w, target, speed, velocity);
    }
}

pub(super) fn hound(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    if morphing(m, events) {
        return;
    }
    land(m, events);
    let tamed = kind_of(m) == Some(Kind::TamedDog);
    let speed = Kind::Dog.body().4;
    let owner = m.extra.owner;
    let owner = w
        .player
        .as_ref()
        .filter(|p| tamed && !p.spectator && Some(p.uuid) == owner)
        .map(|p| p.position);
    let (target, prey) = if tamed {
        // Monsters and mutants, never pets or its owner.
        let prey = nearest(m, w, 16.0, |s| {
            !s.tame
                && (s.hostile
                    || s.species == Species::Warden
                    // Wild hounds and mutant cats, by their size.
                    || (matches!(s.species, Species::Wolf | Species::Cat)
                        && s.bounds.size().x > 1.0))
                && !(s.species == Species::Creeper && s.bounds.size().x <= 0.55)
        });
        (prey.map(|s| s.position), prey.map(|s| s.id))
    } else {
        (sense(m, tactics, w), None)
    };
    let Some(target) = target else {
        if let Some(p) = owner {
            if flat(m, p) > 24.0 {
                m.position = p;
            } else if flat(m, p) > 4.0 {
                walk(m, tactics, w, p, speed, velocity);
            }
        }
        return;
    };
    face(m, target.x - m.position.x, target.z - m.position.z);
    let distance = flat(m, target);
    if !tamed && m.age >= m.extra.mutant.aux_ready {
        m.extra.mutant.aux_ready = m.age + 400;
        sound(m, "entity.wolf.howl", 0.5, events);
        let at = [target.x, target.y, target.z];
        act(m, Action::Howl { at }, events);
    }
    if distance < 2.4 && m.age >= m.extra.mutant.special_ready {
        m.extra.mutant.special_ready = m.age + 20;
        sound(m, "entity.wolf.growl", 0.5, events);
        let attack = match prey {
            Some(id) => Action::Maul {
                target: id,
                damage: 8.0,
                heal: 0.0,
            },
            None => Action::Bite {
                radius: 2.6,
                damage: 7.0,
                bleed: true,
            },
        };
        act(m, attack, events);
    } else if distance > 3.0 && distance < 10.0 && m.on_ground && m.age >= m.extra.mutant.heavy_ready
    {
        m.extra.mutant.heavy_ready = m.age + 70;
        *velocity = pounce(m, target, "entity.wolf.growl", events);
    } else if distance > 1.8 && m.on_ground {
        walk(m, tactics, w, target, speed, velocity);
    }
}

/// A slow straight flight that bursts on a block, a mob, or after four seconds.
pub(super) fn orb(m: &mut Mob, w: &MobWorld, events: &mut Vec<MobEvent>) {
    let [x, y, z] = m.extra.mutant.flight;
    let next = Vec3::new(m.position.x + x, m.position.y + y, m.position.z + z);
    let hit = nearest(m, w, 1.5, |s| !s.tame).is_some();
    if hit || !w.line_of_sight(m.position, next) || m.age > 80 {
        sound(m, "entity.generic.explode", 1.4, events);
        let burst = Action::VoidBurst {
            pos: feet(m),
            ahead: [next.x, next.y, next.z],
        };
        act(m, burst, events);
        m.removed = true;
        return;
    }
    if m.age % 3 == 0 {
        events.push(MobEvent::LevelParticles {
            kind: "portal",
            at: feet(m),
            spread: [0.1, 0.1, 0.1],
            speed: 0.01,
            count: 2,
        });
    }
    m.position = next;
}
