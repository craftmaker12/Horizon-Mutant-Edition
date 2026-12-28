//! The mutants' damage rules and the shared tactics.

use horizon_client::mobs::mutant::{self, Kind, State};
use horizon_client::mobs::{Damage, DamageKind, Mob, MobTypes};
use horizon_core::geometry::Vec3;
use std::sync::Arc;

/// A mutant built from a minimal type of its base mob, without game resources.
fn summoned(kind: Kind) -> Mob {
    let id = format!("minecraft:{}", kind.base());
    let dir = std::env::temp_dir().join(format!(
        "horizon-mutant-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("entity-types.json"), format!(r#"{{"{id}":{{}}}}"#)).unwrap();
    std::fs::write(
        dir.join("entity-models.json"),
        format!(r#"{{"{id}#main":{{}}}}"#),
    )
    .unwrap();
    let types = MobTypes::load(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let mut m = Mob::new(1, Arc::new(types.types[&id].clone()), Vec3::ZERO, 0.0);
    mutant::transform(&mut m, kind);
    m
}

fn hit(m: &mut Mob, kind: DamageKind, amount: f32) -> bool {
    m.invulnerable = 0;
    m.damage(amount, Damage::of(kind))
}

#[test]
fn lightning_and_blasts_heal_the_creeper() {
    let mut m = summoned(Kind::Creeper);
    hit(&mut m, DamageKind::PlayerAttack, 50.0);
    let hurt = m.health;
    assert!(!hit(&mut m, DamageKind::Explosion, 20.0));
    assert!(m.health > hurt);
    assert!(!hit(&mut m, DamageKind::LightningBolt, 5.0));
}

#[test]
fn creeper_and_enderman_turn_critical_before_dying() {
    for kind in [Kind::Creeper, Kind::Enderman] {
        let mut m = summoned(kind);
        hit(&mut m, DamageKind::PlayerAttack, 1000.0);
        assert!(m.alive());
        assert_eq!(m.extra.mutant.state, State::Critical);
        assert!(!hit(&mut m, DamageKind::PlayerAttack, 1000.0));
        hit(&mut m, DamageKind::GenericKill, f32::MAX);
        assert!(!m.alive());
    }
}

#[test]
fn a_skeleton_dies_outright() {
    let mut m = summoned(Kind::Skeleton);
    hit(&mut m, DamageKind::PlayerAttack, 1000.0);
    assert!(!m.alive());
}

#[test]
fn mutants_approach_from_different_sides() {
    let target = Vec3::new(20.0, 0.0, 0.0);
    let one = mutant::flank(1, Vec3::ZERO, target);
    let two = mutant::flank(2, Vec3::ZERO, target);
    assert!((one.x - two.x).hypot(one.z - two.z) > 1.0);
    // Close in, the target itself is the goal.
    let near = mutant::flank(1, Vec3::new(18.0, 0.0, 0.0), target);
    assert_eq!((near.x, near.z), (20.0, 0.0));
}

#[test]
fn a_thrown_boulder_comes_down_on_its_mark() {
    let (from, to) = ([0.0, 4.0, 0.0], [12.0, 0.0, 5.0]);
    let [vx, mut vy, vz] = mutant::throw_velocity(from, to);
    let mut p = from;
    for _ in 0..40 {
        vy -= 0.05;
        p = [p[0] + vx, p[1] + vy, p[2] + vz];
        if p[1] <= to[1] {
            break;
        }
    }
    assert!((p[0] - to[0]).hypot(p[2] - to[2]) < 2.0, "{p:?}");
}

#[test]
fn a_leap_rises_towards_a_player_on_a_pillar() {
    let v = mutant::leap_velocity(Vec3::ZERO, Vec3::new(3.0, 5.0, 0.0));
    assert!(v.y > 0.7 && v.x > 0.0);
}

#[test]
fn every_kind_transforms_and_is_recognised() {
    for kind in Kind::ALL {
        let m = summoned(kind);
        assert_eq!(mutant::kind_of(&m), Some(kind), "{kind:?}");
    }
}

#[test]
fn a_half_dead_wither_turns_projectiles_back() {
    let mut m = summoned(Kind::Wither);
    assert!(!hit(&mut m, DamageKind::Explosion, 20.0));
    assert!(hit(&mut m, DamageKind::Arrow, 9.0));
    hit(&mut m, DamageKind::PlayerAttack, 200.0);
    let hurt = m.health;
    assert!(!hit(&mut m, DamageKind::Arrow, 9.0));
    assert_eq!(m.health, hurt);
    assert!(hit(&mut m, DamageKind::PlayerAttack, 9.0));
}

#[test]
fn milestones_come_one_a_night_in_order() {
    use mutant::due;
    assert!(due(4, 0).is_none());
    assert_eq!(due(5, 0), Some((None, 1)));
    assert!(due(11, 1).is_none());
    assert_eq!(due(12, 1), Some((Some(Kind::Skeleton), 2)));
    // A world that jumped ahead still meets them one by one.
    assert_eq!(due(40, 0), Some((None, 1)));
    assert_eq!(due(16, 3), Some((Some(Kind::Creeper), 4)));
    assert_eq!(due(21, 7), Some((Some(Kind::Enderman), 8)));
    assert_eq!(due(26, 15), Some((None, 0)));
    assert!(due(27, 15).is_none());
}

/// An arrow loosed from `z` blocks along the way a fresh mutant faces.
fn arrow_from(m: &mut Mob, z: f64, amount: f32) -> bool {
    m.invulnerable = 0;
    let from = Some([0.0, 0.0, z]);
    m.damage(
        amount,
        Damage {
            kind: DamageKind::Arrow,
            attacker: None,
            from,
        },
    )
}

#[test]
fn the_wildfire_turns_frontal_arrows_until_its_plates_break() {
    let mut m = summoned(Kind::Wildfire);
    let full = m.health;
    // It faces +z at yaw 0: an arrow from behind gets through.
    assert!(arrow_from(&mut m, -10.0, 5.0));
    assert!(m.health < full);
    let hurt = m.health;
    // Four plates of twenty each.
    for broken in 1..=mutant::PLATES {
        assert!(!arrow_from(&mut m, 10.0, mutant::PLATE_HEALTH));
        assert_eq!(mutant::broken_plates(&m), broken);
    }
    assert_eq!(m.health, hurt);
    assert_eq!(m.extra.mutant.state, State::Staggered);
    assert!(arrow_from(&mut m, 10.0, 9.0));
    assert!(m.health < hurt);
}

#[test]
fn a_change_cannot_be_interrupted() {
    let mut m = summoned(Kind::Cat);
    mutant::beasts::start_morph(&mut m);
    let health = m.health;
    m.damage(
        10.0,
        Damage {
            kind: DamageKind::PlayerAttack,
            attacker: None,
            from: None,
        },
    );
    assert_eq!(m.health, health);
}

#[test]
fn the_beasts_leave_corpses_and_the_orb_does_not() {
    for kind in [Kind::Cat, Kind::Dog, Kind::TamedDog] {
        assert!(mutant::leaves_corpse(&summoned(kind)), "{kind:?}");
    }
    assert!(!mutant::leaves_corpse(&summoned(Kind::VoidOrb)));
}
