//! The jointed bodies of the mutants other than the brute.

use super::{Bone, Mat, Pose};
use crate::mobs::mutant::State;

/// Armoured bones, a horned skull and a great bow.
pub(super) fn skeleton(p: &Pose) -> Bone {
    const BONE: u32 = 0xD8_D2BA;
    const SHADE: u32 = 0x9A_957F;
    const IRON: u32 = 0x4A_505A;
    const EYES: u32 = 0xFF_6A1A;
    const WOOD: u32 = 0x6A_4A2C;
    let mut arms = [p.stride(0.8), p.stride(-0.8)];
    let mut elbows = [-0.3; 2];
    let mut spread = 0.0;
    match p.state {
        State::Volley => (arms, elbows) = ([-1.55, -1.45], [0.0, -0.6]),
        State::Slam => {
            // The ribs open on the wind-up and snap shut.
            spread = if p.t < 16.0 { p.t / 16.0 * 4.0 } else { 0.0 };
            arms = [-1.0, -1.0];
        }
        State::Backleap => arms = [-2.2, -2.2],
        _ => {}
    }
    let mut root = Bone::default();
    for side in [-1.0_f32, 1.0] {
        let mut thigh = Bone::new([side * 5.0, 0.0, 0.0], [p.stride(side), 0.0, 0.0]);
        thigh
            .cube([-1.5, 0.0, -1.5], [3.0, 12.0, 3.0], Mat::Bone, BONE)
            .cube([-2.5, 1.0, -2.5], [5.0, 3.0, 5.0], Mat::Bone, SHADE);
        let mut shin = Bone::new([0.0, 12.0, 0.0], [p.knee(side), 0.0, 0.0]);
        shin.cube([-2.5, -1.5, -2.8], [5.0, 4.0, 5.0], Mat::Plate, IRON)
            .cube([-1.2, 2.0, -1.2], [2.4, 8.0, 2.4], Mat::Bone, BONE)
            .cube([-3.0, 6.0, -3.0], [6.0, 5.0, 6.0], Mat::Plate, IRON)
            .cube([-3.0, 10.0, -5.0], [6.0, 2.0, 8.0], Mat::Plate, IRON);
        thigh.add(shin);
        root.add(thigh);
    }
    root.cube([-7.0, -3.0, -3.0], [14.0, 4.0, 6.0], Mat::Bone, SHADE);
    let mut chest = Bone::new([0.0, -2.0, 0.0], [0.08 + p.breath() * 0.02, 0.0, 0.0]);
    chest.cube([-2.0, -22.0, 0.5], [4.0, 22.0, 3.0], Mat::Bone, SHADE);
    for i in 0..4 {
        let y = -21.0 + i as f32 * 4.5;
        chest
            .pair([1.0 + spread, y, -6.0], [10.0 - i as f32, 2.0, 2.0], Mat::Bone, BONE)
            .pair([9.0 + spread - i as f32, y, -5.0], [2.0, 2.0, 8.0], Mat::Bone, BONE);
    }
    chest
        .cube([-2.5, -17.0, -1.0], [5.0, 6.0, 2.0], Mat::Glow, EYES)
        .pair([7.0, -26.0, -5.0], [9.0, 5.0, 10.0], Mat::Plate, IRON)
        .pair([11.0, -30.0, -1.5], [2.0, 4.0, 3.0], Mat::Bone, BONE);
    for (i, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let mut arm = Bone::new([side * 13.0, -22.0, 0.0], [arms[i], 0.0, -side * 0.1]);
        arm.cube([-1.5, 0.0, -1.5], [3.0, 13.0, 3.0], Mat::Bone, BONE);
        let mut fore = Bone::new([0.0, 13.0, 0.0], [elbows[i], 0.0, 0.0]);
        fore.cube([-2.0, -1.5, -2.0], [4.0, 3.0, 4.0], Mat::Bone, SHADE)
            .cube([-1.2, 1.0, -1.2], [2.4, 11.0, 2.4], Mat::Bone, BONE)
            .cube([-2.5, 4.0, -2.5], [5.0, 6.0, 5.0], Mat::Plate, IRON)
            .cube([-2.0, 12.0, -2.0], [4.0, 3.0, 4.0], Mat::Bone, BONE);
        for x in [-2.0, -0.4, 1.2] {
            fore.cube([x, 15.0, -2.0], [0.8, 3.0, 0.8], Mat::Bone, SHADE);
        }
        if side < 0.0 {
            // The bow, limbs curving back toward the string.
            fore.cube([-1.0, 12.0, -8.0], [2.0, 2.0, 16.0], Mat::Cloth, WOOD)
                .cube([-1.0, 10.0, -13.0], [2.0, 2.0, 6.0], Mat::Cloth, WOOD)
                .cube([-1.0, 10.0, 7.0], [2.0, 2.0, 6.0], Mat::Cloth, WOOD)
                .cube([-1.0, 7.0, -15.0], [2.0, 4.0, 2.0], Mat::Bone, BONE)
                .cube([-1.0, 7.0, 13.0], [2.0, 4.0, 2.0], Mat::Bone, BONE)
                .cube([-0.3, 7.0, -14.0], [0.6, 0.6, 28.0], Mat::Cloth, 0xD8_D8D8);
        }
        arm.add(fore);
        chest.add(arm);
    }
    let mut neck = Bone::new([0.0, -23.0, -1.0], [p.breath() * 0.05, 0.0, 0.0]);
    neck.cube([-1.5, -2.0, -1.5], [3.0, 4.0, 3.0], Mat::Bone, SHADE)
        .cube([-6.0, -13.0, -7.0], [12.0, 10.0, 12.0], Mat::Bone, BONE)
        .cube([-6.5, -14.0, -7.5], [13.0, 4.0, 13.0], Mat::Plate, IRON)
        .pair([1.2, -9.0, -7.3], [3.2, 3.0, 0.4], Mat::Cloth, 0x1A_1410)
        .pair([2.0, -8.2, -7.5], [1.6, 1.4, 0.3], Mat::Glow, EYES)
        .cube([-1.0, -6.0, -7.3], [2.0, 2.0, 0.4], Mat::Cloth, 0x1A_1410)
        .pair([6.0, -17.0, -2.0], [3.0, 6.0, 3.0], Mat::Bone, SHADE)
        .pair([7.5, -21.0, -2.0], [2.0, 4.0, 2.0], Mat::Bone, BONE);
    let mut jaw = Bone::new([0.0, -3.0, 2.0], [0.05 + p.breath().max(0.0) * 0.1, 0.0, 0.0]);
    jaw.cube([-5.0, 0.0, -9.0], [10.0, 3.0, 9.0], Mat::Bone, SHADE);
    for x in [-4.0, -1.5, 1.0, 3.0] {
        jaw.cube([x, -1.0, -9.0], [1.0, 1.0, 1.0], Mat::Bone, BONE);
    }
    neck.add(jaw);
    chest.add(neck);
    root.add(chest);
    root
}

