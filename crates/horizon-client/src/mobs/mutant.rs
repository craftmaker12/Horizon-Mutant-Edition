//! Horizon's mutants: the shared tactical AI and the Skeleton, Creeper and
//! Enderman. Like the brute, each is a vanilla mob known by its custom name,
//! so the wire and the save format stay vanilla's. This half decides what a
//! mutant does; `game/mutant.rs` does it to the players and the world.

use super::{Damage, DamageKind, Mob, MobEvent, MobWorld, Species};
use horizon_core::geometry::Vec3;
use horizon_core::random::RandomSource;
use std::sync::Arc;

/// How far a mutant notices a player it can see.
pub const DETECTION: f64 = 32.0;
/// Under this distance a player is noticed without line of sight.
const CLOSE: f64 = 8.0;
/// Line of sight is checked once every this many ticks, staggered by id.
const SIGHT_INTERVAL: u32 = 4;
/// Ticks a mutant keeps hunting a place it saw or heard.
const MEMORY: u32 = 120;
const REPATH: u32 = 20;
const GRAVITY: f64 = 0.06;
const JUMP: f64 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Skeleton,
    Creeper,
    Enderman,
    Minion,
    TamedMinion,
    Shadow,
    Boulder,
    Warden,
    Wither,
    SpiderPig,
    TamedSpiderPig,
    Web,
    Wildfire,
    Cat,
    Dog,
    TamedDog,
    VoidOrb,
    ViraBot,
    Witch,
    Spider,
    Golem,
    Villager,
    Herobrine,
}

impl Kind {
    pub const ALL: [Self; 23] = [
        Self::Skeleton,
        Self::Creeper,
        Self::Enderman,
        Self::Minion,
        Self::TamedMinion,
        Self::Shadow,
        Self::Boulder,
        Self::Warden,
        Self::Wither,
        Self::SpiderPig,
        Self::TamedSpiderPig,
        Self::Web,
        Self::Wildfire,
        Self::Cat,
        Self::Dog,
        Self::TamedDog,
        Self::VoidOrb,
        Self::ViraBot,
        Self::Witch,
        Self::Spider,
        Self::Golem,
        Self::Villager,
        Self::Herobrine,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Skeleton => "Mutant Skeleton",
            Self::Creeper => "Mutant Creeper",
            Self::Enderman => "Mutant Enderman",
            Self::Minion => "Creeper Minion",
            Self::TamedMinion => "Tamed Creeper Minion",
            Self::Shadow => "Ender Shadow",
            Self::Boulder => "Void Boulder",
            Self::Warden => "Mutant Warden",
            Self::Wither => "Mutant Wither",
            Self::SpiderPig => "Spider Pig",
            Self::TamedSpiderPig => "Tamed Spider Pig",
            Self::Web => "Sticky Web",
            Self::Wildfire => "Wildfire",
            Self::Cat => "Mutant Cat",
            Self::Dog => "Mutant Hound",
            Self::TamedDog => "Loyal Mutant Hound",
            Self::VoidOrb => "Void Orb",
            Self::ViraBot => "ViraBot.exe",
            Self::Witch => "Mutant Witch",
            Self::Spider => "Mutant Spider",
            Self::Golem => "Mutant Iron Golem",
            Self::Villager => "Mutant Villager",
            Self::Herobrine => "Herobrine",
        }
    }

    /// The vanilla mob it travels as.
    pub fn base(self) -> &'static str {
        match self {
            Self::Skeleton => "skeleton",
            Self::Creeper | Self::Minion | Self::TamedMinion => "creeper",
            Self::Enderman | Self::Shadow => "enderman",
            Self::Boulder | Self::Web => "silverfish",
            Self::Warden => "warden",
            // Not "wither": the vanilla boss brings its own bar and blasts.
            Self::Wither => "wither_skeleton",
            Self::SpiderPig | Self::TamedSpiderPig => "pig",
            Self::Wildfire => "blaze",
            Self::Cat => "cat",
            Self::Dog | Self::TamedDog => "wolf",
            Self::VoidOrb | Self::ViraBot => "silverfish",
            Self::Witch => "witch",
            Self::Spider => "spider",
            Self::Golem => "iron_golem",
            Self::Villager => "villager",
            Self::Herobrine => "zombie",
        }
    }

    fn species(self) -> Species {
        match self {
            Self::Skeleton => Species::Skeleton,
            Self::Creeper | Self::Minion | Self::TamedMinion => Species::Creeper,
            Self::Enderman | Self::Shadow => Species::Enderman,
            Self::Boulder | Self::Web => Species::Silverfish,
            Self::Warden => Species::Warden,
            Self::Wither => Species::WitherSkeleton,
            Self::SpiderPig | Self::TamedSpiderPig => Species::Pig,
            Self::Wildfire => Species::Blaze,
            Self::Cat => Species::Cat,
            Self::Dog | Self::TamedDog => Species::Wolf,
            Self::VoidOrb | Self::ViraBot => Species::Silverfish,
            Self::Witch => Species::Witch,
            Self::Spider => Species::Spider,
            Self::Golem => Species::IronGolem,
            Self::Villager => Species::Villager,
            Self::Herobrine => Species::Zombie,
        }
    }

    /// Width, height, eye height, health, chase speed.
    fn body(self) -> (f64, f64, f64, f32, f64) {
        match self {
            Self::Skeleton => (1.2, 3.4, 3.0, 120.0, 0.16),
            Self::Creeper => (1.9, 2.4, 1.9, 140.0, 0.2),
            Self::Enderman => (1.2, 4.2, 3.8, 160.0, 0.17),
            Self::Minion => (0.5, 0.8, 0.6, 8.0, 0.22),
            Self::TamedMinion => (0.5, 0.8, 0.6, 30.0, 0.22),
            Self::Shadow => (1.2, 4.2, 3.8, 1.0, 0.18),
            Self::Boulder => (0.9, 0.9, 0.45, 6.0, 0.0),
            Self::Warden => (1.8, 4.6, 3.9, 420.0, 0.16),
            Self::Wither => (2.0, 3.8, 3.0, 320.0, 0.2),
            Self::SpiderPig | Self::TamedSpiderPig => (2.25, 1.15, 0.75, 40.0, 0.22),
            Self::Web => (0.45, 0.45, 0.2, 1.0, 0.0),
            Self::Wildfire => (1.5, 2.6, 2.1, 200.0, 0.14),
            Self::Cat => (1.1, 1.3, 1.0, 60.0, 0.24),
            Self::Dog => (1.4, 1.7, 1.4, 90.0, 0.22),
            Self::TamedDog => (1.4, 1.7, 1.4, 100.0, 0.22),
            Self::VoidOrb => (0.55, 0.55, 0.28, 1.0, 0.0),
            Self::ViraBot => (0.6, 0.4, 0.25, 12.0, 0.3),
            Self::Witch => (0.9, 3.0, 2.6, 110.0, 0.15),
            Self::Spider => (2.4, 1.6, 1.0, 100.0, 0.22),
            Self::Golem => (2.0, 3.6, 3.1, 220.0, 0.14),
            Self::Villager => (1.1, 2.8, 2.4, 90.0, 0.18),
            Self::Herobrine => (0.62, 1.95, 1.7, 200.0, 0.2),
        }
    }

    /// Those with a health bar and boss loot.
    pub fn is_boss(self) -> bool {
        matches!(
            self,
            Self::Skeleton
                | Self::Creeper
                | Self::Enderman
                | Self::Warden
                | Self::Wither
                | Self::Wildfire
                | Self::Witch
                | Self::Spider
                | Self::Golem
                | Self::Villager
                | Self::Herobrine
        )
    }
}

