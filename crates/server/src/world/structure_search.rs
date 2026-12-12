use std::sync::Arc;

use calcite_structures::StructureState;
use calcite_structures::definition::structure_sets;
use calcite_structures::locate::{is_random_spread, locate_pos, ring_candidates};
use calcite_structures::placement::passes_frequency;

use super::Level;
use super::blocks::Pos;
use super::chunk_map::{ChunkPos, ChunkStatus};
use super::structure_check::{Presence, StartQuery, stored_starts_fixed};
use super::structures::SharedStart;

const RING_LOCATE_Y: i32 = 32;
const CHUNK_CENTER: i32 = 8;

struct Scan<'a> {
    set: usize,
    structures: Vec<usize>,
    state: &'a StructureState,
}

pub type Located = (Pos, usize);

struct Nearest {
    found: Option<Located>,
    distance: f64,
}

impl Nearest {
    fn offer(&mut self, origin: Pos, found: Located) {
        let distance = dist_sqr(origin, found.0);
        if distance < self.distance {
            self.distance = distance;
            self.found = Some(found);
        }
    }
}

impl Level {
    pub fn find_nearest_map_structure(
        &mut self,
        structures: &[usize],
        origin: Pos,
        radius: i32,
        create_reference: bool,
    ) -> Option<Located> {
        let noise = self.generator.worldgen()?;
        self.link.as_ref()?;
        let noise = Arc::clone(noise);
        let state = noise.structure_state()?;
        let mut scans: Vec<Scan> = Vec::new();
        for &structure in structures {
            for &set in state.placements_for(structure) {
                match scans.iter_mut().find(|scan| scan.set == set) {
                    Some(scan) if !scan.structures.contains(&structure) => {
                        scan.structures.push(structure)
                    }
                    Some(_) => {}
                    None => scans.push(Scan {
                        set,
                        structures: vec![structure],
                        state,
                    }),
                }
            }
        }
        let mut nearest = Nearest {
            found: None,
            distance: f64::MAX,
        };
        let (spread, rings): (Vec<Scan>, Vec<Scan>) = scans
            .into_iter()
            .partition(|scan| is_random_spread(scan.set));
        for scan in &rings {
            if let Some(found) = self.nearest_in_rings(scan, origin, create_reference) {
                nearest.offer(origin, found);
            }
        }
        if spread.is_empty() {
            return nearest.found;
        }
        let center = [origin[0] >> 4, origin[2] >> 4];
        for ring in 0..=radius {
            let mut found_something = false;
            for scan in &spread {
                let candidates = ring_candidates(scan.set, scan.state.seed(), center, ring);
                if let Some(found) = candidates
                    .into_iter()
                    .find_map(|[x, z]| self.structure_generating_at(scan, (x, z), create_reference))
                {
                    found_something = true;
                    nearest.offer(origin, found);
                }
            }
            if found_something {
                return nearest.found;
            }
        }
        nearest.found
    }

    fn nearest_in_rings(
        &mut self,
        scan: &Scan,
        origin: Pos,
        create_reference: bool,
    ) -> Option<Located> {
        let rings = scan
            .state
            .rings(scan.set)
            .expect("every possible concentric rings placement has its ring positions");
        let mut closest: Option<(Located, f64)> = None;
        for &[x, z] in &rings.positions {
            let center = [
                (x << 4) + CHUNK_CENTER,
                RING_LOCATE_Y,
                (z << 4) + CHUNK_CENTER,
            ];
            let distance = dist_sqr(center, origin);
            if closest.is_none_or(|(_, best)| distance < best)
                && let Some(found) = self.structure_generating_at(scan, (x, z), create_reference)
            {
                closest = Some((found, distance));
            }
        }
        closest.map(|(found, _)| found)
    }

    fn structure_generating_at(
        &mut self,
        scan: &Scan,
        chunk: ChunkPos,
        create_reference: bool,
    ) -> Option<Located> {
        for &structure in &scan.structures {
            let presence = self.structure_presence(scan, chunk, structure, create_reference);
            if presence == Presence::NotPresent {
                continue;
            }
            if !create_reference && presence == Presence::Present {
                return Some((locate_pos(scan.set, [chunk.0, chunk.1]), structure));
            }
            self.load_now(chunk, ChunkStatus::StructureStarts);
            let Some(start) = self.structures.start_for(chunk, structure) else {
                continue;
            };
            if start.is_valid() && (!create_reference || self.try_add_reference(&start)) {
                return Some((locate_pos(scan.set, start.source), structure));
            }
        }
        None
    }

    fn structure_presence(
        &mut self,
        scan: &Scan,
        pos: ChunkPos,
        structure: usize,
        require_unreferenced: bool,
    ) -> Presence {
        let query = StartQuery {
            pos,
            structure,
            require_unreferenced,
        };
        let passes = passes_frequency(
            &structure_sets()[scan.set].placement,
            scan.state.seed(),
            pos.0,
            pos.1,
        );
        let Some(noise) = self.generator.worldgen() else {
            return Presence::NotPresent;
        };
        let Some(link) = &self.link else {
            return Presence::NotPresent;
        };
        let (dimension, generator) = (&self.name, self.generator.data_fix_name());
        let scanned = || {
            link.scan(pos)
                .map(|chunk| chunk.map(|chunk| stored_starts_fixed(&chunk, dimension, generator)))
        };
        self.structure_check
            .check_start(&query, scanned, passes, || {
                noise.can_create(link.level(), [pos.0, pos.1], structure)
            })
    }

    fn try_add_reference(&mut self, start: &SharedStart) -> bool {
        if start.read().references >= 1 {
            return false;
        }
        self.add_reference(start);
        true
    }

    fn add_reference(&mut self, start: &SharedStart) {
        start.write().references += 1;
        self.structure_check
            .increment_reference((start.source[0], start.source[1]), start.structure);
    }

    pub fn claim_structure_at(&mut self, pos: Pos, structures: &[usize]) {
        let chunk = (pos[0] >> 4, pos[2] >> 4);
        self.load_now(chunk, ChunkStatus::StructureReferences);
        let sources: Vec<(usize, [i32; 2])> =
            self.structures
                .references(chunk)
                .map_or_else(Vec::new, |references| {
                    references
                        .structures()
                        .filter(|(structure, _)| structures.contains(structure))
                        .flat_map(|(structure, sources)| {
                            sources.map(move |source| (structure, source))
                        })
                        .collect()
                });
        let mut starts = Vec::new();
        for (structure, [x, z]) in sources {
            self.load_now((x, z), ChunkStatus::StructureStarts);
            if let Some(start) = self
                .structures
                .start_for((x, z), structure)
                .filter(SharedStart::is_valid)
            {
                starts.push(start);
            }
        }
        if let Some(start) = starts
            .iter()
            .find(|start| start.bounding_box().is_inside(pos))
        {
            self.try_add_reference(start);
        }
    }

    pub(super) fn structures_available(&mut self, pos: ChunkPos) {
        let starts = self.structures.valid_references(pos);
        self.structure_check.on_structure_load(pos, starts);
    }
}

fn dist_sqr(a: Pos, b: Pos) -> f64 {
    let [dx, dy, dz] = [0, 1, 2].map(|axis| f64::from(a[axis]) - f64::from(b[axis]));
    dx * dx + dy * dy + dz * dz
}
