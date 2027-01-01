//! The models of the mutants: jointed skeletons of boxes, each box wearing a
//! tinted 16x16 pixel-art material (`mutant-content/.../mat_*.png`). Measures
//! are model pixels, y down, feet at y 24, the face toward -z.

use super::mutant::{self, Kind, State, pose_time};
use super::render::Atlas;
use super::{Mob, Part, Polygon, anim::Poses, brute};
use crate::mesher::Vertex;

mod beast_body;
mod bodies;
mod brute_body;
mod extra_body;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mat {
    Skin,
    Bone,
    Cloth,
    Plate,
    Scale,
    Void,
    /// Keeps its colour in the dark.
    Glow,
}

impl Mat {
    const ALL: [Self; 7] = [
        Self::Skin,
        Self::Bone,
        Self::Cloth,
        Self::Plate,
        Self::Scale,
        Self::Void,
        Self::Glow,
    ];
    fn sprite(self) -> &'static str {
        match self {
            Self::Skin => "mutant:item/mat_skin",
            Self::Bone => "mutant:item/mat_bone",
            Self::Cloth => "mutant:item/mat_cloth",
            Self::Plate => "mutant:item/mat_plate",
            Self::Scale => "mutant:item/mat_scale",
            Self::Void => "mutant:item/mat_void",
            Self::Glow => "mutant:item/mat_glow",
        }
    }
}

struct Cube {
    from: [f32; 3],
    size: [f32; 3],
    mat: Mat,
    rgb: u32,
}

/// A joint: its boxes and the joints hanging from it turn together.
#[derive(Default)]
struct Bone {
    pivot: [f32; 3],
    /// Radians about x, y and z.
    rot: [f32; 3],
    cubes: Vec<Cube>,
    children: Vec<Bone>,
}

impl Bone {
    fn new(pivot: [f32; 3], rot: [f32; 3]) -> Self {
        Self {
            pivot,
            rot,
            ..Self::default()
        }
    }
    fn at(pivot: [f32; 3]) -> Self {
        Self::new(pivot, [0.0; 3])
    }
    fn cube(&mut self, from: [f32; 3], size: [f32; 3], mat: Mat, rgb: u32) -> &mut Self {
        self.cubes.push(Cube {
            from,
            size,
            mat,
            rgb,
        });
        self
    }
    /// The same box on both sides of the middle.
    fn pair(&mut self, from: [f32; 3], size: [f32; 3], mat: Mat, rgb: u32) -> &mut Self {
        self.cube(from, size, mat, rgb);
        self.cube([-from[0] - size[0], from[1], from[2]], size, mat, rgb)
    }
    fn add(&mut self, child: Bone) -> &mut Self {
        self.children.push(child);
        self
    }
}

/// What a frame's pose is made from. A corpse holds one still pose.
struct Pose {
    state: State,
    /// Ticks into the state.
    t: f32,
    age: f32,
    /// The walk cycle and how much of it shows.
    phase: f32,
    swing: f32,
    dead: bool,
}

impl Pose {
    fn of(m: &Mob, state: State, t: f32, alpha: f32) -> Self {
        if !m.alive() {
            return Self {
                state: State::Hunting,
                t: 0.0,
                age: 0.0,
                phase: 0.0,
                swing: 0.0,
                dead: true,
            };
        }
        Self {
            state,
            t,
            age: m.age as f32 + alpha,
            phase: m.limb_position * 0.6662,
            swing: m.limb_speed.min(1.0),
            dead: false,
        }
    }
    /// A leg or arm's swing, one side the opposite of the other.
    fn stride(&self, side: f32) -> f32 {
        self.phase.cos() * self.swing * side
    }
    /// The bend of the knee while its leg comes forward.
    fn knee(&self, side: f32) -> f32 {
        (self.phase.sin() * side).max(0.0) * self.swing * 1.1
    }
    fn breath(&self) -> f32 {
        if self.dead {
            0.0
        } else {
            (self.age * 0.08).sin()
        }
    }
}

