//! Boxes of the warden, the wither, the spider pig and its web.

use super::{Boxes, Pose};
use crate::mobs::mutant::State;

const SOUL: u32 = 0x29_F0E0;
const SOUL_DIM: u32 = 0x14_8C8A;
const WITHER_EYE: u32 = 0xF4_F4FF;
const SHIELD: u32 = 0x5A_C8FF;
const RED: u32 = 0xD0_1818;
/// Colours drawn at full brightness.
pub(super) const GLOW: [u32; 5] = [SOUL, SOUL_DIM, WITHER_EYE, SHIELD, RED];

/// Plated titan of the deep dark, its ribs open around a soul core.
pub(super) fn warden(p: &Pose) -> Boxes {
    const HIDE: u32 = 0x0B_2A33;
    const PLATE: u32 = 0x12_404A;
    const BONE: u32 = 0xB9_C7B4;
    let mut b = Boxes::default();
    let beat = (p.t * 0.15).sin() > 0.3;
    let core = if beat { SOUL } else { SOUL_DIM };
    let (mut arms, mut open) = ([p.stride * 0.7, -p.stride * 0.7], 0.0);
    match p.state {
        State::Slam => {
            let up = if p.t < 20.0 { -2.8 } else { -0.5 };
            arms = [up, up];
        }
        State::Screaming => {
            open = (p.t / 30.0).min(1.0) * 4.0;
            arms = [0.5, 0.5];
        }
        _ => {}
    }
    for (x, rot) in [(-8.0, p.stride * 0.6), (8.0, -p.stride * 0.6)] {
        let hip = [x, -8.0, 0.0];
        b.add(hip, [-5.0, 0.0, -5.0], [10.0, 32.0, 10.0], rot, HIDE);
        b.add(hip, [-6.0, 12.0, -6.0], [12.0, 8.0, 12.0], rot, PLATE);
        b.add(hip, [-6.5, 28.0, -8.0], [13.0, 4.0, 14.0], rot, PLATE);
    }
    b.add([0.0; 3], [-12.0, -20.0, -6.0], [24.0, 14.0, 12.0], 0.0, HIDE);
    b.add([0.0; 3], [-18.0, -44.0, -7.0], [36.0, 24.0, 16.0], 0.0, HIDE);
    b.add([0.0; 3], [-7.0, -40.0, -7.4], [14.0, 16.0, 0.6], 0.0, core);
    for i in 0..4 {
        let y = -40.0 + i as f32 * 4.5;
        b.add([0.0; 3], [-14.0 - open, y, -9.0], [11.0, 2.0, 3.0], 0.0, BONE);
        b.add([0.0; 3], [3.0 + open, y, -9.0], [11.0, 2.0, 3.0], 0.0, BONE);
    }
    for x in [-24.0, 12.0] {
        b.add([0.0; 3], [x, -50.0, -8.0], [12.0, 9.0, 18.0], 0.0, PLATE);
        b.add([0.0; 3], [x + 4.0, -56.0, -2.0], [4.0, 6.0, 4.0], 0.0, SOUL_DIM);
    }
    for (x, rot) in [(-23.0, arms[0]), (23.0, arms[1])] {
        let shoulder = [x, -40.0, 0.0];
        b.add(shoulder, [-5.0, 0.0, -5.0], [10.0, 40.0, 10.0], rot, HIDE);
        b.add(shoulder, [-7.0, 26.0, -7.0], [14.0, 16.0, 14.0], rot, PLATE);
    }
    let neck = [0.0, -44.0, -4.0];
    b.add(neck, [-9.0, -14.0, -8.0], [18.0, 15.0, 14.0], 0.1, HIDE);
    b.add(neck, [-6.0, -5.0, -8.3], [12.0, 3.0, 0.4], 0.1, BONE);
    // Horn sensors instead of eyes.
    for x in [-17.0, 9.0] {
        b.add(neck, [x, -14.0, -1.0], [8.0, 3.0, 2.0], 0.1, PLATE);
        let tip = if x < 0.0 { x } else { x + 5.0 };
        b.add(neck, [tip, -23.0, -1.0], [3.0, 10.0, 2.0], 0.1, core);
    }
    b
}

