use std::fs;
use std::path::{Path, PathBuf};

use calcite_anvil::{Compression, RegionFile};
use calcite_datafix::schema::Ty;
use calcite_nbt::{Accounter, Compound, Tag, read_named};

use super::print::document;

const DIMENSIONS: [(&str, &str); 6] = [
    ("", "minecraft:overworld"),
    ("DIM-1", "minecraft:the_nether"),
    ("DIM1", "minecraft:the_end"),
    ("dimensions/minecraft/overworld", "minecraft:overworld"),
    ("dimensions/minecraft/the_nether", "minecraft:the_nether"),
    ("dimensions/minecraft/the_end", "minecraft:the_end"),
];

pub struct Job {
    pub kind: &'static str,
    pub label: String,
    pub path: PathBuf,
    pub extra: Vec<String>,
}

impl Job {
    pub fn line(&self) -> String {
        let mut fields = vec![
            self.kind.to_owned(),
            self.label.clone(),
            self.path.display().to_string(),
        ];
        fields.extend(self.extra.iter().cloned());
        fields.join("\t")
    }
}

pub fn jobs(world: &Path) -> Vec<Job> {
    let mut jobs = vec![job("level", "level.dat", world.join("level.dat"), &[])];
    for (folder, dimension) in DIMENSIONS {
        let base = world.join(folder);
        for path in files(&base.join("region"), "mca") {
            let label = relative(world, &path);
            jobs.push(job("chunks", &label, path, &[dimension, "minecraft:noise"]));
        }
        for path in files(&base.join("entities"), "mca") {
            jobs.push(job("entities", &relative(world, &path), path, &[]));
        }
        for path in files(&base.join("poi"), "mca") {
            jobs.push(job("poi", &relative(world, &path), path, &[]));
        }
        for path in files(&base.join("data"), "dat") {
            if let Some(kind) = saved_kind(&path) {
                jobs.push(job("saved", &relative(world, &path), path, &[kind]));
            }
        }
    }
    for path in files(&world.join("playerdata"), "dat") {
        jobs.push(job("player", &relative(world, &path), path, &[]));
    }
    jobs
}

fn job(kind: &'static str, label: &str, path: PathBuf, extra: &[&str]) -> Job {
    Job {
        kind,
        label: label.to_owned(),
        path,
        extra: extra.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn relative(world: &Path, path: &Path) -> String {
    path.strip_prefix(world)
        .unwrap_or(path)
        .display()
        .to_string()
}

fn files(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|e| e == extension))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn saved_kind(path: &Path) -> Option<&'static str> {
    let name = path.file_stem()?.to_str()?;
    Some(match name {
        "scoreboard" => "SAVED_DATA_SCOREBOARD",
        "raids" | "raids_end" => "SAVED_DATA_RAIDS",
        "idcounts" => "SAVED_DATA_MAP_INDEX",
        "chunks" => "SAVED_DATA_FORCED_CHUNKS",
        "random_sequences" => "SAVED_DATA_RANDOM_SEQUENCES",
        _ if name.starts_with("map_") => "SAVED_DATA_MAP_DATA",
        _ if name.starts_with("command_storage_") => "SAVED_DATA_COMMAND_STORAGE",
        _ => return None,
    })
}

fn saved_type(kind: &str) -> Ty {
    match kind {
        "SAVED_DATA_SCOREBOARD" => Ty::SavedScoreboard,
        "SAVED_DATA_RAIDS" => Ty::SavedRaids,
        "SAVED_DATA_MAP_INDEX" => Ty::SavedMapIndex,
        "SAVED_DATA_FORCED_CHUNKS" => Ty::SavedTickets,
        "SAVED_DATA_RANDOM_SEQUENCES" => Ty::SavedRandomSequences,
        "SAVED_DATA_MAP_DATA" => Ty::SavedMapData,
        "SAVED_DATA_COMMAND_STORAGE" => Ty::SavedCommandStorage,
        other => panic!("no type for {other}"),
    }
}

pub fn run(job: &Job, out: &mut Vec<String>) {
    match job.kind {
        "level" => {
            let data = compound(read_file(&job.path).get_compound("Data"));
            document(
                &job.label,
                &Tag::Compound(calcite_datafix::upgrade_level(data)),
                out,
            );
        }
        "player" => {
            let data = compound(read_file(&job.path));
            document(
                &job.label,
                &Tag::Compound(calcite_datafix::upgrade_player(data)),
                out,
            );
        }
        "saved" => {
            let data = compound(read_file(&job.path));
            let fixed = calcite_datafix::upgrade_typed(
                saved_type(&job.extra[0]),
                data,
                1343,
                calcite_datafix::CURRENT,
            );
            document(&job.label, &Tag::Compound(fixed), out);
        }
        "chunks" => region(job, Ty::Chunk, -1, out),
        "entities" => region(job, Ty::EntityChunk, -1, out),
        "poi" => region(job, Ty::PoiChunk, 1945, out),
        other => panic!("unknown job {other}"),
    }
}

fn region(job: &Job, root: Ty, default: i32, out: &mut Vec<String>) {
    let (mut file, _) = RegionFile::open(&job.path, Compression::Deflate).expect("open region");
    for z in 0..32 {
        for x in 0..32 {
            let Ok(Some(bytes)) = file.read_chunk(x, z) else {
                continue;
            };
            let chunk = read_named(&bytes, &mut Accounter::unlimited()).expect("chunk nbt");
            if calcite_datafix::data_version(&chunk, default) >= calcite_datafix::CURRENT {
                continue;
            }
            let fixed = match root {
                Ty::Chunk => {
                    calcite_datafix::upgrade_chunk(chunk, &job.extra[0], Some(&job.extra[1]))
                }
                Ty::EntityChunk => calcite_datafix::upgrade_entity_chunk(chunk),
                _ => calcite_datafix::upgrade_poi_chunk(chunk),
            };
            document(
                &format!("{} {x},{z}", job.label),
                &Tag::Compound(fixed),
                out,
            );
        }
    }
}

fn compound(tag: Tag) -> Compound {
    match tag {
        Tag::Compound(data) => data,
        other => panic!("not a compound: {other:?}"),
    }
}

fn read_file(path: &Path) -> Tag {
    let bytes = fs::read(path).expect("read nbt file");
    let mut raw = Vec::new();
    if bytes.starts_with(&[0x1f, 0x8b]) {
        std::io::Read::read_to_end(
            &mut flate2::read::GzDecoder::new(bytes.as_slice()),
            &mut raw,
        )
        .expect("gunzip");
    } else {
        raw = bytes;
    }
    Tag::Compound(read_named(&raw, &mut Accounter::unlimited()).expect("nbt file"))
}

trait GetCompound {
    fn get_compound(&self, key: &str) -> Tag;
}

impl GetCompound for Tag {
    fn get_compound(&self, key: &str) -> Tag {
        match self {
            Tag::Compound(compound) => {
                Tag::Compound(compound.compound(key).cloned().unwrap_or_default())
            }
            _ => Tag::Compound(Default::default()),
        }
    }
}
