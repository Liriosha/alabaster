use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use calcite_nbt::{Accounter, Tag, read_named, write_named};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

use calcite_protocol::play;

use super::MANIFEST_DIR;
use super::join::Session;
use super::world::copy_world;

const FOLDER: &str = "tests/network_parity/datapacks";
const START: &str = "start";
const DISABLED: &str = "disabled.txt";
const EXPERIMENTS: &str = "experiments.txt";
const LATER: &str = "later";
const WORLD_PACKS: &str = "world/datapacks";
const RELOAD_QUIET: std::time::Duration = std::time::Duration::from_secs(5);
const RELOADING: [&str; 3] = ["datapack enable", "datapack disable", "reload"];

pub fn run_reloading(session: &mut Session, commands: &[&str]) {
    for command in commands {
        let packets = [play::chat_command(command)];
        let label = format!("/{command}");
        if RELOADING.iter().any(|prefix| command.starts_with(prefix)) {
            session.step(&label, &packets, RELOAD_QUIET);
        } else {
            session.answered(&label, &packets);
        }
    }
}

fn group_dir(group: &str) -> PathBuf {
    Path::new(MANIFEST_DIR).join(FOLDER).join(group)
}

pub fn install(group: &str, world: &Path) {
    let dir = group_dir(group);
    let start = dir.join(START);
    if start.is_dir() {
        copy_world(&start, &world.join("datapacks"));
    }
    if let Ok(text) = fs::read_to_string(dir.join(DISABLED)) {
        edit_level(world, |data| {
            pack_list(data, "Disabled").extend(
                text.lines()
                    .filter(|line| !line.is_empty())
                    .map(|id| Tag::String(id.to_owned())),
            )
        });
    }
    if let Ok(text) = fs::read_to_string(dir.join(EXPERIMENTS)) {
        edit_level(world, |data| {
            enable_experiments(data, text.lines().filter(|line| !line.is_empty()))
        });
    }
}

fn enable_experiments<'a>(
    data: &mut calcite_nbt::Compound,
    ids: impl Iterator<Item = &'a str> + Clone,
) {
    pack_list(data, "Enabled").extend(ids.clone().map(|id| Tag::String(id.to_owned())));
    if data.get("enabled_features").is_none() {
        data.insert(
            "enabled_features".to_owned(),
            Tag::List(vec![Tag::String("minecraft:vanilla".to_owned())]),
        );
    }
    let Some(Tag::List(features)) = data.get_mut("enabled_features") else {
        panic!("level.dat's enabled_features is a list");
    };
    features.extend(ids.map(|id| Tag::String(format!("minecraft:{id}"))));
}

fn pack_list<'a>(data: &'a mut calcite_nbt::Compound, key: &str) -> &'a mut Vec<Tag> {
    let Some(Tag::Compound(packs)) = data.get_mut("DataPacks") else {
        panic!("level.dat has no DataPacks");
    };
    let Some(Tag::List(list)) = packs.get_mut(key) else {
        panic!("level.dat has no {key} packs");
    };
    list
}

pub fn add_later(group: &str, pack: &str, servers: [&Path; 2]) {
    let source = group_dir(group).join(LATER).join(pack);
    for server in servers {
        let target = server.join(WORLD_PACKS).join(pack);
        if source.is_file() {
            fs::copy(&source, target).expect("pack files can be copied");
        } else {
            copy_world(&source, &target);
        }
    }
}

pub fn link_later(group: &str, pack: &str, link: &str, servers: [&Path; 2]) {
    let source = group_dir(group).join(LATER).join(pack);
    for server in servers {
        let target = server.join(WORLD_PACKS).join(link);
        fs::create_dir_all(target.parent().expect("pack links sit in folders"))
            .expect("pack folders can be created");
        if target.symlink_metadata().is_ok() {
            fs::remove_file(&target).expect("an earlier pack link can be removed");
        }
        std::os::unix::fs::symlink(&source, target).expect("pack links can be created");
    }
}

pub fn write_file(servers: [&Path; 2], path: &str, text: &str) {
    for server in servers {
        let target = server.join(WORLD_PACKS).join(path);
        fs::create_dir_all(target.parent().expect("pack files sit in folders"))
            .expect("pack folders can be created");
        fs::write(target, text).expect("pack files can be written");
    }
}

pub fn remove_file(servers: [&Path; 2], path: &str) {
    for server in servers {
        fs::remove_file(server.join(WORLD_PACKS).join(path)).expect("pack files can be removed");
    }
}

pub fn edit_level(world: &Path, edit: impl FnOnce(&mut calcite_nbt::Compound)) {
    let path = world.join("level.dat");
    let mut compressed = Vec::new();
    fs::File::open(&path)
        .and_then(|mut file| file.read_to_end(&mut compressed))
        .expect("level.dat is readable");
    let mut raw = Vec::new();
    GzDecoder::new(compressed.as_slice())
        .read_to_end(&mut raw)
        .expect("level.dat is gzip");
    let mut root = read_named(&raw, &mut Accounter::unlimited()).expect("level.dat is NBT");
    let Some(Tag::Compound(data)) = root.get_mut("Data") else {
        panic!("level.dat has no Data");
    };
    edit(data);
    let mut written = Vec::new();
    write_named(&root, &mut written);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&written).expect("gzip writes to memory");
    fs::write(&path, encoder.finish().expect("gzip finishes")).expect("level.dat is writable");
}
