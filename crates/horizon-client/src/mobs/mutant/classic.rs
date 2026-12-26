//! The warden, the wither, the spider pig and its web.

use super::*;

/// How far the warden can hear a player and reach with its beam.
const BEAM: f64 = 24.0;
/// Under this the warden feels a player even if they stand still.
const TOUCH: f64 = 3.0;

fn eyes(m: &Mob) -> [f64; 3] {
    [m.position.x, m.position.y + m.kind.eye_height, m.position.z]
}

/// The last noise, or whoever is close enough to touch. No line of sight.
pub(super) fn hear(m: &Mob, tactics: &mut Tactics, w: &MobWorld) -> Option<Vec3> {
    if let Some(p) = w
        .player
        .as_ref()
        .filter(|p| p.alive && !p.creative && !p.spectator)
        && m.distance_sqr(p.position) <= TOUCH * TOUCH
    {
        tactics.alert = Some(([p.position.x, p.position.y, p.position.z], m.age + MEMORY));
        return Some(p.position);
    }
    let (at, until) = tactics.alert?;
    if m.age >= until {
        tactics.alert = None;
        return None;
    }
    Some(point(at))
}

pub(super) fn warden(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let elapsed = pose_time(m);
    if (m.age + m.id) % 40 == 0 {
        sound(m, "entity.warden.heartbeat", 0.8, events);
    }
    match m.extra.mutant.state {
        // Charging the beam, aimed where the noise was.
        State::Screaming => {
            let mark = m.extra.mutant.mark;
            face(m, mark[0] - m.position.x, mark[2] - m.position.z);
            if elapsed % 6 == 0 && elapsed < 30 {
                warn(feet(m), 1.6, "sculk_charge_pop", events);
            }
            if elapsed == 30 {
                sound(m, "entity.warden.sonic_boom", 1.0, events);
                let from = [m.position.x, m.position.y + 2.8, m.position.z];
                let step = [0, 1, 2].map(|i| mark[i] + [0.0, 1.0, 0.0][i] - from[i]);
                let length = (step[0].powi(2) + step[1].powi(2) + step[2].powi(2))
                    .sqrt()
                    .max(0.1);
                let target = [0, 1, 2].map(|i| from[i] + step[i] / length * BEAM);
                // One burst every two blocks: twelve in all.
                for n in 1..=12 {
                    let k = f64::from(n) / 12.0;
                    events.push(MobEvent::LevelParticles {
                        kind: "sonic_boom",
                        at: [0, 1, 2].map(|i| from[i] + (target[i] - from[i]) * k),
                        spread: [0.0; 3],
                        speed: 0.0,
                        count: 1,
                    });
                }
                act(m, Action::SonicBeam { from, target }, events);
            }
            if elapsed >= 44 {
                enter(m, State::Hunting, events);
            }
        }
        // The seismic slam: a long wind-up, then a wide shock.
        State::Slam => {
            if elapsed % 5 == 0 && elapsed < 20 {
                warn(feet(m), 7.0, "crit", events);
            }
            if elapsed == 20 {
                sound(m, "entity.warden.attack_impact", 0.6, events);
                sound(m, "entity.generic.explode", 0.5, events);
                for radius in [2.5, 5.0] {
                    warn(feet(m), radius, "poof", events);
                }
                let blow = Action::Strike {
                    radius: 7.0,
                    damage: 16.0,
                    push: 1.6,
                    lift: 0.75,
                };
                act(m, blow, events);
            }
            if elapsed >= 36 {
                enter(m, State::Hunting, events);
            }
        }
        _ => {
            let Some(target) = target else {
                return;
            };
            let distance = flat(m, target);
            face(m, target.x - m.position.x, target.z - m.position.z);
            if distance < 5.5 && m.age >= m.extra.mutant.heavy_ready {
                m.extra.mutant.heavy_ready = m.age + 100;
                sound(m, "entity.warden.roar", 0.8, events);
                enter(m, State::Slam, events);
            } else if distance > 6.0 && distance < BEAM && m.age >= m.extra.mutant.special_ready {
                m.extra.mutant.special_ready = m.age + 120;
                m.extra.mutant.mark = [target.x, target.y, target.z];
                sound(m, "entity.warden.sonic_charge", 1.0, events);
                enter(m, State::Screaming, events);
            } else {
                if m.age >= m.extra.mutant.aux_ready {
                    m.extra.mutant.aux_ready = m.age + 240;
                    act(m, Action::Scream { radius: 16.0 }, events);
                }
                chase(m, tactics, w, target, Kind::Warden.body().4, velocity, events);
            }
        }
    }
}

fn shielded(m: &Mob) -> bool {
    m.health <= m.attrs.max_health * 0.5
}

