//! The witch, the spider, the iron golem, the villager and Herobrine.

use super::*;

/// Ticks between two of the witch's potions.
const POTION_COOLDOWN: u32 = 100;

pub(super) fn witch(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let elapsed = pose_time(m);
    if m.extra.mutant.state == State::Volley {
        let mark = m.extra.mutant.mark;
        face(m, mark[0] - m.position.x, mark[2] - m.position.z);
        if elapsed % 5 == 0 {
            warn(mark, 3.0, "witch", events);
        }
        if elapsed >= 24 {
            sound(m, "entity.witch.throw", 0.7, events);
            act(m, Action::Potion { target: mark }, events);
            enter(m, State::Hunting, events);
        }
        return;
    }
    let Some(target) = target else {
        return;
    };
    let distance = flat(m, target);
    face(m, target.x - m.position.x, target.z - m.position.z);
    if distance < 14.0 && m.age >= m.extra.mutant.special_ready {
        m.extra.mutant.special_ready = m.age + POTION_COOLDOWN;
        m.extra.mutant.mark = [target.x, target.y, target.z];
        sound(m, "entity.witch.celebrate", 0.7, events);
        enter(m, State::Volley, events);
    } else if distance > 8.0 {
        chase(m, tactics, w, target, Kind::Witch.body().4, velocity, events);
    }
}

pub(super) fn spider(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let Some(target) = target else {
        return;
    };
    let distance = flat(m, target);
    face(m, target.x - m.position.x, target.z - m.position.z);
    if distance > 5.0 && distance < 14.0 && m.age >= m.extra.mutant.special_ready {
        m.extra.mutant.special_ready = m.age + 90;
        sound(m, "entity.spider.ambient", 0.6, events);
        let spit = Action::Spit {
            from: [m.position.x, m.position.y + 1.2, m.position.z],
            target: [target.x, target.y + 0.5, target.z],
            friendly: false,
        };
        act(m, spit, events);
    } else if distance > 3.0 && distance < 9.0 && m.on_ground && m.age >= m.extra.mutant.heavy_ready
    {
        m.extra.mutant.heavy_ready = m.age + 110;
        *velocity = leap_velocity(m.position, target);
        sound(m, "entity.spider.hurt", 0.5, events);
    } else if distance < 3.0 && m.age >= m.extra.mutant.aux_ready {
        m.extra.mutant.aux_ready = m.age + 30;
        let bite = Action::Strike {
            radius: 3.0,
            damage: 7.0,
            push: 0.6,
            lift: 0.2,
        };
        act(m, bite, events);
    } else {
        chase(m, tactics, w, target, Kind::Spider.body().4, velocity, events);
    }
    if m.horizontal_collision {
        velocity.y = 0.25;
        m.fall_distance = 0.0;
    }
}

/// A wind-up with a warning ring, then one heavy blow.
#[allow(clippy::too_many_arguments)]
fn slammer(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
    (speed, radius, damage, lift, cooldown): (f64, f64, f32, f64, u32),
) {
    let elapsed = pose_time(m);
    if m.extra.mutant.state == State::Slam {
        if elapsed % 4 == 0 && elapsed < 16 {
            warn(feet(m), radius, "crit", events);
        }
        if elapsed == 16 {
            sound(m, "entity.iron_golem.attack", 0.6, events);
            let blow = Action::Strike {
                radius,
                damage,
                push: 1.2,
                lift,
            };
            act(m, blow, events);
        }
        if elapsed >= 28 {
            enter(m, State::Hunting, events);
        }
        return;
    }
    let Some(target) = target else {
        return;
    };
    if flat(m, target) < radius - 0.5 && m.age >= m.extra.mutant.heavy_ready {
        m.extra.mutant.heavy_ready = m.age + cooldown;
        enter(m, State::Slam, events);
    } else {
        chase(m, tactics, w, target, speed, velocity, events);
    }
}

pub(super) fn golem(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let values = (Kind::Golem.body().4, 5.0, 14.0, 0.8, 90);
    slammer(m, tactics, w, target, velocity, events, values);
}

pub(super) fn villager(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let values = (Kind::Villager.body().4, 3.5, 7.0, 0.35, 45);
    slammer(m, tactics, w, target, velocity, events, values);
}

/// Glitch Backstab, Telekinesis Throw and Ground Slam, each with its own
/// cooldown; the last two are announced before they land.
pub(super) fn herobrine(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let elapsed = pose_time(m);
    match m.extra.mutant.state {
        State::Volley => {
            if elapsed % 4 == 0 {
                warn(feet(m), 4.0, "portal", events);
            }
            if elapsed >= 24 {
                sound(m, "entity.evoker.cast_spell", 0.6, events);
                let throw = Action::Strike {
                    radius: 12.0,
                    damage: 5.0,
                    push: 0.4,
                    lift: 0.9,
                };
                act(m, throw, events);
                enter(m, State::Hunting, events);
            }
            return;
        }
        State::Slam => {
            if elapsed % 4 == 0 && elapsed < 20 {
                warn(feet(m), 6.0, "crit", events);
            }
            if elapsed == 20 {
                sound(m, "entity.generic.explode", 0.6, events);
                let slam = Action::Strike {
                    radius: 6.0,
                    damage: 10.0,
                    push: 1.4,
                    lift: 0.5,
                };
                act(m, slam, events);
            }
            if elapsed >= 32 {
                enter(m, State::Hunting, events);
            }
            return;
        }
        _ => {}
    }
    let Some(target) = target else {
        return;
    };
    let distance = flat(m, target);
    face(m, target.x - m.position.x, target.z - m.position.z);
    if distance > 5.0 && m.age >= m.extra.mutant.special_ready {
        m.extra.mutant.special_ready = m.age + 140;
        backstab(m, w, target, events);
    } else if distance < 5.0 && m.age >= m.extra.mutant.heavy_ready {
        m.extra.mutant.heavy_ready = m.age + 160;
        enter(m, State::Slam, events);
    } else if distance < 12.0 && m.age >= m.extra.mutant.aux_ready {
        m.extra.mutant.aux_ready = m.age + 220;
        enter(m, State::Volley, events);
    } else if distance < 2.5 && m.age >= tactics.leap_ready {
        tactics.leap_ready = m.age + 25;
        let blow = Action::Strike {
            radius: 2.5,
            damage: 7.0,
            push: 0.8,
            lift: 0.3,
        };
        act(m, blow, events);
    } else {
        chase(m, tactics, w, target, Kind::Herobrine.body().4, velocity, events);
    }
}

/// Blinks to just behind the prey, if there is floor there.
fn backstab(m: &mut Mob, w: &MobWorld, target: Vec3, events: &mut Vec<MobEvent>) {
    let k = 1.6 / flat(m, target).max(0.1);
    let to = Vec3::new(
        target.x + (target.x - m.position.x) * k,
        target.y,
        target.z + (target.z - m.position.z) * k,
    );
    let chest = |p: Vec3| Vec3::new(p.x, p.y + 1.0, p.z);
    let clear = w.line_of_sight(chest(target), chest(to));
    let floor = !w.line_of_sight(to, Vec3::new(to.x, to.y - 1.5, to.z));
    if clear && floor {
        sound(m, "entity.enderman.teleport", 0.5, events);
        warn(feet(m), 0.8, "portal", events);
        m.position = to;
        face(m, target.x - to.x, target.z - to.z);
        // A short breath before the knife.
        m.extra.mutant.heavy_ready = m.extra.mutant.heavy_ready.max(m.age + 16);
    }
}
