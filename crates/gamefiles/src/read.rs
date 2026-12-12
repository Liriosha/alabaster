use std::collections::BTreeMap;
use std::panic;
use std::thread;

use calcite_data::{FeaturePack, GameFiles, PackFile};

use crate::translations;
use crate::zip::{ZipArchive, ZipEntry};

const DATA: &str = "data/";
const FEATURE_PACKS: &str = "data/minecraft/datapacks/";
const METADATA: &str = "pack.mcmeta";
const JSON: &str = ".json";
const STRUCTURES: &str = "structure/";
const STRUCTURE_SUFFIX: &str = ".nbt";
const LANGUAGE: &str = "assets/minecraft/lang/en_us.json";
const DEPRECATED: &str = "assets/minecraft/lang/deprecated.json";

enum Found<'a> {
    Vanilla(PackFile),
    Feature(&'a str, PackFile),
    Metadata(&'a str, &'static str),
    Structure(&'static str, &'static [u8]),
    Language(String),
    Deprecated(String),
}

#[derive(Default)]
struct Feature {
    metadata: Option<&'static str>,
    files: Vec<PackFile>,
}

#[derive(Default)]
struct Namespaces(Vec<&'static str>);

impl Namespaces {
    fn intern(&mut self, name: &str) -> &'static str {
        if let Some(known) = self.0.iter().find(|known| **known == name) {
            return known;
        }
        let leaked: &'static str = name.to_owned().leak();
        self.0.push(leaked);
        leaked
    }
}

pub fn read(jar: Vec<u8>) -> Result<GameFiles, String> {
    let archive = ZipArchive::from_bytes(jar)?;
    let entries: Vec<&ZipEntry> = archive
        .entries()
        .iter()
        .filter(|entry| !entry.is_directory())
        .collect();
    let workers = thread::available_parallelism().map_or(1, usize::from);
    let found: Vec<Result<Vec<Found>, String>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|worker| {
                let (archive, entries) = (&archive, &entries);
                scope.spawn(move || -> Result<Vec<Found>, String> {
                    let mut namespaces = Namespaces::default();
                    let mut found = Vec::new();
                    for entry in entries.iter().skip(worker).step_by(workers) {
                        if let Some(item) = find(archive, entry, &mut namespaces)? {
                            found.push(item);
                        }
                    }
                    Ok(found)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|payload| panic::resume_unwind(payload))
            })
            .collect()
    });
    let mut vanilla = Vec::new();
    let mut features: BTreeMap<&str, Feature> = BTreeMap::new();
    let mut structures = Vec::new();
    let mut language = None;
    let mut deprecated = None;
    for item in found
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
    {
        match item {
            Found::Vanilla(file) => vanilla.push(file),
            Found::Feature(pack, file) => features.entry(pack).or_default().files.push(file),
            Found::Metadata(pack, text) => features.entry(pack).or_default().metadata = Some(text),
            Found::Structure(id, bytes) => structures.push((id, bytes)),
            Found::Language(text) => language = Some(text),
            Found::Deprecated(text) => deprecated = Some(text),
        }
    }
    let language = language.ok_or_else(|| format!("the game jar has no {LANGUAGE}"))?;
    let deprecated = deprecated.ok_or_else(|| format!("the game jar has no {DEPRECATED}"))?;
    vanilla.sort_by(|left, right| (left.namespace, left.path).cmp(&(right.namespace, right.path)));
    structures.sort_by(|left, right| left.0.cmp(right.0));
    let features = features
        .into_iter()
        .filter_map(|(name, mut feature)| {
            feature.files.sort_by(|left, right| {
                (left.namespace, left.path).cmp(&(right.namespace, right.path))
            });
            Some(FeaturePack {
                name: name.to_owned().leak(),
                metadata: feature.metadata?,
                files: feature.files,
            })
        })
        .collect();
    Ok(GameFiles {
        vanilla,
        features,
        structures,
        translations: translations::read(&language, &deprecated)?,
    })
}

fn find<'a>(
    archive: &ZipArchive,
    entry: &'a ZipEntry,
    namespaces: &mut Namespaces,
) -> Result<Option<Found<'a>>, String> {
    let name = entry.name.as_str();
    if let Some(inside) = name.strip_prefix(FEATURE_PACKS) {
        let Some((pack, path)) = inside.split_once('/') else {
            return Ok(None);
        };
        if path == METADATA {
            return Ok(Some(Found::Metadata(pack, text(archive, entry)?.leak())));
        }
        return Ok(
            pack_file(archive, entry, path, namespaces)?.map(|file| Found::Feature(pack, file))
        );
    }
    if let Some(file) = pack_file(archive, entry, name, namespaces)? {
        return Ok(Some(Found::Vanilla(file)));
    }
    if let Some((namespace, structure)) = structure_id(name) {
        let id: &'static str = format!("{namespace}:{structure}").leak();
        return Ok(Some(Found::Structure(id, archive.read(entry)?.leak())));
    }
    Ok(match name {
        LANGUAGE => Some(Found::Language(text(archive, entry)?)),
        DEPRECATED => Some(Found::Deprecated(text(archive, entry)?)),
        _ => None,
    })
}

fn pack_file(
    archive: &ZipArchive,
    entry: &ZipEntry,
    path: &str,
    namespaces: &mut Namespaces,
) -> Result<Option<PackFile>, String> {
    let Some((namespace, path)) = path
        .strip_prefix(DATA)
        .and_then(|inside| inside.split_once('/'))
    else {
        return Ok(None);
    };
    if !path.ends_with(JSON) {
        return Ok(None);
    }
    let text = minified(&text(archive, entry)?);
    Ok(Some(PackFile {
        namespace: namespaces.intern(namespace),
        path: path.to_owned().leak(),
        text: text.leak(),
    }))
}

fn structure_id(name: &str) -> Option<(&str, &str)> {
    let (namespace, path) = name.strip_prefix(DATA)?.split_once('/')?;
    Some((
        namespace,
        path.strip_prefix(STRUCTURES)?
            .strip_suffix(STRUCTURE_SUFFIX)?,
    ))
}

fn text(archive: &ZipArchive, entry: &ZipEntry) -> Result<String, String> {
    String::from_utf8(archive.read(entry)?).map_err(|_| format!("{} is not UTF-8", entry.name))
}

fn minified(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut quoted = false;
    let mut escaped = false;
    for character in text.chars() {
        if quoted {
            out.push(character);
            match (escaped, character) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => quoted = false,
                _ => {}
            }
        } else if !character.is_ascii_whitespace() {
            quoted = character == '"';
            out.push(character);
        }
    }
    out
}
