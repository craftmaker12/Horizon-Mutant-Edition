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
