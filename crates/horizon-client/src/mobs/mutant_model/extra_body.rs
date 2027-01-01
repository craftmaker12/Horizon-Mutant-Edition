//! The bodies of the witch, the spider, the iron golem and the villager.

use super::{Bone, Mat, Pose};
use crate::mobs::mutant::State;

/// Tall, in a torn robe, under a glowing hat.
pub(super) fn witch(p: &Pose) -> Bone {
    const ROBE: u32 = 0x3A_1F52;
    const SKIN: u32 = 0x8F_A878;
    const GLOW: u32 = 0xB0_50FF;
    const HAT: u32 = 0x1C_1028;
    let raise = if p.state == State::Volley { -2.3 } else { p.stride(0.6) };
    let mut root = Bone::default();
    for side in [-1.0_f32, 1.0] {
        let mut leg = Bone::new([side * 3.0, 6.0, 0.0], [p.stride(side), 0.0, 0.0]);
        leg.cube([-2.0, 0.0, -2.0], [4.0, 18.0, 4.0], Mat::Cloth, HAT);
        root.add(leg);
    }
    root.cube([-7.0, -14.0, -4.0], [14.0, 22.0, 8.0], Mat::Cloth, ROBE);
    for (i, x) in [-7.0_f32, -2.5, 3.0].into_iter().enumerate() {
        root.cube([x, 8.0, -4.2], [4.0, 4.0 + i as f32 * 2.0, 1.0], Mat::Cloth, ROBE);
        root.cube([x, 8.0, 3.2], [4.0, 9.0 - i as f32 * 2.0, 1.0], Mat::Cloth, ROBE);
    }
    for (side, swing) in [(-1.0_f32, raise), (1.0, p.stride(-0.6))] {
        let mut arm = Bone::new([side * 9.0, -12.0, 0.0], [swing, 0.0, -side * 0.15]);
        arm.cube([-2.0, 0.0, -2.0], [4.0, 16.0, 4.0], Mat::Cloth, ROBE)
            .cube([-1.5, 16.0, -1.5], [3.0, 3.0, 3.0], Mat::Skin, SKIN);
        if side < 0.0 {
            arm.cube([-2.0, 19.0, -2.0], [4.0, 4.0, 4.0], Mat::Glow, 0x50_FF70);
        }
        root.add(arm);
    }
    let mut head = Bone::new([0.0, -14.0, 0.0], [p.breath() * 0.05, 0.0, 0.0]);
    head.cube([-5.0, -10.0, -5.0], [10.0, 10.0, 10.0], Mat::Skin, SKIN)
        .cube([-1.0, -5.0, -8.0], [2.0, 5.0, 3.0], Mat::Skin, SKIN)
        .pair([1.5, -7.0, -5.2], [2.0, 1.5, 0.3], Mat::Glow, GLOW)
        .cube([-9.0, -11.0, -9.0], [18.0, 1.5, 18.0], Mat::Cloth, HAT)
        .cube([-5.5, -15.0, -5.5], [11.0, 4.0, 11.0], Mat::Cloth, HAT)
        .cube([-5.8, -12.5, -5.8], [11.6, 1.5, 11.6], Mat::Glow, GLOW)
        .cube([-3.5, -20.0, -3.0], [7.0, 5.0, 7.0], Mat::Cloth, HAT)
        .cube([-2.0, -24.0, 0.0], [4.0, 4.0, 4.0], Mat::Cloth, HAT);
    root.add(head);
    root
}