/// The ViraBot spider: 30 triangles (a box, and one face for each leg,
/// eye and mark).
fn virabot(pose: &Pose) -> Bone {
    let mut root = Bone::at([0.0; 3]);
    root.cube([-3.0, 18.0, -3.0], [6.0, 3.0, 6.0], Mat::Plate, 0x17131a);
    root.cube([-2.0, 19.0, -3.1], [1.0, 1.0, 0.0], Mat::Glow, 0xff1030);
    root.cube([1.0, 19.0, -3.1], [1.0, 1.0, 0.0], Mat::Glow, 0xff1030);
    root.cube([-1.0, 17.9, -1.0], [2.0, 0.0, 2.0], Mat::Glow, 0xff1030);
    for side in [-1.0_f32, 1.0] {
        for (i, z) in [-2.5_f32, 0.0, 2.5].into_iter().enumerate() {
            let step = pose.stride(if i == 1 { -side } else { side }) * 0.4;
            let mut leg = Bone::new([side * 3.0, 20.0, z], [0.0, step, side * 0.65]);
            let from = if side < 0.0 { -6.0 } else { 0.0 };
            leg.cube([from, 0.0, -0.5], [6.0, 0.0, 1.0], Mat::Plate, 0x201820);
            root.children.push(leg);
        }
    }
    root
}

/// A damped spring from 0 to 1 over `x` in 0..=1: it overshoots and settles.
fn spring(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (-6.0 * x).exp() * (8.0 * x).cos() * (1.0 - x)
}

fn part(cube: &Cube) -> Part {
    let [x0, y0, z0] = cube.from;
    let [w, h, d] = cube.size;
    let [x1, y1, z1] = [x0 + w, y0 + h, z0 + d];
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
        ([5, 4, 0, 1], [0.0, -1.0, 0.0], [w, d]),
        ([2, 3, 7, 6], [0.0, 1.0, 0.0], [w, d]),
        ([0, 4, 7, 3], [-1.0, 0.0, 0.0], [d, h]),
        ([1, 0, 3, 2], [0.0, 0.0, -1.0], [w, h]),
        ([5, 1, 2, 6], [1.0, 0.0, 0.0], [d, h]),
        ([4, 5, 6, 7], [0.0, 0.0, 1.0], [w, h]),
    ];
    // Neighbouring boxes start at different texels, so they do not repeat.
    let seed = (x0 * 7.0 + y0 * 13.0 + z0 * 3.0).abs() as u32;
    Part {
        name: "mutant".to_owned(),
        pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        polygons: faces
            .iter()
            // A flat box is one face, not six.
            .filter(|(_, _, [fw, fh])| {
                !cube.size.contains(&0.0) || (*fw > 0.0 && *fh > 0.0)
            })
            .take(if cube.size.contains(&0.0) { 1 } else { 6 })
            .map(|(corners, normal, [fw, fh])| {
                // One texel to a model pixel, up to the whole sprite.
                let su = (fw / 16.0).clamp(1.0 / 16.0, 1.0);
                let sv = (fh / 16.0).clamp(1.0 / 16.0, 1.0);
                let ou = (1.0 - su).min((seed % 8) as f32 / 16.0);
                let ov = (1.0 - sv).min((seed / 8 % 8) as f32 / 16.0);
                let uv = [[ou + su, ov], [ou, ov], [ou, ov + sv], [ou + su, ov + sv]];
                Polygon {
                    normal: *normal,
                    vertices: std::array::from_fn(|k| {
                        let p: [f32; 3] = c[corners[k]];
                        [p[0], p[1], p[2], uv[k][0], uv[k][1]]
                    }),
                }
            })
            .collect(),
        children: Vec::new(),
    }
}

const WING_FLAP: u32 = 1;
const FLOAT: u32 = 2;
const ORBIT: u32 = 3;
const GLOW_PULSE: u32 = 4;

/// Marks vertices for `entity.wgsl`'s secondary motion (`strength` 0..=15).
fn move_on_gpu(vertices: &mut [Vertex], kind: u32, strength: u32) {
    for v in vertices {
        v.layer |= kind << 25 | strength.min(15) << 28;
    }
}

struct Painter<'a> {
    /// Cubes of this material move on the GPU: material, kind, strength.
    motion: Option<(Mat, u32, u32)>,
    sprites: [[f32; 4]; 7],
    poses: Poses,
    light: u32,
    overlay: u32,
    out: &'a mut Vec<Vertex>,
}

