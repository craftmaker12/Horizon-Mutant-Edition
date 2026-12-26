//! The cuboid models of the mutants: vertex-coloured boxes on a plain white
//! sprite, as the brute's. Measures are model pixels, y down, feet at y 24.

use super::mutant::{Kind, State, pose_time};
use super::{Mob, Part, Polygon, anim::Poses};
use crate::mesher::Vertex;

/// A box from `from` with `size`, turned `x_rot` about its pivot.
fn cuboid(pivot: [f32; 3], from: [f32; 3], size: [f32; 3], x_rot: f32, z_rot: f32) -> Part {
    let [x0, y0, z0] = from;
    let [x1, y1, z1] = [x0 + size[0], y0 + size[1], z0 + size[2]];
    let c = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    let faces = [
        ([5, 4, 0, 1], [0.0, -1.0, 0.0]),
        ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
        ([0, 4, 7, 3], [-1.0, 0.0, 0.0]),
        ([1, 0, 3, 2], [0.0, 0.0, -1.0]),
        ([5, 1, 2, 6], [1.0, 0.0, 0.0]),
        ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
    ];
    Part {
        name: "mutant".to_owned(),
        pose: [
            pivot[0], pivot[1], pivot[2], x_rot, 0.0, z_rot, 1.0, 1.0, 1.0,
        ],
        polygons: faces
            .iter()
            .map(|(corners, normal)| Polygon {
                normal: *normal,
                vertices: std::array::from_fn(|k| {
                    let p: [f32; 3] = c[corners[k]];
                    [p[0], p[1], p[2], 0.5, 0.5]
                }),
            })
            .collect(),
        children: Vec::new(),
    }
}

mod classic;

#[derive(Default)]
struct Boxes(Vec<(Part, u32)>);

impl Boxes {
    fn add(&mut self, pivot: [f32; 3], from: [f32; 3], size: [f32; 3], x: f32, rgb: u32) {
        self.0.push((cuboid(pivot, from, size, x, 0.0), rgb));
    }
    fn tilted(&mut self, pivot: [f32; 3], from: [f32; 3], size: [f32; 3], z: f32, rgb: u32) {
        self.0.push((cuboid(pivot, from, size, 0.0, z), rgb));
    }
}

struct Pose {
    stride: f32,
    state: State,
    t: f32,
}