/// A wide abdomen on eight jointed legs.
pub(super) fn spider(p: &Pose) -> Bone {
    const HIDE: u32 = 0x2A_2428;
    const RED: u32 = 0xFF_2030;
    let mut root = Bone::default();
    root.cube([-8.0, 8.0, -6.0], [16.0, 9.0, 12.0], Mat::Scale, HIDE)
        .cube([-11.0, 4.0, 6.0], [22.0, 14.0, 20.0], Mat::Scale, HIDE)
        .cube([-3.0, 3.5, 10.0], [6.0, 0.5, 12.0], Mat::Glow, RED)
        .cube([-6.0, 7.0, -15.0], [12.0, 10.0, 9.0], Mat::Scale, HIDE)
        .pair([1.0, 10.0, -15.2], [2.5, 2.0, 0.3], Mat::Glow, RED)
        .pair([4.0, 8.0, -15.2], [1.5, 1.5, 0.3], Mat::Glow, RED)
        .pair([1.5, 16.0, -16.0], [2.0, 5.0, 2.0], Mat::Bone, 0xD0_C8B0);
    for side in [-1.0_f32, 1.0] {
        for (i, z) in [-5.0_f32, -1.0, 3.0, 7.0].into_iter().enumerate() {
            let turn = if i % 2 == 0 { side } else { -side };
            let yaw = side * (0.6 - i as f32 * 0.4) + p.stride(turn) * 0.4;
            let mut leg = Bone::new([side * 7.0, 12.0, z], [0.0, yaw, -side * 0.5]);
            let from = if side < 0.0 { -13.0 } else { 0.0 };
            leg.cube([from, -1.5, -1.5], [13.0, 3.0, 3.0], Mat::Scale, HIDE);
            let mut shin = Bone::new([side * 13.0, 0.0, 0.0], [0.0, 0.0, side * 1.5]);
            let from = if side < 0.0 { -16.0 } else { 0.0 };
            shin.cube([from, -1.0, -1.0], [16.0, 2.0, 2.0], Mat::Plate, HIDE);
            leg.add(shin);
            root.add(leg);
        }
    }
    root
}

/// A rusted giant with a glowing core and heavy fists.
pub(super) fn golem(p: &Pose) -> Bone {
    const IRON: u32 = 0xB8_B0A8;
    const RUST: u32 = 0x8A_5A40;
    const CORE: u32 = 0xFF_8020;
    let slam = match p.state {
        State::Slam if p.t < 16.0 => Some(-2.8 * (p.t / 16.0).min(1.0)),
        State::Slam => Some(-0.6),
        _ => None,
    };
    let mut root = Bone::default();
    for side in [-1.0_f32, 1.0] {
        let mut leg = Bone::new([side * 7.0, 5.0, 0.0], [p.stride(side) * 0.7, 0.0, 0.0]);
        leg.cube([-4.0, 0.0, -4.0], [8.0, 19.0, 8.0], Mat::Plate, IRON)
            .cube([-4.5, 13.0, -5.0], [9.0, 6.0, 10.0], Mat::Plate, RUST);
        root.add(leg);
    }
    root.cube([-8.0, -1.0, -5.0], [16.0, 7.0, 10.0], Mat::Plate, RUST)
        .cube([-15.0, -20.0, -8.0], [30.0, 19.0, 16.0], Mat::Plate, IRON)
        .cube([-4.0, -15.0, -8.5], [8.0, 8.0, 0.5], Mat::Glow, CORE)
        .pair([9.0, -27.0, -5.0], [8.0, 7.0, 10.0], Mat::Plate, RUST);
    for side in [-1.0_f32, 1.0] {
        let swing = slam.unwrap_or_else(|| p.stride(-side * 0.8));
        let mut arm = Bone::new([side * 19.0, -18.0, 0.0], [swing, 0.0, -side * 0.08]);
        arm.cube([-3.5, -2.0, -4.0], [7.0, 24.0, 8.0], Mat::Plate, IRON)
            .cube([-5.5, 20.0, -6.0], [11.0, 12.0, 12.0], Mat::Plate, RUST);
        root.add(arm);
    }
    let mut head = Bone::new([0.0, -20.0, -4.0], [p.breath() * 0.03, 0.0, 0.0]);
    head.cube([-6.0, -10.0, -6.0], [12.0, 10.0, 11.0], Mat::Plate, IRON)
        .pair([1.5, -7.0, -6.2], [3.0, 2.0, 0.3], Mat::Glow, CORE)
        .cube([-1.5, -5.0, -9.0], [3.0, 7.0, 3.0], Mat::Plate, RUST);
    root.add(head);
    root
}