/// A low, four-legged bulk split by glowing veins.
pub(super) fn creeper(p: &Pose) -> Bone {
    const HIDE: u32 = 0x4E_9A40;
    const DARK: u32 = 0x2E_6A28;
    const HOLE: u32 = 0x0A_0F0A;
    // Veins pulse faster in the critical state.
    let beat = if p.state == State::Critical {
        (p.t * 0.9).sin()
    } else {
        (p.t * 0.2).sin()
    };
    let vein = if beat > 0.0 { 0xD6_FF4A } else { 0x7C_C020 };
    let crouch = match p.state {
        State::Pounce => (p.t / 20.0).min(1.0) * 5.0,
        _ => 0.0,
    };
    let lift = if p.state == State::Airborne { -0.8 } else { 0.0 };
    let mut root = Bone::default();
    for (x, z, side) in [
        (-11.0, -9.0, 1.0_f32),
        (11.0, -9.0, -1.0),
        (-11.0, 10.0, -1.0),
        (11.0, 10.0, 1.0),
    ] {
        let spread = if x < 0.0 { 0.18 } else { -0.18 };
        let mut thigh = Bone::new(
            [x, 5.0 + crouch, z],
            [p.stride(side) * 0.7 + lift, 0.0, spread],
        );
        thigh.cube([-5.0, -3.0, -5.0], [10.0, 12.0, 10.0], Mat::Scale, DARK);
        let mut shin = Bone::new([0.0, 9.0, 0.0], [p.knee(side) * 0.6, 0.0, -spread]);
        shin.cube([-4.0, 0.0, -4.0], [8.0, 10.0 - crouch, 8.0], Mat::Scale, HIDE)
            .cube([-4.3, 1.0, -1.0], [8.6, 6.0 - crouch.min(4.0), 2.0], Mat::Glow, vein)
            .cube([-6.0, 8.0 - crouch, -7.0], [12.0, 3.0, 12.0], Mat::Scale, DARK);
        for tx in [-5.0, -1.0, 3.0] {
            shin.cube([tx, 9.0 - crouch, -9.0], [2.0, 2.0, 2.0], Mat::Bone, 0xC8_D0A0);
        }
        thigh.add(shin);
        root.add(thigh);
    }
    let mut body = Bone::new([0.0, crouch, 0.0], [p.breath() * 0.02, 0.0, 0.0]);
    body.cube([-12.0, -12.0, -12.0], [24.0, 20.0, 26.0], Mat::Scale, HIDE)
        .cube([-9.0, -17.0, -7.0], [18.0, 6.0, 18.0], Mat::Scale, DARK)
        .cube([-5.0, -20.0, -2.0], [10.0, 4.0, 10.0], Mat::Scale, HIDE);
    for (from, size) in [
        ([-12.2, -8.0, -6.0], [0.4, 2.0, 14.0]),
        ([11.8, -4.0, -9.0], [0.4, 2.0, 16.0]),
        ([-7.0, -12.2, 0.0], [2.0, 0.4, 13.0]),
        ([4.0, -10.0, 13.8], [2.0, 14.0, 0.4]),
        ([-8.0, -2.0, 13.8], [12.0, 2.0, 0.4]),
        ([-3.0, -20.2, -1.0], [2.0, 0.4, 8.0]),
    ] {
        body.cube(from, size, Mat::Glow, vein);
    }
    for z in [-4.0, 3.0, 10.0] {
        body.cube([-1.5, -21.0, z], [3.0, 5.0, 3.0], Mat::Bone, 0xC8_D0A0);
    }
    let mut head = Bone::new(
        [0.0, -7.0, -12.0],
        [0.12 + p.breath() * 0.05, p.stride(0.08), 0.0],
    );
    head.cube([-8.0, -11.0, -12.0], [16.0, 14.0, 12.0], Mat::Scale, HIDE)
        .pair([2.0, -8.0, -12.3], [4.0, 4.0, 0.4], Mat::Void, HOLE)
        .pair([3.0, -7.0, -12.5], [2.0, 2.0, 0.3], Mat::Glow, vein)
        .cube([-2.0, -4.0, -12.3], [4.0, 6.0, 0.4], Mat::Void, HOLE)
        .pair([2.0, -1.0, -12.3], [2.0, 4.0, 0.4], Mat::Void, HOLE)
        .cube([-8.2, -10.0, -9.0], [0.4, 2.0, 8.0], Mat::Glow, vein);
    body.add(head);
    root.add(body);
    root
}

