use calcite_data::packets::play::clientbound;

use crate::reader::MAX_STRING;
use crate::writer::{EncodeError, PacketWriter};

const DIRECT_HOLDER: i32 = 0;

pub enum ExplosionSound<'a> {
    Registered(i32),
    Direct(&'a str, Option<f32>),
}

pub struct ExplosionParticle<'a> {
    pub particle: &'a [u8],
    pub scaling: f32,
    pub speed: f32,
    pub weight: i32,
}

pub struct Explode<'a> {
    pub center: [f64; 3],
    pub radius: f32,
    pub block_count: i32,
    pub knockback: Option<[f64; 3]>,
    pub particle: &'a [u8],
    pub sound: ExplosionSound<'a>,
    pub block_particles: &'a [ExplosionParticle<'a>],
    pub play_sound: bool,
}

pub fn explode(explode: &Explode) -> Result<Vec<u8>, EncodeError> {
    let [x, y, z] = explode.center;
    let mut writer = PacketWriter::new(clientbound::EXPLODE);
    writer
        .f64(x)
        .f64(y)
        .f64(z)
        .f32(explode.radius)
        .i32(explode.block_count)
        .bool(explode.knockback.is_some());
    if let Some([x, y, z]) = explode.knockback {
        writer.f64(x).f64(y).f64(z);
    }
    writer.bytes(explode.particle);
    match explode.sound {
        ExplosionSound::Registered(event) => {
            writer.varint(event + 1);
        }
        ExplosionSound::Direct(name, range) => {
            writer
                .varint(DIRECT_HOLDER)
                .utf(name, MAX_STRING)?
                .bool(range.is_some());
            if let Some(range) = range {
                writer.f32(range);
            }
        }
    }
    writer.varint(explode.block_particles.len() as i32);
    for particle in explode.block_particles {
        writer
            .bytes(particle.particle)
            .f32(particle.scaling)
            .f32(particle.speed)
            .varint(particle.weight);
    }
    Ok(writer.bool(explode.play_sound).finish())
}