/// Blasts never hurt the wither; past half health projectiles bounce and a
/// skull goes back to where they came from.
pub(super) fn wither_accepts(m: &mut Mob, source: &Damage) -> bool {
    if matches!(
        source.kind,
        DamageKind::Explosion | DamageKind::WitherSkull
    ) {
        return false;
    }
    let projectile = matches!(
        source.kind,
        DamageKind::Arrow | DamageKind::Thrown | DamageKind::Fireball | DamageKind::Fireworks
    );
    if !(projectile && shielded(m)) {
        return true;
    }
    if let Some(target) = source.from
        && m.age >= m.extra.mutant.reflect_ready
    {
        m.extra.mutant.reflect_ready = m.age + 10;
        let action = Action::Skulls {
            from: eyes(m),
            target,
            count: 1,
        };
        m.outbox.push(MobEvent::Mutant {
            mob: m.id,
            at: feet(m),
            action,
        });
        m.outbox.push(MobEvent::Sound(
            "item.shield.block",
            feet(m),
            1.5,
            0.6,
        ));
    }
    false
}

pub(super) fn wither(
    m: &mut Mob,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let elapsed = pose_time(m);
    let speed = Kind::Wither.body().4;
    if shielded(m) && m.age % 20 == 0 {
        warn(feet(m), 1.8, "soul_fire_flame", events);
    }
    // It hovers: a slow bob when there is nothing to do.
    velocity.y = (f64::from(m.age) * 0.08).sin() * 0.02;
    let Some(target) = target else {
        if m.extra.mutant.state != State::Hunting {
            enter(m, State::Hunting, events);
        }
        return;
    };
    let distance = flat(m, target);
    match m.extra.mutant.state {
        // The dark dash: a marked line, then a rush along it.
        State::Pounce => {
            velocity.y = 0.0;
            let mark = m.extra.mutant.mark;
            face(m, mark[0] - m.position.x, mark[2] - m.position.z);
            if elapsed % 4 == 0 && elapsed < 16 {
                warn(mark, 2.0, "smoke", events);
            }
            if elapsed >= 16 {
                let d = [0, 1, 2].map(|i| mark[i] - feet(m)[i]);
                let length = (d[0].powi(2) + d[1].powi(2) + d[2].powi(2))
                    .sqrt()
                    .max(0.1);
                *velocity = Vec3::new(
                    d[0] / length * 0.9,
                    d[1] / length * 0.9,
                    d[2] / length * 0.9,
                );
                if elapsed % 3 == 0 {
                    warn(feet(m), 1.0, "large_smoke", events);
                    let blow = Action::Strike {
                        radius: 3.0,
                        damage: 5.0,
                        push: 1.4,
                        lift: 0.4,
                    };
                    act(m, blow, events);
                }
                if elapsed >= 36 || length < 1.5 || m.horizontal_collision {
                    enter(m, State::Hunting, events);
                }
            }
        }
        State::Volley => {
            face(m, target.x - m.position.x, target.z - m.position.z);
            if matches!(elapsed, 16 | 28) {
                sound(m, "entity.wither.shoot", 0.9, events);
                let count = if shielded(m) { 5 } else { 3 };
                let target = [target.x, target.y + 0.8, target.z];
                act(
                    m,
                    Action::Skulls {
                        from: eyes(m),
                        target,
                        count,
                    },
                    events,
                );
            }
            if elapsed >= 36 {
                enter(m, State::Hunting, events);
            }
        }
        _ => {
            face(m, target.x - m.position.x, target.z - m.position.z);
            velocity.y = (target.y + 2.5 - m.position.y).clamp(-0.12, 0.15);
            if distance < 2.5 && m.age >= m.extra.mutant.tactics.leap_ready {
                // Close enough to claw.
                velocity.y = -0.15;
                let claw = Action::Strike {
                    radius: 3.5,
                    damage: 9.0,
                    push: 1.0,
                    lift: 0.3,
                };
                act(m, claw, events);
                m.extra.mutant.tactics.leap_ready = m.age + 30;
            } else if m.age >= m.extra.mutant.aux_ready {
                m.extra.mutant.aux_ready = m.age + 500;
                sound(m, "entity.wither.ambient", 0.6, events);
                warn(feet(m), 3.0, "large_smoke", events);
                act(m, Action::Guards, events);
            } else if distance > 5.0 && distance < 20.0 && m.age >= m.extra.mutant.heavy_ready {
                m.extra.mutant.heavy_ready = m.age + 180;
                m.extra.mutant.mark = [target.x, target.y, target.z];
                sound(m, "entity.wither.hurt", 0.5, events);
                enter(m, State::Pounce, events);
            } else if distance < 30.0 && m.age >= m.extra.mutant.special_ready {
                m.extra.mutant.special_ready = m.age + 90;
                enter(m, State::Volley, events);
            }
            if distance > 7.0 {
                let k = speed / distance;
                velocity.x = (target.x - m.position.x) * k;
                velocity.z = (target.z - m.position.z) * k;
            }
        }
    }
    // A wall in the way gives in.
    if m.horizontal_collision && m.age % 20 == 0 {
        let reach = 1.6 / distance.max(0.1);
        let pos = [
            (m.position.x + (target.x - m.position.x) * reach).floor() as i32,
            m.position.y.floor() as i32,
            (m.position.z + (target.z - m.position.z) * reach).floor() as i32,
        ];
        act(m, Action::Smash { pos }, events);
    }
}