/// The night each mutant first comes, in order. `None` is the brute.
const MILESTONES: [(i64, Option<Kind>); 4] = [
    (5, None),
    (12, Some(Kind::Skeleton)),
    (16, Some(Kind::Creeper)),
    (21, Some(Kind::Enderman)),
];
/// After the last milestone, one of the four returns this often.
const RETURN_EVERY: i64 = 5;

/// Whether `night` is one of the milestones.
pub fn is_milestone_night(night: i64) -> bool {
    MILESTONES.iter().any(|(from, _)| *from == night)
}

/// The encounter due on `night`: the first unmet milestone reached, else a
/// return visit. The second value is the milestone's bit.
pub fn due(night: i64, met: u8) -> Option<(Option<Kind>, u8)> {
    for (i, (from, kind)) in MILESTONES.into_iter().enumerate() {
        if night >= from && met & (1 << i) == 0 {
            return Some((kind, 1 << i));
        }
    }
    let (last, _) = MILESTONES[MILESTONES.len() - 1];
    if night > last && (night - last) % RETURN_EVERY == 0 {
        let turn = ((night - last) / RETURN_EVERY - 1).rem_euclid(4) as usize;
        return Some((MILESTONES[turn].1, 0));
    }
    None
}

pub fn kind_of(m: &Mob) -> Option<Kind> {
    let name = m.custom_name.as_deref()?;
    Kind::ALL
        .into_iter()
        .find(|k| k.name() == name && k.species() == m.species())
}

/// What a mutant does to the world; the game carries it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// A blow on every player within `radius`.
    Strike {
        radius: f64,
        damage: f32,
        push: f64,
        lift: f64,
    },
    /// A spread of arrows from the eyes towards `target`.
    Volley { from: [f64; 3], target: [f64; 3] },
    /// An explosion; it breaks blocks only where the rules allow.
    Blast { radius: f32 },
    /// Three creeper minions.
    Minions,
    /// Two shadow clones.
    Shadows,
    /// A block torn from the ground and thrown.
    Throw { from: [f64; 3], target: [f64; 3] },
    /// Darkness and slowness around the mutant.
    Scream { radius: f64 },
    /// Weak blocks in this column, from `pos` up, give way.
    Smash { pos: [i32; 3] },
    /// Players within `radius` are dragged towards the mutant.
    Pull { radius: f64, strength: f64 },
    /// The warden's beam, through walls and armour.
    SonicBeam { from: [f64; 3], target: [f64; 3] },
    /// Wither skulls fanned towards `target`; `count` of them.
    Skulls {
        from: [f64; 3],
        target: [f64; 3],
        count: u8,
    },
    /// Wither skeleton guards.
    Guards,
    /// A glob of web spat at `target`; a friendly one spares players.
    Spit {
        from: [f64; 3],
        target: [f64; 3],
        friendly: bool,
    },
    /// Where a web lands.
    Web { pos: [f64; 3], friendly: bool },
    /// One of the wildfire's burst of fireballs.
    Fireball { from: [f64; 3], target: [f64; 3] },
    /// The wildfire's ground slam: a blow that also sets players alight.
    FireShock { radius: f64, damage: f32 },
    /// Claws into another mob; the attacker feeds by `heal`.
    Maul { target: u32, damage: f32, heal: f32 },
    /// A bite on players; `bleed` also slows and bleeds them.
    Bite {
        radius: f64,
        damage: f32,
        bleed: bool,
    },
    /// Mutants nearby learn where the prey is.
    Howl { at: [f64; 3] },
    /// The void orb breaks at `pos`; `ahead` is what stopped it.
    VoidBurst { pos: [f64; 3], ahead: [f64; 3] },
    /// A poison and slowness potion bursting at `target`.
    Potion { target: [f64; 3] },
    /// The critical state is over: the mutant dies now.
    Finish,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Hunting,
    Volley,
    Slam,
    Backleap,
    Pounce,
    Airborne,
    Spawning,
    Throwing,
    Screaming,
    Critical,
    /// Every shield plate is broken: the wildfire is open to all blows.
    Staggered,
}

