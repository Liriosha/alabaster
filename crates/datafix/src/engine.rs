use calcite_nbt::Tag;

use crate::layout::{self, Shape, Ty};
use crate::{fix, raw, read};

pub(crate) fn run(root: Ty, data: &mut Tag, from: i32, to: i32) -> Result<(), &'static str> {
    if from >= to {
        return Ok(());
    }
    let first = from.max(0) as u32 * 10;
    let last = to as u32;
    let shape = Shape::Ref(root);
    let input = layout::schema(first);
    if read::reads(input, &shape, data) {
        read::read(input, &shape, data);
        raw::remember(input, root, data, false);
    }
    let mut refusal = None;
    for &(key, apply) in fix::fixes()
        .iter()
        .filter(|(key, _)| *key > first && key / 10 <= last)
    {
        let mut cx = fix::Cx::new(key, root, data);
        apply(&mut cx);
        refusal = refusal.or(cx.refusal());
    }
    let output = layout::schema(last * 10 + 9);
    if read::reads(output, &shape, data) {
        read::write(output, &shape, data);
    }
    raw::strip(data);
    refusal.map_or(Ok(()), Err)
}
