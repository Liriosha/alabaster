use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

pub type NameId = u16;

#[derive(Default)]
struct Interner {
    ids: HashMap<&'static str, NameId>,
    names: Vec<&'static str>,
}

static NAMES: LazyLock<RwLock<Interner>> = LazyLock::new(RwLock::default);

pub fn intern(name: &str) -> NameId {
    if let Some(id) = find(name) {
        return id;
    }
    let mut interner = NAMES
        .write()
        .expect("no thread panics while it interns a name");
    if let Some(&id) = interner.ids.get(name) {
        return id;
    }
    let id =
        NameId::try_from(interner.names.len()).expect("fewer than 65536 distinct structure names");
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    interner.names.push(leaked);
    interner.ids.insert(leaked, id);
    id
}

pub fn find(name: &str) -> Option<NameId> {
    NAMES
        .read()
        .expect("no thread panics while it interns a name")
        .ids
        .get(name)
        .copied()
}

pub fn name(id: NameId) -> &'static str {
    NAMES
        .read()
        .expect("no thread panics while it interns a name")
        .names[usize::from(id)]
}

pub fn empty() -> NameId {
    static EMPTY: LazyLock<NameId> = LazyLock::new(|| intern("minecraft:empty"));
    *EMPTY
}
