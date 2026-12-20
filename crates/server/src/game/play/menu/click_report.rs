use calcite_protocol::play::{ClickInput, ContainerClick, HashedItem};

const ITEMS: &str = "minecraft:item";
const COMPONENT_TYPES: &str = "minecraft:data_component_type";
const LOAD_FACTOR: f64 = 0.75;
const PHI: u32 = 0x9E37_79B9;

pub(in crate::game::play) fn describe(click: &ContainerClick) -> String {
    format!(
        "ServerboundContainerClickPacket[containerId={}, stateId={}, slotNum={}, buttonNum={}, containerInput={}, changedSlots={}, carriedItem={}]",
        click.container,
        click.state_id,
        click.slot,
        click.button,
        input_name(click.input),
        changed_slots(&click.changed),
        hashed(click.carried.as_ref()),
    )
}

fn input_name(input: ClickInput) -> &'static str {
    match input {
        ClickInput::Pickup => "PICKUP",
        ClickInput::QuickMove => "QUICK_MOVE",
        ClickInput::Swap => "SWAP",
        ClickInput::Clone => "CLONE",
        ClickInput::Throw => "THROW",
        ClickInput::QuickCraft => "QUICK_CRAFT",
        ClickInput::PickupAll => "PICKUP_ALL",
    }
}

fn changed_slots(changed: &[(i16, Option<HashedItem>)]) -> String {
    let size = ((changed.len() as f64 / LOAD_FACTOR).ceil() as usize)
        .next_power_of_two()
        .max(2);
    let mask = size - 1;
    let mut table: Vec<Option<(i32, Option<&HashedItem>)>> = vec![None; size];
    let mut zero = None;
    for (slot, item) in changed {
        let key = i32::from(*slot);
        if key == 0 {
            zero = Some(item.as_ref());
            continue;
        }
        let mut position = mix(key) & mask;
        while let Some((existing, _)) = table[position]
            && existing != key
        {
            position = (position + 1) & mask;
        }
        table[position] = Some((key, item.as_ref()));
    }
    let entries = zero
        .map(|item| (0, item))
        .into_iter()
        .chain(table.into_iter().rev().flatten());
    let texts: Vec<String> = entries
        .map(|(key, item)| format!("{key}=>{}", hashed(item)))
        .collect();
    format!("{{{}}}", texts.join(", "))
}

fn mix(key: i32) -> usize {
    let hash = (key as u32).wrapping_mul(PHI);
    (hash ^ (hash >> 16)) as usize
}

fn hashed(item: Option<&HashedItem>) -> String {
    let Some(item) = item else {
        return "<empty>".to_owned();
    };
    let name = registered(ITEMS, item.item);
    let added: Vec<String> = item
        .added
        .iter()
        .map(|(kind, hash)| format!("{}={hash}", registered(COMPONENT_TYPES, *kind)))
        .collect();
    let removed: Vec<&str> = item
        .removed
        .iter()
        .map(|kind| registered(COMPONENT_TYPES, *kind))
        .collect();
    format!(
        "ActualItem[item=Reference{{ResourceKey[{ITEMS} / {name}]={name}}}, count={}, components=HashedPatchMap[addedComponents={{{}}}, removedComponents=[{}]]]",
        item.count,
        added.join(", "),
        removed.join(", "),
    )
}

fn registered(registry: &str, id: i32) -> &'static str {
    usize::try_from(id)
        .ok()
        .and_then(|id| calcite_data::registry(registry)?.name_of(id))
        .unwrap_or_default()
}
