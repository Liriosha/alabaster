use calcite_java::json::JsonElement;
use calcite_java::{hash_map_order, string_hash};

use super::spec::{Component, Schema, Spec, schema};

const OBJECT: &str = "object";
const ARRAY: &str = "array";
const STRING: &str = "string";

pub fn discover(spec: &Spec) -> JsonElement {
    let mut methods: Vec<JsonElement> = spec
        .methods
        .iter()
        .filter(|method| method.discoverable)
        .map(|method| {
            named(
                spec,
                &spec.identifier(&method.name),
                &method.description,
                method.param.as_ref(),
                Some(&method.result),
            )
        })
        .collect();
    methods.extend(spec.notifications.iter().map(|notification| {
        named(
            spec,
            &spec.notification_identifier(&notification.name),
            &notification.description,
            notification.param.as_ref(),
            None,
        )
    }));
    object(vec![
        ("openrpc", text(&spec.openrpc)),
        (
            "info",
            object(vec![
                ("title", text(&spec.title)),
                ("version", text(&spec.version)),
            ]),
        ),
        ("methods", JsonElement::Array(methods)),
        ("components", object(vec![("schemas", schemas(spec))])),
    ])
}

fn named(
    spec: &Spec,
    name: &str,
    description: &str,
    param: Option<&(String, String)>,
    result: Option<&(String, String)>,
) -> JsonElement {
    let params = param
        .map(|(name, text)| {
            object(vec![
                ("name", self::text(name)),
                ("schema", encode(spec, &schema(text))),
                ("required", JsonElement::Bool(true)),
            ])
        })
        .into_iter()
        .collect();
    let mut members = vec![
        ("name", text(name)),
        ("description", text(description)),
        ("params", JsonElement::Array(params)),
    ];
    if let Some((name, schema_text)) = result {
        members.push((
            "result",
            object(vec![
                ("name", text(name)),
                ("schema", encode(spec, &schema(schema_text))),
            ]),
        ));
    }
    object(members)
}

fn schemas(spec: &Spec) -> JsonElement {
    let hashes: Vec<i32> = spec
        .components
        .iter()
        .map(|component| string_hash(&component.name))
        .collect();
    let members = hash_map_order(&hashes)
        .into_iter()
        .map(|index| {
            let component = &spec.components[index];
            (component.name.clone(), component_schema(spec, component))
        })
        .collect();
    JsonElement::Object(members)
}

fn component_schema(spec: &Spec, component: &Component) -> JsonElement {
    if let Some(text) = &component.schema {
        return encode(spec, &schema(text));
    }
    let hashes: Vec<i32> = component
        .properties
        .iter()
        .map(|(name, _)| string_hash(name))
        .collect();
    let properties = hash_map_order(&hashes)
        .into_iter()
        .map(|index| {
            let (name, text) = &component.properties[index];
            (name.clone(), encode(spec, &schema(text)))
        })
        .collect();
    object(vec![
        ("type", text(OBJECT)),
        ("properties", JsonElement::Object(properties)),
    ])
}

fn encode(spec: &Spec, schema: &Schema) -> JsonElement {
    match schema {
        Schema::Reference(name) => object(vec![(
            "$ref",
            text(&format!("{}{name}", spec.reference_prefix)),
        )]),
        Schema::Types(types) if types.len() == 1 => object(vec![("type", text(types[0]))]),
        Schema::Types(types) => object(vec![(
            "type",
            JsonElement::Array(types.iter().map(|kind| text(kind)).collect()),
        )]),
        Schema::Array(item) => object(vec![("type", text(ARRAY)), ("items", encode(spec, item))]),
        Schema::Enum(values) => object(vec![
            ("type", text(STRING)),
            (
                "enum",
                JsonElement::Array(values.iter().map(|value| text(value)).collect()),
            ),
        ]),
    }
}

pub fn object(members: Vec<(&str, JsonElement)>) -> JsonElement {
    JsonElement::Object(
        members
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

pub fn text(value: &str) -> JsonElement {
    JsonElement::String(value.to_owned())
}
