use calcite_java::date::{JavaDate, JavaInstant, ListDateFormat};
use calcite_parity::{compare_lines, run_java};

const CASES: &str = include_str!("date_cases.txt");
const WINTER: JavaDate = JavaDate(1_767_268_800_000);
const SUMMER: JavaDate = JavaDate(1_782_907_200_000);

fn madrid() -> ListDateFormat {
    ListDateFormat::in_zone(
        calcite_java::time_zone::zone("Europe/Madrid").expect("the system has Europe/Madrid"),
    )
}

fn attempt(format: &mut ListDateFormat, text: &str) -> String {
    let parsed = match format.parse(text) {
        Some(date) => format!("{} {}", date.millis(), format.format(date)),
        None => "fail".to_owned(),
    };
    format!(
        "{parsed} zone {} winter {} summer {}",
        format.zone_id(),
        format.format(WINTER),
        format.format(SUMMER)
    )
}

#[test]
fn list_dates_read_and_write_like_simple_date_format() {
    let mut shared = madrid();
    let mut ours = Vec::new();
    for line in CASES.lines() {
        if let Some(millis) = line.strip_prefix("instant ") {
            let instant =
                JavaInstant::of_date(JavaDate(millis.parse().expect("instant cases hold a long")));
            ours.push(format!("{line}={} {}", instant.iso(), instant.java_hash()));
            continue;
        }
        ours.push(format!("fresh {line}={}", attempt(&mut madrid(), line)));
        ours.push(format!("shared {line}={}", attempt(&mut shared, line)));
    }
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/DateParity.java",
        &[],
        CASES.as_bytes(),
    );
    compare_lines(&vanilla, &ours);
}