/// Armoured bones, a horned skull and a great bow.
fn skeleton(p: &Pose) -> Boxes {
    const BONE: u32 = 0xC9_C4AE;
    const SHADE: u32 = 0x8E_8A78;
    const IRON: u32 = 0x3D_424A;
    const EYES: u32 = 0xFF_6A1A;
    const WOOD: u32 = 0x4A_3320;
    const STRING: u32 = 0xD8_D8D8;
    let mut b = Boxes::default();
    let (mut arms, mut spread) = ([p.stride * 0.8, -p.stride * 0.8], 0.0);
    match p.state {
        State::Volley => arms = [-1.55, -1.45],
        State::Slam => {
            // The ribs open on the wind-up and snap shut.
            spread = if p.t < 16.0 { p.t / 16.0 * 4.0 } else { 0.0 };
            arms = [-1.0, -1.0];
        }
        State::Backleap => arms = [-2.2, -2.2],
        _ => {}
    }
    for (x, rot) in [(-5.0, p.stride), (5.0, -p.stride)] {
        let hip = [x, 0.0, 0.0];
        b.add(hip, [-2.0, 0.0, -2.0], [4.0, 24.0, 4.0], rot, BONE);
        b.add(hip, [-2.6, 9.0, -2.6], [5.2, 4.0, 5.2], rot, SHADE);
        b.add(hip, [-3.0, 16.0, -3.0], [6.0, 6.0, 6.0], rot, IRON);
    }
    b.add(
        [0.0, 0.0, 0.0],
        [-8.0, -3.0, -3.0],
        [16.0, 4.0, 6.0],
        0.0,
        SHADE,
    );
    b.add(
        [0.0, 0.0, 0.0],
        [-2.0, -24.0, 0.0],
        [4.0, 22.0, 4.0],
        0.0,
        SHADE,
    );
    for i in 0..4 {
        let y = -22.0 + i as f32 * 4.5;
        for side in [-1.0_f32, 1.0] {
            let x = if side < 0.0 {
                -11.0 - spread
            } else {
                1.0 + spread
            };
            b.add([0.0; 3], [x, y, -6.0], [10.0, 2.5, 2.0], 0.0, BONE);
            let outer = if side < 0.0 {
                -11.0 - spread
            } else {
                9.0 + spread
            };
            b.add([0.0; 3], [outer, y, -5.0], [2.0, 2.5, 9.0], 0.0, BONE);
        }
    }
    // Shoulder plates.
    for x in [-15.0, 7.0] {
        b.add([0.0; 3], [x, -27.0, -5.0], [8.0, 5.0, 10.0], 0.0, IRON);
    }
    for (x, rot) in [(-13.0, arms[0]), (13.0, arms[1])] {
        let shoulder = [x, -23.0, 0.0];
        b.add(shoulder, [-2.0, 0.0, -2.0], [4.0, 26.0, 4.0], rot, BONE);
        b.add(shoulder, [-2.8, 15.0, -2.8], [5.6, 8.0, 5.6], rot, IRON);
    }
    // The bow in the left hand.
    let hand = [-13.0, -23.0, 0.0];
    b.add(hand, [-1.0, 23.0, -14.0], [2.0, 2.0, 28.0], arms[0], WOOD);
    b.add(hand, [-1.0, 19.0, -14.0], [2.0, 4.0, 2.0], arms[0], WOOD);
    b.add(hand, [-1.0, 19.0, 12.0], [2.0, 4.0, 2.0], arms[0], WOOD);
    b.add(hand, [-0.3, 19.0, -13.0], [0.6, 0.6, 26.0], arms[0], STRING);
    let neck = [0.0, -26.0, -2.0];
    b.add(neck, [-6.0, -11.0, -6.0], [12.0, 11.0, 12.0], 0.1, BONE);
    b.add(neck, [-6.5, -12.0, -6.5], [13.0, 4.0, 13.0], 0.1, IRON);
    for x in [-4.0, 1.0] {
        b.add(neck, [x, -6.0, -6.2], [3.0, 3.0, 0.3], 0.1, EYES);
    }
    for x in [-9.0, 6.0] {
        b.add(neck, [x, -13.0, -2.0], [3.0, 6.0, 3.0], 0.1, SHADE);
    }
    b
}

