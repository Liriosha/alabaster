use calcite_java::mth::{floor, rad_to_deg, wrap_degrees};
use calcite_random::{LegacyRandom, RandomSource};

use crate::combat::CombatView;
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::{MotionView, PlayerGlimpse};
use crate::selector::{Goal, reduced_tick_delay};
use crate::targeting::{Targeting, origin};

const LOW_AIR: i32 = 140;
const AIR_SEARCH_HEIGHT: i32 = 8;
const AIR_STEPS: [[i32; 2]; 5] = [[0, 0], [0, -1], [1, 0], [0, 1], [-1, 0]];
const AIR_SWIM_SPEED: f32 = 0.02;
const LIQUID_SEARCH: f64 = 2.0;
const JUMP_STEPS: [i32; 6] = [0, 1, 4, 5, 6, 7];
const JUMP_PUSH: f64 = 0.6;
const JUMP_LIFT: f64 = 0.7;
const LEVEL_FLIGHT: f64 = 0.03f32 as f64;
const LEVEL_PITCH: f32 = 10.0;
const PITCH_EASE: f32 = 0.2;
const MOVING: f64 = 1.0e-5f32 as f64;
const SWIM_RANGE: f64 = 10.0;
const SWIM_LEAVE_DISTANCE_SQR: f64 = 256.0;
const SWIM_CLOSE_DISTANCE_SQR: f64 = 6.25;
const SWIM_LOOK_EXTRA: i32 = 20;
const GRACE_CHANCE: i32 = 6;

pub trait DolphinView: CombatView + MotionView {
    fn air_supply(&self) -> i32;

    fn gives_air(&self, block: [i32; 3]) -> bool;

    fn liquid_to_find(&self, block: [i32; 3]) -> bool;

    fn blocks_jump(&self, block: [i32; 3]) -> bool;

    fn is_air(&self, block: [i32; 3]) -> bool;

    fn jump_sound(&mut self);

    fn swimming(&self, player: i32) -> bool;

    fn give_dolphins_grace(&mut self, player: i32);

    fn level_random(&mut self) -> &mut LegacyRandom;
}

pub fn motion_step(y_rot: f32) -> [i32; 2] {
    match floor(f64::from(y_rot) / 90.0 + 0.5) & 3 {
        0 => [0, 1],
        1 => [-1, 0],
        2 => [0, -1],
        _ => [1, 0],
    }
}

#[derive(Default)]
pub struct BreathAirGoal;

impl BreathAirGoal {
    fn find_air_position<C: DolphinView>(mob: &mut C) {
        let [x, y, z] = mob.body().block_position();
        let mut column = AIR_STEPS
            .iter()
            .flat_map(|&[dx, dz]| (0..=AIR_SEARCH_HEIGHT).map(move |dy| [x + dx, y + dy, z + dz]));
        let destination = column
            .find(|&block| mob.gives_air(block))
            .unwrap_or_else(|| {
                let [x, y, z] = mob.body().position();
                [x, y + f64::from(AIR_SEARCH_HEIGHT), z].map(floor)
            });
        let [x, y, z] = destination;
        mob.move_to([f64::from(x), f64::from(y + 1), f64::from(z)], 1.0);
    }
}

impl<C: DolphinView> Goal<C> for BreathAirGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.air_supply() < LOW_AIR
    }

    fn is_interruptable(&self) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        mob.stop_navigation();
        BreathAirGoal::find_air_position(mob);
    }

    fn tick(&mut self, mob: &mut C) {
        BreathAirGoal::find_air_position(mob);
        mob.move_relative(AIR_SWIM_SPEED);
        mob.move_self();
    }
}

#[derive(Default)]
pub struct TryFindLiquidGoal;

impl<C: DolphinView> Goal<C> for TryFindLiquidGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.body().on_ground() && !mob.liquid_to_find(mob.body().block_position())
    }

    fn start(&mut self, mob: &mut C) {
        let [x, y, z] = mob.body().position();
        let [min_x, min_y, min_z] = [x, y, z].map(|axis| floor(axis - LIQUID_SEARCH));
        let [max_x, max_z] = [x, z].map(|axis| floor(axis + LIQUID_SEARCH));
        let max_y = mob.body().block_position()[1];
        let found = (min_z..=max_z)
            .flat_map(|z| {
                (min_y..=max_y).flat_map(move |y| (min_x..=max_x).map(move |x| [x, y, z]))
            })
            .find(|&block| mob.liquid_to_find(block));
        if let Some(block) = found {
            mob.controls()
                .movement
                .set_wanted_position(block.map(f64::from), 1.0);
        }
    }
}

pub struct DolphinJumpGoal {
    interval: i32,
    breached: bool,
}

impl DolphinJumpGoal {
    pub fn new(interval: i32) -> DolphinJumpGoal {
        DolphinJumpGoal {
            interval: reduced_tick_delay(interval),
            breached: false,
        }
    }

    fn water_is_clear<C: DolphinView>(
        mob: &C,
        [x, y, z]: [i32; 3],
        [step_x, step_z]: [i32; 2],
        step: i32,
    ) -> bool {
        let next = [x + step_x * step, y, z + step_z * step];
        mob.is_water(next) && !mob.blocks_jump(next)
    }