/// A floating spine and rib cage with three skulls and two huge arms.
pub(super) fn wither(p: &Pose, shielded: bool) -> Boxes {
    const BONE: u32 = 0x2B_2B2F;
    const PALE: u32 = 0x55_555C;
    let mut b = Boxes::default();
    let bob = (p.t * 0.12).sin() * 2.0;
    let sway = (p.t * 0.08).sin() * 0.2;
    let (mut arms, mut lean) = ([sway, -sway], 0.0);
    match p.state {
        State::Volley => arms = [-1.3, -1.3],
        State::Pounce => {
            arms = [1.2, 1.2];
            lean = 0.5;
        }
        _ => {}
    }
    let spine = [0.0, -20.0 + bob, 0.0];
    b.add(spine, [-2.0, 0.0, -2.0], [4.0, 34.0, 4.0], lean, PALE);
    b.add(spine, [-1.0, 34.0, -1.0], [2.0, 10.0, 2.0], lean + 0.3, BONE);
    for i in 0..4 {
        let w = 13.0 - i as f32 * 2.0;
        let y = 3.0 + i as f32 * 6.0;
        b.add(spine, [-w, y, -6.0], [w * 2.0, 2.5, 2.5], lean, BONE);
        b.add(spine, [-w, y, -4.0], [2.0, 2.5, 8.0], lean, BONE);
        b.add(spine, [w - 2.0, y, -4.0], [2.0, 2.5, 8.0], lean, BONE);
    }
    b.add(spine, [-16.0, -4.0, -4.0], [32.0, 6.0, 8.0], lean, BONE);
    for (x, rot) in [(-18.0, arms[0]), (18.0, arms[1])] {
        let shoulder = [x, -19.0 + bob, 0.0];
        b.add(shoulder, [-3.0, 0.0, -3.0], [6.0, 24.0, 6.0], rot, BONE);
        b.add(shoulder, [-2.5, 24.0, -2.5], [5.0, 18.0, 5.0], rot - 0.3, PALE);
        for claw in [-3.0, -0.5, 2.0] {
            b.add(shoulder, [claw, 40.0, -10.0], [1.0, 2.0, 9.0], rot - 0.3, PALE);
        }
    }
    for (x, y, size) in [(0.0, -24.0, 14.0), (-17.0, -26.0, 10.0), (17.0, -26.0, 10.0)] {
        let neck = [x, y + bob, 0.0];
        let h = size / 2.0;
        b.add(neck, [-h, -size, -h], [size, size, size], 0.0, BONE);
        for side in [-h + 1.5, h - 4.5] {
            b.add(neck, [side, -size * 0.65, -h - 0.2], [3.0, 2.0, 0.3], 0.0, WITHER_EYE);
        }
        b.add(neck, [-h * 0.6, -3.0, -h - 0.2], [h * 1.2, 1.0, 0.3], 0.0, PALE);
    }
    if shielded {
        // Six shards circling it.
        for i in 0..6 {
            let a = p.t * 0.15 + i as f32 * std::f32::consts::TAU / 6.0;
            let at = [a.cos() * 30.0, -12.0 + bob, a.sin() * 30.0];
            b.add(at, [-3.0, -9.0, -1.0], [6.0, 18.0, 2.0], 0.0, SHIELD);
        }
    }
    b
}

/// A pig on eight jointed legs.
pub(super) fn spider_pig(p: &Pose, tamed: bool, saddled: bool) -> Boxes {
    const SKIN: u32 = 0xE8_9A9A;
    const SNOUT: u32 = 0xC8_6E74;
    const LEG: u32 = 0x2E_2024;
    let mut b = Boxes::default();
    for i in 0..4 {
        let z = -6.0 + i as f32 * 4.5;
        let swing = p.stride * if i % 2 == 0 { 0.5 } else { -0.5 };
        for side in [-1.0_f32, 1.0] {
            let knee = if side < 0.0 { -17.0 } else { 6.0 };
            let hip = [side * 6.0, 16.0, z];
            let tip = if side < 0.0 { -17.0 } else { 15.0 };
            b.add(hip, [knee, -4.0, -1.0], [11.0, 2.0, 2.0], swing, LEG);
            b.add(hip, [tip, -4.0, -1.0], [2.0, 12.0, 2.0], swing, LEG);
        }
    }
    b.add([0.0; 3], [-7.0, 9.0, -8.0], [14.0, 10.0, 18.0], 0.0, SKIN);
    b.add([0.0; 3], [-5.0, 10.0, 10.0], [10.0, 8.0, 6.0], 0.0, LEG);
    let neck = [0.0, 13.0, -8.0];
    b.add(neck, [-5.0, -5.0, -8.0], [10.0, 9.0, 8.0], 0.0, SKIN);
    b.add(neck, [-3.0, -1.0, -10.0], [6.0, 4.0, 2.0], 0.0, SNOUT);
    let eye = if tamed { 0x10_1010 } else { RED };
    for x in [-4.0, 2.0] {
        b.add(neck, [x, -3.0, -8.2], [2.0, 1.6, 0.3], 0.0, eye);
        b.add(neck, [x * 0.6, -4.6, -8.2], [1.0, 1.0, 0.3], 0.0, eye);
    }
    if saddled {
        b.add([0.0; 3], [-7.4, 8.0, -3.0], [14.8, 2.0, 9.0], 0.0, 0x7A_4A24);
        b.add([0.0; 3], [-7.6, 10.0, 0.0], [15.2, 7.0, 2.0], 0.0, 0x3A_2412);
    }
    b
}

pub(super) fn web(p: &Pose) -> Boxes {
    let mut b = Boxes::default();
    let spin = p.t * 0.5;
    let centre = [0.0, 20.0, 0.0];
    b.add(centre, [-3.0, -3.0, -3.0], [6.0, 6.0, 6.0], spin, 0xE8_E8E8);
    b.add(centre, [-5.0, -0.5, -0.5], [10.0, 1.0, 1.0], spin, 0xFF_FFFF);
    b.add(centre, [-0.5, -5.0, -0.5], [1.0, 10.0, 1.0], spin, 0xFF_FFFF);
    b
}
