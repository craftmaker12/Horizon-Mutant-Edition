//! The Mutant Cat, the Mutant Hound and the void orb. Few boxes, for phones.

use super::{Bone, Mat, Pose};
use crate::mobs::mutant::{State, beasts::MORPH_TICKS};

const BONE: u32 = 0xD8_D2BA;
const DARK: u32 = 0x14_1014;

/// Grows out of the pet it was while the change runs.
fn swell(p: &Pose, root: &mut Bone) {
    if p.state == State::Spawning && p.t < MORPH_TICKS as f32 {
        let shake = (p.t * 2.7).sin() * 0.12 * (1.0 - p.t / MORPH_TICKS as f32);
        root.rot[2] = shake;
    }
}

/// Long-limbed, ribs bared, a jaw too big for its head.
pub(super) fn cat(p: &Pose) -> Bone {
    const HIDE: u32 = 0x2B_2630;
    const FLESH: u32 = 0x7A_2028;
    const EYES: u32 = 0xB8_FF2A;
    let leap = p.state == State::Airborne;
    let mut root = Bone::default();
    for (x, z, side) in [(-5.0, -8.0, 1.0), (5.0, -8.0, -1.0), (-5.0, 8.0, -1.0), (5.0, 8.0, 1.0)] {
        let swing = if leap {
            if z < 0.0 { -1.1 } else { 1.1 }
        } else {
            p.stride(side)
        };
        let mut leg = Bone::new([x, 9.0, z], [swing, 0.0, 0.0]);
        leg.cube([-1.5, -1.0, -1.5], [3.0, 8.0, 3.0], Mat::Skin, HIDE);
        let mut shin = Bone::new([0.0, 7.0, 0.0], [p.knee(side), 0.0, 0.0]);
        shin.cube([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], Mat::Bone, BONE)
            .cube([-1.8, 7.0, -3.0], [3.6, 1.0, 5.0], Mat::Skin, HIDE);
        leg.add(shin);
        root.add(leg);
    }
    root.cube([-4.0, 4.0, -10.0], [8.0, 6.0, 8.0], Mat::Skin, HIDE)
        .cube([-2.5, 5.0, -2.0], [5.0, 4.0, 8.0], Mat::Skin, FLESH)
        .cube([-3.5, 4.0, 6.0], [7.0, 6.0, 5.0], Mat::Skin, HIDE)
        .cube([-1.0, 2.5, -8.0], [2.0, 2.0, 18.0], Mat::Bone, BONE);
    for z in [-1.0, 1.5, 4.0] {
        root.pair([3.0, 4.0, z], [1.0, 6.0, 1.0], Mat::Bone, BONE);
    }
    let mut tail = Bone::new([0.0, 5.0, 11.0], [0.7 + p.breath() * 0.2, p.breath() * 0.3, 0.0]);
    tail.cube([-1.0, -1.0, 0.0], [2.0, 2.0, 14.0], Mat::Bone, BONE);
    root.add(tail);
    let mut head = Bone::new([0.0, 6.0, -10.0], [p.breath() * 0.05, 0.0, 0.0]);
    head.cube([-4.5, -5.0, -7.0], [9.0, 6.0, 8.0], Mat::Skin, HIDE)
        .pair([2.0, -8.0, -2.0], [2.0, 3.0, 2.0], Mat::Skin, HIDE)
        .pair([1.2, -3.5, -7.3], [2.2, 1.2, 0.4], Mat::Glow, EYES)
        .pair([2.6, 0.8, -8.6], [0.8, 2.6, 0.8], Mat::Bone, BONE);
    let open = if p.state == State::Hunting { 0.2 + p.breath() * 0.08 } else { 0.7 };
    let mut jaw = Bone::new([0.0, 1.0, -1.0], [open, 0.0, 0.0]);
    jaw.cube([-4.0, 0.0, -8.0], [8.0, 2.0, 8.0], Mat::Skin, FLESH)
        .pair([2.4, -2.0, -7.8], [0.8, 2.0, 0.8], Mat::Bone, BONE)
        .pair([0.6, -1.0, -7.8], [0.8, 1.0, 0.8], Mat::Bone, BONE);
    head.add(jaw);
    root.add(head);
    swell(p, &mut root);
    root
}

