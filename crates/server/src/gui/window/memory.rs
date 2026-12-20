use crate::system_info;

const KIB: u64 = 1024;

pub struct Memory {
    pub used: u64,
    pub total: u64,
}

pub fn read() -> Option<Memory> {
    let total = system_info::total_kilobytes();
    (total > 0).then_some(Memory {
        used: system_info::resident_kilobytes() * KIB,
        total: total * KIB,
    })
}