/// A tall black frame with four two-jointed arms.
pub(super) fn enderman(p: &Pose) -> Bone {
    const VOID: u32 = 0x1E_1428;
    const EDGE: u32 = 0x3C_2A52;
    const GLOW: u32 = 0xC0_40FF;
    let sway = (p.t * 0.1).sin() * 0.08;
    // Upper and lower pairs: (x rotation, spread).
    let (mut upper, mut lower, mut spread) = (p.stride(0.6), p.stride(-0.6), 0.25);
    match p.state {
        State::Throwing => {
            upper = if p.t < 24.0 { -3.0 } else { -0.8 };
            spread = 0.1;
        }
        State::Screaming => (upper, lower, spread) = (-0.4, -0.2, 1.3),
        State::Slam => (upper, lower) = (-2.4 + (p.t / 12.0).min(1.0) * 1.8, -1.2),
        State::Critical => (upper, lower, spread) = (0.0, 0.0, 1.5 + sway),
        _ => {}
    }
    let mut root = Bone::default();
    for side in [-1.0_f32, 1.0] {
        let mut thigh = Bone::new([side * 4.0, -10.0, 0.0], [p.stride(side) * 0.7, 0.0, 0.0]);
        thigh.cube([-1.5, 0.0, -1.5], [3.0, 17.0, 3.0], Mat::Void, VOID);
        let mut shin = Bone::new([0.0, 17.0, 0.0], [p.knee(side), 0.0, 0.0]);
        shin.cube([-2.0, -2.0, -2.0], [4.0, 4.0, 4.0], Mat::Void, EDGE)
            .cube([-1.2, 1.0, -1.2], [2.4, 16.0, 2.4], Mat::Void, VOID)
            .cube([-2.0, 15.0, -4.0], [4.0, 2.0, 6.0], Mat::Void, EDGE);
        thigh.add(shin);
        root.add(thigh);
    }
    let mut chest = Bone::new([0.0, -10.0, 0.0], [0.05 + p.breath() * 0.03, 0.0, 0.0]);
    chest
        .cube([-4.0, -7.0, -2.5], [8.0, 8.0, 5.0], Mat::Void, VOID)
        .cube([-7.0, -19.0, -4.0], [14.0, 12.0, 8.0], Mat::Void, VOID)
        .cube([-1.0, -16.0, -4.3], [2.0, 12.0, 0.4], Mat::Glow, GLOW)
        .pair([1.0, -16.0, -4.2], [4.0, 1.0, 0.3], Mat::Glow, GLOW)
        .pair([1.0, -12.0, -4.2], [3.0, 1.0, 0.3], Mat::Glow, GLOW)
        .pair([3.0, -24.0, 2.0], [2.0, 6.0, 2.0], Mat::Void, EDGE);
    for side in [-1.0_f32, 1.0] {
        for (y, rot, out) in [(-17.0, upper, spread), (-9.0, lower, spread * 0.6)] {
            let mut arm = Bone::new([side * 9.0, y, 0.0], [rot, 0.0, -side * out]);
            arm.cube([-2.0, -2.0, -2.0], [4.0, 4.0, 4.0], Mat::Void, EDGE)
                .cube([-1.5, 1.0, -1.5], [3.0, 14.0, 3.0], Mat::Void, VOID);
            let mut fore = Bone::new([0.0, 15.0, 0.0], [-0.35 - sway, 0.0, 0.0]);
            fore.cube([-1.8, -1.5, -1.8], [3.6, 3.0, 3.6], Mat::Void, EDGE)
                .cube([-1.0, 1.0, -1.0], [2.0, 14.0, 2.0], Mat::Void, VOID);
            for x in [-1.6, -0.3, 1.0] {
                fore.cube([x, 15.0, -1.0], [0.6, 4.0, 0.6], Mat::Void, EDGE);
            }
            arm.add(fore);
            chest.add(arm);
        }
    }
    let jaw = if p.state == State::Screaming { 0.6 } else { 0.05 };
    let shake = if p.state == State::Screaming {
        (p.t * 2.3).sin() * 0.15
    } else {
        0.0
    };
    let mut neck = Bone::new([0.0, -19.0, 0.0], [p.breath() * 0.04, shake, 0.0]);
    neck.cube([-1.5, -2.0, -1.5], [3.0, 3.0, 3.0], Mat::Void, EDGE)
        .cube([-6.0, -11.0, -6.0], [12.0, 9.0, 12.0], Mat::Void, VOID)
        .pair([1.0, -7.0, -6.3], [4.0, 1.6, 0.4], Mat::Glow, GLOW);
    let mut mouth = Bone::new([0.0, -2.0, 4.0], [jaw, 0.0, 0.0]);
    mouth.cube([-6.0, 0.0, -10.0], [12.0, 2.5, 12.0], Mat::Void, EDGE);
    neck.add(mouth);
    chest.add(neck);
    root.add(chest);
    root
}