/// A low, four-legged bulk split by glowing veins.
fn creeper(p: &Pose) -> Boxes {
    const HIDE: u32 = 0x2F_6B2A;
    const DARK: u32 = 0x1C_4519;
    const EYES: u32 = 0x0A_0F0A;
    let mut b = Boxes::default();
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
    let lift = if p.state == State::Airborne {
        -0.8
    } else {
        0.0
    };
    for (x, z, rot) in [
        (-12.0, -10.0, p.stride),
        (12.0, -10.0, -p.stride),
        (-12.0, 11.0, -p.stride),
        (12.0, 11.0, p.stride),
    ] {
        let hip = [x, 6.0 + crouch, z];
        let h = 18.0 - crouch;
        b.add(hip, [-5.0, 0.0, -5.0], [10.0, h, 10.0], rot + lift, DARK);
        b.add(
            hip,
            [-5.2, h - 8.0, -5.2],
            [3.0, 6.0, 10.4],
            rot + lift,
            vein,
        );
        b.add(
            hip,
            [-6.0, h - 2.0, -7.0],
            [12.0, 2.0, 12.0],
            rot + lift,
            HIDE,
        );
    }
    let body = [0.0, crouch, 0.0];
    b.add(body, [-12.0, -12.0, -12.0], [24.0, 20.0, 26.0], 0.0, HIDE);
    b.add(body, [-9.0, -17.0, -6.0], [18.0, 6.0, 18.0], 0.0, DARK);
    for (from, size) in [
        ([-12.2, -8.0, -6.0], [0.4, 2.0, 14.0]),
        ([11.8, -4.0, -9.0], [0.4, 2.0, 16.0]),
        ([-7.0, -12.2, 0.0], [2.0, 0.4, 13.0]),
        ([4.0, -10.0, 13.8], [2.0, 14.0, 0.4]),
        ([-8.0, -2.0, 13.8], [12.0, 2.0, 0.4]),
        ([-3.0, -17.2, -4.0], [2.0, 0.4, 14.0]),
    ] {
        b.add(body, from, size, 0.0, vein);
    }
    let neck = [0.0, -8.0 + crouch, -12.0];
    b.add(neck, [-8.0, -10.0, -12.0], [16.0, 14.0, 12.0], 0.1, HIDE);
    for x in [-6.0, 2.0] {
        b.add(neck, [x, -7.0, -12.2], [4.0, 4.0, 0.3], 0.1, EYES);
    }
    b.add(neck, [-2.0, -3.0, -12.2], [4.0, 6.0, 0.3], 0.1, EYES);
    b.add(neck, [-4.0, 0.0, -12.2], [2.0, 4.0, 0.3], 0.1, EYES);
    b.add(neck, [2.0, 0.0, -12.2], [2.0, 4.0, 0.3], 0.1, EYES);
    b.add(neck, [-8.2, -9.0, -9.0], [0.4, 2.0, 8.0], 0.1, vein);
    b
}

/// A tall black frame with four arms.
fn enderman(p: &Pose) -> Boxes {
    const VOID: u32 = 0x12_0C18;
    const EDGE: u32 = 0x2A_1C3A;
    const GLOW: u32 = 0xC0_40FF;
    let mut b = Boxes::default();
    let sway = (p.t * 0.1).sin() * 0.08;
    // Upper and lower pairs: (x rotation, spread).
    let (mut upper, mut lower, mut spread) = (p.stride * 0.6, -p.stride * 0.6, 0.25);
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
    for (x, rot) in [(-4.0, p.stride), (4.0, -p.stride)] {
        let hip = [x, -10.0, 0.0];
        b.add(hip, [-1.5, 0.0, -1.5], [3.0, 34.0, 3.0], rot, VOID);
        b.add(hip, [-2.0, 16.0, -2.0], [4.0, 3.0, 4.0], rot, EDGE);
    }
    b.add([0.0; 3], [-7.0, -28.0, -4.0], [14.0, 19.0, 8.0], 0.0, VOID);
    b.add([0.0; 3], [-1.0, -26.0, -4.2], [2.0, 12.0, 0.3], 0.0, GLOW);
    for (side, x) in [(-1.0_f32, -9.0), (1.0, 9.0)] {
        for (y, rot, out) in [(-27.0, upper, spread), (-17.0, lower, spread * 0.6)] {
            let shoulder = [x, y, 0.0];
            let z = -side * out;
            b.tilted(shoulder, [-1.5, 0.0, -1.5], [3.0, 30.0, 3.0], z, EDGE);
            // The forearms follow the swing of their pair.
            b.add(shoulder, [-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], rot, VOID);
            b.add(shoulder, [-1.0, 6.0, -1.0], [2.0, 16.0, 2.0], rot, VOID);
        }
    }
    let jaw = if p.state == State::Screaming {
        5.0
    } else {
        0.0
    };
    let neck = [0.0, -29.0, 0.0];
    b.add(neck, [-6.0, -10.0, -6.0], [12.0, 9.0, 12.0], 0.0, VOID);
    b.add(neck, [-6.0, -1.0 + jaw, -6.0], [12.0, 3.0, 12.0], 0.0, EDGE);
    for x in [-5.0, 1.0] {
        b.add(neck, [x, -6.0, -6.2], [4.0, 1.6, 0.3], 0.0, GLOW);
    }
    b
}