    fn surface_is_clear<C: DolphinView>(
        mob: &C,
        [x, y, z]: [i32; 3],
        [step_x, step_z]: [i32; 2],
        step: i32,
    ) -> bool {
        let [x, z] = [x + step_x * step, z + step_z * step];
        mob.is_air([x, y + 1, z]) && mob.is_air([x, y + 2, z])
    }

    fn pitch(mob: &impl Controlled) -> Option<f32> {
        let [x, y, z] = mob.delta_movement();
        if y * y < LEVEL_FLIGHT && mob.x_rot() != 0.0 {
            return Some(mob.x_rot() + PITCH_EASE * wrap_degrees(0.0 - mob.x_rot()));
        }
        let horizontal = (x * x + z * z).sqrt();
        let moving = (x * x + y * y + z * z).sqrt() > MOVING;
        moving.then(|| rad_to_deg(calcite_math::atan2(-y, horizontal)) as f32)
    }
}

impl<C: DolphinView> Goal<C> for DolphinJumpGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Jump])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.random().next_int_bounded(self.interval) != 0 {
            return false;
        }
        let step = motion_step(mob.body().y_rot());
        let block = mob.body().block_position();
        JUMP_STEPS.iter().all(|&i| {
            DolphinJumpGoal::water_is_clear(mob, block, step, i)
                && DolphinJumpGoal::surface_is_clear(mob, block, step, i)
        })
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        let body = mob.body();
        let y = body.delta_movement()[1];
        let x_rot = body.x_rot();
        (y * y >= LEVEL_FLIGHT || x_rot == 0.0 || x_rot.abs() >= LEVEL_PITCH || !body.in_water())
            && !body.on_ground()
    }

    fn is_interruptable(&self) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        let [step_x, step_z] = motion_step(mob.body().y_rot());
        let (body, _) = mob.parts();
        body.push([
            f64::from(step_x) * JUMP_PUSH,
            JUMP_LIFT,
            f64::from(step_z) * JUMP_PUSH,
        ]);
        mob.stop_navigation();
    }

    fn stop(&mut self, mob: &mut C) {
        let (body, _) = mob.parts();
        body.set_x_rot(0.0);
    }

    fn tick(&mut self, mob: &mut C) {
        let already_breached = self.breached;
        if !already_breached {
            self.breached = mob.is_water(mob.body().block_position());
        }
        if self.breached && !already_breached {
            mob.jump_sound();
        }
        if let Some(pitch) = DolphinJumpGoal::pitch(mob.body()) {
            let (body, _) = mob.parts();
            body.set_x_rot(pitch);
        }
    }
}

pub struct DolphinSwimWithPlayerGoal {
    speed_modifier: f64,
    player: Option<i32>,
}

impl DolphinSwimWithPlayerGoal {
    pub fn new(speed_modifier: f64) -> DolphinSwimWithPlayerGoal {
        DolphinSwimWithPlayerGoal {
            speed_modifier,
            player: None,
        }
    }

    fn player<C: DolphinView>(&self, mob: &C) -> Option<PlayerGlimpse> {
        let id = self.player?;
        mob.players()
            .iter()
            .find(|player| player.glimpse.id == id)
            .copied()
    }
}

impl<C: DolphinView> Goal<C> for DolphinSwimWithPlayerGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let conditions = Targeting::non_combat()
            .range(SWIM_RANGE)
            .ignore_line_of_sight();
        let at = origin(mob);
        self.player = conditions
            .nearest_player(mob, at, |_| true)
            .map(|player| player.glimpse.id);
        self.player
            .is_some_and(|id| mob.swimming(id) && mob.target() != Some(id))
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.player(mob).is_some_and(|player| {
            mob.swimming(player.glimpse.id)
                && mob.distance_to_sqr(player.glimpse.position) < SWIM_LEAVE_DISTANCE_SQR
        })
    }

    fn start(&mut self, mob: &mut C) {
        if let Some(id) = self.player {
            mob.give_dolphins_grace(id);
        }
    }

    fn stop(&mut self, mob: &mut C) {
        self.player = None;
        mob.stop_navigation();
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(player) = self.player(mob) else {
            return;
        };
        let glimpse = player.glimpse;
        let y_max = (mob.body().max_head_y_rot() + SWIM_LOOK_EXTRA) as f32;
        let x_max = mob.body().max_head_x_rot() as f32;
        mob.controls().look.set_look_at_with(
            [glimpse.position[0], glimpse.eye_y, glimpse.position[2]],
            y_max,
            x_max,
        );
        if mob.distance_to_sqr(glimpse.position) < SWIM_CLOSE_DISTANCE_SQR {
            mob.stop_navigation();
        } else {
            mob.move_to_entity(glimpse.id, self.speed_modifier);
        }
        if mob.swimming(glimpse.id) && mob.level_random().next_int_bounded(GRACE_CHANCE) == 0 {
            mob.give_dolphins_grace(glimpse.id);
        }
    }
}