/// The small creepers; a tamed one wears a blue band.
pub(super) fn minion(p: &Pose, tamed: bool) -> Bone {
    let hide = if p.state == State::Pounce && (p.t as u32 / 3) % 2 == 0 {
        0xF2_F2F2
    } else {
        0x5C_B848
    };
    let mut root = Bone::default();
    for (x, z, side) in [
        (-2.0, -2.5, 1.0),
        (2.0, -2.5, -1.0),
        (-2.0, 2.5, -1.0),
        (2.0, 2.5, 1.0),
    ] {
        let mut leg = Bone::new([x, 20.0, z], [p.stride(side), 0.0, 0.0]);
        leg.cube([-1.5, 0.0, -1.5], [3.0, 4.0, 3.0], Mat::Scale, 0x2E_6A28);
        root.add(leg);
    }
    root.cube([-3.0, 14.0, -2.0], [6.0, 7.0, 4.0], Mat::Scale, hide)
        .cube([-4.0, 8.0, -4.0], [8.0, 7.0, 8.0], Mat::Scale, hide)
        .pair([1.0, 10.0, -4.2], [2.0, 2.0, 0.3], Mat::Void, 0x0A_0F0A);
    if tamed {
        root.cube([-3.2, 14.0, -2.2], [6.4, 1.5, 4.4], Mat::Cloth, 0x2F_7BD6);
    }
    root
}

pub(super) fn boulder(p: &Pose) -> Bone {
    let mut rock = Bone::new([0.0, 17.0, 0.0], [p.t * 0.3, p.t * 0.17, 0.0]);
    rock.cube([-7.0, -7.0, -7.0], [14.0, 14.0, 14.0], Mat::Scale, 0x8A_8A8A)
        .cube([-7.2, -3.0, -7.2], [5.0, 5.0, 14.4], Mat::Scale, 0x6A_6A6A)
        .cube([1.0, -7.2, -2.0], [6.0, 14.4, 5.0], Mat::Void, 0x3C_2A52);
    let mut root = Bone::default();
    root.add(rock);
    root
}

const SOUL: u32 = 0x29_F0E0;
const SOUL_DIM: u32 = 0x14_8C8A;

