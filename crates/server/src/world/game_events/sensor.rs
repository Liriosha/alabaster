use calcite_data::{BlockState, Direction, GameEvent, note_pitch};
use calcite_random::RandomSource;

use super::super::Level;
use super::super::block_entities::{BlockEntity, Data, SculkSensor};
use super::super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS, UPDATE_KNOWN_SHAPE};
use super::super::interaction::{
    Destination, Effect, VibrationParticle, block_center, is_true, value, with,
};
use super::super::tags::{block_tag, game_event_tag};
use super::listeners::ListenerKind;
use super::vibration::{VibrationInfo, Vibrations};
use super::{BLOCK_DESTROY, BLOCK_PLACE};
use super::{Context, Source, containing};

const VIBRATIONS: &str = "minecraft:vibrations";
const STEP: &str = "minecraft:step";
const SHRIEKER_CAN_LISTEN: &str = "minecraft:shrieker_can_listen";
const IGNORE_SNEAKING: &str = "minecraft:ignore_vibrations_sneaking";
const OCCLUDES: &str = "minecraft:occludes_vibration_signals";
const RESONATORS: &str = "minecraft:vibration_resonators";
const TENDRILS_CLICKING: &str = "minecraft:sculk_sensor_tendrils_clicking";
const CLICKING: &str = "minecraft:block.sculk_sensor.clicking";
const CLICKING_STOP: &str = "minecraft:block.sculk_sensor.clicking_stop";
const RESONATE: &str = "minecraft:block.amethyst_block.resonate";
const PHASE: &str = "sculk_sensor_phase";
const POWER: &str = "power";
const FACING: &str = "facing";
const WATERLOGGED: &str = "waterlogged";
const INACTIVE: &str = "inactive";
const ACTIVE: &str = "active";
const COOLDOWN: &str = "cooldown";
const SENSOR_ACTIVE_TICKS: i32 = 30;
const CALIBRATED_ACTIVE_TICKS: i32 = 10;
const COOLDOWN_TICKS: i32 = 10;
const MAX_POWER: f64 = 15.0;
const NUDGE: f32 = 1.0E-5;
const RESONANCE_NOTES: [usize; 16] = [0, 0, 2, 4, 6, 7, 9, 10, 12, 14, 15, 18, 19, 21, 22, 24];
const PITCH_BASE: f32 = 0.8;
const PITCH_SPREAD: f32 = 0.2;

fn sound(name: &str) -> u32 {
    calcite_data::registry("minecraft:sound_event")
        .and_then(|sounds| sounds.id_of(name))
        .unwrap_or_else(|| panic!("{name} is a vanilla sound")) as u32
}

pub fn can_activate(state: BlockState) -> bool {
    value(state, PHASE) == Some(INACTIVE)
}

fn redstone_strength(distance: f32, radius: i32) -> i32 {
    let scale = MAX_POWER / f64::from(radius);
    1.max(15 - (scale * f64::from(distance)).floor() as i32)
}

fn listenable(kind: ListenerKind) -> &'static str {
    if kind == ListenerKind::Shrieker {
        SHRIEKER_CAN_LISTEN
    } else {
        VIBRATIONS
    }
}

fn valid_vibration(kind: ListenerKind, event: GameEvent, context: &Context) -> bool {
    valid_vibration_for(listenable(kind), event, context)
}

pub fn valid_vibration_for(listenable: &'static str, event: GameEvent, context: &Context) -> bool {
    if !game_event_tag(listenable).contains_game_event(event) {
        return false;
    }
    if let Some(source) = &context.source {
        let sneaking =
            source.stepping_carefully && game_event_tag(IGNORE_SNEAKING).contains_game_event(event);
        if source.spectator || sneaking || source.dampens_vibrations {
            return false;
        }
    }
    !context.dampened()
}

fn avoided_by(kind: ListenerKind, event: GameEvent, context: &Context) -> Option<u128> {
    avoided_vibration(listenable(kind), event, context).filter(|_| kind != ListenerKind::Shrieker)
}

pub fn avoided_vibration(
    listenable: &'static str,
    event: GameEvent,
    context: &Context,
) -> Option<u128> {
    let source = context.source?;
    let sneaking =
        source.stepping_carefully && game_event_tag(IGNORE_SNEAKING).contains_game_event(event);
    let heard = game_event_tag(listenable).contains_game_event(event);
    let player = source.player.filter(|&player| player == source.uuid)?;
    (heard && !source.spectator && sneaking).then_some(player)
}

fn distance_between(from: [f64; 3], to: [f64; 3]) -> f64 {
    (0..3)
        .map(|axis| (from[axis] - to[axis]).powi(2))
        .sum::<f64>()
        .sqrt()
}

