use super::super::blocks::Pos;

const TARGETS: usize = 256;
const MAX_CHUNK_READS: u32 = 16;
const REACH: i32 = 2;
const SPAN: i32 = REACH * 2 + 1;

type ChunkPos = (i32, i32);

#[derive(Clone, Copy)]
pub(super) struct ReadChunks {
    origin: ChunkPos,
    steps: u64,
    count: u32,
}

impl ReadChunks {
    pub(super) fn around([x, _, z]: Pos) -> ReadChunks {
        ReadChunks {
            origin: (x >> 4, z >> 4),
            steps: 0,
            count: 0,
        }
    }

    fn step(self, (x, z): ChunkPos) -> Option<u64> {
        let (x, z) = (x - self.origin.0 + 1, z - self.origin.1 + 1);
        ((0..3).contains(&x) && (0..3).contains(&z)).then_some((x * 3 + z) as u64)
    }

    pub(super) fn ends_at(self, chunk: ChunkPos) -> bool {
        self.count > 0 && self.step(chunk) == Some(self.steps >> ((self.count - 1) * 4) & 15)
    }

    pub(super) fn add(&mut self, chunk: ChunkPos) -> bool {
        match self.step(chunk) {
            Some(step) if self.count < MAX_CHUNK_READS => {
                self.steps |= step << (self.count * 4);
                self.count += 1;
                true
            }
            _ => false,
        }
    }

    pub(super) fn chunks(self) -> impl Iterator<Item = ChunkPos> {
        (0..self.count).map(move |index| {
            let step = (self.steps >> (index * 4) & 15) as i32;
            (self.origin.0 + step / 3 - 1, self.origin.1 + step % 3 - 1)
        })
    }
}

pub(super) fn read_bit(center: Pos, read: Pos) -> Option<u128> {
    let [x, y, z] = [
        read[0] - center[0],
        read[1] - center[1],
        read[2] - center[2],
    ];
    (x.abs() + y.abs() + z.abs() <= REACH)
        .then(|| 1 << (((x + REACH) * SPAN + y + REACH) * SPAN + z + REACH))
}

#[derive(Clone, Copy)]
pub(super) struct Target {
    pos: Pos,
    rewrites: u64,
    target: u8,
    read: u128,
    chunks: ReadChunks,
}

pub(super) struct Targets {
    known: Box<[Target]>,
    newest: u64,
}

impl Default for Targets {
    fn default() -> Targets {
        let empty = Target {
            pos: [0; 3],
            rewrites: 0,
            target: 0,
            read: 0,
            chunks: ReadChunks::around([0; 3]),
        };
        Targets {
            known: vec![empty; TARGETS].into(),
            newest: 0,
        }
    }
}

impl Targets {
    pub(super) fn known(&self, pos: Pos, rewrites: u64) -> Option<Target> {
        let known = self.known[slot(pos)];
        (known.rewrites == rewrites && known.pos == pos).then_some(known)
    }

    pub(super) fn remember(
        &mut self,
        pos: Pos,
        rewrites: u64,
        target: i32,
        read: u128,
        chunks: ReadChunks,
    ) {
        self.restore(Target {
            pos,
            rewrites,
            target: target as u8,
            read,
            chunks,
        });
    }

    pub(super) fn restore(&mut self, target: Target) {
        self.newest = target.rewrites;
        self.known[slot(target.pos)] = target;
    }

    pub(super) fn written(&mut self, block: Pos, rewrites: u64) {
        if self.newest != rewrites {
            return;
        }
        let mixed = mix(block);
        for x in -REACH..=REACH {
            for y in x.abs() - REACH..=REACH - x.abs() {
                let reach = REACH - x.abs() - y.abs();
                for z in -reach..=reach {
                    let pos = [block[0] + x, block[1] + y, block[2] + z];
                    let known = &mut self.known[slot_of(mixed.wrapping_add(mix([x, y, z])))];
                    let bit = 1 << (((REACH - x) * SPAN + REACH - y) * SPAN + REACH - z);
                    if known.pos == pos && known.read & bit != 0 {
                        known.rewrites = 0;
                    }
                }
            }
        }
    }
}

impl Target {
    pub(super) fn strength(self) -> i32 {
        i32::from(self.target)
    }

    pub(super) fn chunks(self) -> impl Iterator<Item = ChunkPos> {
        self.chunks.chunks()
    }
}

fn mix([x, y, z]: Pos) -> u32 {
    (x as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((z as u32).wrapping_mul(0x85EB_CA77))
        .wrapping_add((y as u32).wrapping_mul(0xC2B2_AE3D))
}

fn slot_of(mixed: u32) -> usize {
    (mixed >> 24) as usize % TARGETS
}

fn slot(pos: Pos) -> usize {
    slot_of(mix(pos))
}
