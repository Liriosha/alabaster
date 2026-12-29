use calcite_java::json::{JsonElement, gson_type as describe, parse_lenient};

use super::discover::{discover, object, text};
use super::spec::{Method, spec};
use crate::log;
use crate::remote::generic::current_thread;

const PARSE_ERROR: (i32, &str) = (-32700, "Parse error");
const INVALID_REQUEST: (i32, &str) = (-32600, "Invalid Request");
const METHOD_NOT_FOUND: (i32, &str) = (-32601, "Method not found");
const INVALID_PARAMS: (i32, &str) = (-32602, "Invalid params");
const INTERNAL_ERROR: (i32, &str) = (-32603, "Internal error");
const UNKNOWN_ERROR: &str = "Unknown error handling request - check server logs for stack trace";

pub enum Failure {
    InvalidParams(String),
    Internal(Option<String>),
}

pub trait Dispatch {
    fn started(&self) -> bool;
    fn run(
        &self,
        method: &'static Method,
        param: Option<JsonElement>,
    ) -> Result<JsonElement, Failure>;
}

pub enum Reply {
    Send(String),
    Fail(String),
    Nothing,
}

pub fn handle_text(message: &str, dispatch: &impl Dispatch) -> Reply {
    let element = match parse_lenient(message) {
        Ok(element) => element,
        Err(error) => {
            return Reply::Send(
                error_reply(
                    JsonElement::Null,
                    PARSE_ERROR,
                    Some(&error.syntax_exception()),
                )
                .to_string(),
            );
        }
    };
    match element {
        JsonElement::Object(members) => handle_object(&members, dispatch)
            .map_or(Reply::Nothing, |reply| Reply::Send(reply.to_string())),
        JsonElement::Array(elements) => {
            let mut replies = Vec::new();
            for element in &elements {
                let JsonElement::Object(members) = element else {
                    return Reply::Fail(format!(
                        "java.lang.IllegalStateException: Not a JSON Object: {element}"
                    ));
                };
                replies.extend(handle_object(members, dispatch));
            }
            Reply::Send(JsonElement::Array(replies).to_string())
        }
        _ => Reply::Send(error_reply(JsonElement::Null, INVALID_REQUEST, None).to_string()),
    }
}

fn member<'a>(members: &'a [(String, JsonElement)], name: &str) -> Option<&'a JsonElement> {
    members
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

fn handle_object(
    members: &[(String, JsonElement)],
    dispatch: &impl Dispatch,
) -> Option<JsonElement> {
    match envelope(members, dispatch) {
        Ok(reply) => reply,
        Err(exception) => {
            log::error_from(
                &current_thread(),
                &format!("Error while handling rpc request\n{exception}"),
            );
            Some(error_reply(
                JsonElement::Null,
                INTERNAL_ERROR,
                Some(UNKNOWN_ERROR),
            ))
        }
    }
}

fn envelope(
    members: &[(String, JsonElement)],
    dispatch: &impl Dispatch,
) -> Result<Option<JsonElement>, String> {
    let id = member(members, "id");
    let method = match member(members, "method") {
        Some(value) => Some(primitive_text(value, "method")?),
        None => None,
    };
    let result = member(members, "result");
    let params = member(members, "params");
    let error = match member(members, "error") {
        Some(JsonElement::Object(error)) => Some(error),
        Some(other) => {
            return Err(format!(
                "com.google.gson.JsonSyntaxException: Expected error to be a JsonObject, was {}",
                describe(other)
            ));
        }
        None => None,
    };
    if let (Some(method), None, None) = (&method, result, error) {
        if id.is_some_and(|id| {
            !matches!(
                id,
                JsonElement::Null | JsonElement::Number(_) | JsonElement::String(_)
            )
        }) {
            return Ok(Some(error_reply(
                JsonElement::Null,
                INVALID_REQUEST,
                Some("Invalid request id - only String, Number and NULL supported"),
            )));
        }
        return Ok(incoming(id.cloned(), method, params.cloned(), dispatch));
    }
    if let (None, Some(result), None, Some(id)) = (&method, result, error, id) {
        match id {
            JsonElement::Number(number) => log::warn_from(
                &current_thread(),
                &format!(
                    "Received unknown response (id: {}): {result}",
                    int_value(number)
                ),
            ),
            _ => log::warn_from(
                &current_thread(),
                &format!("Received respose {result} with id {id} we did not request"),
            ),
        }
        return Ok(None);
    }
    if let (None, None, Some(error)) = (&method, result, error) {
        let shown = id.map_or_else(|| "null".to_owned(), ToString::to_string);
        log::error_from(
            &current_thread(),
            &format!(
                "Received error (id: {shown}): {}",
                JsonElement::Object(error.clone())
            ),
        );
        return Ok(None);
    }
    Ok(Some(error_reply(
        id.cloned().unwrap_or(JsonElement::Null),
        INVALID_REQUEST,
        None,
    )))
}

