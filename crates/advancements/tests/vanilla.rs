#[test]
fn every_vanilla_advancement_loads_into_the_tree() {
    calcite_parity::install_reference();
    calcite_registries::install_vanilla();
    calcite_loot::decode::load_vanilla();
    calcite_advancements::load_vanilla();
    let files = calcite_data::vanilla_pack_files()
        .iter()
        .filter(|file| file.path.starts_with("advancement/"))
        .count();
    assert_eq!(calcite_advancements::advancements().len(), files);
}
