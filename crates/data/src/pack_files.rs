use std::sync::OnceLock;

#[derive(Debug)]
pub struct PackFile {
    pub namespace: &'static str,
    pub path: &'static str,
    pub text: &'static str,
}

pub struct FeaturePack {
    pub name: &'static str,
    pub metadata: &'static str,
    pub files: Vec<PackFile>,
}

pub struct GameFiles {
    pub vanilla: Vec<PackFile>,
    pub features: Vec<FeaturePack>,
    pub structures: Vec<(&'static str, &'static [u8])>,
    pub translations: Vec<(&'static str, &'static str)>,
}

static GAME_FILES: OnceLock<GameFiles> = OnceLock::new();

pub fn install_game_files(files: GameFiles) {
    let _ = GAME_FILES.set(files);
}

pub(crate) fn game_files() -> &'static GameFiles {
    GAME_FILES
        .get()
        .expect("the vanilla game files are installed before anything reads them")
}

pub fn vanilla_pack_files() -> &'static [PackFile] {
    &game_files().vanilla
}

pub fn feature_packs() -> &'static [FeaturePack] {
    &game_files().features
}

pub fn vanilla_structure(id: &str) -> Option<&'static [u8]> {
    let structures = &game_files().structures;
    structures
        .binary_search_by(|(known, _)| (*known).cmp(id))
        .ok()
        .map(|index| structures[index].1)
}

pub fn vanilla_structure_names() -> impl Iterator<Item = &'static str> {
    game_files().structures.iter().map(|(id, _)| *id)
}
