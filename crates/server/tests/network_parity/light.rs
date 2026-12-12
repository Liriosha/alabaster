use std::net::SocketAddr;
use std::path::Path;

use calcite_anvil::{Compression, RegionFile};
use calcite_data::packets::play::serverbound;
use calcite_nbt::{Accounter, Tag, read_named, write_named};
use calcite_protocol::configuration;
use calcite_world::dimension_folder;

use super::commands::run;
use super::join::{Session, information};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

pub const GROUP: &str = "light";
const OVERWORLD: &str = "minecraft:overworld";
pub const LATECOMER: &str = "Latecomer";
const UNLIT_CHUNKS: [(i32, i32); 2] = [(2, 2), (-1, 3)];
const SHORT_VIEW: i8 = 2;

const FAR_CHANGES: &[&str] = &[
    "gamerule random_tick_speed 0",
    "setblock 130 -60 3 glowstone",
    "setblock 130 -59 3 stone",
    "setblock 127 -60 20 sea_lantern",
    "setblock 2 -60 2 glowstone",
];

const NEAR_CHANGES: &[&str] = &[
    "setblock 50 -60 5 glowstone",
    "setblock 50 -60 5 air",
    "setblock 46 -60 6 sea_lantern",
    "setblock 47 -60 7 stone",
    "setblock 46 -60 6 air",
    "fill 48 -59 0 63 -59 15 stone",
    "setblock 55 -60 8 light[level=12]",
    "fill 52 -59 4 53 -59 5 air",
    "fill 48 -59 0 63 -59 15 air",
    "setblock 44 -40 4 stone",
    "setblock 44 -41 4 light[level=7]",
    "setblock 44 -40 4 air",
    "setblock 44 -41 4 air",
    "setblock 48 -49 48 sea_lantern",
    "setblock 49 -50 49 glass",
    "setblock -33 -60 -33 jack_o_lantern",
    "fill -40 -59 -40 -33 -57 -33 tinted_glass hollow",
    "fill -40 -59 -40 -33 -57 -33 air replace tinted_glass",
    "setblock -48 -60 20 shroomlight",
    "setblock -47 -60 20 oak_stairs[facing=west]",
    "setblock -49 -60 20 oak_slab[type=top]",
    "setblock 20 -60 -48 light[level=9]",
    "fill 18 -61 -50 22 -61 -46 glass",
    "setblock 40 318 5 glowstone",
    "setblock 40 319 5 stone",
    "fill 40 318 5 40 319 5 air",
    "setblock 49 -50 49 air",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, relight), (LATECOMER, arrive)],
    )
}

fn relight(session: &mut Session) {
    run(session, FAR_CHANGES);
    session.step("shortens view", &[short_view()], STEP);
    run(session, NEAR_CHANGES);
}

fn arrive(session: &mut Session) {
    session.step("watching", &[], STEP);
}

fn short_view() -> Vec<u8> {
    let mut changed = information();
    changed.view_distance = SHORT_VIEW;
    let mut packet = configuration::client_information(&changed).expect("short");
    packet[0] = serverbound::CLIENT_INFORMATION as u8;
    packet
}

pub fn prepare_world(group: &str, world: &Path) {
    if group != GROUP {
        return;
    }
    for (x, z) in UNLIT_CHUNKS {
        let path = dimension_folder(world, OVERWORLD)
            .join("region")
            .join(format!("r.{}.{}.mca", x >> 5, z >> 5));
        let (mut region, _) =
            RegionFile::open(&path, Compression::Deflate).expect("the region file opens");
        let bytes = region
            .read_chunk(x, z)
            .expect("the chunk reads")
            .expect("the chunk is saved");
        let mut chunk = read_named(&bytes, &mut Accounter::unlimited()).expect("the chunk is NBT");
        chunk.remove("isLightOn");
        if let Some(Tag::List(sections)) = chunk.get_mut("sections") {
            for section in sections {
                if let Tag::Compound(section) = section {
                    section.remove("BlockLight");
                    section.remove("SkyLight");
                }
            }
        }
        let mut unlit = Vec::new();
        write_named(&chunk, &mut unlit);
        region.write_chunk(x, z, &unlit).expect("the chunk writes");
        region.close().expect("the region file closes");
    }
}
