use std::io;

const MAGIC: &[u8; 8] = b"LZ4Block";
const HEADER: usize = MAGIC.len() + 13;
const METHOD_RAW: u8 = 0x10;
const METHOD_LZ4: u8 = 0x20;
const BLOCK_SIZE: usize = 1 << 16;
const LEVEL_BASE: u32 = 10;
const CHECKSUM_SEED: u32 = 0x9747_b28c;
const CHECKSUM_MASK: u32 = 0x0fff_ffff;
const MIN_MATCH: usize = 4;
const MIN_LENGTH: usize = 13;
const MF_LIMIT: usize = 12;
const LAST_LITERALS: usize = 5;
const HASH_LOG_64K: u32 = 13;
const SKIP_STRENGTH: u32 = 6;
const LENGTH_MASK: usize = 15;
const HASH_PRIME: u32 = 0x9e37_79b1;
const PRIME_1: u32 = 0x9e37_79b1;
const PRIME_2: u32 = 0x85eb_ca77;
const PRIME_3: u32 = 0xc2b2_ae3d;
const PRIME_4: u32 = 0x27d4_eb2f;
const PRIME_5: u32 = 0x1656_67b1;

pub fn decompress(mut data: &[u8], out: &mut Vec<u8>) -> io::Result<()> {
    loop {
        if data.len() < HEADER || &data[..MAGIC.len()] != MAGIC {
            return Err(corrupted());
        }
        let method = data[MAGIC.len()] & 0xf0;
        let compressed = read_length(data, MAGIC.len() + 1)?;
        let original = read_length(data, MAGIC.len() + 5)?;
        let check = u32::from_le_bytes(
            data[MAGIC.len() + 9..HEADER]
                .try_into()
                .expect("four bytes"),
        );
        if original == 0 && compressed == 0 {
            return if check == 0 { Ok(()) } else { Err(corrupted()) };
        }
        let body = data
            .get(HEADER..HEADER + compressed)
            .ok_or_else(corrupted)?;
        let start = out.len();
        match method {
            METHOD_RAW if compressed == original => out.extend_from_slice(body),
            METHOD_LZ4 => decompress_block(body, original, out)?,
            _ => return Err(corrupted()),
        }
        if out.len() - start != original || xxhash32(&out[start..]) & CHECKSUM_MASK != check {
            return Err(corrupted());
        }
        data = &data[HEADER + compressed..];
    }
}

pub fn compress(data: &[u8], out: &mut Vec<u8>) {
    let mut compressed = Vec::with_capacity(BLOCK_SIZE);
    for block in data.chunks(BLOCK_SIZE) {
        let check = xxhash32(block) & CHECKSUM_MASK;
        compressed.clear();
        compress_block(block, &mut compressed);
        if compressed.len() < block.len() {
            write_header(out, METHOD_LZ4, compressed.len(), block.len(), check);
            out.extend_from_slice(&compressed);
        } else {
            write_header(out, METHOD_RAW, block.len(), block.len(), check);
            out.extend_from_slice(block);
        }
    }
    write_header(out, METHOD_RAW, 0, 0, 0);
}

fn compress_block(src: &[u8], out: &mut Vec<u8>) {
    let mut anchor = 0;
    if src.len() >= MIN_LENGTH {
        anchor = compress_sequences(src, out);
    }
    write_token_literals(&src[anchor..], out);
}

fn compress_sequences(src: &[u8], out: &mut Vec<u8>) -> usize {
    let match_limit = src.len() - MF_LIMIT;
    let copy_limit = src.len() - LAST_LITERALS;
    let mut table = vec![0u16; 1 << HASH_LOG_64K];
    let mut anchor = 0;
    let mut pos = 1;
    loop {
        let Some((found, candidate)) = find_match(src, &mut table, pos, match_limit) else {
            return anchor;
        };
        let back = common_bytes_backward(src, candidate, found, anchor);
        let (mut pos_now, mut reference) = (found - back, candidate - back);
        let mut token = out.len();
        write_token_literals(&src[anchor..pos_now], out);
        loop {
            out.extend_from_slice(&((pos_now - reference) as u16).to_le_bytes());
            pos_now += MIN_MATCH;
            reference += MIN_MATCH;
            let length = common_bytes(src, reference, pos_now, copy_limit);
            pos_now += length;
            write_match_length(length, token, out);
            if pos_now > match_limit {
                return pos_now;
            }
            table[hash64k(read_word(src, pos_now - 2))] = (pos_now - 2) as u16;
            let slot = hash64k(read_word(src, pos_now));
            reference = usize::from(table[slot]);
            table[slot] = pos_now as u16;
            if read_word(src, pos_now) != read_word(src, reference) {
                anchor = pos_now;
                pos = pos_now + 1;
                break;
            }
            token = out.len();
            out.push(0);
        }
    }
}

fn find_match(
    src: &[u8],
    table: &mut [u16],
    start: usize,
    match_limit: usize,
) -> Option<(usize, usize)> {
    let mut forward = start;
    let mut step = 1;
    let mut searches = 1usize << SKIP_STRENGTH;
    loop {
        let pos = forward;
        forward += step;
        step = searches >> SKIP_STRENGTH;
        searches += 1;
        if forward > match_limit {
            return None;
        }
        let slot = hash64k(read_word(src, pos));
        let candidate = usize::from(table[slot]);
        table[slot] = pos as u16;
        if read_word(src, candidate) == read_word(src, pos) {
            return Some((pos, candidate));
        }
    }
}

fn hash64k(word: u32) -> usize {
    (word.wrapping_mul(HASH_PRIME) >> (32 - HASH_LOG_64K)) as usize
}

