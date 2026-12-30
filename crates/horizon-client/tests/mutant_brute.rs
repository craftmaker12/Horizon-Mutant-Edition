//! The Mutant Brute's knock-down and death rules.

use horizon_client::mobs::brute::{BossState, transform};
use horizon_client::mobs::{Damage, DamageKind, Mob, MobTypes};
use horizon_core::geometry::Vec3;
use std::sync::Arc;

/// A brute built from a minimal zombie type, without game resources.
fn brute() -> Mob {
    let dir = std::env::temp_dir().join(format!(
        "horizon-brute-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("entity-types.json"), r#"{"minecraft:zombie":{}}"#).unwrap();
    std::fs::write(
        dir.join("entity-models.json"),
        r#"{"minecraft:zombie#main":{}}"#,
    )
    .unwrap();
    let types = MobTypes::load(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let kind = Arc::new(types.types["minecraft:zombie"].clone());
    let mut m = Mob::new(1, kind, Vec3::ZERO, 0.0);
    transform(&mut m);
    m
}

/// One hit that lands outside the hurt cooldown.
fn hit(m: &mut Mob, kind: DamageKind, amount: f32) -> bool {
    m.invulnerable = 0;
    m.damage(amount, Damage::of(kind))
}

fn stand_up(m: &mut Mob) {
    m.health = 45.0;
    m.extra.brute.state = BossState::Chasing;
}

#[test]
fn falls_twice_and_dies_on_the_third_lethal_hit() {
    let mut m = brute();
    assert_eq!(m.health, 150.0);
    for _ in 0..2 {
        assert!(hit(&mut m, DamageKind::PlayerAttack, 1000.0));
        assert!(m.alive());
        assert_eq!(m.extra.brute.state, BossState::DownedReviving);
        // A downed brute shrugs off an ordinary blow.
        assert!(!hit(&mut m, DamageKind::PlayerAttack, 1000.0));
        stand_up(&mut m);
    }
    hit(&mut m, DamageKind::PlayerAttack, 1000.0);
    assert!(!m.alive());
}

#[test]
fn fire_or_a_critical_hit_finishes_a_downed_brute() {
    let mut burned = brute();
    hit(&mut burned, DamageKind::PlayerAttack, 1000.0);
    hit(&mut burned, DamageKind::OnFire, 1.0);
    assert!(!burned.alive());

    let mut struck = brute();
    hit(&mut struck, DamageKind::PlayerAttack, 1000.0);
    struck.extra.brute.critical = true;
    hit(&mut struck, DamageKind::PlayerAttack, 1.0);
    assert!(!struck.alive());
}

#[test]
fn a_kill_command_is_not_survived() {
    let mut m = brute();
    hit(&mut m, DamageKind::GenericKill, f32::MAX);
    assert!(!m.alive());
}

/// The game's own mod reader accepts the built-in items.
#[test]
fn the_built_in_mod_loads_with_its_items() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("mutant-content");
    let package = horizon_mods::Package::read(&root).unwrap();
    let content = horizon_mods::Content::read(&root, &package.manifest).unwrap();
    assert_eq!(content.items.len(), 50);
    assert_eq!(content.creative_tabs.len(), 1);
    assert_eq!(content.blocks.len(), 10);
}
