use calcite_ai::PlayerGlimpse;
use calcite_java::mth;
use calcite_pathfinding::Path;
use calcite_random::RandomSource;
use calcite_world::HeightmapKind;

use super::graph::{closest_node, closest_node_to, find_path, wrap_target};
use super::sight::{ANYWHERE, line_of_sight, nearest_player};
use super::{Arena, Me, PODIUM, Part, Phase};
use crate::game::entities::data::SILENT;
use crate::game::entities::mob::Fireball;
use crate::game::entities::mob::gaze::{dot, normalize};
use crate::game::entities::mob::living::set_health;
use crate::game::entities::tick::Effect;

const NEAR: f64 = 100.0;
const FAR: f64 = 22500.0;
const TURN_EXTRA: i32 = 6;
const TURN_CHANCE: i32 = 8;
const LANDING_SHARE: i32 = 3;
const STRAFE_SHARE: i32 = 2;
const STRAFE_SPREAD: f64 = 512.0;
const LONELY_DISTANCE: f64 = 64.0;
const SPREAD_BIAS: f64 = 2.0;
const NODE_LIFT: f32 = 20.0;
const STRAFE_HEIGHT_BASE: f32 = 0.4;
const STRAFE_HEIGHT_SCALE: f64 = 80.0;
const STRAFE_HEIGHT_LIMIT: f64 = 10.0;
const FIREBALL_REACH: f64 = 4096.0;
const FIREBALL_CHARGE: i32 = 5;
const FIREBALL_CONE: f32 = 10.0;
const ANGLE_BIAS: f32 = 0.5;
const FIREBALL_SOUND: i32 = 1017;
const FIREBALL: &str = "minecraft:dragon_fireball";
const APPROACH_RADIUS: f64 = 40.0;
const APPROACH_HEIGHT: f64 = 105.0;
const LANDED: f64 = 1.0;
const TAKEOFF_REACH: f64 = 10.0;
const CHARGE_RECOVERY: i32 = 10;

fn too_close_or_far(distance: f64) -> bool {
    distance < NEAR || distance > FAR
}

fn distance_to(me: &Me, target: Option<[f64; 3]>) -> f64 {
    target.map_or(0.0, |target| me.distance_sqr(target))
}

pub fn podium_top(arena: &Arena, kind: HeightmapKind) -> [i32; 3] {
    [
        PODIUM[0],
        arena.level.height(kind, PODIUM[0], PODIUM[2]),
        PODIUM[2],
    ]
}

pub fn center_distance_sqr(block: [i32; 3], [x, y, z]: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (
        f64::from(block[0]) + 0.5 - x,
        f64::from(block[1]) + 0.5 - y,
        f64::from(block[2]) + 0.5 - z,
    );
    dx * dx + dy * dy + dz * dz
}

