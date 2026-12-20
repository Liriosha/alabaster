use crate::flags::{Flag, Flags};

pub trait Goal<C: ?Sized> {
    fn flags(&self) -> Flags;

    fn trace_name(&self) -> &'static str {
        let name = std::any::type_name::<Self>();
        let name = name.split('<').next().unwrap_or(name);
        name.rsplit("::").next().unwrap_or(name)
    }

    fn can_use(&mut self, mob: &mut C) -> bool;

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.can_use(mob)
    }

    fn is_interruptable(&self) -> bool {
        true
    }

    fn start(&mut self, _mob: &mut C) {}

    fn stop(&mut self, _mob: &mut C) {}

    fn requires_update_every_tick(&self) -> bool {
        false
    }

    fn tick(&mut self, _mob: &mut C) {}

    fn panics(&self) -> bool {
        false
    }

    fn breaks_doors(&self) -> bool {
        false
    }

    fn springs_trap(&self) -> bool {
        false
    }

    fn weapon_goal(&self) -> bool {
        false
    }

    fn shy(&self) -> bool {
        false
    }

    fn halts_hopping_on_stop(&self) -> bool {
        false
    }

    fn held_entity(&self) -> Option<i32> {
        None
    }

    fn debug_name(&self) -> &'static str {
        short_type_name(std::any::type_name::<Self>())
    }
}