pub mod beasts;
mod classic;
mod extra;
mod wildfire;
pub use wildfire::{PLATE_HEALTH, PLATES, broken_plates};
const STATES: [State; 11] = [
    State::Hunting,
    State::Volley,
    State::Slam,
    State::Backleap,
    State::Pounce,
    State::Airborne,
    State::Spawning,
    State::Throwing,
    State::Screaming,
    State::Critical,
    State::Staggered,
];
/// The entity event of `STATES[0]`. Vanilla and the brute use none of these.
const EVENT_BASE: i8 = 115;

/// The senses and movement memory every mutant and the brute share.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tactics {
    /// A place heard or last seen, and until when it is worth visiting.
    alert: Option<([f64; 3], u32)>,
    sees: bool,
    repath: u32,
    pub leap_ready: u32,
    smash_ready: u32,
}

impl Tactics {
    /// A noise at `at` (sprinting, mining, fighting).
    pub fn hear(&mut self, at: [f64; 3], age: u32) {
        self.alert = Some((at, age + MEMORY));
    }
}

/// A mutant's own state.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mutant {
    pub tactics: Tactics,
    pub state: State,
    /// `Mob::age` when the state began.
    since: u32,
    special_ready: u32,
    heavy_ready: u32,
    aux_ready: u32,
    /// Where a telegraphed attack will land.
    pub mark: [f64; 3],
    /// A boulder's or web's flight.
    pub flight: [f64; 3],
    /// A wild spider pig stays hostile until this age.
    pub angry_until: u32,
    /// A web spat by a tamed spider pig.
    pub friendly: bool,
    reflect_ready: u32,
    /// Damage the wildfire's shield plates have soaked up.
    pub shield_wear: f32,
}

fn feet(m: &Mob) -> [f64; 3] {
    [m.position.x, m.position.y, m.position.z]
}

