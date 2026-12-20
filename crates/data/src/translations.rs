use crate::pack_files::game_files;

pub fn translation(key: &str) -> Option<&'static str> {
    let translations = &game_files().translations;
    translations
        .binary_search_by(|(known, _)| (*known).cmp(key))
        .ok()
        .map(|index| translations[index].1)
}