/// Plated titan of the deep dark, its ribs open around a soul core.
pub(super) fn warden(p: &Pose) -> Bone {
    const HIDE: u32 = 0x12_404C;
    const PLATE: u32 = 0x1C_5C68;
    const BONE: u32 = 0xC9_D4C0;
    let beat = (p.t * 0.15).sin() > 0.3;
    let core = if beat && !p.dead { SOUL } else { SOUL_DIM };
    let mut arms = [p.stride(0.7), p.stride(-0.7)];
    let mut elbows = [-0.2; 2];
    let mut open = 0.0;
    match p.state {
        State::Slam => {
            let up = p.t < 20.0;
            arms = [if up { -2.8 } else { -0.5 }; 2];
            elbows = [if up { -0.7 } else { 0.0 }; 2];
        }
        State::Screaming => {
            open = (p.t / 30.0).min(1.0) * 4.0;
            arms = [0.5, 0.5];
            elbows = [-1.0; 2];
        }
        _ => {}
    }
    let mut root = Bone::default();
    for side in [-1.0_f32, 1.0] {
        let mut thigh = Bone::new([side * 8.0, -8.0, 0.0], [p.stride(side) * 0.6, 0.0, 0.0]);
        thigh.cube([-5.0, 0.0, -5.0], [10.0, 17.0, 10.0], Mat::Skin, HIDE);
        let mut shin = Bone::new([0.0, 16.0, 0.0], [p.knee(side) * 0.7, 0.0, 0.0]);
        shin.cube([-6.0, -3.0, -6.5], [12.0, 8.0, 12.0], Mat::Plate, PLATE)
            .cube([-4.5, 4.0, -4.5], [9.0, 10.0, 9.0], Mat::Skin, HIDE)
            .cube([-6.5, 12.0, -9.0], [13.0, 4.0, 15.0], Mat::Plate, PLATE);
        thigh.add(shin);
        root.add(thigh);
    }
    root.cube([-12.0, -16.0, -6.0], [24.0, 10.0, 12.0], Mat::Skin, HIDE);
    let mut chest = Bone::new([0.0, -16.0, 0.0], [0.12 + p.breath() * 0.02, 0.0, 0.0]);
    chest
        .cube([-13.0, -6.0, -6.0], [26.0, 8.0, 12.0], Mat::Skin, HIDE)
        .cube([-18.0, -28.0, -7.0], [36.0, 23.0, 16.0], Mat::Skin, HIDE)
        .cube([-7.0, -24.0, -7.4], [14.0, 16.0, 0.6], Mat::Glow, core)
        .cube([-10.0, -30.0, 3.0], [20.0, 6.0, 9.0], Mat::Plate, PLATE);
    for i in 0..4 {
        let y = -24.0 + i as f32 * 4.5;
        chest
            .pair([3.0 + open, y, -9.0], [11.0, 2.0, 3.0], Mat::Bone, BONE)
            .pair([2.0 + open, y + 0.5, -10.0], [3.0, 1.2, 2.0], Mat::Bone, BONE);
    }
    chest
        .pair([12.0, -34.0, -8.0], [12.0, 9.0, 18.0], Mat::Plate, PLATE)
        .pair([16.0, -40.0, -2.0], [4.0, 6.0, 4.0], Mat::Glow, SOUL_DIM)
        .pair([17.5, -44.0, -1.0], [1.5, 4.0, 1.5], Mat::Glow, core);
    for (i, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let mut arm = Bone::new([side * 23.0, -24.0, 0.0], [arms[i], 0.0, -side * 0.06]);
        arm.cube([-5.0, -4.0, -5.0], [10.0, 24.0, 10.0], Mat::Skin, HIDE);
        let mut fore = Bone::new([0.0, 20.0, 0.0], [elbows[i], 0.0, 0.0]);
        fore.cube([-6.0, 0.0, -6.0], [12.0, 16.0, 12.0], Mat::Plate, PLATE)
            .cube([-6.3, 4.0, -2.0], [12.6, 2.0, 4.0], Mat::Glow, core)
            .cube([-7.0, 14.0, -7.0], [14.0, 8.0, 14.0], Mat::Skin, HIDE);
        for x in [-6.0, -1.5, 3.0] {
            fore.cube([x, 22.0, -7.0], [3.0, 4.0, 3.0], Mat::Bone, BONE);
        }
        arm.add(fore);
        chest.add(arm);
    }
    let roar = if p.state == State::Screaming { 0.6 } else { 0.08 };
    let mut neck = Bone::new([0.0, -28.0, -4.0], [p.breath() * 0.05 - 0.05, 0.0, 0.0]);
    neck.cube([-9.0, -14.0, -9.0], [18.0, 13.0, 14.0], Mat::Skin, HIDE)
        .cube([-8.0, -5.0, -9.3], [16.0, 2.0, 0.5], Mat::Bone, BONE)
        .pair([3.0, -10.0, -9.2], [3.0, 1.0, 0.3], Mat::Glow, SOUL_DIM);
    let mut jaw = Bone::new([0.0, -2.0, 2.0], [roar, 0.0, 0.0]);
    jaw.cube([-8.0, 0.0, -11.0], [16.0, 4.0, 12.0], Mat::Skin, PLATE);
    for x in [-7.0, -3.5, 0.0, 3.5, 6.0] {
        jaw.cube([x, -2.0, -11.0], [1.0, 2.0, 1.0], Mat::Bone, BONE);
    }
    neck.add(jaw);
    // Horn sensors instead of eyes, twitching.
    for side in [-1.0_f32, 1.0] {
        let twitch = (p.t * 0.4 + side).sin() * 0.12;
        let mut horn = Bone::new([side * 9.0, -12.0, 0.0], [0.0, 0.0, side * twitch]);
        let x = if side < 0.0 { -8.0 } else { 0.0 };
        horn.cube([x, -1.5, -1.0], [8.0, 3.0, 2.0], Mat::Plate, PLATE);
        let tip = if side < 0.0 { -8.0 } else { 5.0 };
        horn.cube([tip, -10.0, -1.0], [3.0, 10.0, 2.0], Mat::Glow, core);
        neck.add(horn);
    }
    chest.add(neck);
    root.add(chest);
    root
}

