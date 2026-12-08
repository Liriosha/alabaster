use crate::town;

use std::collections::HashMap;

use calcite_ai::brain::keys::{
    BREED_TARGET, HEARD_BELL_TIME, INTERACTION_TARGET, LOOK_TARGET, MEETING_POINT,
    NEAREST_VISIBLE_LIVING_ENTITIES, NEAREST_VISIBLE_PLAYER, VISIBLE_VILLAGER_BABIES, WALK_TARGET,
};
use calcite_ai::brain::mobs::villager::{
    GiveGiftToHero, InteractWith, LookAndFollowTradingPlayerSink, OfferFace, PlayTagWithOtherKids,
    ReactToBell, RingBell, SetLookAndInteract, ShowTradesToPlayer, SocializeAtBell,
    TradeWithVillager, VillagerMakeLove, can_breed, full_look, minimal_look,
};
use calcite_ai::brain::{
    Activity, ActivityData, Behavior, Brain, Entities, EntityRef, Fixed, GlobalPos, MemoryKind,
    MemoryStatus, Mind, OneShot, PositionTracker, Sensor, Status, Timed, VisibleEntities,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use town::farm::BREAD;
use town::rest::VILLAGER_KIND;
use town::social::{CAT, CAT_KIND, ITEM_NAMES, PLAYER_KIND, Player, max_stack};
use town::{HOME, NETHER, OVERWORLD, Town, Townie, around};

const SEEDS: [i64; 6] = [5, 91, -733, 2048, 47, 6006];
const TICKS: i32 = 1500;
const NEIGHBOURS: usize = 3;
const PLAYERS: usize = 2;
const SEEN: [i32; 6] = [20, 21, 22, 30, 31, CAT];
const CALM_HOMES: [[i32; 2]; 3] = [[0, 4], [3, -2], [-4, 1]];
const ITEMS: usize = 7;
const PROFESSIONS: i32 = 4;
const BODY_MEMORIES: [MemoryKind; 9] = [
    MemoryKind::WalkTarget,
    MemoryKind::LookTarget,
    MemoryKind::InteractionTarget,
    MemoryKind::BreedTarget,
    MemoryKind::VisibleMobs,
    MemoryKind::VisibleVillagerBabies,
    MemoryKind::NearestVisiblePlayer,
    MemoryKind::MeetingPoint,
    MemoryKind::HeardBellTime,
];
const NEIGHBOUR_MEMORIES: [MemoryKind; 4] = [
    MemoryKind::WalkTarget,
    MemoryKind::LookTarget,
    MemoryKind::InteractionTarget,
    MemoryKind::BreedTarget,
];

type Boxed = Box<dyn Behavior<Town>>;

fn breedable(town: &Town, villager: i32) -> bool {
    can_breed(town, villager)
}

fn behaviors(script: &mut LegacyRandom) -> Vec<Boxed> {
    let kinds = calcite_ai::brain::mobs::villager::SocialKinds {
        villager: VILLAGER_KIND,
        player: PLAYER_KIND,
        cat: CAT_KIND,
    };
    let mut full = full_look::<Town>(kinds);
    full.reseed(script.next_long());
    let mut minimal = minimal_look::<Town>(kinds);
    minimal.reseed(script.next_long());
    vec![
        Box::new(OneShot::new(SetLookAndInteract::new(PLAYER_KIND, 4))),
        Box::new(OneShot::new(InteractWith::new(
            VILLAGER_KIND,
            8,
            breedable,
            BREED_TARGET,
            0.5,
            2,
        ))),
        Box::new(OneShot::new(InteractWith::new(
            VILLAGER_KIND,
            8,
            Fixed(true),
            INTERACTION_TARGET,
            0.5,
            2,
        ))),
        Box::new(OneShot::new(InteractWith::new(
            CAT_KIND,
            8,
            Fixed(true),
            INTERACTION_TARGET,
            0.5,
            2,
        ))),
        Box::new(OneShot::new(SocializeAtBell::new(VILLAGER_KIND))),
        Box::new(OneShot::new(RingBell)),
        Box::new(OneShot::new(ReactToBell)),
        Box::new(OneShot::new(PlayTagWithOtherKids)),
        Box::new(Timed::new(TradeWithVillager::default())),
        Box::new(Timed::lasting(
            ShowTradesToPlayer::<u32>::default(),
            400,
            1600,
        )),
        Box::new(Timed::lasting(
            LookAndFollowTradingPlayerSink::new(0.5),
            i32::MAX,
            i32::MAX,
        )),
        Box::new(Timed::lasting(VillagerMakeLove::new(HOME), 350, 350)),
        Box::new(Timed::lasting(GiveGiftToHero::default(), 100, 100)),
        Box::new(full),
        Box::new(minimal),
    ]
}

fn body_mind() -> Mind {
    let activities = vec![
        ActivityData::prioritized(Activity::Idle, Vec::new()),
        ActivityData::prioritized(Activity::Hide, Vec::new())
            .requiring(&[(MemoryKind::HeardBellTime, MemoryStatus::ValuePresent)]),
    ];
    let (_, mut mind) = Brain::<dyn Behavior<Town>, dyn Sensor<Town>>::build::<Town>(
        Vec::new(),
        activities,
        Vec::new(),
        &mut LegacyRandom::new(0),
    );
    for kind in BODY_MEMORIES {
        mind.memories.register(kind);
    }
    mind.set_default_activity(Activity::Idle);
    mind.use_default_activity();
    mind
}

fn item(script: &mut LegacyRandom) -> u32 {
    1 + script.next_int_bounded(ITEMS as i32 - 1) as u32
}

fn offers(script: &mut LegacyRandom) -> Vec<OfferFace<u32>> {
    let count = script.next_int_bounded(4);
    (0..count)
        .map(|_| {
            let cost_a = item(script);
            let cost_b = (script.next_int_bounded(3) == 0).then(|| item(script));
            let result = item(script);
            let out_of_stock = script.next_int_bounded(4) == 0;
            OfferFace {
                cost_a,
                cost_b,
                out_of_stock,
                result,
            }
        })
        .collect()
}

fn townie_mut(town: &mut Town, who: usize) -> &mut Townie {
    if who >= NEIGHBOURS {
        &mut town.body
    } else {
        &mut town.neighbours[who]
    }
}

fn change(script: &mut LegacyRandom, town: &mut Town, calm: bool) {
    if calm && script.next_int_bounded(48) != 0 {
        if script.next_int_bounded(40) == 0 {
            town.body.mind.memories.erase(MemoryKind::WalkTarget);
        }
        return;
    }
    match script.next_int_bounded(24) {
        0..=2 if calm => {}
        0 | 1 => {
            let x = f64::from(around(script, 3)) + 0.5 + f64::from(around(script, 1)) * 0.25;
            let z = f64::from(around(script, 3)) + 0.5 + f64::from(around(script, 1)) * 0.25;
            town.body.position = [x, 0.0, z];
        }
        2 if !calm => {
            let index = script.next_int_bounded(NEIGHBOURS as i32) as usize;
            let x = town.body.position[0] + f64::from(around(script, 4)) * 0.75;
            let z = town.body.position[2] + f64::from(around(script, 4)) * 0.75;
            town.neighbours[index].position = [x, 0.0, z];
        }
        3 => {
            let which = script.next_int_bounded(PLAYERS as i32 + 1) as usize;
            let x = town.body.position[0] + f64::from(around(script, 5)) * 0.75;
            let z = town.body.position[2] + f64::from(around(script, 5)) * 0.75;
            if which == PLAYERS {
                town.social.cat = [x, 0.0, z];
            } else {
                town.social.players[which].position = [x, 0.0, z];
            }
        }
        4 => {
            let mut nearby: Vec<i32> = Vec::new();
            for id in SEEN {
                if script.next_int_bounded(4) != 0 {
                    let at = script.next_int_bounded(nearby.len() as i32 + 1) as usize;
                    nearby.insert(at, id);
                }
            }
            if nearby.is_empty() && script.next_boolean() {
                town.body.mind.memories.erase(MemoryKind::VisibleMobs);
            } else {
                town.body.mind.memories.set(
                    NEAREST_VISIBLE_LIVING_ENTITIES,
                    VisibleEntities::new(nearby),
                );
            }
        }
        5 => {
            let id = SEEN[script.next_int_bounded(SEEN.len() as i32) as usize];
            if !town.social.sight.remove(&id) {
                town.social.sight.insert(id);
            }
        }
        6 => {
            let babies: Vec<i32> = town
                .neighbours
                .iter()
                .map(|neighbour| neighbour.id)
                .filter(|_| script.next_boolean())
                .collect();
            town.body
                .mind
                .memories
                .set(VISIBLE_VILLAGER_BABIES, Entities(babies));
        }
        7 => {
            let roll = script.next_int_bounded(3) as usize;
            if roll == PLAYERS {
                town.body
                    .mind
                    .memories
                    .erase(MemoryKind::NearestVisiblePlayer);
            } else {
                town.body.mind.memories.set(
                    NEAREST_VISIBLE_PLAYER,
                    EntityRef(town.social.players[roll].id),
                );
            }
        }
        8 => {
            town.body.baby = script.next_int_bounded(4) == 0;
            town.body.alive = script.next_int_bounded(10) != 0;
            town.body.sleeping = script.next_int_bounded(6) == 0;
        }
        9 => {
            let index = script.next_int_bounded(NEIGHBOURS as i32) as usize;
            let neighbour = &mut town.neighbours[index];
            neighbour.baby = script.next_int_bounded(3) == 0;
            neighbour.alive = script.next_int_bounded(8) != 0;
            neighbour.sleeping = script.next_int_bounded(6) == 0;
            neighbour.profession = script.next_int_bounded(PROFESSIONS) as u32;
        }
        10 => town.body.profession = script.next_int_bounded(PROFESSIONS) as u32,
        11 => {
            let who = script.next_int_bounded(NEIGHBOURS as i32 + 2) as usize;
            let slot = script.next_int_bounded(8) as usize;
            let item = script.next_int_bounded(ITEMS as i32) as u32;
            let stack = if item == 0 {
                (0, 0)
            } else {
                (item, (1 + script.next_int_bounded(40)).min(max_stack(item)))
            };
            townie_mut(town, who).stacks[slot] = stack;
        }
        12 => {
            let who = script.next_int_bounded(NEIGHBOURS as i32 + 1) as usize;
            let food = script.next_int_bounded(16);
            townie_mut(town, who).food_level = food;
        }
        13 => {
            let index = script.next_int_bounded(NEIGHBOURS as i32) as usize;
            let roll = script.next_int_bounded(NEIGHBOURS as i32 + 1) as usize;
            if roll == NEIGHBOURS {
                town.neighbours[index]
                    .mind
                    .memories
                    .erase(MemoryKind::InteractionTarget);
            } else {
                let target = town.neighbours[roll].id;
                town.neighbours[index]
                    .mind
                    .memories
                    .set(INTERACTION_TARGET, EntityRef(target));
            }
        }
        14 => {
            let breed = script.next_boolean();
            let roll = script.next_int_bounded(SEEN.len() as i32 + 2) as usize;
            let memory = if breed {
                MemoryKind::BreedTarget
            } else {
                MemoryKind::InteractionTarget
            };
            if roll >= SEEN.len() {
                town.body.mind.memories.erase(memory);
            } else if breed {
                let partner = town.neighbours[roll % NEIGHBOURS].id;
                town.body
                    .mind
                    .memories
                    .set(BREED_TARGET, EntityRef(partner));
            } else {
                town.body
                    .mind
                    .memories
                    .set(INTERACTION_TARGET, EntityRef(SEEN[roll]));
            }
        }
        15 => {
            if script.next_int_bounded(4) == 0 {
                town.body.mind.memories.erase(MemoryKind::MeetingPoint);
            } else {
                let [x, _, z] = town.body.block();
                let x = x + around(script, 3);
                let pos = [x, 0, z + around(script, 3)];
                let dimension = if script.next_int_bounded(10) == 0 {
                    NETHER
                } else {
                    OVERWORLD
                };
                town.body.mind.memories.set(
                    MEETING_POINT,
                    GlobalPos {
                        dimension: dimension.to_owned(),
                        pos,
                    },
                );
            }
        }
        16 => {
            let [x, _, z] = town.body.block();
            let x = x + around(script, 3);
            let pos = [x, 0, z + around(script, 3)];
            if script.next_int_bounded(3) == 0 {
                town.social.bells.remove(&pos);
            } else {
                town.social.bells.insert(pos);
            }
        }
        17 => {
            if script.next_int_bounded(3) == 0 {
                town.body.mind.use_default_activity();
            } else if script.next_boolean() {
                town.body.mind.memories.erase(MemoryKind::HeardBellTime);
            } else {
                town.body.mind.memories.set(HEARD_BELL_TIME, town.time);
            }
        }
        18 => town.social.offers = offers(script),
        19 => {
            let index = script.next_int_bounded(PLAYERS as i32) as usize;
            if script.next_boolean() {
                let item = script.next_int_bounded(ITEMS as i32) as u32;
                town.social.players[index].main = (item != 0).then_some(item);
            } else {
                town.social.players[index].hero = script.next_int_bounded(3) != 0;
                town.social.players[index].alive = script.next_int_bounded(8) != 0;
            }
        }
        20 => {
            let roll = script.next_int_bounded(PLAYERS as i32 + 1) as usize;
            town.social.trading = (roll != PLAYERS).then(|| town.social.players[roll].id);
            town.social.water = script.next_int_bounded(6) == 0;
            town.social.hurt = script.next_int_bounded(6) == 0;
        }
        21 => {
            if !town.pois.is_empty() && script.next_int_bounded(3) == 0 {
                let index = script.next_int_bounded(town.pois.len() as i32) as usize;
                town.pois.remove(index);
            } else {
                let [x, _, z] = town.body.block();
                let x = x + around(script, 8);
                let pos = [x, 0, z + around(script, 8)];
                let occupied = script.next_int_bounded(3) == 0;
                town.add_poi(pos, HOME, occupied);
            }
        }
        22 => {
            let kind = if script.next_boolean() {
                MemoryKind::WalkTarget
            } else {
                MemoryKind::LookTarget
            };
            town.body.mind.memories.erase(kind);
        }
        _ => {}
    }
}

fn tracker(tracker: PositionTracker) -> String {
    match tracker {
        PositionTracker::Entity {
            id,
            track_eye_height,
            ..
        } => format!("e{id}{}", if track_eye_height { "^" } else { "" }),
        PositionTracker::Block([x, y, z]) => format!("{x},{y},{z}"),
        PositionTracker::Point(point) => {
            let [x, y, z] = point.map(|axis| axis.floor() as i32);
            format!("{x},{y},{z}")
        }
    }
}

fn memories(townie: &Townie) -> String {
    let memories = &townie.mind.memories;
    let walk = memories.get(WALK_TARGET).map_or("-".to_owned(), |walk| {
        format!(
            "{}@{}/{}",
            tracker(walk.target),
            walk.speed.to_bits() as i32,
            walk.close_enough
        )
    });
    let look = memories
        .get_copy(LOOK_TARGET)
        .map_or("-".to_owned(), tracker);
    let interaction = memories
        .get(INTERACTION_TARGET)
        .map_or("-".to_owned(), |target| target.0.to_string());
    let breed = memories
        .get(BREED_TARGET)
        .map_or("-".to_owned(), |target| target.0.to_string());
    format!("{walk} {look} {interaction} {breed}")
}

fn inventory(townie: &Townie) -> String {
    let slots: Vec<String> = townie
        .stacks
        .iter()
        .map(|&(item, count)| {
            if item == 0 || count <= 0 {
                "-".to_owned()
            } else {
                format!("{}x{count}", ITEM_NAMES[item as usize])
            }
        })
        .collect();
    slots.join(",")
}

fn events(townie: &mut Townie) -> String {
    let mut events = std::mem::take(&mut townie.log);
    events.sort();
    events.join(";")
}

fn town(seed: i64, kinds: &HashMap<u16, town::KindFacts>) -> Town {
    let mut body = Townie::new(7, seed + 10, &[]);
    body.food_level = 12;
    body.mind = body_mind();
    let neighbours = (0..NEIGHBOURS)
        .map(|index| {
            let mut neighbour = Townie::new(
                20 + index as i32,
                seed + 20 + index as i64 * 2,
                &NEIGHBOUR_MEMORIES,
            );
            neighbour.position = [
                if seed & 1 == 1 {
                    1.5 + index as f64 * 0.5
                } else {
                    2.5 + index as f64
                },
                0.0,
                0.5,
            ];
            neighbour.food_level = 12;
            neighbour
        })
        .collect();
    let mut town = Town {
        body,
        neighbours,
        pois: Vec::new(),
        beds: HashMap::new(),
        kinds: kinds.clone(),
        level_random: LegacyRandom::new(seed + 2),
        time: 0,
        farm: town::farm::Farm::default(),
        rest: town::rest::Rest::default(),
        social: town::social::Social::default(),
    };
    town.social.players = (0..PLAYERS)
        .map(|index| Player {
            id: 30 + index as i32,
            position: [-2.5 - index as f64, 0.0, 0.5],
            main: None,
            hero: false,
            alive: true,
        })
        .collect();
    town.social.cat = [0.5, 0.0, 3.5];
    town.social.sight = [20, 21, 30, CAT].into_iter().collect();
    town.social.entity_random = LegacyRandom::new(seed + 10);
    town.social.breed_script = LegacyRandom::new(seed + 70);
    if seed & 1 == 1 {
        for player in &mut town.social.players {
            player.hero = true;
        }
        town.body
            .mind
            .memories
            .set(NEAREST_VISIBLE_PLAYER, EntityRef(town.social.players[0].id));
        town.body.mind.memories.set(
            NEAREST_VISIBLE_LIVING_ENTITIES,
            VisibleEntities::new(SEEN.to_vec()),
        );
        town.body.stacks[0] = (BREAD, 20);
        for neighbour in &mut town.neighbours {
            neighbour.stacks[0] = (BREAD, 20);
        }
        for [x, z] in CALM_HOMES {
            town.add_poi([x, 0, z], HOME, false);
        }
    }
    town
}

fn ours(seed: i64, kinds: &HashMap<u16, town::KindFacts>) -> Vec<String> {
    let mut script = LegacyRandom::new(seed);
    let mut town = town(seed, kinds);
    let mut behaviors = behaviors(&mut script);
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut script, &mut town, seed & 1 == 1);
        town.time += 1;
        let time = town.time;
        for behavior in &mut behaviors {
            if behavior.status() == Status::Stopped {
                behavior.try_start(&mut town, time);
            }
        }
        let mut running = String::new();
        for behavior in &mut behaviors {
            if behavior.status() == Status::Running {
                behavior.tick_or_stop(&mut town, time);
            }
            running.push(if behavior.status() == Status::Running {
                'R'
            } else {
                '.'
            });
        }
        let mut others = String::new();
        for neighbour in &mut town.neighbours {
            let logged = events(neighbour);
            let line = format!(
                " | {} {} {} {logged}",
                memories(neighbour),
                neighbour.food_level,
                inventory(neighbour)
            );
            others.push_str(&line);
        }
        let activity = town
            .body
            .mind
            .active_non_core_activity()
            .map_or("-", Activity::name);
        let home = town
            .social
            .child_home
            .map_or("-".to_owned(), |[x, _, z]| format!("{x},{z}"));
        let logged = events(&mut town.body);
        let body = format!(
            "{} {activity} {} {} {home} {logged}",
            memories(&town.body),
            town.body.food_level,
            inventory(&town.body)
        );
        lines.push(format!("{seed} {tick} {running} {body}{others}"));
    }
    lines
}

#[test]
fn villager_social_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/VillagerSocialParity.java",
        &args,
        &[],
    );
    let kinds = Town::read_kinds(&vanilla);
    let vanilla: Vec<String> = vanilla
        .into_iter()
        .filter(|line| !line.starts_with("kind "))
        .collect();
    let lines: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed, &kinds)).collect();
    compare_lines(&vanilla, &lines);
    let markers = [
        "gossip ",
        "spawn -",
        "offspring ",
        "true;",
        "gift ",
        "blockEvent ",
        "hold mainhand ",
        " hide ",
        "event 18",
        "event 13",
        "path ",
        "drop mainhand 0",
    ];
    let missing: Vec<&str> = markers
        .into_iter()
        .filter(|marker| !lines.iter().any(|line| line.contains(marker)))
        .collect();
    assert!(missing.is_empty(), "the scene never produced {missing:?}");
}
