use calcite_data::{Block, BlockState};
use calcite_lighting::{DataLayer, LightLayer};

use super::terrain::Terrain;
use super::world::{TestChunk, World};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub fn parse_state(text: &str) -> BlockState {
    let (name, properties) = match text.split_once('[') {
        Some((name, rest)) => (
            name,
            rest.strip_suffix(']').expect("block properties end with ]"),
        ),
        None => (text, ""),
    };
    let block = Block::from_name(name).unwrap_or_else(|| panic!("unknown block {name}"));
    let mut state = block.default_state();
    for pair in properties.split(',').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').expect("a block property is key=value");
        state = state
            .with_named(key, value)
            .unwrap_or_else(|| panic!("{name} has no {key}={value}"));
    }
    state
}

fn describe(layer: Option<&DataLayer>) -> String {
    let Some(layer) = layer else {
        return "null".to_string();
    };
    match layer.raw() {
        None => {
            let value = (0..16)
                .find(|&value| layer.is_definitely_filled_with(value))
                .expect("a homogenous layer holds a nibble");
            format!("fill{value}")
        }
        Some(bytes) => {
            let hash = bytes.iter().fold(FNV_OFFSET, |hash, &byte| {
                (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
            });
            format!("data{}", hash as i64)
        }
    }
}

fn sections(sections: Vec<[i32; 3]>) -> String {
    sections
        .iter()
        .map(|[x, y, z]| format!("{x},{y},{z}"))
        .collect::<Vec<_>>()
        .join(";")
}

fn column(world: &World, layer: LightLayer, x: i32, z: i32) -> String {
    let mut runs: Vec<(u8, usize)> = Vec::new();
    for y in world.min_y - 17..=world.min_y + world.height + 16 {
        let value = world.engine.light_value(layer, x, y, z);
        match runs.last_mut() {
            Some((known, run)) if *known == value => *run += 1,
            _ => runs.push((value, 1)),
        }
    }
    runs.iter()
        .map(|(value, run)| format!("{value:x}*{run}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn dump(world: &World, label: &str, out: &mut Vec<String>) {
    for &(x, z) in &world.chunks.order {
        for y in world.engine.min_light_section()..world.engine.max_light_section() {
            let block = describe(world.engine.data_layer(LightLayer::Block, x, y, z));
            let sky = describe(world.engine.data_layer(LightLayer::Sky, x, y, z));
            out.push(format!(
                "{label} chunk {x},{z} section {y} block={block} sky={sky}"
            ));
        }
        let (column_x, column_z) = (x * 16 + 5, z * 16 + 9);
        out.push(format!(
            "{label} chunk {x},{z} column block={}",
            column(world, LightLayer::Block, column_x, column_z)
        ));
        out.push(format!(
            "{label} chunk {x},{z} column sky={}",
            column(world, LightLayer::Sky, column_x, column_z)
        ));
    }
}

fn run(world: &mut World, label: &str, out: &mut Vec<String>) {
    let [block, sky] = world.engine.run_light_updates(&world.chunks);
    out.push(format!("{label} run={block},{sky}"));
    out.push(format!(
        "{label} updates block={}",
        sections(world.engine.take_light_updates(LightLayer::Block))
    ));
    out.push(format!(
        "{label} updates sky={}",
        sections(world.engine.take_light_updates(LightLayer::Sky))
    ));
    dump(world, label, out);
}

fn chunk_range(words: &[&str]) -> Vec<(i32, i32)> {
    let number = |index: usize| {
        words[index]
            .parse::<i32>()
            .expect("chunk coordinates are numbers")
    };
    let (x0, z0, x1, z1) = (number(0), number(1), number(2), number(3));
    (z0..=z1)
        .flat_map(|z| (x0..=x1).map(move |x| (x, z)))
        .collect()
}

fn initialize_sources(world: &mut World, range: &[(i32, i32)]) {
    for &(x, z) in range {
        let chunk = world.chunk_mut(x, z);
        chunk.initialize_light_sources();
        chunk.lit = true;
    }
}

fn initialize_sections(world: &mut World, range: &[(i32, i32)]) {
    for &(x, z) in range {
        let chunk = world
            .chunks
            .loaded
            .get(&(x, z))
            .unwrap_or_else(|| panic!("chunk {x},{z} is not loaded"));
        world.engine.initialize_light_sections(x, z, &chunk.blocks);
    }
}

fn enable(world: &mut World, range: &[(i32, i32)], lighted: bool) {
    for &(x, z) in range {
        world
            .engine
            .finish_initialize_light(&world.chunks, x, z, lighted);
    }
}

fn propagate(world: &mut World, range: &[(i32, i32)]) {
    for &(x, z) in range {
        world.engine.light_chunk(&world.chunks, x, z, false);
    }
}

pub fn run_script(script: &str, terrain: &mut Terrain, out: &mut Vec<String>) {
    let mut world: Option<World> = None;
    let mut name = String::new();
    let mut step = 0;
    for line in script.lines() {
        let text = line.split('#').next().unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        let words: Vec<&str> = text.split_whitespace().collect();
        if words[0] == "dimension" {
            name = words[1].to_string();
            step = 0;
            let number = |index: usize| {
                words[index]
                    .parse::<i32>()
                    .expect("dimension heights are numbers")
            };
            world = Some(World::new(number(2), number(3), words[4] == "sky"));
            continue;
        }
        let world = world.as_mut().expect("a script starts with a dimension");
        let mut label = || {
            step += 1;
            format!("{name} {}", step - 1)
        };
        let number = |index: usize| {
            words[index]
                .parse::<i32>()
                .expect("coordinates are numbers")
        };
        match words[0] {
            "chunks" => {
                for (x, z) in chunk_range(&words[1..]) {
                    if !world.chunks.order.contains(&(x, z)) {
                        world.put(x, z, TestChunk::new(world.min_y, world.height));
                    }
                }
            }
            "generate" => {
                let seed = words[1].parse::<i64>().expect("a seed is a number");
                for (x, z) in chunk_range(&words[2..]) {
                    let chunk = terrain.generate(seed, x, z);
                    world.put(x, z, chunk);
                }
            }
            "fill" => {
                let state = parse_state(words[7]);
                for y in number(2)..=number(5) {
                    for z in number(3)..=number(6) {
                        for x in number(1)..=number(4) {
                            world.set(x, y, z, state);
                        }
                    }
                }
            }
            "set" => world.set(number(1), number(2), number(3), parse_state(words[4])),
            "sources" => initialize_sources(world, &chunk_range(&words[1..])),
            "sections" => initialize_sections(world, &chunk_range(&words[1..])),
            "enable" => enable(world, &chunk_range(&words[1..5]), words[5] == "true"),
            "propagate" => propagate(world, &chunk_range(&words[1..])),
            "light" => {
                let range = chunk_range(&words[1..]);
                initialize_sources(world, &range);
                initialize_sections(world, &range);
                run(world, &label(), out);
                enable(world, &range, false);
                propagate(world, &range);
                run(world, &label(), out);
            }
            "run" => run(world, &label(), out),
            "unload" => world.unload(number(1), number(2)),
            "load" => world.load(number(1), number(2)),
            command => panic!("unknown light script command {command}"),
        }
    }
}
