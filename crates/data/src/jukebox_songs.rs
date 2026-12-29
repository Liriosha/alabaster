use std::sync::OnceLock;

pub struct JukeboxSong {
    pub length_in_seconds: f32,
    pub comparator_output: i32,
}

static JUKEBOX_SONGS: OnceLock<Vec<JukeboxSong>> = OnceLock::new();

pub fn install_jukebox_songs(songs: Vec<JukeboxSong>) {
    if JUKEBOX_SONGS.set(songs).is_err() {
        panic!("the jukebox songs are installed once per process");
    }
}

pub fn jukebox_song(id: u32) -> Option<&'static JukeboxSong> {
    JUKEBOX_SONGS
        .get()
        .expect("the world registries are loaded before jukebox songs are read")
        .get(id as usize)
}