impl Level {
    pub(super) fn hear_vibration(
        &mut self,
        pos: Pos,
        kind: ListenerKind,
        event: GameEvent,
        position: [f64; 3],
        context: Context,
    ) {
        if self
            .vibrations(pos)
            .is_none_or(|vibrations| vibrations.current.is_some())
        {
            return;
        }
        if let Some(player) = avoided_by(kind, event, &context) {
            self.queue_effect(Effect::AvoidVibration(player));
        }
        if !valid_vibration(kind, event, &context) {
            return;
        }
        let destination = block_center(pos);
        let receives = match kind {
            ListenerKind::Shrieker => self.shrieker_can_receive(pos, &context),
            _ => self.sensor_can_receive(pos, kind, containing(position), event),
        };
        if !receives || self.vibration_occluded(position, destination) {
            return;
        }
        let distance = distance_between(position, destination) as f32;
        let tick = self.game_time();
        if let Some(vibrations) = self.vibrations_mut(pos) {
            vibrations.add_candidate(
                VibrationInfo {
                    event,
                    distance,
                    pos: position,
                    source: context.source,
                },
                tick,
            );
        }
    }

    pub fn step_on_sensor(&mut self, pos: Pos, position: [f64; 3], source: Source) {
        let kind = match self.block_entity(pos) {
            Some(entity) if matches!(entity.data, Data::SculkSensor(_)) => {
                ListenerKind::of(entity.kind)
            }
            _ => None,
        };
        let Some(kind) = kind else {
            return;
        };
        let event = GameEvent::named(STEP);
        if !can_activate(self.block(pos)) || !self.sensor_can_receive(pos, kind, pos, event) {
            return;
        }
        let distance = distance_between(position, block_center(pos)) as f32;
        let tick = self.game_time();
        if let Some(vibrations) = self.vibrations_mut(pos) {
            vibrations.add_candidate(
                VibrationInfo {
                    event,
                    distance,
                    pos: position,
                    source: Some(source),
                },
                tick,
            );
        }
    }

    fn sensor_can_receive(
        &self,
        pos: Pos,
        kind: ListenerKind,
        origin: Pos,
        event: GameEvent,
    ) -> bool {
        let state = self.block(pos);
        if kind == ListenerKind::CalibratedSensor {
            let calibration = self.calibrated_back_signal(pos, state);
            if calibration != 0 && event.vibration_frequency() != calibration {
                return false;
            }
        }
        if origin == pos
            && (event == GameEvent::named(BLOCK_DESTROY) || event == GameEvent::named(BLOCK_PLACE))
        {
            return false;
        }
        event.vibration_frequency() != 0 && can_activate(state)
    }

    fn calibrated_back_signal(&self, pos: Pos, state: BlockState) -> i32 {
        let Some(back) = value(state, FACING)
            .and_then(Direction::from_name)
            .map(Direction::opposite)
        else {
            return 0;
        };
        self.signal(back.relative(pos), back)
    }

    pub fn vibration_occluded(&self, origin: [f64; 3], destination: [f64; 3]) -> bool {
        let center = |position: [f64; 3]| position.map(|axis| axis.floor() + 0.5);
        let (from, to) = (center(origin), center(destination));
        let occludes = block_tag(OCCLUDES);
        Direction::ALL.into_iter().all(|direction| {
            let step = direction.offset();
            let nudged =
                [0, 1, 2].map(|axis| from[axis] + f64::from(step[axis]) * f64::from(NUDGE));
            calcite_physics::traverse_blocks(nudged, to, |at| {
                occludes.contains(self.block(at)).then_some(())
            })
            .is_some()
        })
    }

    pub(in crate::world) fn tick_vibrations(&mut self, pos: Pos) {
        let time = self.game_time();
        let Some(vibrations) = self.vibrations_mut(pos) else {
            return;
        };
        if vibrations.current.is_none()
            && let Some(chosen) = vibrations.chosen(time)
        {
            let ticks = chosen.distance.floor() as i32;
            vibrations.current = Some(chosen);
            vibrations.travel_ticks = ticks;
            vibrations.candidate = None;
            self.queue_effect(Effect::Vibration(VibrationParticle {
                position: chosen.pos,
                destination: Destination::Block(pos),
                ticks,
                reload: false,
            }));
            self.block_entity_changed(pos);
        }
        self.advance_vibration(pos);
    }