fn point(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn flat(m: &Mob, to: Vec3) -> f64 {
    (to.x - m.position.x).hypot(to.z - m.position.z)
}

/// Where the mutant believes its enemy is: a player in sight or close by,
/// else the last place seen or heard. Creative players are never targets.
pub fn sense(m: &Mob, tactics: &mut Tactics, w: &MobWorld) -> Option<Vec3> {
    let player = w
        .player
        .as_ref()
        .filter(|p| p.alive && !p.creative && !p.spectator);
    if let Some(p) = player {
        let distance = m.distance_sqr(p.position);
        if m.age % SIGHT_INTERVAL == m.id % SIGHT_INTERVAL {
            let eye = Vec3::new(m.position.x, m.position.y + m.kind.eye_height, m.position.z);
            tactics.sees = distance <= DETECTION * DETECTION && w.line_of_sight(eye, point(p.eye));
        }
        if tactics.sees || distance <= CLOSE * CLOSE {
            tactics.alert = Some(([p.position.x, p.position.y, p.position.z], m.age + MEMORY));
            return Some(p.position);
        }
    }
    let (at, until) = tactics.alert?;
    // Nothing left to find once it has arrived and nobody is there.
    if player.is_none() || m.age >= until || flat(m, point(at)) < 1.5 {
        tactics.alert = None;
        return None;
    }
    Some(point(at))
}

/// A goal beside the target, so that several mutants surround it instead of
/// stacking: each id takes its own angle of approach.
pub fn flank(id: u32, from: Vec3, target: Vec3) -> Vec3 {
    if (target.x - from.x).hypot(target.z - from.z) <= 4.0 {
        return target;
    }
    let angle = f64::from(id % 64) * 2.399_963;
    Vec3::new(
        target.x + angle.cos() * 2.5,
        target.y,
        target.z + angle.sin() * 2.5,
    )
}

pub fn face(m: &mut Mob, dx: f64, dz: f64) {
    let yaw = (-dx).atan2(dz).to_degrees() as f32;
    m.yaw = yaw;
    m.body_yaw = yaw;
    m.head_yaw = yaw;
}

/// Heads for `goal`, around obstacles when the pathfinder knows a way.
pub fn walk(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    goal: Vec3,
    speed: f64,
    velocity: &mut Vec3,
) {
    if m.age >= tactics.repath && (m.on_ground || m.fluids.in_water) {
        tactics.repath = m.age + REPATH + m.id % 5;
        m.ai.nav.stop();
        m.update_max_visited_nodes();
        m.ai.nav.path = m.create_path_to_entity(w, [goal.x, goal.y, goal.z], 1);
    }
    let width = m.width();
    let position = m.position;
    let mut next = goal;
    if let Some(path) = m.ai.nav.path.as_mut() {
        while !path.is_done() {
            let node = path.entity_pos_at(path.next, width);
            if (node.x - position.x).hypot(node.z - position.z) > 0.5 {
                next = node;
                break;
            }
            path.advance();
        }
    }
    let (dx, dz) = (next.x - position.x, next.z - position.z);
    let distance = dx.hypot(dz);
    if distance < 1.0e-4 {
        return;
    }
    face(m, dx, dz);
    velocity.x = dx / distance * speed;
    velocity.z = dz / distance * speed;
    if m.horizontal_collision && m.on_ground {
        velocity.y = JUMP;
    }
}

/// The velocity that carries the mutant to `target` in one bound.
pub fn leap_velocity(from: Vec3, target: Vec3) -> Vec3 {
    let rise = (target.y - from.y).max(0.0);
    let up = (2.0 * GRAVITY * (rise + 2.5)).sqrt().min(1.3);
    let ticks = 2.0 * up / GRAVITY * 0.8;
    // Air drag eats about a third of the distance over such a flight.
    let scale = 1.5 / ticks;
    Vec3::new(
        ((target.x - from.x) * scale).clamp(-1.2, 1.2),
        up,
        ((target.z - from.z) * scale).clamp(-1.2, 1.2),
    )
}

/// Anti-cheese: a target up on a pillar or behind a low wall is leapt at, or
/// the blocks in the way are broken. Returns the leap to take and the column
/// to smash.
pub fn anti_cheese(
    m: &Mob,
    tactics: &mut Tactics,
    target: Vec3,
) -> (Option<Vec3>, Option<[i32; 3]>) {
    let distance = flat(m, target);
    let high = target.y - m.position.y > 2.0;
    let blocked = m.horizontal_collision;
    if distance > 12.0 || !(high || blocked) {
        return (None, None);
    }
    let mut leap = None;
    if m.on_ground && m.age >= tactics.leap_ready {
        tactics.leap_ready = m.age + 80;
        leap = Some(leap_velocity(m.position, target));
    }
    let mut smash = None;
    if m.age >= tactics.smash_ready && distance < 4.0 {
        tactics.smash_ready = m.age + 30;
        let reach = m.kind.width / 2.0 + 0.6;
        let (x, z) = if high {
            // The foot of the pillar the player stands on.
            (target.x, target.z)
        } else {
            let k = reach / distance.max(0.1);
            (
                m.position.x + (target.x - m.position.x) * k,
                m.position.z + (target.z - m.position.z) * k,
            )
        };
        smash = Some([
            x.floor() as i32,
            m.position.y.floor() as i32,
            z.floor() as i32,
        ]);
    }
    (leap, smash)
}

fn set_kind(m: &mut Mob, kind: Kind) {
    let (width, height, eye, health, _) = kind.body();
    let mut own = (*m.kind).clone();
    own.width = width;
    own.height = height;
    own.eye_height = eye;
    own.max_health = health;
    own.step_height = 1.0;
    own.gravity = if matches!(
        kind,
        Kind::Boulder | Kind::Web | Kind::Wither | Kind::Wildfire | Kind::VoidOrb
    ) {
        0.0
    } else {
        GRAVITY
    };
    own.follow_range = DETECTION;
    own.knockback_resistance = if kind.is_boss() { 0.9 } else { 0.0 };
    own.flags.burns_in_day = false;
    own.flags.climber = false;
    m.kind = Arc::new(own);
    m.attrs.max_health = health;
    m.attrs.knockback_resistance = m.kind.knockback_resistance;
    m.attrs.follow_range = DETECTION;
}

/// Gives a mutant its own type values. Safe to call every tick.
pub fn ensure(m: &mut Mob) {
    let Some(kind) = kind_of(m) else {
        return;
    };
    if m.kind.width != kind.body().0 {
        set_kind(m, kind);
        m.persistent = kind.is_boss()
            || matches!(
                kind,
                Kind::TamedMinion
                    | Kind::SpiderPig
                    | Kind::TamedSpiderPig
                    | Kind::Cat
                    | Kind::Dog
                    | Kind::TamedDog
            );
    }
}

/// Turns a freshly summoned mob into a mutant.
pub fn transform(m: &mut Mob, kind: Kind) {
    m.custom_name = Some(kind.name().to_owned());
    m.custom_name_text = None;
    m.name_visible = kind.is_boss() || matches!(kind, Kind::TamedSpiderPig | Kind::TamedDog);
    m.extra.head = None;
    m.extra.chest = None;
    m.extra.legs = None;
    m.extra.feet = None;
    m.extra.main_hand = None;
    ensure(m);
    m.health = kind.body().3;
    m.extra.mutant.special_ready = m.age + 60;
    m.extra.mutant.heavy_ready = m.age + 40;
    m.extra.mutant.aux_ready = m.age + 100;
}

fn enter(m: &mut Mob, state: State, events: &mut Vec<MobEvent>) {
    m.extra.mutant.state = state;
    m.extra.mutant.since = m.age;
    let index = STATES.iter().position(|s| *s == state).unwrap_or(0);
    events.push(MobEvent::EntityEvent {
        mob: m.id,
        event: EVENT_BASE + index as i8,
        at: feet(m),
    });
}

/// Raises a boss above its kind's usual health.
pub fn empower(m: &mut Mob, health: f32) {
    let mut own = (*m.kind).clone();
    own.max_health = health;
    m.kind = Arc::new(own);
    m.attrs.max_health = health;
    m.health = health;
}

/// Keeps a boss from attacking for the next two seconds.
pub fn hold(m: &mut Mob) {
    let until = m.age + 40;
    m.extra.mutant.special_ready = until;
    m.extra.mutant.heavy_ready = until;
    m.extra.mutant.aux_ready = until;
}

/// A client's copy of the pose the server entered.
pub fn client_event(m: &mut Mob, event: i8) {
    if kind_of(m).is_none() {
        return;
    }
    if wildfire::client_plates(m, event) {
        return;
    }
    if let Some(state) = usize::try_from(i32::from(event) - i32::from(EVENT_BASE))
        .ok()
        .and_then(|i| STATES.get(i))
    {
        m.extra.mutant.state = *state;
        m.extra.mutant.since = m.age;
    }
}

/// Ticks since the current pose began.
pub fn pose_time(m: &Mob) -> u32 {
    m.age.saturating_sub(m.extra.mutant.since)
}

fn sound(m: &Mob, name: &'static str, pitch: f32, events: &mut Vec<MobEvent>) {
    events.push(MobEvent::Sound(name, feet(m), 1.5, pitch));
}

/// The warning ring of a coming blow: twelve particles, to spare phones.
fn warn(centre: [f64; 3], radius: f64, kind: &'static str, events: &mut Vec<MobEvent>) {
    for i in 0..12 {
        let angle = f64::from(i) * std::f64::consts::TAU / 12.0;
        events.push(MobEvent::LevelParticles {
            kind,
            at: [
                centre[0] + angle.cos() * radius,
                centre[1] + 0.2,
                centre[2] + angle.sin() * radius,
            ],
            spread: [0.05, 0.05, 0.05],
            speed: 0.01,
            count: 1,
        });
    }
}

fn act(m: &Mob, action: Action, events: &mut Vec<MobEvent>) {
    events.push(MobEvent::Mutant {
        mob: m.id,
        at: feet(m),
        action,
    });
}

/// The whole AI step of a mutant, in place of the vanilla mob's.
pub fn ai_step(m: &mut Mob, w: &MobWorld, events: &mut Vec<MobEvent>) {
    let Some(kind) = kind_of(m) else {
        return;
    };
    match kind {
        Kind::Boulder => return boulder(m, w, events),
        Kind::Web => return classic::web(m, w, events),
        Kind::VoidOrb => return beasts::orb(m, w, events),
        Kind::ViraBot => return virabot(m, w, events),
        _ => {}
    }
    let mut tactics = m.extra.mutant.tactics;
    let target = match kind {
        Kind::TamedMinion | Kind::TamedSpiderPig => hostile_near(m, w),
        // The warden is blind: only what it has heard, or what touches it.
        Kind::Warden => classic::hear(m, &mut tactics, w),
        // The beasts choose their own prey.
        Kind::Cat | Kind::Dog | Kind::TamedDog => None,
        Kind::SpiderPig if m.age >= m.extra.mutant.angry_until => None,
        _ => sense(m, &mut tactics, w),
    };
    let mut velocity = Vec3::new(0.0, m.velocity.y, 0.0);
    if !m.on_ground {
        // Keep the momentum of a leap.
        velocity.x = m.velocity.x;
        velocity.z = m.velocity.z;
    }
    match kind {
        Kind::Skeleton => skeleton(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Creeper => creeper(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Enderman => enderman(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Minion | Kind::TamedMinion => {
            minion(m, &mut tactics, w, target, &mut velocity, events);
        }
        Kind::Shadow => shadow(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Warden => classic::warden(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Wither => classic::wither(m, target, &mut velocity, events),
        Kind::SpiderPig | Kind::TamedSpiderPig => {
            classic::spider_pig(m, &mut tactics, w, target, &mut velocity, events);
        }
        Kind::Wildfire => {
            wildfire::ai_step(m, &mut tactics, target, &mut velocity, events);
        }
        Kind::Witch => extra::witch(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Spider => extra::spider(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Golem => extra::golem(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Villager => extra::villager(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Herobrine => extra::herobrine(m, &mut tactics, w, target, &mut velocity, events),
        Kind::Cat => beasts::cat(m, &mut tactics, w, &mut velocity, events),
        Kind::Dog | Kind::TamedDog => {
            beasts::hound(m, &mut tactics, w, &mut velocity, events);
        }
        Kind::Boulder | Kind::Web | Kind::VoidOrb | Kind::ViraBot => {}
    }
    if m.fluids.in_water {
        velocity.y = 0.1;
    }
    m.extra.mutant.tactics = tactics;
    m.velocity = velocity;
    m.travel(w, Vec3::ZERO, events);
}

/// The shared chase: flank, path, and get at a player who is out of reach.
#[allow(clippy::too_many_arguments)]
fn chase(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Vec3,
    speed: f64,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let goal = flank(m.id, m.position, target);
    if flat(m, target) > 1.6 {
        walk(m, tactics, w, goal, speed, velocity);
    } else {
        face(m, target.x - m.position.x, target.z - m.position.z);
    }
    let (leap, smash) = anti_cheese(m, tactics, target);
    if let Some(leap) = leap {
        *velocity = leap;
        sound(m, "entity.ravager.roar", 1.3, events);
    }
    if let Some(pos) = smash {
        act(m, Action::Smash { pos }, events);
    }
}

fn skeleton(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let elapsed = pose_time(m);
    let speed = Kind::Skeleton.body().4;
    let Some(target) = target else {
        if m.extra.mutant.state != State::Hunting {
            enter(m, State::Hunting, events);
        }
        return;
    };
    let distance = flat(m, target);
    let level = (target.y - m.position.y).abs() < 3.0;
    match m.extra.mutant.state {
        State::Volley => {
            face(m, target.x - m.position.x, target.z - m.position.z);
            if elapsed % 6 == 0 && elapsed < 24 {
                warn(feet(m), 1.2, "crit", events);
            }
            if matches!(elapsed, 24 | 30 | 36) {
                sound(m, "entity.skeleton.shoot", 0.6, events);
                let from = [
                    m.position.x,
                    m.position.y + m.kind.eye_height - 0.4,
                    m.position.z,
                ];
                let target = [target.x, target.y + 1.0, target.z];
                act(m, Action::Volley { from, target }, events);
            }
            if elapsed >= 44 {
                enter(m, State::Hunting, events);
            }
        }
        State::Slam => {
            if elapsed % 4 == 0 && elapsed < 16 {
                warn(feet(m), 4.0, "crit", events);
            }
            if elapsed == 16 {
                sound(m, "entity.zombie.attack_iron_door", 0.5, events);
                sound(m, "entity.skeleton.hurt", 0.4, events);
                let blow = Action::Strike {
                    radius: 4.0,
                    damage: 11.0,
                    push: 1.8,
                    lift: 0.45,
                };
                act(m, blow, events);
            }
            if elapsed >= 28 {
                enter(m, State::Hunting, events);
            }
        }
        State::Backleap => {
            if elapsed > 5 && m.on_ground {
                m.extra.mutant.special_ready = m.age;
                enter(m, State::Hunting, events);
            }
        }
        _ => {
            face(m, target.x - m.position.x, target.z - m.position.z);
            if level && distance < 3.5 && m.age >= m.extra.mutant.heavy_ready {
                m.extra.mutant.heavy_ready = m.age + 90;
                sound(m, "entity.wither_skeleton.ambient", 0.5, events);
                enter(m, State::Slam, events);
            } else if distance < 5.0 && m.on_ground && m.age >= m.extra.mutant.aux_ready {
                m.extra.mutant.aux_ready = m.age + 110;
                let away = 0.9 / distance.max(0.1);
                *velocity = Vec3::new(
                    (m.position.x - target.x) * away,
                    0.6,
                    (m.position.z - target.z) * away,
                );
                sound(m, "entity.skeleton.step", 0.5, events);
                enter(m, State::Backleap, events);
            } else if tactics.sees && distance > 5.0 && m.age >= m.extra.mutant.special_ready {
                m.extra.mutant.special_ready = m.age + 100;
                sound(m, "item.crossbow.loading_start", 0.5, events);
                enter(m, State::Volley, events);
            } else if distance > 10.0 || !tactics.sees || !level {
                chase(m, tactics, w, target, speed, velocity, events);
            }
        }
    }
}

fn creeper(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let elapsed = pose_time(m);
    if m.extra.mutant.state == State::Critical {
        velocity.x = 0.0;
        velocity.z = 0.0;
        if elapsed % 10 == 0 {
            sound(
                m,
                "entity.creeper.primed",
                0.5 + elapsed as f32 / 60.0,
                events,
            );
            warn(feet(m), 7.0, "smoke", events);
        }
        let pull = Action::Pull {
            radius: 10.0,
            strength: 0.07,
        };
        act(m, pull, events);
        if elapsed == 60 {
            act(m, Action::Blast { radius: 6.0 }, events);
            act(m, Action::Finish, events);
        }
        return;
    }
    let speed = Kind::Creeper.body().4;
    let Some(target) = target else {
        if m.extra.mutant.state != State::Hunting {
            enter(m, State::Hunting, events);
        }
        return;
    };
    let distance = flat(m, target);
    match m.extra.mutant.state {
        State::Pounce => {
            // Crouched, with the landing spot marked.
            if elapsed % 5 == 0 {
                warn(m.extra.mutant.mark, 4.0, "flame", events);
            }
            if elapsed >= 20 {
                *velocity = leap_velocity(m.position, point(m.extra.mutant.mark));
                sound(m, "entity.ravager.roar", 1.4, events);
                enter(m, State::Airborne, events);
            }
        }
        State::Airborne => {
            if (elapsed > 3 && m.on_ground) || elapsed > 60 {
                act(m, Action::Blast { radius: 3.0 }, events);
                enter(m, State::Hunting, events);
            }
        }
        State::Spawning => {
            if elapsed % 5 == 0 {
                warn(feet(m), 2.0, "poof", events);
            }
            if elapsed >= 24 {
                act(m, Action::Minions, events);
                enter(m, State::Hunting, events);
            }
        }
        State::Slam => {
            if elapsed == 10 {
                sound(m, "entity.ravager.attack", 0.8, events);
                let bite = Action::Strike {
                    radius: 3.0,
                    damage: 8.0,
                    push: 1.0,
                    lift: 0.3,
                };
                act(m, bite, events);
            }
            if elapsed >= 20 {
                enter(m, State::Hunting, events);
            }
        }
        _ => {
            face(m, target.x - m.position.x, target.z - m.position.z);
            if m.on_ground
                && distance > 5.0
                && distance < 18.0
                && m.age >= m.extra.mutant.heavy_ready
            {
                m.extra.mutant.heavy_ready = m.age + 160;
                m.extra.mutant.mark = [target.x, target.y, target.z];
                sound(m, "entity.creeper.primed", 0.5, events);
                enter(m, State::Pounce, events);
            } else if m.age >= m.extra.mutant.aux_ready {
                m.extra.mutant.aux_ready = m.age + 300;
                sound(m, "entity.creeper.hurt", 0.5, events);
                enter(m, State::Spawning, events);
            } else if distance < 3.0 && m.age >= m.extra.mutant.special_ready {
                m.extra.mutant.special_ready = m.age + 30;
                enter(m, State::Slam, events);
            } else {
                chase(m, tactics, w, target, speed, velocity, events);
            }
        }
    }
}

fn enderman(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let elapsed = pose_time(m);
    if m.extra.mutant.state == State::Critical {
        // It rises while the void opens under it.
        velocity.x = 0.0;
        velocity.z = 0.0;
        velocity.y = 0.04;
        if elapsed % 5 == 0 {
            warn(
                feet(m),
                6.0 * (1.0 - elapsed as f64 / 80.0),
                "portal",
                events,
            );
        }
        if elapsed % 20 == 0 {
            sound(m, "entity.enderman.scream", 0.4, events);
        }
        let pull = Action::Pull {
            radius: 9.0,
            strength: 0.09,
        };
        act(m, pull, events);
        if elapsed == 60 {
            sound(m, "entity.generic.explode", 0.5, events);
            let burst = Action::Strike {
                radius: 5.0,
                damage: 10.0,
                push: 1.5,
                lift: 0.6,
            };
            act(m, burst, events);
            act(m, Action::Finish, events);
        }
        return;
    }
    let speed = Kind::Enderman.body().4;
    let Some(target) = target else {
        if m.extra.mutant.state != State::Hunting {
            enter(m, State::Hunting, events);
        }
        return;
    };
    let distance = flat(m, target);
    face(m, target.x - m.position.x, target.z - m.position.z);
    match m.extra.mutant.state {
        State::Throwing => {
            if elapsed % 5 == 0 {
                warn(m.extra.mutant.mark, 2.0, "portal", events);
            }
            if elapsed == 24 {
                sound(m, "entity.enderman.teleport", 0.6, events);
                let from = [m.position.x, m.position.y + 4.0, m.position.z];
                let target = m.extra.mutant.mark;
                act(m, Action::Throw { from, target }, events);
            }
            if elapsed >= 34 {
                enter(m, State::Hunting, events);
            }
        }
        State::Screaming => {
            if elapsed % 5 == 0 && elapsed < 20 {
                warn(feet(m), 9.0, "portal", events);
            }
            if elapsed == 20 {
                sound(m, "entity.enderman.scream", 0.6, events);
                sound(m, "entity.warden.sonic_boom", 1.2, events);
                act(m, Action::Scream { radius: 9.0 }, events);
            }
            if elapsed >= 32 {
                enter(m, State::Hunting, events);
            }
        }
        State::Slam => {
            if elapsed == 12 {
                sound(m, "entity.enderman.hurt", 0.5, events);
                let blow = Action::Strike {
                    radius: 3.5,
                    damage: 10.0,
                    push: 1.2,
                    lift: 0.4,
                };
                act(m, blow, events);
            }
            if elapsed >= 22 {
                enter(m, State::Hunting, events);
            }
        }
        _ => {
            if m.age >= m.extra.mutant.aux_ready {
                m.extra.mutant.aux_ready = m.age + 400;
                sound(m, "entity.illusioner.mirror_move", 0.8, events);
                act(m, Action::Shadows, events);
            } else if distance < 7.0 && m.age >= m.extra.mutant.heavy_ready {
                m.extra.mutant.heavy_ready = m.age + 220;
                sound(m, "entity.enderman.stare", 0.6, events);
                enter(m, State::Screaming, events);
            } else if distance < 3.0 {
                if m.age >= tactics.leap_ready {
                    tactics.leap_ready = m.age + 30;
                    enter(m, State::Slam, events);
                }
            } else if distance > 6.0 && m.age >= m.extra.mutant.special_ready {
                m.extra.mutant.special_ready = m.age + 80;
                // Alternate between throwing and blinking closer.
                if m.random.next_float() < 0.6 {
                    m.extra.mutant.mark = [target.x, target.y, target.z];
                    sound(m, "entity.enderman.ambient", 0.5, events);
                    enter(m, State::Throwing, events);
                } else {
                    teleport_around(m, w, target, events);
                }
            } else {
                chase(m, tactics, w, target, speed, velocity, events);
            }
        }
    }
}

/// Blinks to open ground beside the target; a few tries, then stays put.
fn teleport_around(m: &mut Mob, w: &MobWorld, target: Vec3, events: &mut Vec<MobEvent>) {
    for _ in 0..6 {
        let angle = m.random.next_double() * std::f64::consts::TAU;
        let to = Vec3::new(
            target.x + angle.cos() * 4.0,
            target.y,
            target.z + angle.sin() * 4.0,
        );
        // Clear from the target to the spot at head and foot height.
        let clear = [0.3, 3.5].iter().all(|h| {
            w.line_of_sight(
                Vec3::new(target.x, target.y + h, target.z),
                Vec3::new(to.x, to.y + h, to.z),
            )
        });
        let ground = !w.line_of_sight(to, Vec3::new(to.x, to.y - 1.5, to.z));
        if clear && ground {
            sound(m, "entity.enderman.teleport", 0.7, events);
            warn(feet(m), 0.8, "portal", events);
            m.position = to;
            warn(feet(m), 0.8, "portal", events);
            return;
        }
    }
}

fn minion(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    let Some(target) = target else {
        // A tamed one trails its owner.
        if let Some(p) = w
            .player
            .as_ref()
            .filter(|_| kind_of(m) == Some(Kind::TamedMinion))
            && flat(m, p.position) > 4.0
        {
            walk(m, tactics, w, p.position, 0.22, velocity);
        }
        return;
    };
    if m.extra.mutant.state == State::Pounce {
        if pose_time(m) % 4 == 0 {
            warn(feet(m), 1.5, "smoke", events);
        }
        if pose_time(m) == 20 {
            // A small blast that leaves the ground alone, and the minion with it.
            let blow = Action::Strike {
                radius: 2.2,
                damage: 6.0,
                push: 0.8,
                lift: 0.3,
            };
            if kind_of(m) == Some(Kind::Minion) {
                act(m, blow, events);
            }
            act(m, Action::Blast { radius: 0.0 }, events);
            act(m, Action::Finish, events);
        }
    } else if m.distance_sqr(target) < 4.0 {
        sound(m, "entity.creeper.primed", 1.6, events);
        enter(m, State::Pounce, events);
    } else {
        walk(m, tactics, w, target, 0.22, velocity);
    }
}

/// Runs and leaps at `mark`, which the game points at prey; without one
/// (all zero) it trails its owner.
fn virabot(m: &mut Mob, w: &MobWorld, events: &mut Vec<MobEvent>) {
    let mut tactics = m.extra.mutant.tactics;
    let mut velocity = Vec3::new(0.0, m.velocity.y, 0.0);
    if !m.on_ground {
        velocity.x = m.velocity.x;
        velocity.z = m.velocity.z;
    }
    if m.extra.mutant.mark != [0.0; 3] {
        let goal = point(m.extra.mutant.mark);
        let distance = flat(m, goal);
        if m.on_ground && distance > 1.5 && distance < 6.0 && m.age >= tactics.leap_ready {
            tactics.leap_ready = m.age + 20;
            velocity = leap_velocity(m.position, goal);
        } else if distance > 0.8 {
            walk(m, &mut tactics, w, goal, 0.3, &mut velocity);
        }
    } else if let Some(p) = w.player.as_ref()
        && flat(m, p.position) > 3.0
    {
        walk(m, &mut tactics, w, p.position, 0.3, &mut velocity);
    }
    m.extra.mutant.tactics = tactics;
    m.velocity = velocity;
    m.travel(w, Vec3::ZERO, events);
}

fn hostile_near(m: &Mob, w: &MobWorld) -> Option<Vec3> {
    w.others
        .iter()
        .filter(|s| {
            s.alive
                && s.id != m.id
                && matches!(
                    s.species,
                    Species::Zombie | Species::Skeleton | Species::Spider | Species::Enderman
                )
                && m.distance_sqr(s.position) < 144.0
        })
        .map(|s| s.position)
        .min_by(|a, b| m.distance_sqr(*a).total_cmp(&m.distance_sqr(*b)))
}

fn shadow(
    m: &mut Mob,
    tactics: &mut Tactics,
    w: &MobWorld,
    target: Option<Vec3>,
    velocity: &mut Vec3,
    events: &mut Vec<MobEvent>,
) {
    if m.age > 200 {
        warn(feet(m), 0.8, "smoke", events);
        m.removed = true;
        return;
    }
    let Some(target) = target else {
        return;
    };
    if flat(m, target) < 2.5 && m.age >= tactics.leap_ready {
        tactics.leap_ready = m.age + 40;
        let nip = Action::Strike {
            radius: 2.5,
            damage: 2.0,
            push: 0.3,
            lift: 0.1,
        };
        act(m, nip, events);
    } else {
        let goal = flank(m.id, m.position, target);
        walk(m, tactics, w, goal, 0.18, velocity);
    }
}

/// A thrown boulder: a plain ballistic flight that ends on anything it meets.
fn boulder(m: &mut Mob, w: &MobWorld, events: &mut Vec<MobEvent>) {
    let [x, mut y, z] = m.extra.mutant.flight;
    y -= 0.05;
    m.extra.mutant.flight = [x, y, z];
    let next = Vec3::new(m.position.x + x, m.position.y + y, m.position.z + z);
    let near_player = w
        .player
        .as_ref()
        .is_some_and(|p| p.alive && !p.creative && m.distance_sqr(p.position) < 4.0);
    if near_player || !w.line_of_sight(m.position, next) || m.age > 100 {
        sound(m, "block.stone.break", 0.5, events);
        warn(feet(m), 2.0, "poof", events);
        let blow = Action::Strike {
            radius: 2.5,
            damage: 9.0,
            push: 1.0,
            lift: 0.35,
        };
        act(m, blow, events);
        m.removed = true;
    } else {
        m.position = next;
    }
}

/// The velocity of a boulder thrown from `from` to land on `target`.
pub fn throw_velocity(from: [f64; 3], target: [f64; 3]) -> [f64; 3] {
    let (dx, dz) = (target[0] - from[0], target[2] - from[2]);
    let ticks = (dx.hypot(dz) / 0.8).clamp(8.0, 40.0);
    [
        dx / ticks,
        (target[1] - from[1]) / ticks + 0.025 * ticks,
        dz / ticks,
    ]
}

/// How long a dead mutant lies where it fell: 45 seconds.
pub const CORPSE_TICKS: i32 = 900;

/// Whether `m` leaves a corpse: the seven mutants, not their lesser spawn.
pub fn leaves_corpse(m: &Mob) -> bool {
    super::brute::is_brute(m)
        || kind_of(m)
            .is_some_and(|k| k.is_boss()
                || matches!(
                    k,
                    Kind::SpiderPig
                        | Kind::TamedSpiderPig
                        | Kind::Cat
                        | Kind::Dog
                        | Kind::TamedDog
                ))
}

/// A corpse lies still: no walking, and a flyer drops to the ground.
pub fn settle_corpse(m: &mut Mob) {
    m.velocity.x = 0.0;
    m.velocity.z = 0.0;
    m.limb_speed = 0.0;
    m.fire_ticks = 0;
    if m.kind.gravity == 0.0 {
        let mut own = (*m.kind).clone();
        own.gravity = GRAVITY;
        m.kind = Arc::new(own);
    }
}

/// Before a blow lands. `false` turns it away.
pub fn accept_damage(m: &mut Mob, amount: f32, source: &Damage) -> bool {
    let Some(kind) = kind_of(m) else {
        return true;
    };
    if source.kind.bypasses_invulnerability() || matches!(source.kind, DamageKind::OutOfWorld) {
        return true;
    }
    if kind == Kind::VoidOrb
        || (m.extra.mutant.state == State::Spawning
            && matches!(kind, Kind::Cat | Kind::Dog | Kind::TamedDog))
    {
        return false;
    }
    if m.extra.mutant.state == State::Critical {
        return false;
    }
    if kind == Kind::Wither && !classic::wither_accepts(m, source) {
        return false;
    }
    if kind == Kind::Wildfire && !wildfire::accepts(m, amount, source) {
        return false;
    }
    // Lightning and blasts feed the mutant creeper; its minions are its own.
    if kind == Kind::Creeper
        && matches!(
            source.kind,
            DamageKind::Explosion | DamageKind::LightningBolt
        )
    {
        m.health = (m.health + amount.max(10.0)).min(kind.body().3);
        return false;
    }
    // Arrows skid off a skeleton's armour.
    !(kind == Kind::Skeleton && source.kind == DamageKind::Arrow && m.health > 0.0 && amount < 4.0)
}

/// After a blow lands: a lethal one leaves the creeper and the enderman
/// critical for three seconds before they die.
pub fn after_damage(m: &mut Mob, source: &Damage) {
    let Some(kind) = kind_of(m) else {
        return;
    };
    // Being hit is as good as hearing the attacker.
    if let Some(from) = source.from {
        let age = m.age;
        m.extra.mutant.tactics.hear(from, age);
        if kind == Kind::SpiderPig
            || (kind == Kind::Cat && !matches!(source.attacker, Some(super::Who::Mob(_))))
        {
            m.extra.mutant.angry_until = age + 400;
        }
    }
    if m.health > 0.0
        || !matches!(kind, Kind::Creeper | Kind::Enderman)
        || m.extra.mutant.state == State::Critical
        || source.kind.bypasses_invulnerability()
        || matches!(source.kind, DamageKind::OutOfWorld)
    {
        return;
    }
    m.health = 1.0;
    let mut events = Vec::new();
    enter(m, State::Critical, &mut events);
    m.outbox.append(&mut events);
}
