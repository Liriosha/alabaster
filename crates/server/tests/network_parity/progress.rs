use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Mutex;

static LAST_STEPS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

pub fn stepped(session: &str, step: &str) {
    if let Some((address, name)) = session.split_once(' ') {
        LAST_STEPS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(address.to_owned(), format!("{name} at {step:?}"));
    }
}

pub fn last_step(address: SocketAddr) -> Option<String> {
    LAST_STEPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&address.to_string())
        .cloned()
}
