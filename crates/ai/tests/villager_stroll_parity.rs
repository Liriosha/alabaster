use crate::support;

use calcite_ai::Controlled;
use calcite_ai::brain::keys::{
    CANT_REACH_WALK_TARGET_SINCE, JOB_SITE, MEETING_POINT, SECONDARY_JOB_SITE, WALK_TARGET,
};
use calcite_ai::brain::mobs::villager::{
    GoToClosestVillage, SetWalkTargetFromBlockMemory, StrollAroundPoi, StrollToPoi,
    StrollToPoiList, VillageBoundRandomStroll,
};
use calcite_ai::brain::{
    Behavior, BrainView, GlobalPos, MemoryKind, OneShot, PositionTracker, Positions,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::brain::OVERWORLD;
use support::brain_script::setup;
use support::offset;
use support::world::{World, bits64};

const SEEDS: [i64; 6] = [8, 64, -1200, 4545, 19, 777];
const TICKS: i32 = 1500;
const NETHER: &str = "minecraft:the_nether";
const BEHAVIOURS: usize = 8;

fn around(script: &mut LegacyRandom, spread: i32) -> i32 {
    script.next_int_bounded(spread * 2 + 1) - spread
}

fn near(world: &mut World, spread: i32) -> GlobalPos {
    let dimension = if world.script.next_int_bounded(6) == 0 {
        NETHER
    } else {
        OVERWORLD
    };
    let [bx, _, bz] = world.body.block_position();
    let x = bx + around(&mut world.script, spread);
    let z = bz + around(&mut world.script, spread);
    GlobalPos {
        dimension: dimension.to_owned(),
        pos: [x, 0, z],
    }
}

fn change(world: &mut World) {
    match world.script.next_int_bounded(13) {
        0 => {
            let [x, _, z] = world.body.position;
            let x = x + offset(&mut world.script, 6.0);
            let z = z + offset(&mut world.script, 6.0);
            world.body.position = [x, 0.0, z];
        }
        1 => {
            let at = near(world, 12);
            world.memories_mut().set(JOB_SITE, at);
        }
        2 => {
            let at = near(world, 50);
            world.memories_mut().set(MEETING_POINT, at);
        }
        3 => {
            let count = world.script.next_int_bounded(4);
            let sites = (0..count).map(|_| near(world, 6)).collect();
            world
                .memories_mut()
                .set(SECONDARY_JOB_SITE, Positions(sites));
        }
        4 | 5 => world.memories_mut().erase(MemoryKind::WalkTarget),
        6 => {
            let kind = if world.script.next_boolean() {
                MemoryKind::JobSite
            } else {
                MemoryKind::MeetingPoint
            };
            world.memories_mut().erase(kind);
        }
        7 => {
            world.hunt.town.centers.clear();
            let count = world.script.next_int_bounded(3);
            let [bx, _, bz] = world.body.block_position().map(|axis| axis >> 4);
            for _ in 0..count {
                let x = bx + around(&mut world.script, 3);
                let y = around(&mut world.script, 1);
                let z = bz + around(&mut world.script, 3);
                world.hunt.town.centers.push([x, y, z]);
            }
        }
        8 => {
            if world.script.next_boolean() {
                world
                    .memories_mut()
                    .erase(MemoryKind::CantReachWalkTargetSince);
            } else {
                let since = world.thinking.time - i64::from(world.script.next_int_bounded(300));
                world
                    .memories_mut()
                    .set(CANT_REACH_WALK_TARGET_SINCE, since);
            }
        }
        _ => {}
    }
}

fn walk(world: &World) -> String {
    world
        .memories()
        .get_copy(WALK_TARGET)
        .map_or("-".to_owned(), |walk| {
            let PositionTracker::Block([x, y, z]) = walk.target else {
                panic!("strolls only walk to blocks");
            };
            format!(
                "{x},{y},{z}@{}/{}",
                walk.speed.to_bits() as i32,
                walk.close_enough
            )
        })
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    for kind in [
        MemoryKind::WalkTarget,
        MemoryKind::JobSite,
        MemoryKind::MeetingPoint,
        MemoryKind::SecondaryJobSite,
        MemoryKind::CantReachWalkTargetSince,
    ] {
        world.thinking.mind.memories.register(kind);
    }
    let mut behaviors: Vec<Box<dyn Behavior<World>>> = vec![
        Box::new(OneShot::new(StrollAroundPoi::new(JOB_SITE, 0.4, 4))),
        Box::new(OneShot::new(StrollToPoi::new(JOB_SITE, 0.4, 1, 10))),
        Box::new(OneShot::new(StrollToPoiList::new(
            SECONDARY_JOB_SITE,
            0.5,
            1,
            6,
            JOB_SITE,
        ))),
        Box::new(OneShot::new(StrollAroundPoi::new(MEETING_POINT, 0.4, 40))),
        Box::new(OneShot::new(VillageBoundRandomStroll::new(0.5))),
        Box::new(OneShot::new(VillageBoundRandomStroll::within(0.75, 2, 2))),
        Box::new(OneShot::new(SetWalkTargetFromBlockMemory::new(
            MEETING_POINT,
            0.5,
            6,
            30,
            200,
        ))),
        Box::new(OneShot::new(GoToClosestVillage::new(0.5, 4))),
    ];
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.thinking.time += 1;
        let time = world.thinking.time;
        let mut started = String::new();
        for behavior in &mut behaviors {
            let start = behavior.try_start(&mut world, time);
            started.push(if start { 'S' } else { '.' });
            if start {
                behavior.tick_or_stop(&mut world, time);
            }
        }
        let [x, _, z] = world.body.position;
        let since = world
            .memories()
            .get_copy(CANT_REACH_WALK_TARGET_SINCE)
            .unwrap_or(-1);
        lines.push(format!(
            "{seed} {tick} {started} {} {since} {} {} | {}",
            walk(&world),
            bits64(x),
            bits64(z),
            world.events.join(";")
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn villager_strolls_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/VillagerStrollParity.java",
        &args,
        &[],
    );
    let lines: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    for index in 0..BEHAVIOURS {
        let started = lines
            .iter()
            .filter(|line| {
                line.split(' ')
                    .nth(2)
                    .is_some_and(|started| started.as_bytes()[index] == b'S')
            })
            .count();
        assert!(started > 0, "behaviour {index} never started");
    }
    assert!(
        lines
            .iter()
            .any(|line| line.contains("release meeting_point")),
        "the block memory walk never gave up"
    );
    compare_lines(&vanilla, &lines);
}