pub(super) fn spider_pig(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    if let Some(r) = m.rider.filter(|_| m.extra.saddled) {
        ride(m, r, velocity);
        return;
    }
    let tamed = kind_of(m) == Some(Kind::TamedSpiderPig);
    let speed = Kind::SpiderPig.body().4;
    if (m.age + m.id * 7) % 120 == 0 {
        sound(m, "entity.pig.ambient", 0.8, events);
    }
    let Some(target) = target else {
        if let Some(p) = w.player.as_ref().filter(|p| tamed && !p.spectator)
            && flat(m, p.position) > 5.0
        {
            walk(m, tactics, w, p.position, speed, velocity);
        } else if ((m.age / 60 + m.id) % 4) == 0 {
            // A short stroll now and then.
            let angle = f64::from((m.age / 60 + m.id * 13) % 16) * std::f64::consts::TAU / 16.0;
            face(m, angle.cos(), angle.sin());
            velocity.x = angle.cos() * 0.07;
            velocity.z = angle.sin() * 0.07;
        }
        climb(m, velocity);
        return;
    };
    let distance = flat(m, target);
    face(m, target.x - m.position.x, target.z - m.position.z);
    if distance > 4.0 && distance < 14.0 && m.age >= m.extra.mutant.special_ready {
        m.extra.mutant.special_ready = m.age + 80;
        sound(m, "entity.spider.ambient", 1.4, events);
        let spit = Action::Spit {
            from: [m.position.x, m.position.y + 0.8, m.position.z],
            target: [target.x, target.y + 0.5, target.z],
            friendly: tamed,
        };
        act(m, spit, events);
    } else if distance > 2.5 && distance < 8.0 && m.on_ground && m.age >= m.extra.mutant.heavy_ready
    {
        m.extra.mutant.heavy_ready = m.age + 100;
        *velocity = leap_velocity(m.position, target);
        sound(m, "entity.pig.hurt", 0.7, events);
    } else if distance < 1.9 && m.age >= m.extra.mutant.aux_ready {
        m.extra.mutant.aux_ready = m.age + 25;
        sound(m, "entity.spider.hurt", 0.8, events);
        if tamed {
            // A tame one bites only monsters.
            act(
                m,
                Action::Web {
                    pos: [target.x, target.y, target.z],
                    friendly: true,
                },
                events,
            );
        } else {
            let bite = Action::Strike {
                radius: 2.2,
                damage: 4.0,
                push: 0.6,
                lift: 0.2,
            };
            act(m, bite, events);
        }
    } else if distance > 1.4 && m.on_ground {
        walk(m, tactics, w, target, speed, velocity);
    }
    climb(m, velocity);
}

/// Pressed against a wall, it goes up it.
fn climb(m: &mut Mob, velocity: &mut Vec3) {
    if m.horizontal_collision {
        velocity.y = 0.25;
        m.fall_distance = 0.0;
    }
}

/// The saddled ride: the rider's keys steer it, no carrot needed.
fn ride(m: &mut Mob, r: super::super::equine::Rider, velocity: &mut Vec3) {
    m.yaw = r.yaw;
    m.body_yaw = r.yaw;
    m.head_yaw = r.yaw;
    m.ai.nav.stop();
    let (sin, cos) = f64::from(r.yaw).to_radians().sin_cos();
    let forward = f64::from(r.forward) * if r.sprint { 0.38 } else { 0.27 };
    let strafe = f64::from(r.strafe) * 0.14;
    velocity.x = -sin * forward + cos * strafe;
    velocity.z = cos * forward + sin * strafe;
    if r.jumping && m.on_ground {
        velocity.y = 0.62;
    }
    // Climbs while pushed into a wall.
    if r.forward > 0.0 {
        climb(m, velocity);
    }
    m.fall_distance = 0.0;
}

/// A glob of web: a short ballistic flight.
pub(super) fn web(m: &mut Mob, w: &MobWorld, events: &mut Vec<MobEvent>) {
    let [x, mut y, z] = m.extra.mutant.flight;
    y -= 0.05;
    m.extra.mutant.flight = [x, y, z];
    let next = Vec3::new(m.position.x + x, m.position.y + y, m.position.z + z);
    let friendly = m.extra.mutant.friendly;
    let hit = if friendly {
        hostile_near(m, w).is_some_and(|p| m.distance_sqr(p) < 3.0)
    } else {
        w.player
            .as_ref()
            .is_some_and(|p| p.alive && !p.creative && m.distance_sqr(p.position) < 3.0)
    };
    if hit || !w.line_of_sight(m.position, next) || m.age > 60 {
        sound(m, "block.cobweb.place", 1.0, events);
        act(
            m,
            Action::Web {
                pos: feet(m),
                friendly,
            },
            events,
        );
        m.removed = true;
    } else {
        m.position = next;
    }
}
