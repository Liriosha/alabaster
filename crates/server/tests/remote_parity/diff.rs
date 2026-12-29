const REQUEST: &str = "> ";

fn blocks(lines: &[String]) -> Vec<Vec<&str>> {
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    for line in lines {
        if line.starts_with(REQUEST) || blocks.is_empty() {
            blocks.push(Vec::new());
        }
        blocks
            .last_mut()
            .expect("a block was just opened")
            .push(line);
    }
    blocks
}

pub fn differing_blocks(vanilla: &[String], ours: &[String]) -> String {
    let (vanilla, ours) = (blocks(vanilla), blocks(ours));
    let show = |block: Option<&Vec<&str>>| {
        block.map_or_else(|| "nothing".to_owned(), |lines| lines.join("\n    "))
    };
    (0..vanilla.len().max(ours.len()))
        .filter(|&index| vanilla.get(index) != ours.get(index))
        .map(|index| {
            format!(
                "  vanilla:\n    {}\n  ours:\n    {}",
                show(vanilla.get(index)),
                show(ours.get(index))
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
