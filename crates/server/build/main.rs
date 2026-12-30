use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

use calcite_mark::Mark;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use jiff::Timestamp;
use serde::Deserialize;

const SETTINGS: &str = "data/server.toml";
const ICON_FILE: &str = "calcite.ico";
const RESOURCE_SCRIPT: &str = "calcite.rc";
const RESOURCE_OBJECT: &str = "calcite-resources.o";
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
const PNG_RGBA: [u8; 5] = [8, 6, 0, 0, 0];
const PNG_NO_FILTER: u8 = 0;
const RGBA: usize = 4;
const ICON_TYPE: u16 = 1;
const ICON_HEADER: usize = 6;
const ICON_ENTRY: usize = 16;
const ICON_PLANES: u16 = 1;
const ICON_BITS: u16 = 32;
const ICON_FULL_SIDE: u32 = 256;

#[derive(Deserialize)]
struct Settings {
    gui: Gui,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Gui {
    file_icon_pixels: Vec<u32>,
    mark: Mark,
}

fn main() -> Result<(), String> {
    let output = Command::new("git")
        .args(&["rev-parse", "--short", "HEAD"])
        .output()
        .unwrap();
    let git_hash = String::from_utf8(output.stdout).unwrap();
    println!("cargo:rustc-env=GIT_HASH={}", git_hash);

    let build_time = format!("{}", Timestamp::now().strftime("%Y-%m-%dT%H:%M:%S%:z"));
    println!("cargo:rustc-env=BUILD_TIME={}", build_time);

    println!("cargo:rerun-if-changed={SETTINGS}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    let text = fs::read_to_string(SETTINGS).map_err(|error| format!("{SETTINGS}: {error}"))?;
    let gui = toml::from_str::<Settings>(&text)
        .map_err(|error| format!("{SETTINGS}: {error}"))?
        .gui;
    gui.mark.validate()?;
    for &pixels in &gui.file_icon_pixels {
        calcite_mark::validate_pixels(pixels)?;
    }
    let out = PathBuf::from(env::var("OUT_DIR").map_err(|error| format!("OUT_DIR: {error}"))?);
    fs::write(out.join(ICON_FILE), icon(&gui.mark, &gui.file_icon_pixels)?)
        .map_err(|error| format!("{ICON_FILE}: {error}"))?;
    fs::write(
        out.join(RESOURCE_SCRIPT),
        format!("1 ICON \"{ICON_FILE}\"\n"),
    )
    .map_err(|error| format!("{RESOURCE_SCRIPT}: {error}"))?;
    let arch = env::var("CARGO_CFG_TARGET_ARCH")
        .map_err(|error| format!("CARGO_CFG_TARGET_ARCH: {error}"))?;
    let windres = format!("{arch}-w64-mingw32-windres");
    let status = Command::new(&windres)
        .current_dir(&out)
        .args([RESOURCE_SCRIPT, "-O", "coff", "-o", RESOURCE_OBJECT])
        .status()
        .map_err(|error| format!("{windres}: {error}"))?;
    if !status.success() {
        return Err(format!("{windres} failed: {status}"));
    }
    println!(
        "cargo:rustc-link-arg-bins={}",
        out.join(RESOURCE_OBJECT).display()
    );
    Ok(())
}

fn icon(mark: &Mark, sizes: &[u32]) -> Result<Vec<u8>, String> {
    let images = sizes
        .iter()
        .map(|&pixels| png(pixels, &mark.rgba(pixels)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    for field in [0, ICON_TYPE, sizes.len() as u16] {
        out.extend(field.to_le_bytes());
    }
    let mut offset = ICON_HEADER + ICON_ENTRY * sizes.len();
    for (&pixels, image) in sizes.iter().zip(&images) {
        let side = if pixels >= ICON_FULL_SIDE {
            0
        } else {
            pixels as u8
        };
        out.extend([side, side, 0, 0]);
        out.extend(ICON_PLANES.to_le_bytes());
        out.extend(ICON_BITS.to_le_bytes());
        out.extend((image.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    for image in images {
        out.extend(image);
    }
    Ok(out)
}

fn png(pixels: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut raw = Vec::with_capacity(rgba.len() + pixels as usize);
    for line in rgba.chunks_exact(pixels as usize * RGBA) {
        raw.push(PNG_NO_FILTER);
        raw.extend_from_slice(line);
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(&raw)
        .map_err(|error| format!("icon: {error}"))?;
    let data = encoder.finish().map_err(|error| format!("icon: {error}"))?;
    let mut header = Vec::new();
    header.extend(pixels.to_be_bytes());
    header.extend(pixels.to_be_bytes());
    header.extend(PNG_RGBA);
    let mut out = PNG_SIGNATURE.to_vec();
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &data);
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(kind);
    hasher.update(data);
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);
    out.extend(hasher.finalize().to_be_bytes());
}