/// Heavy shoulders under spiked plate and a skull for a face.
pub(super) fn hound(p: &Pose, tamed: bool) -> Bone {
    const HIDE: u32 = 0x3A_3438;
    const IRON: u32 = 0x55_5A66;
    let eyes = if tamed { 0x30_F0FF } else { 0xFF_2A1A };
    let leap = p.state == State::Airborne;
    let mut root = Bone::default();
    for (x, z, side) in [(-8.0, -8.0, 1.0), (8.0, -8.0, -1.0), (-6.0, 10.0, -1.0), (6.0, 10.0, 1.0)] {
        let swing = if leap {
            if z < 0.0 { -1.0 } else { 1.0 }
        } else {
            p.stride(side)
        };
        let mut leg = Bone::new([x, 8.0, z], [swing, 0.0, 0.0]);
        leg.cube([-3.0, -2.0, -3.0], [6.0, 10.0, 6.0], Mat::Skin, HIDE);
        let mut paw = Bone::new([0.0, 8.0, 0.0], [p.knee(side), 0.0, 0.0]);
        paw.cube([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], Mat::Skin, HIDE)
            .cube([-3.0, 6.0, -5.0], [6.0, 2.0, 8.0], Mat::Skin, DARK)
            .pair([0.8, 7.0, -7.0], [1.2, 1.0, 2.0], Mat::Bone, BONE);
        leg.add(paw);
        root.add(leg);
    }
    root.cube([-8.0, -4.0, -13.0], [16.0, 14.0, 14.0], Mat::Skin, HIDE)
        .cube([-6.0, 0.0, 1.0], [12.0, 10.0, 14.0], Mat::Skin, HIDE)
        .pair([5.0, -7.0, -12.0], [6.0, 5.0, 12.0], Mat::Plate, IRON);
    for z in [-11.0, -6.0] {
        root.pair([7.0, -12.0, z], [2.0, 5.0, 2.0], Mat::Bone, BONE);
    }
    for z in [-2.0, 3.0, 8.0] {
        root.cube([-1.0, -4.0, z], [2.0, 4.0, 3.0], Mat::Bone, BONE);
    }
    if tamed {
        root.cube([-8.3, -4.3, -13.3], [16.6, 14.6, 2.0], Mat::Cloth, 0x2F_7BD6);
    }
    let mut tail = Bone::new([0.0, 2.0, 15.0], [0.5, p.breath() * 0.35, 0.0]);
    tail.cube([-2.0, -2.0, 0.0], [4.0, 4.0, 12.0], Mat::Skin, HIDE);
    root.add(tail);
    // It lifts its head to howl while it stands.
    let mut head = Bone::new([0.0, 0.0, -13.0], [p.breath() * 0.05, 0.0, 0.0]);
    head.cube([-6.0, -6.0, -9.0], [12.0, 10.0, 10.0], Mat::Skin, HIDE)
        .cube([-6.3, -7.0, -9.3], [12.6, 5.0, 7.0], Mat::Bone, BONE)
        .cube([-4.0, -1.0, -15.0], [8.0, 4.0, 6.0], Mat::Bone, BONE)
        .pair([1.6, -3.0, -9.6], [3.0, 2.0, 0.4], Mat::Glow, eyes)
        .pair([4.0, -11.0, -3.0], [2.0, 5.0, 3.0], Mat::Skin, DARK)
        .pair([2.4, 3.0, -14.6], [1.0, 2.5, 1.0], Mat::Bone, BONE);
    let open = if p.state == State::Hunting { 0.15 + p.breath() * 0.08 } else { 0.65 };
    let mut jaw = Bone::new([0.0, 3.0, -4.0], [open, 0.0, 0.0]);
    jaw.cube([-4.5, 0.0, -11.0], [9.0, 3.0, 11.0], Mat::Skin, DARK)
        .pair([2.5, -2.0, -10.6], [1.0, 2.0, 1.0], Mat::Bone, BONE);
    head.add(jaw);
    root.add(head);
    swell(p, &mut root);
    root
}

/// A dark core in three turning rings: cyan, crimson and purple.
pub(super) fn orb(age: f32) -> Bone {
    let mut root = Bone::default();
    let mut core = Bone::new([0.0, 20.0, 0.0], [age * 0.2, age * 0.13, 0.0]);
    core.cube([-3.0, -3.0, -3.0], [6.0, 6.0, 6.0], Mat::Void, 0x2A_0A46);
    for (i, rgb) in [0x20_E8F0, 0xE0_1A3A, 0xA0_30FF].into_iter().enumerate() {
        let turn = age * 0.25 + i as f32 * 2.1;
        let mut ring = Bone::new([0.0; 3], [turn, i as f32 * 1.05, turn * 0.6]);
        ring.pair([4.5, -0.4, -5.0], [0.8, 0.8, 10.0], Mat::Glow, rgb)
            .cube([-5.0, -0.4, -5.3], [10.0, 0.8, 0.8], Mat::Glow, rgb)
            .cube([-5.0, -0.4, 4.5], [10.0, 0.8, 0.8], Mat::Glow, rgb);
        core.add(ring);
    }
    root.add(core);
    root
}
