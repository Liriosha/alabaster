use calcite_nbt::Tag;

pub fn document(label: &str, tag: &Tag, out: &mut Vec<String>) {
    out.push(format!("# {label}"));
    print("", tag, out);
}

fn print(path: &str, tag: &Tag, out: &mut Vec<String>) {
    match tag {
        Tag::Compound(compound) => {
            if compound.is_empty() {
                out.push(format!("{path}={{}}"));
            }
            let mut keys: Vec<&str> = compound.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            for key in keys {
                print(
                    &format!("{path}/{key}"),
                    compound.get(key).expect("listed key"),
                    out,
                );
            }
        }
        Tag::List(items) => {
            if items.is_empty() {
                out.push(format!("{path}=[]"));
            }
            for (index, item) in items.iter().enumerate() {
                print(&format!("{path}[{index}]"), item, out);
            }
        }
        leaf => out.push(format!("{path}={}", value(leaf))),
    }
}

fn value(tag: &Tag) -> String {
    match tag {
        Tag::Byte(value) => format!("{value}b"),
        Tag::Short(value) => format!("{value}s"),
        Tag::Int(value) => format!("{value}i"),
        Tag::Long(value) => format!("{value}L"),
        Tag::Float(value) => format!(
            "f{:x}",
            if value.is_nan() {
                0x7fc0_0000
            } else {
                value.to_bits()
            }
        ),
        Tag::Double(value) => format!(
            "d{:x}",
            if value.is_nan() {
                0x7ff8_0000_0000_0000
            } else {
                value.to_bits()
            }
        ),
        Tag::String(text) => quote(text),
        Tag::ByteArray(values) => format!("B[{}]", join(values)),
        Tag::IntArray(values) => format!("I[{}]", join(values)),
        Tag::LongArray(values) => format!("L[{}]", join(values)),
        Tag::List(_) | Tag::Compound(_) => unreachable!("containers are printed by path"),
    }
}

fn join<T: ToString>(values: &[T]) -> String {
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
