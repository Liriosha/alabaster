use calcite_parity::{compare_lines, run_java};

#[test]
fn letter_or_digit_table_matches_character() {
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/LetterOrDigitParity.java",
        &[],
        &[],
    );
    let ours: Vec<String> = calcite_java::character::letter_or_digit_ranges()
        .iter()
        .map(|(start, end)| format!("{start:#x} {end:#x}"))
        .collect();
    compare_lines(&vanilla, &ours);
}

#[test]
fn character_names_resolve_like_code_point_of() {
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/CodePointOfParity.java",
        &[],
        &[],
    );
    let ours: Vec<String> = vanilla
        .iter()
        .map(|line| {
            let name = line
                .rsplit_once('\t')
                .map_or(line.as_str(), |(name, _)| name);
            let result = calcite_java::code_point_of(name).map_or_else(
                || "error".to_owned(),
                |code_point| format!("{code_point:x}"),
            );
            format!("{name}\t{result}")
        })
        .collect();
    compare_lines(&vanilla, &ours);
}

#[test]
fn addresses_check_like_guava() {
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/InetAddressParity.java",
        &[],
        &[],
    );
    let ours: Vec<String> = vanilla
        .iter()
        .map(|line| {
            let input = line
                .rsplit_once('\t')
                .map_or(line.as_str(), |(input, _)| input);
            format!("{input}\t{}", calcite_java::is_inet_address(input))
        })
        .collect();
    compare_lines(&vanilla, &ours);
}