fn read_word(src: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(src[at..at + 4].try_into().expect("four bytes"))
}

fn common_bytes_backward(src: &[u8], mut reference: usize, mut pos: usize, anchor: usize) -> usize {
    let mut count = 0;
    while reference > 0 && pos > anchor {
        reference -= 1;
        pos -= 1;
        if src[reference] != src[pos] {
            break;
        }
        count += 1;
    }
    count
}

fn common_bytes(src: &[u8], reference: usize, pos: usize, limit: usize) -> usize {
    src[pos..limit]
        .iter()
        .zip(&src[reference..])
        .take_while(|(a, b)| a == b)
        .count()
}

fn write_token_literals(literals: &[u8], out: &mut Vec<u8>) {
    let run = literals.len();
    if run >= LENGTH_MASK {
        out.push((LENGTH_MASK << 4) as u8);
        write_length(run - LENGTH_MASK, out);
    } else {
        out.push((run << 4) as u8);
    }
    out.extend_from_slice(literals);
}

fn write_match_length(length: usize, token: usize, out: &mut Vec<u8>) {
    if length >= LENGTH_MASK {
        out[token] |= LENGTH_MASK as u8;
        write_length(length - LENGTH_MASK, out);
    } else {
        out[token] |= length as u8;
    }
}

fn write_length(mut length: usize, out: &mut Vec<u8>) {
    while length >= 255 {
        out.push(255);
        length -= 255;
    }
    out.push(length as u8);
}

fn write_header(out: &mut Vec<u8>, method: u8, compressed: usize, original: usize, check: u32) {
    let level = 32 - (BLOCK_SIZE as u32 - 1).leading_zeros() - LEVEL_BASE;
    out.extend_from_slice(MAGIC);
    out.push(method | level as u8);
    out.extend_from_slice(&(compressed as u32).to_le_bytes());
    out.extend_from_slice(&(original as u32).to_le_bytes());
    out.extend_from_slice(&check.to_le_bytes());
}

fn read_length(data: &[u8], at: usize) -> io::Result<usize> {
    let length = i32::from_le_bytes(data[at..at + 4].try_into().expect("four bytes"));
    usize::try_from(length).map_err(|_| corrupted())
}

fn decompress_block(mut input: &[u8], original: usize, out: &mut Vec<u8>) -> io::Result<()> {
    let start = out.len();
    loop {
        let (&token, rest) = input.split_first().ok_or_else(corrupted)?;
        input = rest;
        let literals = extended_length(usize::from(token >> 4), &mut input)?;
        let (copied, rest) = input.split_at_checked(literals).ok_or_else(corrupted)?;
        out.extend_from_slice(copied);
        input = rest;
        if out.len() - start >= original {
            return if input.is_empty() {
                Ok(())
            } else {
                Err(corrupted())
            };
        }
        let (offset, rest) = input.split_at_checked(2).ok_or_else(corrupted)?;
        input = rest;
        let offset = usize::from(u16::from_le_bytes([offset[0], offset[1]]));
        let length = extended_length(usize::from(token & 15), &mut input)? + MIN_MATCH;
        if offset == 0 || offset > out.len() - start {
            return Err(corrupted());
        }
        let from = out.len() - offset;
        for index in 0..length {
            out.push(out[from + index]);
        }
    }
}

fn extended_length(mut length: usize, input: &mut &[u8]) -> io::Result<usize> {
    if length != 15 {
        return Ok(length);
    }
    loop {
        let (&byte, rest) = input.split_first().ok_or_else(corrupted)?;
        *input = rest;
        length += usize::from(byte);
        if byte != 255 {
            return Ok(length);
        }
    }
}

fn xxhash32(data: &[u8]) -> u32 {
    let round = |acc: u32, lane: u32| {
        acc.wrapping_add(lane.wrapping_mul(PRIME_2))
            .rotate_left(13)
            .wrapping_mul(PRIME_1)
    };
    let (stripes, tail) = data.as_chunks::<16>();
    let mut hash = if stripes.is_empty() {
        CHECKSUM_SEED.wrapping_add(PRIME_5)
    } else {
        let mut lanes = [
            CHECKSUM_SEED.wrapping_add(PRIME_1).wrapping_add(PRIME_2),
            CHECKSUM_SEED.wrapping_add(PRIME_2),
            CHECKSUM_SEED,
            CHECKSUM_SEED.wrapping_sub(PRIME_1),
        ];
        for stripe in stripes {
            let (words, _) = stripe.as_chunks::<4>();
            for (lane, word) in lanes.iter_mut().zip(words) {
                *lane = round(*lane, u32::from_le_bytes(*word));
            }
        }
        lanes[0]
            .rotate_left(1)
            .wrapping_add(lanes[1].rotate_left(7))
            .wrapping_add(lanes[2].rotate_left(12))
            .wrapping_add(lanes[3].rotate_left(18))
    };
    hash = hash.wrapping_add(data.len() as u32);
    let (words, bytes) = tail.as_chunks::<4>();
    for word in words {
        hash = hash
            .wrapping_add(u32::from_le_bytes(*word).wrapping_mul(PRIME_3))
            .rotate_left(17)
            .wrapping_mul(PRIME_4);
    }
    for &byte in bytes {
        hash = hash
            .wrapping_add(u32::from(byte).wrapping_mul(PRIME_5))
            .rotate_left(11)
            .wrapping_mul(PRIME_1);
    }
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(PRIME_2);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(PRIME_3);
    hash ^ (hash >> 16)
}

fn corrupted() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Stream is corrupted")
}
