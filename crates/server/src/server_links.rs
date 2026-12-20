use crate::log;

const URI_EXCEPTION: &str = "java.net.URISyntaxException";

pub fn bug_report_link(link: &str, thread: &str) -> Option<String> {
    if link.is_empty() {
        return None;
    }
    match calcite_java::uri::untrusted_link_error(link) {
        None => Some(link.to_owned()),
        Some(message) => {
            log::warn_from(
                thread,
                &format!("Failed to parse bug link {link}\n{URI_EXCEPTION}: {message}"),
            );
            None
        }
    }
}