/// A floating spine and rib cage with three skulls and two huge arms.
pub(super) fn wither(p: &Pose, shielded: bool) -> Bone {
    const BONE: u32 = 0x3A_3A40;
    const PALE: u32 = 0x6A_6A74;
    const EYE: u32 = 0xF4_F4FF;
    const SHIELD: u32 = 0x5A_C8FF;
    const CORE: u32 = 0x9A_40E0;
    let bob = if p.dead {
        0.0
    } else {
        (p.t * 0.12).sin() * 2.0
    };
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
    let mut root = Bone::default();
    let mut spine = Bone::new([0.0, -20.0 + bob, 0.0], [lean, 0.0, 0.0]);
    for i in 0..7 {
        let y = i as f32 * 5.0;
        spine.cube([-2.5, y, -2.0], [5.0, 4.0, 4.0], Mat::Bone, PALE);
    }
    for i in 0..4 {
        let w = 13.0 - i as f32 * 2.0;
        let y = 3.0 + i as f32 * 6.0;
        spine
            .pair([2.0, y, -6.0], [w - 2.0, 2.5, 2.5], Mat::Bone, BONE)
            .pair([w - 2.0, y, -4.0], [2.0, 2.5, 8.0], Mat::Bone, BONE);
    }
    spine
        .cube([-3.0, 6.0, -4.0], [6.0, 8.0, 4.0], Mat::Glow, CORE)
        .cube([-16.0, -4.0, -4.0], [32.0, 6.0, 8.0], Mat::Bone, BONE);
    let mut tail = Bone::new([0.0, 35.0, 0.0], [0.3 + sway, 0.0, 0.0]);
    tail.cube([-1.5, 0.0, -1.5], [3.0, 7.0, 3.0], Mat::Bone, BONE);
    let mut tip = Bone::new([0.0, 7.0, 0.0], [0.3 + sway, 0.0, 0.0]);
    tip.cube([-1.0, 0.0, -1.0], [2.0, 6.0, 2.0], Mat::Bone, PALE);
    tail.add(tip);
    spine.add(tail);
    for (i, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let mut arm = Bone::new([side * 18.0, 0.0, 0.0], [arms[i], 0.0, -side * 0.15]);
        arm.cube([-4.0, -4.0, -4.0], [8.0, 8.0, 8.0], Mat::Bone, PALE)
            .cube([-2.5, 3.0, -2.5], [5.0, 21.0, 5.0], Mat::Bone, BONE);
        let mut fore = Bone::new([0.0, 24.0, 0.0], [-0.3, 0.0, 0.0]);
        fore.cube([-3.0, -2.0, -3.0], [6.0, 4.0, 6.0], Mat::Bone, PALE)
            .cube([-2.0, 0.0, -2.0], [4.0, 18.0, 4.0], Mat::Bone, BONE)
            .cube([-3.5, 16.0, -3.5], [7.0, 4.0, 7.0], Mat::Bone, PALE);
        for x in [-3.0, -0.5, 2.0] {
            fore.cube([x, 18.0, -10.0], [1.0, 2.0, 8.0], Mat::Bone, PALE)
                .cube([x, 20.0, -10.0], [1.0, 3.0, 1.0], Mat::Bone, PALE);
        }
        arm.add(fore);
        spine.add(arm);
    }
    root.add(spine);
    for (x, y, size, turn) in [
        (0.0, -24.0, 14.0, 0.0),
        (-17.0, -26.0, 10.0, 1.7),
        (17.0, -26.0, 10.0, 3.9),
    ] {
        let look = if p.dead {
            0.0
        } else {
            (p.t * 0.05 + turn).sin() * 0.3
        };
        let mut neck = Bone::new([x, y + bob, 0.0], [0.0, look, 0.0]);
        let h = size / 2.0;
        neck.cube([-h, -size, -h], [size, size, size], Mat::Bone, BONE)
            .cube([-h - 0.5, -size - 1.0, -h - 0.5], [size + 1.0, 3.0, size + 1.0], Mat::Plate, PALE)
            .pair([1.5, -size * 0.65, -h - 0.3], [h - 3.0, 2.0, 0.4], Mat::Glow, EYE);
        let mut jaw = Bone::new([0.0, -2.0, h], [0.1 + (p.t * 0.2 + turn).sin().max(0.0) * 0.25, 0.0, 0.0]);
        jaw.cube([-h * 0.8, 0.0, -size], [h * 1.6, 2.5, size], Mat::Bone, PALE);
        neck.add(jaw);
        root.add(neck);
    }
    if shielded {
        // Six shards circling it.
        for i in 0..6 {
            let a = p.t * 0.15 + i as f32 * std::f32::consts::TAU / 6.0;
            let mut shard = Bone::new(
                [a.cos() * 30.0, -12.0 + bob, a.sin() * 30.0],
                [0.0, -a, 0.0],
            );
            shard.cube([-1.0, -9.0, -3.0], [2.0, 18.0, 6.0], Mat::Glow, SHIELD);
            root.add(shard);
        }
    }
    root
}