/// The small creepers; a tamed one wears a blue band.
fn minion(p: &Pose, tamed: bool) -> Boxes {
    let hide = if p.state == State::Pounce && (p.t as u32 / 3) % 2 == 0 {
        0xF2_F2F2
    } else {
        0x4C_A83C
    };
    let mut b = Boxes::default();
    for (x, z, rot) in [
        (-2.0, -2.5, p.stride),
        (2.0, -2.5, -p.stride),
        (-2.0, 2.5, -p.stride),
        (2.0, 2.5, p.stride),
    ] {
        b.add(
            [x, 20.0, z],
            [-1.5, 0.0, -1.5],
            [3.0, 4.0, 3.0],
            rot,
            0x1C_4519,
        );
    }
    b.add([0.0; 3], [-3.0, 14.0, -2.0], [6.0, 7.0, 4.0], 0.0, hide);
    b.add([0.0; 3], [-4.0, 8.0, -4.0], [8.0, 7.0, 8.0], 0.0, hide);
    for x in [-3.0, 1.0] {
        b.add([0.0; 3], [x, 10.0, -4.2], [2.0, 2.0, 0.3], 0.0, 0x0A_0F0A);
    }
    if tamed {
        b.add(
            [0.0; 3],
            [-3.2, 14.0, -2.2],
            [6.4, 1.5, 4.4],
            0.0,
            0x2F_7BD6,
        );
    }
    b
}

fn boulder(p: &Pose) -> Boxes {
    let mut b = Boxes::default();
    let spin = p.t * 0.3;
    let centre = [0.0, 17.0, 0.0];
    b.add(
        centre,
        [-7.0, -7.0, -7.0],
        [14.0, 14.0, 14.0],
        spin,
        0x6E_6E6E,
    );
    b.add(
        centre,
        [-7.2, -3.0, -7.2],
        [5.0, 5.0, 14.4],
        spin,
        0x55_5555,
    );
    b.add(centre, [1.0, -7.2, -2.0], [6.0, 14.4, 5.0], spin, 0x2A_1C3A);
    b
}

pub fn draw(
    m: &Mob,
    kind: Kind,
    alpha: f32,
    base: glam::Mat4,
    uv: [f32; 4],
    light: u32,
    overlay: u32,
    out: &mut Vec<Vertex>,
) {
    let timed = matches!(kind, Kind::Boulder)
        || matches!(kind, Kind::Wither | Kind::Warden)
        || (kind == Kind::Creeper && m.extra.mutant.state == State::Hunting);
    let pose = Pose {
        stride: (m.limb_position * 0.6662).cos() * m.limb_speed.min(1.0),
        state: m.extra.mutant.state,
        t: if timed { m.age } else { pose_time(m) } as f32 + alpha,
    };
    let boxes = match kind {
        Kind::Skeleton => skeleton(&pose),
        Kind::Creeper => creeper(&pose),
        Kind::Enderman | Kind::Shadow => enderman(&pose),
        Kind::Minion => minion(&pose, false),
        Kind::TamedMinion => minion(&pose, true),
        Kind::Boulder => boulder(&pose),
        Kind::Warden => classic::warden(&pose),
        // The shield shows once it is half dead.
        Kind::Wither => classic::wither(&pose, m.health <= m.attrs.max_health * 0.5),
        Kind::SpiderPig => classic::spider_pig(&pose, false, m.extra.saddled),
        Kind::TamedSpiderPig => classic::spider_pig(&pose, true, m.extra.saddled),
        Kind::Web => classic::web(&pose),
    };
    let poses = Poses::default();
    for (part, rgb) in &boxes.0 {
        let color = super::render::abgr(*rgb);
        // Glowing parts keep their colour in the dark.
        let light = if classic::GLOW.contains(rgb) {
            240 | 240 << 8
        } else {
            light
        };
        super::render::draw(part, base, &poses, uv, color, light, overlay, out);
    }
}
