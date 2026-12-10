use std::io;
use std::path::Path;

use calcite_codec::{DataResult, Fields, boolean, field, int};
use calcite_nbt::{Compound, Tag};

use crate::saved_data::write_saved_data;
use crate::saved_maps::Parsed;

pub const WEATHER_FILE: &str = "weather";

pub struct Weather {
    clear_weather_time: i32,
    rain_time: i32,
    thunder_time: i32,
    raining: bool,
    thundering: bool,
    dirty: bool,
}

impl Weather {
    pub fn load(saved: Option<&Compound>) -> Parsed<Weather> {
        match saved {
            None => Parsed {
                value: Weather::fresh(),
                problem: None,
            },
            Some(saved) => Parsed::of(Weather::decode(saved), Weather::fresh),
        }
    }

    fn fresh() -> Weather {
        Weather {
            clear_weather_time: 0,
            rain_time: 0,
            thunder_time: 0,
            raining: false,
            thundering: false,
            dirty: true,
        }
    }

    fn decode(saved: &Compound) -> DataResult<'_, Weather> {
        let mut fields = Fields::new();
        let clear_weather_time = fields.take(field(saved, "clear_weather_time", int));
        let rain_time = fields.take(field(saved, "rain_time", int));
        let thunder_time = fields.take(field(saved, "thunder_time", int));
        let raining = fields.take(field(saved, "raining", boolean));
        let thundering = fields.take(field(saved, "thundering", boolean));
        fields.finish(|| {
            Some(Weather {
                clear_weather_time: clear_weather_time?,
                rain_time: rain_time?,
                thunder_time: thunder_time?,
                raining: raining?,
                thundering: thundering?,
                dirty: false,
            })
        })
    }

    pub fn clear_weather_time(&self) -> i32 {
        self.clear_weather_time
    }

    pub fn rain_time(&self) -> i32 {
        self.rain_time
    }

    pub fn thunder_time(&self) -> i32 {
        self.thunder_time
    }

    pub fn raining(&self) -> bool {
        self.raining
    }

    pub fn thundering(&self) -> bool {
        self.thundering
    }

    pub fn set(
        &mut self,
        clear_weather_time: i32,
        rain_time: i32,
        thunder_time: i32,
        raining: bool,
        thundering: bool,
    ) {
        self.clear_weather_time = clear_weather_time;
        self.rain_time = rain_time;
        self.thunder_time = thunder_time;
        self.raining = raining;
        self.thundering = thundering;
        self.dirty = true;
    }

    pub fn save_if_dirty(&mut self, folder: &Path) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        self.dirty = false;
        let mut data = Compound::new();
        data.insert(
            "clear_weather_time".to_owned(),
            Tag::Int(self.clear_weather_time),
        );
        data.insert("rain_time".to_owned(), Tag::Int(self.rain_time));
        data.insert("thunder_time".to_owned(), Tag::Int(self.thunder_time));
        data.insert("raining".to_owned(), Tag::Byte(i8::from(self.raining)));
        data.insert(
            "thundering".to_owned(),
            Tag::Byte(i8::from(self.thundering)),
        );
        write_saved_data(folder, WEATHER_FILE, data)
    }
}