    fn advance_vibration(&mut self, pos: Pos) {
        let Some(vibrations) = self.vibrations_mut(pos) else {
            return;
        };
        let Some(current) = vibrations.current else {
            return;
        };
        let travel = vibrations.travel_ticks;
        let reload = std::mem::take(&mut vibrations.reload_particle);
        vibrations.travel_ticks = (travel - 1).max(0);
        let arrived = vibrations.travel_ticks <= 0;
        if reload {
            self.reload_vibration_particle(pos, current, travel);
        }
        let changed = if arrived {
            self.receive_vibration(pos, current)
        } else {
            travel > 0
        };
        if changed {
            self.block_entity_changed(pos);
        }
    }

    fn reload_vibration_particle(&mut self, pos: Pos, current: VibrationInfo, travel: i32) {
        let destination = block_center(pos);
        let initial = current.distance.floor() as i32;
        let alpha = 1.0 - f64::from(travel) / f64::from(initial);
        let position = [0, 1, 2]
            .map(|axis| current.pos[axis] + alpha * (destination[axis] - current.pos[axis]));
        self.queue_effect(Effect::Vibration(VibrationParticle {
            position,
            destination: Destination::Block(pos),
            ticks: travel,
            reload: true,
        }));
    }

    fn receive_vibration(&mut self, pos: Pos, current: VibrationInfo) -> bool {
        let (chunk_x, chunk_z) = (pos[0] >> 4, pos[2] >> 4);
        let ticking = (chunk_x - 1..=chunk_x + 1).all(|x| {
            (chunk_z - 1..=chunk_z + 1)
                .all(|z| self.chunk_map.is_ticking((x, z)) && self.has_chunk_now(x, z))
        });
        if !ticking {
            return false;
        }
        let origin = current.origin();
        let distance = (0..3)
            .map(|axis| f64::from(origin[axis] - pos[axis]).powi(2))
            .sum::<f64>()
            .sqrt() as f32;
        match self.block_entity(pos).map(|entity| &entity.data) {
            Some(Data::SculkShrieker(_)) => self.shrieker_received(pos, current.source),
            _ => self.sensor_received(pos, current.event, current.source, distance),
        }
        if let Some(vibrations) = self.vibrations_mut(pos) {
            vibrations.current = None;
        }
        true
    }

    fn sensor_received(
        &mut self,
        pos: Pos,
        event: GameEvent,
        source: Option<Source>,
        distance: f32,
    ) {
        let state = self.block(pos);
        if !can_activate(state) {
            return;
        }
        let frequency = event.vibration_frequency();
        let calibrated = state.block().property(FACING).is_some();
        let kind = if calibrated {
            ListenerKind::CalibratedSensor
        } else {
            ListenerKind::Sensor
        };
        if let Some(sensor) = self.sensor_mut(pos) {
            sensor.last_frequency = frequency;
        }
        let power = redstone_strength(distance, kind.radius());
        let active_ticks = if calibrated {
            CALIBRATED_ACTIVE_TICKS
        } else {
            SENSOR_ACTIVE_TICKS
        };
        self.activate_sensor(source, pos, state, [power, frequency, active_ticks]);
    }

    fn activate_sensor(
        &mut self,
        source: Option<Source>,
        pos: Pos,
        state: BlockState,
        [power, frequency, active_ticks]: [i32; 3],
    ) {
        let active = with(with(state, PHASE, ACTIVE), POWER, &power.to_string());
        self.set_block(pos, active, UPDATE_ALL);
        self.schedule_tick(pos, state.block(), active_ticks);
        self.update_sensor_neighbours(pos, state);
        self.resonate(source, pos, frequency);
        self.block_game_event(TENDRILS_CLICKING, pos, Context::of(source, None));
        if !is_true(state, WATERLOGGED) {
            let pitch = self.random.next_float() * PITCH_SPREAD + PITCH_BASE;
            self.play_sound_at(sound(CLICKING), block_center(pos), 1.0, pitch, false);
        }
    }

    fn resonate(&mut self, source: Option<Source>, pos: Pos, frequency: i32) {
        let Some(event) = GameEvent::resonance(frequency) else {
            return;
        };
        let pitch = RESONANCE_NOTES
            .get(frequency as usize)
            .and_then(|&note| note_pitch(note))
            .unwrap_or(1.0);
        for direction in Direction::ALL {
            let relative = direction.relative(pos);
            let state = self.block(relative);
            if block_tag(RESONATORS).contains(state) {
                self.game_event(
                    event,
                    block_center(relative),
                    Context::of(source, Some(state)),
                );
                self.play_sound(sound(RESONATE), relative, 1.0, pitch);
            }
        }
    }

    fn update_sensor_neighbours(&mut self, [x, y, z]: Pos, state: BlockState) {
        self.update_neighbors_at([x, y, z], state.block());
        self.update_neighbors_at([x, y - 1, z], state.block());
    }

