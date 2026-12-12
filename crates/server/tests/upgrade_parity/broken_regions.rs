use std::fs;
use std::io::Write;
use std::path::Path;

use calcite_anvil::{Compression as RegionCompression, RegionFile};
use flate2::Compression;
use flate2::write::ZlibEncoder;

const SECTOR: usize = 4096;
const FIRST_SECTOR: usize = 2;
const CHUNKS: usize = 1024;
const DEFLATE: u8 = 2;
const CUSTOM: u8 = 127;
const EXTERNAL: u8 = 128;
const UNKNOWN: u8 = 9;
const CUSTOM_NAME: &str = "sharp:custom";
const TRUNCATED_HEADER_BYTES: usize = 100;
const OVERSIZED_STREAM: i32 = 5000;
const MIXED_STREAM: i32 = 10;
const OLD_REGIONS: &str = "region";

struct Region {
    offsets: Vec<u32>,
    body: Vec<u8>,
}

impl Region {
    fn new() -> Region {
        Region {
            offsets: vec![0; CHUNKS],
            body: Vec::new(),
        }
    }

    fn put(&mut self, index: usize, data: &[u8], sectors: usize) {
        let sector = FIRST_SECTOR + self.body.len() / SECTOR;
        self.body.extend_from_slice(data);
        self.body
            .resize((sector - FIRST_SECTOR + sectors) * SECTOR, 0);
        self.set(index, sector, sectors);
    }

    fn set(&mut self, index: usize, sector: usize, sectors: usize) {
        self.offsets[index] = ((sector as u32) << 8) | sectors as u32;
    }

    fn bytes(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = self
            .offsets
            .iter()
            .flat_map(|offset| offset.to_be_bytes())
            .collect();
        bytes.resize(FIRST_SECTOR * SECTOR, 0);
        bytes.extend_from_slice(&self.body);
        bytes
    }
}

pub fn add(world: &Path) {
    let folder = world.join(OLD_REGIONS);
    let chunk = valid_chunk(&folder);
    let sectors = chunk.len().div_ceil(SECTOR);
    for (name, bytes) in [
        ("r.20.20.mca", truncated_header()),
        ("r.21.21.mca", broken_entries(&chunk, sectors)),
        ("r.22.22.mca", truncated_stream(&chunk, sectors)),
        ("r.23.23.mca", custom_compression()),
    ] {
        fs::write(folder.join(name), bytes).expect("the region folder is writable");
    }
}

fn valid_chunk(folder: &Path) -> Vec<u8> {
    let mut files: Vec<_> = fs::read_dir(folder)
        .expect("the old world has regions")
        .flatten()
        .map(|entry| entry.path())
        .collect();
    files.sort();
    for path in files {
        let Ok((mut region, _)) = RegionFile::open(&path, RegionCompression::Deflate) else {
            continue;
        };
        for index in 0..CHUNKS as i32 {
            if let Ok(Some(nbt)) = region.read_chunk(index % 32, index / 32) {
                let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(&nbt).expect("zlib writes to memory");
                return stream(DEFLATE, &encoder.finish().expect("zlib finishes"));
            }
        }
    }
    panic!("the old world has no chunk in {}", folder.display());
}

fn stream(version: u8, data: &[u8]) -> Vec<u8> {
    let mut bytes = ((data.len() + 1) as i32).to_be_bytes().to_vec();
    bytes.push(version);
    bytes.extend_from_slice(data);
    bytes
}

fn declared(length: i32, version: u8) -> Vec<u8> {
    let mut bytes = length.to_be_bytes().to_vec();
    bytes.push(version);
    bytes
}

fn truncated_header() -> Vec<u8> {
    let mut region = Region::new();
    region.set(0, 5, 1);
    region.set(1, 1, 1);
    region.set(2, 3, 0);
    let mut bytes = region.bytes();
    bytes.truncate(TRUNCATED_HEADER_BYTES);
    bytes
}

fn broken_entries(chunk: &[u8], sectors: usize) -> Vec<u8> {
    let mut region = Region::new();
    region.put(0, chunk, sectors);
    region.set(1, 1, 1);
    region.set(2, FIRST_SECTOR, 0);
    region.set(3, 1000, 1);
    region.put(4, &declared(10, UNKNOWN), 1);
    region.put(5, &declared(0, DEFLATE), 1);
    region.put(6, &declared(1, DEFLATE | EXTERNAL), 1);
    region.put(7, &declared(OVERSIZED_STREAM, DEFLATE), 1);
    region.put(8, &declared(MIXED_STREAM, DEFLATE | EXTERNAL), 1);
    region.bytes()
}

fn truncated_stream(chunk: &[u8], sectors: usize) -> Vec<u8> {
    let mut region = Region::new();
    region.put(0, chunk, sectors);
    region.put(32, &declared(OVERSIZED_STREAM, DEFLATE), 2);
    let mut bytes = region.bytes();
    bytes.truncate(bytes.len() - 2 * SECTOR + TRUNCATED_HEADER_BYTES);
    bytes
}

fn custom_compression() -> Vec<u8> {
    let mut name = (CUSTOM_NAME.len() as u16).to_be_bytes().to_vec();
    name.extend_from_slice(CUSTOM_NAME.as_bytes());
    let mut region = Region::new();
    region.put(0, &stream(CUSTOM, &name), 1);
    region.bytes()
}