/// A pig's big head on a black spider: eight long legs with high knees and a
/// swollen abdomen behind.
pub(super) fn spider_pig(p: &Pose, tamed: bool, saddled: bool) -> Bone {
    const SKIN: u32 = 0xF4_AEAA;
    const SNOUT: u32 = 0xE8_9296;
    const NOSTRIL: u32 = 0x8A_4650;
    const HIDE: u32 = 0x32_2420;
    const BELLY: u32 = 0x26_1A18;
    const LEG: u32 = 0x24_1A18;
    let mut root = Bone::default();
    for i in 0..4 {
        let z = -2.5 + i as f32 * 3.0;
        let wave = if i % 2 == 0 { 1.0 } else { -1.0 };
        for side in [-1.0_f32, 1.0] {
            let step = p.stride(wave * side);
            let lift = p.knee(wave * side) * 0.3;
            // The front pair reach forward, the hind pair back.
            let fan = (1.5 - i as f32) * 0.48 * side;
            let mut hip = Bone::new([side * 5.0, 15.0, z], [0.0, fan + step * 0.35 * side, 0.0]);
            // Up and out to the knee, then a long drop to the ground.
            let mut thigh = Bone::new([0.0; 3], [0.0, 0.0, side * (-0.74 - lift)]);
            let x = if side < 0.0 { -15.0 } else { 0.0 };
            thigh.cube([x, -1.5, -1.5], [15.0, 3.0, 3.0], Mat::Scale, LEG);
            let mut shin = Bone::new([side * 15.0, 0.0, 0.0], [0.0, 0.0, side * 0.49]);
            shin.cube([-1.6, -1.6, -1.6], [3.2, 3.2, 3.2], Mat::Scale, HIDE)
                .cube([-1.2, 0.0, -1.2], [2.4, 19.6, 2.4], Mat::Scale, LEG);
            thigh.add(shin);
            hip.add(thigh);
            root.add(hip);
        }
    }
    let mut body = Bone::new([0.0, 14.0, 0.0], [p.breath() * 0.02, 0.0, 0.0]);
    body.cube([-5.5, -4.0, -5.0], [11.0, 8.0, 12.0], Mat::Scale, BELLY);
    let mut abdomen = Bone::new([0.0, -1.0, 6.0], [0.12 + p.breath() * 0.03, 0.0, 0.0]);
    abdomen
        .cube([-7.5, -7.0, 0.0], [15.0, 13.0, 15.0], Mat::Scale, HIDE)
        .cube([-5.5, -8.5, 2.0], [11.0, 1.5, 11.0], Mat::Scale, HIDE)
        .cube([-5.0, -5.0, 15.0], [10.0, 9.0, 2.0], Mat::Scale, BELLY);
    body.add(abdomen);
    let mut head = Bone::new([0.0, -1.0, -5.0], [p.breath() * 0.06, p.stride(0.1), 0.0]);
    head.cube([-6.5, -6.5, -11.0], [13.0, 12.0, 11.0], Mat::Skin, SKIN)
        .cube([-3.5, -0.5, -13.0], [7.0, 4.5, 2.0], Mat::Skin, SNOUT)
        .pair([1.5, 0.8, -13.2], [1.4, 1.8, 0.3], Mat::Void, NOSTRIL)
        .pair([3.0, -2.8, -11.2], [1.6, 1.8, 0.3], Mat::Glow, 0xF4_F4F4)
        .pair([4.6, -2.8, -11.2], [1.6, 1.8, 0.3], Mat::Void, 0x14_0C0C);
    body.add(head);
    if tamed {
        // A red collar marks a friend.
        body.cube([-5.8, -4.3, -5.2], [11.6, 8.6, 1.6], Mat::Cloth, 0xC8_2020);
    }
    if saddled {
        body.cube([-5.9, -5.2, -3.0], [11.8, 1.4, 8.0], Mat::Cloth, 0x9A_5C30)
            .cube([-6.1, -4.0, 0.0], [12.2, 6.0, 2.0], Mat::Cloth, 0x4A_3018);
    }
    root.add(body);
    root
}

pub(super) fn web(p: &Pose) -> Bone {
    let mut glob = Bone::new([0.0, 20.0, 0.0], [p.t * 0.5, p.t * 0.3, 0.0]);
    glob.cube([-3.0, -3.0, -3.0], [6.0, 6.0, 6.0], Mat::Cloth, 0xE8_E8E8)
        .cube([-5.0, -0.5, -0.5], [10.0, 1.0, 1.0], Mat::Cloth, 0xFF_FFFF)
        .cube([-0.5, -5.0, -0.5], [1.0, 10.0, 1.0], Mat::Cloth, 0xFF_FFFF);
    let mut root = Bone::default();
    root.add(glob);
    root
}

