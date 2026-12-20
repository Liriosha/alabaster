const INDEX_OUT_OF_BOUNDS: &str = "java.lang.IndexOutOfBoundsException";
const ARRAY_INDEX_OUT_OF_BOUNDS: &str = "java.lang.ArrayIndexOutOfBoundsException";
const SMALL_LIST_PREFIX: &str = "Index: ";
const NAMED_CLASSES: [&str; 2] = [
    "java.lang.ArithmeticException",
    "java.lang.IllegalStateException",
];
const CLASS_SEPARATOR: &str = ": ";

pub struct LootThrown {
    pub class: &'static str,
    pub message: String,
}

impl LootThrown {
    pub fn line(&self) -> String {
        format!("{}: {}", self.class, self.message)
    }
}

impl From<calcite_loot::Escaped> for LootThrown {
    fn from(escaped: calcite_loot::Escaped) -> LootThrown {
        if let Some((class, rest)) = NAMED_CLASSES
            .iter()
            .find_map(|class| Some((*class, escaped.0.strip_prefix(class)?)))
        {
            return LootThrown {
                class,
                message: rest
                    .strip_prefix(CLASS_SEPARATOR)
                    .unwrap_or(rest)
                    .to_owned(),
            };
        }
        let class = if escaped.0.starts_with(SMALL_LIST_PREFIX) {
            INDEX_OUT_OF_BOUNDS
        } else {
            ARRAY_INDEX_OUT_OF_BOUNDS
        };
        LootThrown {
            class,
            message: escaped.0,
        }
    }
}
