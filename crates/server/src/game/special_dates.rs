const HALLOWEEN: (i8, i8) = (10, 31);

pub fn is_halloween() -> bool {
    let now = calcite_java::time_zone::now();
    (now.month(), now.day()) == HALLOWEEN
}