/// A hunched villager grown too big, with emerald growths.
pub(super) fn villager(p: &Pose) -> Bone {
    const ROBE: u32 = 0x6A_4A30;
    const SKIN: u32 = 0xB0_8060;
    const GEM: u32 = 0x30_FF80;
    let fist = if p.state == State::Slam { -2.2 } else { p.stride(-0.7) };
    let mut root = Bone::default();
    for side in [-1.0_f32, 1.0] {
        let mut leg = Bone::new([side * 3.5, 9.0, 0.0], [p.stride(side), 0.0, 0.0]);
        leg.cube([-2.5, 0.0, -2.5], [5.0, 15.0, 5.0], Mat::Cloth, ROBE);
        root.add(leg);
    }
    let mut body = Bone::new([0.0, 9.0, 0.0], [0.25 + p.breath() * 0.02, 0.0, 0.0]);
    body.cube([-8.0, -20.0, -5.0], [16.0, 20.0, 10.0], Mat::Cloth, ROBE)
        .cube([-6.0, -23.0, 3.0], [5.0, 8.0, 5.0], Mat::Glow, GEM)
        .cube([2.0, -18.0, 4.0], [4.0, 6.0, 4.0], Mat::Glow, GEM);
    for (side, swing) in [(-1.0_f32, fist), (1.0, p.stride(0.7))] {
        let mut arm = Bone::new([side * 10.0, -17.0, 0.0], [swing, 0.0, -side * 0.1]);
        arm.cube([-2.5, 0.0, -2.5], [5.0, 18.0, 5.0], Mat::Cloth, ROBE)
            .cube([-3.0, 17.0, -3.0], [6.0, 6.0, 6.0], Mat::Skin, SKIN);
        body.add(arm);
    }
    let mut head = Bone::new([0.0, -20.0, -3.0], [-0.2, 0.0, 0.0]);
    head.cube([-5.0, -12.0, -5.0], [10.0, 12.0, 10.0], Mat::Skin, SKIN)
        .cube([-1.5, -5.0, -9.0], [3.0, 8.0, 4.0], Mat::Skin, SKIN)
        .cube([-4.0, -8.5, -5.2], [8.0, 1.0, 0.3], Mat::Cloth, 0x30_2018)
        .pair([1.5, -7.5, -5.2], [2.0, 1.5, 0.3], Mat::Glow, GEM);
    body.add(head);
    root.add(body);
    root
}

/// A plain miner with empty white eyes.
pub(super) fn herobrine(p: &Pose) -> Bone {
    const SKIN: u32 = 0xB0_8060;
    const SHIRT: u32 = 0x10_A0A8;
    const TROUSERS: u32 = 0x3A_3A98;
    const HAIR: u32 = 0x30_2010;
    let mut root = Bone::default();
    for side in [-1.0_f32, 1.0] {
        let mut leg = Bone::new([side * 2.0, 12.0, 0.0], [p.stride(side), 0.0, 0.0]);
        leg.cube([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], Mat::Cloth, TROUSERS);
        root.add(leg);
        let mut arm = Bone::new([side * 6.0, 2.0, 0.0], [p.stride(-side), 0.0, 0.0]);
        arm.cube([-2.0, -2.0, -2.0], [4.0, 4.0, 4.0], Mat::Cloth, SHIRT)
            .cube([-2.0, 2.0, -2.0], [4.0, 8.0, 4.0], Mat::Skin, SKIN);
        root.add(arm);
    }
    root.cube([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], Mat::Cloth, SHIRT);
    let mut head = Bone::at([0.0, 0.0, 0.0]);
    head.cube([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], Mat::Skin, SKIN)
        .cube([-4.2, -8.2, -4.2], [8.4, 2.5, 8.4], Mat::Cloth, HAIR)
        .pair([1.0, -4.5, -4.2], [2.0, 1.0, 0.2], Mat::Glow, 0xFF_FFFF);
    root.add(head);
    root
}