    pub(in crate::world) fn sculk_sensor_tick(&mut self, state: BlockState, pos: Pos) {
        match value(state, PHASE) {
            Some(ACTIVE) => self.deactivate_sensor(pos, state),
            Some(COOLDOWN) => {
                self.set_block(pos, with(state, PHASE, INACTIVE), UPDATE_ALL);
                if !is_true(state, WATERLOGGED) {
                    let pitch = self.random.next_float() * PITCH_SPREAD + PITCH_BASE;
                    self.play_sound(sound(CLICKING_STOP), pos, 1.0, pitch);
                }
            }
            _ => {}
        }
    }

    fn deactivate_sensor(&mut self, pos: Pos, state: BlockState) {
        self.set_block(
            pos,
            with(with(state, PHASE, COOLDOWN), POWER, "0"),
            UPDATE_ALL,
        );
        self.schedule_tick(pos, state.block(), COOLDOWN_TICKS);
        self.update_sensor_neighbours(pos, state);
    }

    pub(in crate::world) fn sculk_sensor_placed(
        &mut self,
        state: BlockState,
        pos: Pos,
        old: BlockState,
    ) {
        if state.block() != old.block()
            && value(state, POWER) != Some("0")
            && !self.has_scheduled_tick(pos, state.block())
        {
            self.set_block(
                pos,
                with(state, POWER, "0"),
                UPDATE_CLIENTS | UPDATE_KNOWN_SHAPE,
            );
        }
    }

    pub(in crate::world) fn sculk_sensor_removed(&mut self, state: BlockState, pos: Pos) {
        if value(state, PHASE) == Some(ACTIVE) {
            self.update_sensor_neighbours(pos, state);
        }
    }

    pub(in crate::world) fn sculk_sensor_output(&self, state: BlockState, pos: Pos) -> i32 {
        match self.sensor(pos) {
            Some(sensor) if value(state, PHASE) == Some(ACTIVE) => sensor.last_frequency,
            _ => 0,
        }
    }

    pub(in crate::world) fn note_stale_vibration(&mut self, entity: &BlockEntity) {
        let vibrations = match &entity.data {
            Data::SculkSensor(sensor) => &sensor.vibrations,
            Data::SculkShrieker(shrieker) => &shrieker.vibrations,
            _ => return,
        };
        if !vibrations.stale_sources().is_empty() {
            self.stale_vibrations.push(entity.pos);
        }
    }

    pub fn take_stale_vibrations(&mut self) -> Vec<(Pos, Vec<u128>)> {
        let positions = std::mem::take(&mut self.stale_vibrations);
        positions
            .into_iter()
            .filter_map(|pos| Some((pos, self.vibrations(pos)?.stale_sources())))
            .filter(|(_, uuids)| !uuids.is_empty())
            .collect()
    }

    pub fn refresh_vibration_sources(&mut self, pos: Pos, fresh: &[Source]) {
        let Some(vibrations) = self.vibrations_mut(pos) else {
            return;
        };
        vibrations.refresh_sources(fresh);
        if !vibrations.stale_sources().is_empty() {
            self.stale_vibrations.push(pos);
        }
    }

    pub fn keep_reloading_vibration(&mut self, pos: Pos) {
        if let Some(vibrations) = self.vibrations_mut(pos) {
            vibrations.reload_particle = true;
        }
    }

    fn vibrations(&self, pos: Pos) -> Option<&Vibrations> {
        match self.block_entity(pos).map(|entity| &entity.data) {
            Some(Data::SculkSensor(sensor)) => Some(&sensor.vibrations),
            Some(Data::SculkShrieker(shrieker)) => Some(&shrieker.vibrations),
            _ => None,
        }
    }

    fn vibrations_mut(&mut self, pos: Pos) -> Option<&mut Vibrations> {
        match self.block_entity_mut(pos).map(|entity| &mut entity.data) {
            Some(Data::SculkSensor(sensor)) => Some(&mut sensor.vibrations),
            Some(Data::SculkShrieker(shrieker)) => Some(&mut shrieker.vibrations),
            _ => None,
        }
    }

    fn sensor(&self, pos: Pos) -> Option<&SculkSensor> {
        match self.block_entity(pos).map(|entity| &entity.data) {
            Some(Data::SculkSensor(sensor)) => Some(sensor),
            _ => None,
        }
    }

    fn sensor_mut(&mut self, pos: Pos) -> Option<&mut SculkSensor> {
        match self.block_entity_mut(pos).map(|entity| &mut entity.data) {
            Some(Data::SculkSensor(sensor)) => Some(sensor),
            _ => None,
        }
    }
}
