use std::sync::LazyLock;

use serde::Deserialize;

const BUILT_IN: &str = include_str!("../../data/management.toml");
const ARRAY_SUFFIX: &str = "[]";
const REFERENCE: char = '$';
const ENUM_PREFIX: &str = "enum:";
const TYPE_SEPARATOR: char = '|';
const PLAIN_TYPES: [&str; 4] = ["boolean", "integer", "number", "string"];

pub static SPEC: LazyLock<Result<Spec, String>> = LazyLock::new(load);

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Spec {
    pub title: String,
    pub version: String,
    pub openrpc: String,
    pub jsonrpc: String,
    pub namespace: String,
    pub notification_prefix: String,
    pub reference_prefix: String,
    pub activity_seconds: u64,
    pub io_thread_name: String,
    pub components: Vec<Component>,
    pub methods: Vec<Method>,
    pub notifications: Vec<Notification>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Component {
    pub name: String,
    pub schema: Option<String>,
    #[serde(default)]
    pub properties: Vec<(String, String)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Method {
    pub name: String,
    pub description: String,
    pub param: Option<(String, String)>,
    pub result: (String, String),
    #[serde(default = "yes")]
    pub discoverable: bool,
    #[serde(default = "yes")]
    pub main_thread: bool,
    #[serde(default)]
    pub before_start: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Notification {
    pub name: String,
    pub description: String,
    pub param: Option<(String, String)>,
    #[serde(default)]
    pub before_start: bool,
}

fn yes() -> bool {
    true
}

pub enum Schema<'a> {
    Types(Vec<&'a str>),
    Reference(&'a str),
    Array(Box<Schema<'a>>),
    Enum(Vec<&'a str>),
}

pub fn schema(text: &str) -> Schema<'_> {
    if let Some(item) = text.strip_suffix(ARRAY_SUFFIX) {
        return Schema::Array(Box::new(schema(item)));
    }
    if let Some(name) = text.strip_prefix(REFERENCE) {
        return Schema::Reference(name);
    }
    if let Some(values) = text.strip_prefix(ENUM_PREFIX) {
        return Schema::Enum(values.split(',').collect());
    }
    Schema::Types(text.split(TYPE_SEPARATOR).collect())
}

impl Spec {
    pub fn method(&self, name: &str) -> Option<&Method> {
        self.methods.iter().find(|method| method.name == name)
    }

    pub fn notification(&self, name: &str) -> Option<&Notification> {
        self.notifications
            .iter()
            .find(|notification| notification.name == name)
    }

    pub fn identifier(&self, name: &str) -> String {
        format!("{}:{name}", self.namespace)
    }

    pub fn notification_identifier(&self, name: &str) -> String {
        format!("{}:{}{name}", self.namespace, self.notification_prefix)
    }
}

pub fn spec() -> &'static Spec {
    SPEC.as_ref()
        .expect("the management spec was checked at startup")
}

pub fn check() -> Result<(), String> {
    let spec = SPEC.as_ref().map_err(Clone::clone)?;
    let texts = spec
        .components
        .iter()
        .flat_map(|component| {
            component
                .schema
                .iter()
                .chain(component.properties.iter().map(|(_, schema)| schema))
        })
        .chain(spec.methods.iter().flat_map(|method| {
            method
                .param
                .iter()
                .chain(std::iter::once(&method.result))
                .map(|(_, schema)| schema)
        }))
        .chain(
            spec.notifications
                .iter()
                .flat_map(|notification| notification.param.iter().map(|(_, schema)| schema)),
        );
    for text in texts {
        check_schema(spec, &schema(text)).map_err(|problem| format!("schema {text}: {problem}"))?;
    }
    Ok(())
}

fn check_schema(spec: &Spec, schema: &Schema) -> Result<(), String> {
    match schema {
        Schema::Types(types) => match types.iter().find(|kind| !PLAIN_TYPES.contains(kind)) {
            Some(kind) => Err(format!("unknown type {kind}")),
            None => Ok(()),
        },
        Schema::Reference(name)
            if spec
                .components
                .iter()
                .any(|component| component.name == *name) =>
        {
            Ok(())
        }
        Schema::Reference(name) => Err(format!("unknown component {name}")),
        Schema::Array(item) => check_schema(spec, item),
        Schema::Enum(values) if values.iter().all(|value| !value.is_empty()) => Ok(()),
        Schema::Enum(_) => Err("an empty enum value".to_owned()),
    }
}

fn load() -> Result<Spec, String> {
    toml::from_str(BUILT_IN).map_err(|error| format!("Invalid built-in management.toml: {error}"))
}