fn bottom_center([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

fn crystals(arena: &Arena) -> i32 {
    arena.fight.map_or(0, |fight| fight.crystals)
}

fn next_node_target(me: &mut Me, path: &mut Option<Path>) -> Option<[f64; 3]> {
    let path = path.as_mut().filter(|path| !path.is_done())?;
    let [x, y, z] = path.next_node_pos();
    path.advance();
    let mut lifted;
    loop {
        lifted = f64::from(y as f32 + me.random.next_float() * NODE_LIFT);
        if lifted >= f64::from(y) {
            break;
        }
    }
    Some([f64::from(x), lifted, f64::from(z)])
}

fn turned_node(me: &mut Me, clockwise: &mut bool, current: usize) -> i32 {
    let mut target = current as i32;
    if me.random.next_int_bounded(TURN_CHANCE) == 0 {
        *clockwise = !*clockwise;
        target += TURN_EXTRA;
    }
    if *clockwise { target + 1 } else { target - 1 }
}

fn advanced(path: Option<Path>) -> Option<Path> {
    path.map(|mut path| {
        path.advance();
        path
    })
}

pub fn tick(me: &mut Me, arena: &Arena, effects: &mut Vec<Effect>) {
    match me.dragon.phases.current() {
        Phase::HoldingPattern => hold(me, arena, effects),
        Phase::StrafePlayer => strafe(me, arena, effects),
        Phase::LandingApproach => approach(me, arena, effects),
        Phase::Landing => land(me, arena, effects),
        Phase::Takeoff => take_off(me, arena, effects),
        Phase::ChargingPlayer => charge(me, effects),
        Phase::Dying => die(me, arena),
        Phase::Hover => {
            if me.dragon.phases.hover.is_none() {
                me.dragon.phases.hover = Some(me.position());
            }
        }
        Phase::SittingFlaming => super::sitting::flame(me, arena, effects),
        Phase::SittingScanning => super::sitting::scan(me, arena, effects),
        Phase::SittingAttacking => super::sitting::roar(me, effects),
    }
}

fn hold(me: &mut Me, arena: &Arena, effects: &mut Vec<Effect>) {
    if !too_close_or_far(distance_to(me, me.dragon.phases.holding.target)) {
        return;
    }
    if me
        .dragon
        .phases
        .holding
        .path
        .as_ref()
        .is_some_and(Path::is_done)
    {
        let egg = podium_top(arena, HeightmapKind::MotionBlockingNoLeaves);
        let crystals = crystals(arena);
        if me.random.next_int_bounded(crystals + LANDING_SHARE) == 0 {
            me.set_phase(Phase::LandingApproach, effects);
            return;
        }
        let origin = egg.map(f64::from);
        let nearest = nearest_player(me, arena, ANYWHERE, origin, |_| true);
        let spread = nearest.map_or(LONELY_DISTANCE, |player| {
            center_distance_sqr(egg, player.glimpse.position) / STRAFE_SPREAD
        });
        if let Some(player) = nearest
            && (me.random.next_int_bounded((spread + SPREAD_BIAS) as i32) == 0
                || me.random.next_int_bounded(crystals + STRAFE_SHARE) == 0)
        {
            strafe_player(me, arena, player, effects);
            return;
        }
    }
    if me
        .dragon
        .phases
        .holding
        .path
        .as_ref()
        .is_none_or(Path::is_done)
    {
        let current = closest_node(me, arena);
        let mut clockwise = me.dragon.phases.holding.clockwise;
        let turned = turned_node(me, &mut clockwise, current);
        me.dragon.phases.holding.clockwise = clockwise;
        let target = wrap_target(arena, turned, false);
        let path = find_path(me, arena, current, target, None);
        me.dragon.phases.holding.path = advanced(path);
    }
    let mut path = me.dragon.phases.holding.path.take();
    if let Some(target) = next_node_target(me, &mut path) {
        me.dragon.phases.holding.target = Some(target);
    }
    me.dragon.phases.holding.path = path;
}

pub fn strafe_player(me: &mut Me, arena: &Arena, player: PlayerGlimpse, effects: &mut Vec<Effect>) {
    me.set_phase(Phase::StrafePlayer, effects);
    me.dragon.phases.strafe.victim = Some(player);
    let current = closest_node(me, arena);
    let target = closest_node_to(me, arena, player.glimpse.position);
    let [px, py, pz] = player.glimpse.position;
    let (fx, fz) = (mth::floor(px), mth::floor(pz));
    let [x, _, z] = me.position();
    let (xd, zd) = (f64::from(fx) - x, f64::from(fz) - z);
    let lift = strafe_height(xd, zd);
    let last = [fx, mth::floor(py + lift), fz];
    let path = find_path(me, arena, current, target, Some(last));
    if let Some(mut path) = path {
        path.advance();
        let mut path = Some(path);
        if let Some(target) = next_node_target(me, &mut path) {
            me.dragon.phases.strafe.target = Some(target);
        }
        me.dragon.phases.strafe.path = path;
    } else {
        me.dragon.phases.strafe.path = None;
    }
}

fn strafe_height(xd: f64, zd: f64) -> f64 {
    let distance = (xd * xd + zd * zd).sqrt();
    (f64::from(STRAFE_HEIGHT_BASE) + distance / STRAFE_HEIGHT_SCALE - 1.0).min(STRAFE_HEIGHT_LIMIT)
}

fn refresh_victim(arena: &Arena, victim: PlayerGlimpse) -> PlayerGlimpse {
    arena
        .players
        .iter()
        .find(|player| player.glimpse.id == victim.glimpse.id)
        .copied()
        .unwrap_or(victim)
}

fn strafe(me: &mut Me, arena: &Arena, effects: &mut Vec<Effect>) {
    let Some(victim) = me
        .dragon
        .phases
        .strafe
        .victim
        .map(|victim| refresh_victim(arena, victim))
    else {
        me.set_phase(Phase::HoldingPattern, effects);
        return;
    };
    let [vx, vy, vz] = victim.glimpse.position;
    if me
        .dragon
        .phases
        .strafe
        .path
        .as_ref()
        .is_some_and(Path::is_done)
    {
        let [x, _, z] = me.position();
        let lift = strafe_height(vx - x, vz - z);
        me.dragon.phases.strafe.target = Some([vx, vy + lift, vz]);
    }
    if too_close_or_far(distance_to(me, me.dragon.phases.strafe.target)) {
        strafe_new_target(me, arena);
    }
    if me.distance_sqr(victim.glimpse.position) >= FIREBALL_REACH {
        cool_fireball(me);
        return;
    }
    if !line_of_sight(arena, me, &victim) {
        cool_fireball(me);
        return;
    }
    me.dragon.phases.strafe.charge += 1;
    let [x, _, z] = me.position();
    let aim = normalize([vx - x, 0.0, vz - z]);
    let yaw = me.y_rot() * mth::DEG_TO_RAD;
    let facing = normalize([
        f64::from(mth::sin(f64::from(yaw))),
        0.0,
        f64::from(-mth::cos(f64::from(yaw))),
    ]);
    let cosine = dot(facing, aim) as f32;
    let angle = mth::rad_to_deg(calcite_math::acos(f64::from(cosine))) as f32 + ANGLE_BIAS;
    if me.dragon.phases.strafe.charge < FIREBALL_CHARGE || !(0.0..FIREBALL_CONE).contains(&angle) {
        return;
    }
    let view = crate::game::play::body::view_vector(me.body.rotation[1], me.body.head);
    let [hx, hy, hz] = me.part(Part::Head);
    let [_, head_height] = Part::Head.size();
    let start = [
        hx - view[0],
        hy + f64::from(head_height) * 0.5 + 0.5,
        hz - view[2],
    ];
    let direction = [
        vx - start[0],
        vy + f64::from(victim.glimpse.size[1]) * 0.5 - start[1],
        vz - start[2],
    ];
    if !me.data.boolean(SILENT) {
        effects.push(Effect::LevelEvent(
            FIREBALL_SOUND,
            me.body.block_position(),
            0,
        ));
    }
    if let Some(fireball) = Fireball::new(FIREBALL, start, normalize(direction), [0.0, 0.0]) {
        effects.push(Effect::Fireball(Box::new(fireball)));
    }
    me.dragon.phases.strafe.charge = 0;
    if let Some(path) = me.dragon.phases.strafe.path.as_mut() {
        while !path.is_done() {
            path.advance();
        }
    }
    me.set_phase(Phase::HoldingPattern, effects);
}

fn cool_fireball(me: &mut Me) {
    if me.dragon.phases.strafe.charge > 0 {
        me.dragon.phases.strafe.charge -= 1;
    }
}

fn strafe_new_target(me: &mut Me, arena: &Arena) {
    if me
        .dragon
        .phases
        .strafe
        .path
        .as_ref()
        .is_none_or(Path::is_done)
    {
        let current = closest_node(me, arena);
        let mut clockwise = me.dragon.phases.strafe.clockwise;
        let turned = turned_node(me, &mut clockwise, current);
        me.dragon.phases.strafe.clockwise = clockwise;
        let target = wrap_target(arena, turned, true);
        let path = find_path(me, arena, current, target, None);
        me.dragon.phases.strafe.path = advanced(path);
    }
    let mut path = me.dragon.phases.strafe.path.take();
    if let Some(target) = next_node_target(me, &mut path) {
        me.dragon.phases.strafe.target = Some(target);
    }
    me.dragon.phases.strafe.path = path;
}

fn approach(me: &mut Me, arena: &Arena, effects: &mut Vec<Effect>) {
    if !too_close_or_far(distance_to(me, me.dragon.phases.approach.target)) {
        return;
    }
    if me
        .dragon
        .phases
        .approach
        .path
        .as_ref()
        .is_none_or(Path::is_done)
    {
        let current = closest_node(me, arena);
        let egg = podium_top(arena, HeightmapKind::MotionBlockingNoLeaves);
        let nearest = nearest_player(me, arena, ANYWHERE, egg.map(f64::from), |_| true);
        let target = match nearest {
            Some(player) => {
                let [px, _, pz] = player.glimpse.position;
                let aim = normalize([px, 0.0, pz]);
                closest_node_to(
                    me,
                    arena,
                    [
                        -aim[0] * APPROACH_RADIUS,
                        APPROACH_HEIGHT,
                        -aim[2] * APPROACH_RADIUS,
                    ],
                )
            }
            None => closest_node_to(me, arena, [APPROACH_RADIUS, f64::from(egg[1]), 0.0]),
        };
        let path = find_path(me, arena, current, target, Some(egg));
        me.dragon.phases.approach.path = advanced(path);
    }
    let mut path = me.dragon.phases.approach.path.take();
    if let Some(target) = next_node_target(me, &mut path) {
        me.dragon.phases.approach.target = Some(target);
    }
    let landed = path.as_ref().is_some_and(Path::is_done);
    me.dragon.phases.approach.path = path;
    if landed {
        me.set_phase(Phase::Landing, effects);
    }
}

fn land(me: &mut Me, arena: &Arena, effects: &mut Vec<Effect>) {
    let target = *me.dragon.phases.landing.get_or_insert_with(|| {
        bottom_center(podium_top(arena, HeightmapKind::MotionBlockingNoLeaves))
    });
    if me.distance_sqr(target) < LANDED {
        me.dragon.phases.flaming.count = 0;
        me.set_phase(Phase::SittingScanning, effects);
    }
}

fn take_off(me: &mut Me, arena: &Arena, effects: &mut Vec<Effect>) {
    if !me.dragon.phases.takeoff.first_tick && me.dragon.phases.takeoff.path.is_some() {
        let egg = podium_top(arena, HeightmapKind::MotionBlockingNoLeaves);
        if center_distance_sqr(egg, me.position()) >= TAKEOFF_REACH * TAKEOFF_REACH {
            me.set_phase(Phase::HoldingPattern, effects);
        }
        return;
    }
    me.dragon.phases.takeoff.first_tick = false;
    let current = closest_node(me, arena);
    let look = super::flight::head_look(me, arena);
    let target = closest_node_to(
        me,
        arena,
        [
            -look[0] * APPROACH_RADIUS,
            APPROACH_HEIGHT,
            -look[2] * APPROACH_RADIUS,
        ],
    );
    let target = wrap_target(arena, target as i32, true);
    let mut path = find_path(me, arena, current, target, None);
    if let Some(found) = path.as_mut() {
        found.advance();
        if let Some(target) = next_node_target(me, &mut path) {
            me.dragon.phases.takeoff.target = Some(target);
        }
    }
    me.dragon.phases.takeoff.path = path;
}

fn charge(me: &mut Me, effects: &mut Vec<Effect>) {
    let Some(target) = me.dragon.phases.charge.target else {
        me.set_phase(Phase::HoldingPattern, effects);
        return;
    };
    let since = me.dragon.phases.charge.since_charge;
    if since > 0 {
        me.dragon.phases.charge.since_charge += 1;
        if since >= CHARGE_RECOVERY {
            me.set_phase(Phase::HoldingPattern, effects);
            return;
        }
    }
    if too_close_or_far(me.distance_sqr(target)) {
        me.dragon.phases.charge.since_charge += 1;
    }
}

fn die(me: &mut Me, arena: &Arena) {
    me.dragon.phases.dying.time += 1;
    let target = *me
        .dragon
        .phases
        .dying
        .target
        .get_or_insert_with(|| bottom_center(podium_top(arena, HeightmapKind::MotionBlocking)));
    let health = if too_close_or_far(me.distance_sqr(target)) {
        0.0
    } else {
        1.0
    };
    set_health(me.data, me.living, health);
}
