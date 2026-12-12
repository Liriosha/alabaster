use std::io::Write;
use std::path::{Path, PathBuf};
use std::{fs, io};

use calcite_nbt::{Accounter, Compound, Oversized, Tag, write_named};
use flate2::Compression;
use flate2::write::GzEncoder;

use crate::DATA_VERSION;
use crate::nbt_file::{FileError, read_nbt_file};
use calcite_data::identifier;

const NAMESPACE: &str = "minecraft";

#[derive(Clone)]
pub struct Dimension {
    pub name: String,
    pub dimension_type: Option<String>,
    pub generator: String,
    pub noise_settings: Option<String>,
    pub generator_settings: Option<Compound>,
    pub biome_source: Option<Compound>,
    pub stem: Compound,
}

pub struct WorldGenSettings {
    pub seed: i64,
    pub generate_structures: bool,
    pub bonus_chest: bool,
    pub legacy_custom_options: Option<String>,
    pub dimensions: Vec<Dimension>,
}

pub enum SavedDataError {
    Missing(&'static str),
    Unreadable(&'static str, FileError),
}

pub(crate) fn saved_data_path(folder: &Path, namespace: &str, name: &str) -> PathBuf {
    folder.join(namespace).join(format!("{name}.dat"))
}

pub enum SavedFile {
    Missing,
    Unreadable(FileError),
    Read(Option<Tag>),
}

pub fn read_saved_file(folder: &Path, namespace: &str, name: &str) -> SavedFile {
    let path = saved_data_path(folder, namespace, name);
    match read_nbt_file(&path, Accounter::unlimited()) {
        Ok(None) => SavedFile::Missing,
        Ok(Some(root)) => {
            let relative = format!("{namespace}/{name}");
            SavedFile::Read(
                calcite_datafix::upgrade_saved_data(&relative, root)
                    .get("data")
                    .cloned(),
            )
        }
        Err(error) => SavedFile::Unreadable(error),
    }
}

pub fn write_saved_data(folder: &Path, name: &str, data: Compound) -> io::Result<()> {
    write_named_saved_data(folder, NAMESPACE, name, data).map(|_| ())
}

pub fn write_named_saved_data(
    folder: &Path,
    namespace: &str,
    name: &str,
    data: Compound,
) -> io::Result<Vec<Oversized>> {
    let mut root = Compound::new();
    root.insert("data".to_owned(), Tag::Compound(data));
    root.insert("DataVersion".to_owned(), Tag::Int(DATA_VERSION));
    let mut raw = Vec::new();
    let oversized = write_named(&root.into_java_order(), &mut raw);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&raw)?;
    let path = saved_data_path(folder, namespace, name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, encoder.finish()?)?;
    Ok(oversized)
}

const WORLD_GEN_SETTINGS: &str = "world_gen_settings";

impl Dimension {
    pub fn from_stem(name: &str, stem: &Compound) -> Option<Dimension> {
        let generator = stem.compound("generator")?;
        Some(Dimension {
            name: identifier::parse(name)?,
            dimension_type: match stem.get("type")? {
                Tag::String(name) => Some(identifier::parse(name)?),
                Tag::Compound(_) => None,
                _ => return None,
            },
            generator: identifier::parse(generator.string("type")?)?,
            noise_settings: generator.string("settings").and_then(identifier::parse),
            generator_settings: generator.compound("settings").cloned(),
            biome_source: generator.compound("biome_source").cloned(),
            stem: stem.clone(),
        })
    }
}

impl WorldGenSettings {
    pub fn load(folder: &Path) -> Result<WorldGenSettings, SavedDataError> {
        let path = saved_data_path(folder, NAMESPACE, WORLD_GEN_SETTINGS);
        let root = read_nbt_file(&path, Accounter::unlimited())
            .map_err(|error| SavedDataError::Unreadable(WORLD_GEN_SETTINGS, error))?;
        let settings = root
            .ok_or(SavedDataError::Missing(WORLD_GEN_SETTINGS))?
            .compound("data")
            .cloned()
            .unwrap_or_default();
        let dimensions = settings
            .compound("dimensions")
            .map(|dimensions| {
                dimensions
                    .iter()
                    .filter_map(|(name, stem)| match stem {
                        Tag::Compound(stem) => Dimension::from_stem(name, stem),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(WorldGenSettings {
            seed: settings.long("seed").unwrap_or(0),
            generate_structures: settings.boolean("generate_structures").unwrap_or(true),
            bonus_chest: settings.boolean("bonus_chest").unwrap_or(false),
            legacy_custom_options: settings.string("legacy_custom_options").map(str::to_owned),
            dimensions,
        })
    }

    pub fn save(&self, folder: &Path) -> io::Result<()> {
        let mut dimensions = Compound::new();
        for dimension in &self.dimensions {
            dimensions.insert(
                dimension.name.clone(),
                Tag::Compound(dimension.stem.clone()),
            );
        }
        let mut settings = Compound::new();
        settings.insert(
            "bonus_chest".to_owned(),
            Tag::Byte(i8::from(self.bonus_chest)),
        );
        settings.insert("dimensions".to_owned(), Tag::Compound(dimensions));
        settings.insert(
            "generate_structures".to_owned(),
            Tag::Byte(i8::from(self.generate_structures)),
        );
        settings.insert("seed".to_owned(), Tag::Long(self.seed));
        if let Some(options) = &self.legacy_custom_options {
            settings.insert(
                "legacy_custom_options".to_owned(),
                Tag::String(options.clone()),
            );
        }
        write_saved_data(folder, WORLD_GEN_SETTINGS, settings)
    }
}
