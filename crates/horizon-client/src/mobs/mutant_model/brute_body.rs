//! The Mutant Brute: a hunched giant with knees, elbows and fists.

use super::{Bone, Mat, Pose, spring};
use crate::mobs::Mob;
use crate::mobs::brute::{BossState, SMASH_WINDUP};

const SKIN: u32 = 0x5E_8E42;
const DEEP: u32 = 0x46_6C31;
const SHIRT: u32 = 0x00_9A9A;
const PANTS: u32 = 0x4A_3A96;
const NAIL: u32 = 0x8A_8A5A;
const TOOTH: u32 = 0xE8_E0C0;
const EYES: u32 = 0xFF_B020;

pub(super) fn brute(m: &Mob, alpha: f32) -> Bone {
    let b = &m.extra.brute;
    let t = m.age.saturating_sub(b.since) as f32 + alpha;
    let p = Pose::of(m, Default::default(), t, alpha);
    let mut arms = [p.stride(0.9), p.stride(-0.9)];
    let mut elbows = [-0.25 - p.breath() * 0.05; 2];
    let mut head = 0.1;
    if !p.dead {
        match b.state {
            BossState::MeleeSmash => {
                let arm = usize::from(b.swings & 1);
                let winding = t < SMASH_WINDUP as f32;
                // Both arms rise on a spring, strike, then ease back.
                let raise = spring(t / SMASH_WINDUP as f32);
                let recover = spring((t - SMASH_WINDUP as f32) / 12.0);
                arms[arm] = if winding {
                    -2.6 * raise
                } else {
                    -2.6 + 2.2 * spring((t - SMASH_WINDUP as f32) / 3.0)
                };
                elbows[arm] = if winding {
                    -1.2 * raise
                } else {
                    -0.1 - 0.15 * recover
                };
            }
            BossState::GroundSlam => {
                // Overhead in the air, down once it lands.
                let down = m.on_ground && t > 3.0;
                arms = [if down { -0.5 } else { -2.9 }; 2];
                elbows = [if down { -0.1 } else { -0.5 }; 2];
            }
            BossState::RoarSummon => {
                head = -0.7;
                arms = [-0.5; 2];
                elbows = [-1.4; 2];
            }
            BossState::Chasing | BossState::DownedReviving => {}
        }
    }
    let mut root = Bone::default();
    for side in [-1.0_f32, 1.0] {
        let mut thigh = Bone::new([side * 5.0, 6.0, 0.0], [p.stride(side), 0.0, 0.0]);
        thigh.cube([-4.0, -1.0, -4.0], [8.0, 10.0, 8.0], Mat::Cloth, PANTS);
        let mut shin = Bone::new([0.0, 9.0, 0.0], [p.knee(side), 0.0, 0.0]);
        shin.cube([-3.5, 0.0, -3.5], [7.0, 7.0, 7.0], Mat::Skin, SKIN)
            .cube([-4.0, 0.0, -4.0], [8.0, 2.0, 8.0], Mat::Cloth, PANTS)
            .cube([-4.5, 6.0, -6.0], [9.0, 3.0, 10.0], Mat::Skin, DEEP)
            .cube([-3.5, 7.5, -7.0], [2.0, 1.5, 1.0], Mat::Bone, NAIL)
            .cube([1.5, 7.5, -7.0], [2.0, 1.5, 1.0], Mat::Bone, NAIL);
        thigh.add(shin);
        root.add(thigh);
    }
    root.cube([-8.0, 1.0, -5.0], [16.0, 6.0, 10.0], Mat::Cloth, PANTS)
        .cube([-8.5, 1.0, -5.5], [17.0, 2.0, 11.0], Mat::Plate, 0x5A_4028)
        .cube([-2.0, 0.5, -6.0], [4.0, 3.0, 1.0], Mat::Plate, 0xB8_9A50);
    // The torso leans forward and breathes.
    let mut chest = Bone::new([0.0, 2.0, 0.0], [0.26 + p.breath() * 0.02, 0.0, 0.0]);
    chest
        .cube([-9.0, -9.0, -5.5], [18.0, 10.0, 11.0], Mat::Skin, SKIN)
        .cube([-13.0, -21.0, -7.6], [26.0, 13.0, 15.0], Mat::Cloth, SHIRT)
        .pair([1.0, -20.0, -9.0], [10.0, 8.0, 2.0], Mat::Skin, SKIN)
        .pair([1.0, -8.0, -6.5], [6.0, 4.0, 1.0], Mat::Skin, DEEP)
        .pair([1.0, -3.5, -6.5], [6.0, 3.0, 1.0], Mat::Skin, DEEP)
        .cube([-7.0, -23.0, 0.0], [14.0, 3.0, 8.0], Mat::Skin, DEEP)
        .cube([-1.5, -20.0, 7.2], [3.0, 3.0, 2.0], Mat::Bone, TOOTH)
        .cube([-1.5, -14.0, 7.2], [3.0, 3.0, 2.0], Mat::Bone, TOOTH);
    for (i, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let mut arm = Bone::new(
            [side * 16.5, -17.0, -1.0],
            [arms[i], 0.0, -side * 0.08],
        );
        arm.cube([-5.0, -5.0, -5.0], [10.0, 9.0, 10.0], Mat::Skin, SKIN)
            .cube([-5.5, -5.5, -5.5], [11.0, 4.0, 11.0], Mat::Cloth, SHIRT)
            .cube([-3.5, 4.0, -3.5], [7.0, 11.0, 7.0], Mat::Skin, SKIN);
        let mut fore = Bone::new([0.0, 14.0, 0.0], [elbows[i], 0.0, 0.0]);
        fore.cube([-4.5, 0.0, -4.5], [9.0, 12.0, 9.0], Mat::Skin, DEEP)
            .cube([-5.0, 7.0, -5.0], [10.0, 3.0, 10.0], Mat::Cloth, SHIRT);
        let mut fist = Bone::at([0.0, 12.0, 0.0]);
        fist.cube([-5.0, 0.0, -5.0], [10.0, 7.0, 10.0], Mat::Skin, SKIN);
        for x in [-4.5, -1.0, 2.5] {
            fist.cube([x, 4.0, -6.0], [2.0, 3.0, 1.0], Mat::Bone, NAIL);
        }
        fore.add(fist);
        arm.add(fore);
        chest.add(arm);
    }
    let mut neck = Bone::new([0.0, -18.0, -8.0], [head - 0.26, p.breath() * 0.03, 0.0]);
    neck.cube([-5.5, -7.0, -8.0], [11.0, 10.0, 10.0], Mat::Skin, SKIN)
        .cube([-6.0, -5.0, -9.0], [12.0, 2.0, 2.0], Mat::Skin, DEEP)
        .pair([1.2, -3.0, -8.2], [2.4, 1.6, 0.4], Mat::Glow, EYES)
        .cube([-1.5, -2.0, -9.2], [3.0, 3.0, 1.5], Mat::Skin, DEEP);
    let open = if b.state == BossState::RoarSummon && !p.dead {
        0.5
    } else {
        0.05
    };
    let mut jaw = Bone::new([0.0, 1.0, 0.0], [open, 0.0, 0.0]);
    jaw.cube([-6.0, 0.0, -8.5], [12.0, 3.0, 9.0], Mat::Skin, DEEP)
        .pair([2.5, -2.0, -8.7], [1.5, 2.0, 1.0], Mat::Bone, TOOTH);
    neck.add(jaw);
    chest.add(neck);
    root.add(chest);
    root
}