impl Painter<'_> {
    fn bone(&mut self, bone: &Bone, parent: glam::Mat4) {
        let m = parent
            * glam::Mat4::from_translation(glam::Vec3::from(bone.pivot) / 16.0)
            * glam::Mat4::from_quat(glam::Quat::from_euler(
                glam::EulerRot::ZYX,
                bone.rot[2],
                bone.rot[1],
                bone.rot[0],
            ));
        for cube in &bone.cubes {
            let slot = Mat::ALL.iter().position(|&k| k == cube.mat).unwrap_or(0);
            let light = if cube.mat == Mat::Glow {
                240 | 240 << 8
            } else {
                self.light
            };
            let start = self.out.len();
            super::render::draw(
                &part(cube),
                m,
                &self.poses,
                self.sprites[slot],
                super::render::abgr(cube.rgb),
                light,
                self.overlay,
                self.out,
            );
            let motion = if cube.mat == Mat::Glow {
                Some((GLOW_PULSE, 15))
            } else {
                self.motion.filter(|m| m.0 == cube.mat).map(|m| (m.1, m.2))
            };
            if let Some((kind, strength)) = motion {
                move_on_gpu(&mut self.out[start..], kind, strength);
            }
        }
        for child in &bone.children {
            self.bone(child, m);
        }
    }
}

/// Draws `m`, a mutant of `kind` or the brute (`None`), in place of its
/// vanilla model. `plain` is used where a material sprite is missing.
/// The Dragon Sovereign Wings on a player's back (the face is toward -z).
pub fn sovereign_wings(
    m: &Mob,
    alpha: f32,
    base: glam::Mat4,
    atlas: Atlas,
    plain: [f32; 4],
    light: u32,
    out: &mut Vec<Vertex>,
) {
    // The beat itself is the shader's.
    let _ = (m, alpha);
    let mut root = Bone::at([0.0, 0.0, 0.0]);
    for side in [-1.0_f32, 1.0] {
        let x = |from: f32, width: f32| if side < 0.0 { -from - width } else { from };
        let mut wing = Bone::new([side * 2.0, 3.0, 3.0], [0.0, -side * 0.45, 0.0]);
        wing.cube([x(0.0, 18.0), -3.0, 0.0], [18.0, 2.0, 2.0], Mat::Scale, 0x1a1024);
        wing.cube([x(1.0, 15.0), -1.0, 0.5], [15.0, 9.0, 1.0], Mat::Void, 0x3b1459);
        wing.cube([x(1.0, 9.0), 8.0, 0.5], [9.0, 6.0, 1.0], Mat::Void, 0x2a0f40);
        wing.cube([x(16.0, 2.0), -5.0, 0.0], [2.0, 4.0, 2.0], Mat::Bone, 0x8a3ad0);
        root.children.push(wing);
    }
    let start = out.len();
    Painter {
        motion: None,
        sprites: Mat::ALL.map(|k| atlas(k.sprite()).unwrap_or(plain)),
        poses: Poses::default(),
        light,
        overlay: 0,
        out,
    }
    .bone(&root, base);
    // The further from the shoulders, the wider the beat.
    let shoulders = base.transform_point3(glam::Vec3::new(0.0, 3.0 / 16.0, 3.0 / 16.0));
    for v in &mut out[start..] {
        let away = glam::Vec3::from(v.pos).distance(shoulders);
        v.layer &= 0x01FF_FFFF;
        move_on_gpu(std::slice::from_mut(v), WING_FLAP, (away * 12.0) as u32);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    m: &Mob,
    kind: Option<Kind>,
    alpha: f32,
    mut base: glam::Mat4,
    atlas: Atlas,
    plain: [f32; 4],
    light: u32,
    overlay: u32,
    out: &mut Vec<Vertex>,
) {
    // Far away the pose advances once a tick instead of every frame.
    let alpha = if base.w_axis.truncate().length_squared() > 32.0 * 32.0 {
        0.0
    } else {
        alpha
    };
    let root = match kind {
        None => {
            if m.alive() && m.extra.brute.state == brute::BossState::DownedReviving {
                // Flat on its back, pivoting at the feet.
                base *= glam::Mat4::from_translation(glam::Vec3::new(0.0, 1.5 - 0.4, 0.0))
                    * glam::Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2)
                    * glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.5, 0.0));
            }
            brute_body::brute(m, alpha)
        }
        Some(kind) => {
            let timed = matches!(kind, Kind::Boulder)
                || (kind == Kind::Creeper && m.extra.mutant.state == State::Hunting);
            let t = if timed { m.age } else { pose_time(m) } as f32 + alpha;
            let pose = Pose::of(m, m.extra.mutant.state, t, alpha);
            match kind {
                Kind::Skeleton => bodies::skeleton(&pose),
                Kind::Creeper => bodies::creeper(&pose),
                Kind::Enderman | Kind::Shadow => bodies::enderman(&pose),
                Kind::Minion => bodies::minion(&pose, false),
                Kind::TamedMinion => bodies::minion(&pose, true),
                Kind::Boulder => bodies::boulder(&pose),
                Kind::Warden => bodies::warden(&pose),
                // The shield shows once it is half dead.
                Kind::Wither => {
                    bodies::wither(&pose, !pose.dead && m.health <= m.attrs.max_health * 0.5)
                }
                Kind::SpiderPig => bodies::spider_pig(&pose, false, m.extra.saddled),
                Kind::TamedSpiderPig => bodies::spider_pig(&pose, true, m.extra.saddled),
                Kind::Web => bodies::web(&pose),
                Kind::Wildfire => bodies::wildfire(&pose, mutant::broken_plates(m)),
                Kind::Cat => beast_body::cat(&pose),
                Kind::Dog => beast_body::hound(&pose, false),
                Kind::TamedDog => beast_body::hound(&pose, true),
                Kind::VoidOrb => beast_body::orb(m.age as f32 + alpha),
                Kind::ViraBot => virabot(&pose),
                Kind::Witch => extra_body::witch(&pose),
                Kind::Spider => extra_body::spider(&pose),
                Kind::Golem => extra_body::golem(&pose),
                Kind::Villager => extra_body::villager(&pose),
                Kind::Herobrine => extra_body::herobrine(&pose),
            }
        }
    };
    let start = out.len();
    let feet = base.transform_point3(glam::Vec3::new(0.0, 1.5, 0.0)).y;
    let motion = match kind.filter(|_| m.alive()) {
        Some(Kind::Wildfire) => Some((Mat::Plate, ORBIT, 15)),
        Some(Kind::VoidOrb) => Some((Mat::Void, FLOAT, 15)),
        _ => None,
    };
    Painter {
        motion,
        sprites: Mat::ALL.map(|k| atlas(k.sprite()).unwrap_or(plain)),
        poses: Poses::default(),
        light,
        overlay,
        out,
    }
    .bone(&root, base);
    // A corpse, tipped on its side, rests on the ground instead of in it.
    if !m.alive() {
        let low = out[start..]
            .iter()
            .fold(f32::MAX, |low, v| low.min(v.pos[1]));
        if low < feet {
            for v in &mut out[start..] {
                v.pos[1] += feet - low;
            }
        }
    }
}