/// A crowned core of fire inside four armoured plates. `broken` of the plates
/// are gone; the rest circle it.
pub(super) fn wildfire(p: &Pose, broken: u8) -> Bone {
    const CORE: u32 = 0xFF_B020;
    const HOT: u32 = 0xFF_E860;
    const EMBER: u32 = 0xFF_6A10;
    const ROD: u32 = 0xE8_9820;
    const PLATE: u32 = 0x5A_3A32;
    const TRIM: u32 = 0xC8_8A2A;
    const DARK: u32 = 0x24_1410;
    let staggered = p.state == State::Staggered;
    let age = if p.dead { 0.0 } else { p.age };
    let spin = match p.state {
        State::Volley => age * 0.35,
        State::Slam => age * 0.5,
        State::Staggered => age * 0.02,
        _ => age * 0.12,
    };
    let bob = if p.dead { 0.0 } else { (age * 0.1).sin() * 1.5 };
    let mut root = Bone::default();
    let mut core = Bone::new(
        [0.0, bob, 0.0],
        [if staggered { 0.35 } else { 0.0 }, 0.0, 0.0],
    );
    // The head, its burning eyes and mouth.
    core.cube([-6.0, -12.0, -6.0], [12.0, 12.0, 12.0], Mat::Glow, CORE)
        .cube([-6.3, -12.3, -5.0], [12.6, 3.0, 11.3], Mat::Plate, PLATE)
        .pair([1.4, -7.5, -6.3], [3.4, 2.0, 0.4], Mat::Cloth, DARK)
        .pair([2.2, -7.2, -6.5], [1.8, 1.4, 0.3], Mat::Glow, HOT)
        .cube([-2.5, -3.5, -6.3], [5.0, 1.4, 0.4], Mat::Cloth, DARK);
    // The crown: a band, a tall front spike and its lesser neighbours.
    core.cube([-7.0, -15.0, -7.0], [14.0, 3.0, 14.0], Mat::Plate, TRIM)
        .cube([-1.2, -22.0, -7.2], [2.4, 7.0, 2.4], Mat::Plate, TRIM)
        .pair([4.8, -20.0, -7.2], [2.2, 5.0, 2.2], Mat::Plate, TRIM)
        .pair([4.8, -19.0, 5.0], [2.2, 4.0, 2.2], Mat::Plate, TRIM)
        .cube([-1.0, -18.5, -7.6], [2.0, 2.0, 0.6], Mat::Glow, EMBER);
    // The molten spine under the head.
    core.cube([-3.0, 1.0, -3.0], [6.0, 8.0, 6.0], Mat::Glow, EMBER)
        .cube([-2.0, 10.0, -2.0], [4.0, 5.0, 4.0], Mat::Glow, CORE)
        .cube([-1.0, 16.0, -1.0], [2.0, 3.0, 2.0], Mat::Glow, HOT);
    // Flame licks, flickering out of step.
    for i in 0..6 {
        let a = i as f32 * std::f32::consts::TAU / 6.0 - age * 0.09;
        let flick = (age * 0.6 + i as f32 * 2.1).sin();
        let mut lick = Bone::new(
            [a.cos() * 6.0, 4.0 + flick * 3.0, a.sin() * 6.0],
            [0.0, -a, 0.0],
        );
        lick.cube(
            [-0.8, -2.0 - flick, -0.8],
            [1.6, 4.0 + flick * 2.0, 1.6],
            Mat::Glow,
            if i % 2 == 0 { HOT } else { EMBER },
        );
        core.add(lick);
    }
    // Four blaze rods turning against the plates.
    for i in 0..4 {
        let a = -spin * 1.6 + i as f32 * std::f32::consts::FRAC_PI_2;
        let y = 10.0 + (age * 0.25 + i as f32 * 1.7).sin() * 1.5;
        let mut rod = Bone::new([a.cos() * 8.0, y, a.sin() * 8.0], [0.0; 3]);
        rod.cube([-1.0, -4.0, -1.0], [2.0, 10.0, 2.0], Mat::Glow, ROD);
        core.add(rod);
    }
    root.add(core);
    // The plates, each on its own arm: a turn about the middle, then a tilt.
    for i in broken.min(4)..4 {
        let a = spin + f32::from(i) * std::f32::consts::FRAC_PI_2;
        let reach = if p.state == State::Slam { 18.0 } else { 15.0 };
        let mut arm = Bone::new([0.0, 2.0 + bob, 0.0], [0.0, a, 0.0]);
        let mut plate = Bone::new(
            [0.0, 0.0, -reach],
            [if p.dead { 0.5 } else { -0.12 }, 0.0, 0.0],
        );
        plate
            .cube([-6.0, -10.0, -1.5], [12.0, 20.0, 3.0], Mat::Plate, PLATE)
            .cube([-6.6, -11.0, -2.0], [13.2, 2.0, 4.0], Mat::Plate, TRIM)
            .cube([-6.6, 9.0, -2.0], [13.2, 2.0, 4.0], Mat::Plate, TRIM)
            .cube([-1.0, -8.0, -2.1], [2.0, 16.0, 0.8], Mat::Plate, TRIM)
            .cube([-2.0, -2.0, -2.6], [4.0, 4.0, 1.2], Mat::Glow, EMBER)
            .cube([-3.5, 11.0, -1.0], [7.0, 3.0, 2.0], Mat::Plate, PLATE);
        arm.add(plate);
        root.add(arm);
    }
    root
}