fn incoming(
    id: Option<JsonElement>,
    method: &str,
    params: Option<JsonElement>,
    dispatch: &impl Dispatch,
) -> Option<JsonElement> {
    let outcome = run(method, params, dispatch);
    let id = id?;
    Some(match outcome {
        Ok(result) => object(vec![
            ("jsonrpc", text(&spec().jsonrpc)),
            ("id", id),
            ("result", result),
        ]),
        Err(Failed(code, data)) => error_reply(id, code, data.as_deref()),
    })
}

struct Failed((i32, &'static str), Option<String>);

fn run(
    method: &str,
    params: Option<JsonElement>,
    dispatch: &impl Dispatch,
) -> Result<JsonElement, Failed> {
    let spec = spec();
    let Some(name) = method_name(method, &spec.namespace) else {
        return Err(Failed(
            INVALID_REQUEST,
            Some(format!("Failed to parse method value: {method}")),
        ));
    };
    let Some(found) = spec.method(&name) else {
        return Err(Failed(
            METHOD_NOT_FOUND,
            Some(format!("Method not found: {method}")),
        ));
    };
    if !found.before_start && !dispatch.started() {
        return Err(Failed(
            INVALID_REQUEST,
            Some(format!(
                "Method cannot be dispatched pre server initialization: {method}"
            )),
        ));
    }
    let param =
        single_param(found, params).map_err(|message| Failed(INVALID_PARAMS, Some(message)))?;
    if !found.main_thread {
        return Ok(discover(spec));
    }
    dispatch.run(found, param).map_err(|failure| match failure {
        Failure::InvalidParams(message) => Failed(INVALID_PARAMS, Some(message)),
        Failure::Internal(data) => Failed(INTERNAL_ERROR, data),
    })
}

fn single_param(
    method: &Method,
    params: Option<JsonElement>,
) -> Result<Option<JsonElement>, String> {
    let Some((name, _)) = &method.param else {
        return match params {
            None => Ok(None),
            Some(JsonElement::Array(elements)) if elements.is_empty() => Ok(None),
            Some(_) => Err("Expected no params, or an empty array".to_owned()),
        };
    };
    match params {
        Some(JsonElement::Object(members)) => {
            match members.into_iter().find(|(key, _)| key == name) {
                Some((_, value)) => Ok(Some(value)),
                None => Err(format!(
                    "Params passed by-name, but expected param [{name}] does not exist"
                )),
            }
        }
        Some(JsonElement::Array(mut elements)) if elements.len() == 1 => Ok(elements.pop()),
        Some(JsonElement::Array(_)) => {
            Err("Expected exactly one element in the params array".to_owned())
        }
        _ => Err("Expected params as array or named".to_owned()),
    }
}

fn method_name(method: &str, namespace: &str) -> Option<String> {
    let id = calcite_data::identifier::parse(method)?;
    Some(
        id.strip_prefix(namespace)
            .and_then(|rest| rest.strip_prefix(':'))
            .unwrap_or_default()
            .to_owned(),
    )
}

fn primitive_text(value: &JsonElement, name: &str) -> Result<String, String> {
    match value {
        JsonElement::String(text) => Ok(text.clone()),
        JsonElement::Number(number) => Ok(number.clone()),
        JsonElement::Bool(flag) => Ok(flag.to_string()),
        other => Err(format!(
            "com.google.gson.JsonSyntaxException: Expected {name} to be a string, was {}",
            describe(other)
        )),
    }
}

fn int_value(number: &str) -> i64 {
    number
        .parse::<i32>()
        .map(i64::from)
        .or_else(|_| number.parse::<i64>().map(|long| i64::from(long as i32)))
        .unwrap_or_else(|_| {
            number
                .parse::<f64>()
                .map(|double| i64::from(double.trunc() as i64 as i32))
                .unwrap_or(0)
        })
}

fn error_reply(id: JsonElement, (code, message): (i32, &str), data: Option<&str>) -> JsonElement {
    let mut error = vec![
        ("code", JsonElement::Number(code.to_string())),
        ("message", text(message)),
    ];
    if let Some(data) = data.filter(|data| !data.trim().is_empty()) {
        error.push(("data", text(data)));
    }
    object(vec![
        ("jsonrpc", text(&spec().jsonrpc)),
        ("id", id),
        ("error", object(error)),
    ])
}