pub(crate) fn short_type_name(full: &'static str) -> &'static str {
    let plain = full.split('<').next().unwrap_or(full);
    plain.rsplit("::").next().unwrap_or(plain)
}

pub fn reduced_tick_delay(ticks: i32) -> i32 {
    ticks.div_euclid(2) + i32::from(ticks.rem_euclid(2) != 0)
}

pub fn adjusted_tick_delay(every_tick: bool, ticks: i32) -> i32 {
    if every_tick {
        ticks
    } else {
        reduced_tick_delay(ticks)
    }
}

struct Wrapped<G: ?Sized> {
    priority: i32,
    running: bool,
    goal: Box<G>,
}

#[repr(C)]
pub struct GoalSelector<G: ?Sized> {
    goals: Vec<Wrapped<G>>,
    retired: Vec<Box<G>>,
    disabled: Flags,
    locked: [Option<usize>; 4],
}

impl<G: ?Sized> Default for GoalSelector<G> {
    fn default() -> GoalSelector<G> {
        GoalSelector {
            goals: Vec::new(),
            locked: [None; 4],
            disabled: Flags::NONE,
            retired: Vec::new(),
        }
    }
}

impl<G: ?Sized> GoalSelector<G> {
    pub fn add_goal(&mut self, priority: i32, goal: Box<G>) {
        self.goals.push(Wrapped {
            priority,
            running: false,
            goal,
        });
    }

    pub fn remove_where(&mut self, matches: impl Fn(&G) -> bool) {
        while let Some(taken) = self.take_wrapped(&matches) {
            if taken.running {
                self.retired.push(taken.goal);
            }
        }
    }

    pub fn stop_retired<C: ?Sized>(&mut self, mob: &mut C)
    where
        G: Goal<C>,
    {
        for mut goal in std::mem::take(&mut self.retired) {
            goal.stop(mob);
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = (i32, bool, &G)> {
        self.goals
            .iter()
            .map(|wrapped| (wrapped.priority, wrapped.running, &*wrapped.goal))
    }

    pub fn running_where(&self, matches: impl Fn(&G) -> bool) -> bool {
        self.goals
            .iter()
            .any(|wrapped| wrapped.running && matches(&wrapped.goal))
    }

    pub fn take_where(&mut self, matches: impl Fn(&G) -> bool) -> Option<Box<G>> {
        self.take_wrapped(matches).map(|taken| taken.goal)
    }

    fn take_wrapped(&mut self, matches: impl Fn(&G) -> bool) -> Option<Wrapped<G>> {
        let index = self
            .goals
            .iter()
            .position(|wrapped| matches(&wrapped.goal))?;
        let taken = self.goals.remove(index);
        for holder in &mut self.locked {
            *holder = match *holder {
                Some(locked) if locked == index => None,
                Some(locked) if locked > index => Some(locked - 1),
                other => other,
            };
        }
        Some(taken)
    }

    pub fn clear(&mut self) {
        self.goals.clear();
        self.locked = [None; 4];
    }

    pub fn take_stopped<C: ?Sized>(
        &mut self,
        matches: impl Fn(&G) -> bool,
        mob: &mut C,
    ) -> Option<Box<G>>
    where
        G: Goal<C>,
    {
        let index = self
            .goals
            .iter()
            .position(|wrapped| matches(&wrapped.goal))?;
        self.stop(index, mob);
        self.take_where(matches)
    }

    pub fn set_control_flag(&mut self, flag: Flag, enabled: bool) {
        self.disabled = self.disabled.with(flag, !enabled);
    }

    pub fn len(&self) -> usize {
        self.goals.len()
    }

    pub fn is_empty(&self) -> bool {
        self.goals.is_empty()
    }

    pub fn is_running(&self, index: usize) -> bool {
        self.goals[index].running
    }

    pub fn goal_mut(&mut self, index: usize) -> &mut G {
        &mut self.goals[index].goal
    }

    pub fn running(&self) -> impl Iterator<Item = &G> {
        self.goals
            .iter()
            .filter(|wrapped| wrapped.running)
            .map(|wrapped| &*wrapped.goal)
    }

    pub fn tick<C: ?Sized>(&mut self, mob: &mut C)
    where
        G: Goal<C>,
    {
        self.tick_traced(mob, |_| 0);
    }

    pub fn tick_traced<C: ?Sized>(&mut self, mob: &mut C, state: fn(&mut C) -> i64)
    where
        G: Goal<C>,
    {
        for index in 0..self.goals.len() {
            let wrapped = &mut self.goals[index];
            if wrapped.running
                && (wrapped.goal.flags().intersects(self.disabled)
                    || !checked(
                        wrapped.goal.as_mut(),
                        (mob, state),
                        "canContinueToUse",
                        G::can_continue_to_use,
                    ))
            {
                self.stop(index, mob);
            }
        }
        for flag in Flag::ALL {
            if self.locked[flag as usize].is_some_and(|holder| !self.goals[holder].running) {
                self.locked[flag as usize] = None;
            }
        }
        for index in 0..self.goals.len() {
            let flags = self.goals[index].goal.flags();
            if self.goals[index].running
                || flags.intersects(self.disabled)
                || !self.replaceable_for_all::<C>(index, flags)
            {
                continue;
            }
            if !checked(
                self.goals[index].goal.as_mut(),
                (mob, state),
                "canUse",
                G::can_use,
            ) {
                continue;
            }
            for flag in flags.iter() {
                if let Some(holder) = self.locked[flag as usize] {
                    self.stop(holder, mob);
                }
                self.locked[flag as usize] = Some(index);
            }
            let wrapped = &mut self.goals[index];
            if !wrapped.running {
                wrapped.running = true;
                trace(wrapped.goal.trace_name(), "start");
                wrapped.goal.start(mob);
            }
        }
        self.tick_running_goals(mob, true);
    }

    pub fn tick_running_goals<C: ?Sized>(&mut self, mob: &mut C, force: bool)
    where
        G: Goal<C>,
    {
        for wrapped in &mut self.goals {
            if wrapped.running && (force || wrapped.goal.requires_update_every_tick()) {
                wrapped.goal.tick(mob);
            }
        }
    }

    fn replaceable_for_all<C: ?Sized>(&self, index: usize, flags: Flags) -> bool
    where
        G: Goal<C>,
    {
        let priority = self.goals[index].priority;
        flags.iter().all(|flag| match self.locked[flag as usize] {
            Some(holder) => {
                self.goals[holder].goal.is_interruptable() && priority < self.goals[holder].priority
            }
            None => priority < i32::MAX,
        })
    }

    fn stop<C: ?Sized>(&mut self, index: usize, mob: &mut C)
    where
        G: Goal<C>,
    {
        let wrapped = &mut self.goals[index];
        if wrapped.running {
            wrapped.running = false;
            trace(wrapped.goal.trace_name(), "stop");
            wrapped.goal.stop(mob);
        }
    }
}

thread_local! {
    static TRACED_MOB: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

static TRACING: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

pub fn tracing() -> bool {
    *TRACING.get_or_init(|| std::env::var_os("CALCITE_GOAL_TRACE").is_some())
}

pub fn trace_goals_of(mob: Option<(i32, i32)>) {
    if tracing() {
        TRACED_MOB.set(mob);
    }
}

pub fn trace_look((id, tick): (i32, i32), (cooldown, wanted): (i32, [f64; 3])) {
    if !tracing() {
        return;
    }
    let [x, y, z] = wanted.map(f64::to_bits);
    eprintln!("LOOKTRACE {id} {tick} {cooldown} {x:016x} {y:016x} {z:016x}");
}

pub fn trace_move((id, tick): (i32, i32), wanted: [f64; 3]) {
    if !tracing() {
        return;
    }
    let [x, y, z] = wanted.map(f64::to_bits);
    eprintln!("MOVETRACE {id} {tick} {x:016x} {y:016x} {z:016x}");
}

pub fn trace_turn(
    (id, tick, state): (i32, i32, i64),
    rotations: [f32; 3],
    [position, motion]: [[f64; 3]; 2],
) {
    if !tracing() {
        return;
    }
    let [x_rot, y_rot, y_head_rot] = rotations.map(f32::to_bits);
    let [x, y, z] = position.map(f64::to_bits);
    let [dx, dy, dz] = motion.map(f64::to_bits);
    eprintln!(
        "TURNTRACE {id} {tick} {x_rot:08x} {y_rot:08x} {y_head_rot:08x} {x:016x} {y:016x} {z:016x} {dx:016x} {dy:016x} {dz:016x} {state}"
    );
}

fn checked<C: ?Sized, G: Goal<C> + ?Sized>(
    goal: &mut G,
    (mob, state): (&mut C, fn(&mut C) -> i64),
    event: &str,
    check: fn(&mut G, &mut C) -> bool,
) -> bool {
    if let Some((id, tick)) = TRACED_MOB.get() {
        eprintln!(
            "GOALTRACE {id} {tick} {event} {} {}",
            state(mob),
            goal.trace_name()
        );
    }
    check(goal, mob)
}

fn trace(name: &str, event: &str) {
    if let Some((id, tick)) = TRACED_MOB.get() {
        eprintln!("GOALTRACE {id} {tick} {event} {name}");
    }
}