/// The joints of the dragon's model with nothing on them but the mutant's
/// armor: horns, spines along neck and back, and blades on the wings. Drawn
/// with the dragon's own poses, so it follows every movement.
pub fn dragon_armor(model: &Part) -> Part {
    let mut children: Vec<Part> = model.children.iter().map(dragon_armor).collect();
    let name = model.name.as_str();
    let mut add = |from: [f32; 3], size: [f32; 3]| {
        children.push(part(&Cube {
            from,
            size,
            mat: Mat::Plate,
            rgb: 0,
        }));
    };
    if name == "head" {
        for x in [-8.0, 4.0] {
            add([x, -16.0, 0.0], [4.0, 10.0, 4.0]);
            add([x, -22.0, 4.0], [3.0, 8.0, 3.0]);
            add([x, -26.0, 8.0], [2.0, 6.0, 2.0]);
        }
    } else if name.starts_with("neck") {
        add([-1.5, -13.0, -3.0], [3.0, 9.0, 6.0]);
    } else if name == "body" {
        for z in [-12.0, 4.0, 20.0, 36.0] {
            add([-9.0, -2.0, z], [18.0, 5.0, 10.0]);
            add([-2.0, -14.0, z + 2.0], [4.0, 12.0, 6.0]);
        }
    } else if name.contains("wing") {
        let side = if name.starts_with("left") { 1.0 } else { -1.0 };
        for i in 0..4 {
            let x = side * (8.0 + i as f32 * 14.0) - 4.0;
            add([x, -8.0, -7.0], [8.0, 6.0, 8.0]);
            add([x + 2.0, -18.0, -4.0], [4.0, 10.0, 4.0]);
        }
        if name.ends_with("tip") {
            add([side * 60.0 - 6.0, -3.0, -4.0], [12.0, 4.0, 4.0]);
        }
    }
    Part {
        name: model.name.clone(),
        pose: model.pose,
        polygons: Vec::new(),
        children,
    }
}
