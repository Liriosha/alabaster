use crate::tables::features::inline_processor_list;
use crate::tables::tables;
use crate::template::processor::Processor;

pub fn processor_list(index: u16) -> &'static [Processor] {
    let index = usize::from(index);
    let loaded = &tables().processors;
    loaded.get(index).map_or_else(
        || inline_processor_list(index - loaded.len()),
        Vec::as_slice,
    )
}
