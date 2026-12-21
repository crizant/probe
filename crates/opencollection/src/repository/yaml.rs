use probe_core::{
    Authentication, AuthenticationKind, AuthenticationValue, Body, BodyVariantItem, Documentation,
    FieldPatch, FileReference, FormField, GraphqlBody, GraphqlOperation, Header, MultipartPart,
    MultipartPartKind, MultipartValue, QueryParameter, RawBodyKind, RequestBody,
    RequestProtocolError, VariantOrigins, WebSocketMessage, WebSocketMessageSet,
};
use serde_yaml_ng::Value;

pub(super) fn string_key(name: &str) -> Value {
    Value::String(name.to_owned())
}

pub(super) fn documentation_value(documentation: &Documentation) -> Value {
    match documentation {
        Documentation::Text(text) => Value::String(text.clone()),
        Documentation::Null => Value::Null,
        Documentation::Content {
            content,
            media_type,
        } => {
            let mut mapping = serde_yaml_ng::Mapping::new();
            mapping.insert(string_key("content"), Value::String(content.clone()));
            mapping.insert(string_key("type"), Value::String(media_type.clone()));
            Value::Mapping(mapping)
        }
    }
}

pub(super) fn set_documentation(
    mapping: &mut serde_yaml_ng::Mapping,
    name: &str,
    patch: &FieldPatch<Documentation>,
) {
    set_patch(mapping, name, patch, documentation_value);
}

pub(super) fn set_patch<T>(
    mapping: &mut serde_yaml_ng::Mapping,
    name: &str,
    patch: &FieldPatch<T>,
    serialize: impl FnOnce(&T) -> Value,
) {
    let value = match patch {
        FieldPatch::Unchanged => return,
        FieldPatch::Set(value) => Some(serialize(value)),
        FieldPatch::Clear => None,
    };
    set_optional(mapping, name, value);
}

pub(super) fn set_optional(mapping: &mut serde_yaml_ng::Mapping, name: &str, value: Option<Value>) {
    let key = string_key(name);
    if let Some(value) = value {
        mapping.insert(key, value);
    } else {
        mapping.remove(&key);
    }
}

pub(super) fn set_optional_merged(
    mapping: &mut serde_yaml_ng::Mapping,
    name: &str,
    value: Option<Value>,
) {
    let key = string_key(name);
    if let Some(mut value) = value {
        if let Some(existing) = mapping.remove(&key) {
            merge_yaml(&mut value, existing);
        }
        mapping.insert(key, value);
    } else {
        mapping.remove(&key);
    }
}

pub(super) fn merge_yaml(replacement: &mut Value, existing: Value) {
    match (replacement, existing) {
        (Value::Mapping(replacement), Value::Mapping(existing)) => {
            for (key, old_value) in existing {
                if let Some(new_value) = replacement.get_mut(&key) {
                    merge_yaml(new_value, old_value);
                } else {
                    replacement.insert(key, old_value);
                }
            }
        }
        (Value::Sequence(replacement), Value::Sequence(existing)) => {
            for (new_value, old_value) in replacement.iter_mut().zip(existing) {
                merge_yaml(new_value, old_value);
            }
        }
        _ => {}
    }
}

pub(super) fn map(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Mapping(
        entries
            .into_iter()
            .map(|(key, value)| (string_key(key), value))
            .collect(),
    )
}

pub(super) fn merge_sequence_preserving(
    parent: &mut serde_yaml_ng::Mapping,
    name: &str,
    replacements: Vec<Value>,
    preserved_keys: &[&str],
) {
    let key = string_key(name);
    let existing = parent
        .get(&key)
        .and_then(Value::as_sequence)
        .cloned()
        .unwrap_or_default();
    let merged = replacements
        .into_iter()
        .enumerate()
        .map(|(index, replacement)| {
            let Some(Value::Mapping(mut old)) = existing.get(index).cloned() else {
                return replacement;
            };
            let Value::Mapping(new) = replacement else {
                return replacement;
            };
            for (key, value) in new {
                if preserved_keys
                    .iter()
                    .any(|preserved| key == string_key(preserved))
                    && old.contains_key(&key)
                {
                    continue;
                }
                old.insert(key, value);
            }
            Value::Mapping(old)
        })
        .collect();
    parent.insert(key, Value::Sequence(merged));
}

pub(super) fn header_value(header: &Header) -> Value {
    map([
        ("name", Value::String(header.name.clone())),
        ("value", Value::String(header.value.clone())),
        ("disabled", Value::Bool(header.disabled)),
    ])
}

pub(super) fn query_parameter_value(parameter: &QueryParameter) -> Value {
    parameter_value(parameter, "query")
}

pub(super) fn path_parameter_value(parameter: &QueryParameter) -> Value {
    parameter_value(parameter, "path")
}

pub(super) fn parameter_value(parameter: &QueryParameter, parameter_type: &str) -> Value {
    map([
        ("name", Value::String(parameter.name.clone())),
        ("value", Value::String(parameter.value.clone())),
        ("type", Value::String(parameter_type.to_owned())),
        ("disabled", Value::Bool(parameter.disabled)),
    ])
}

pub(super) fn merge_parameters(
    parent: &mut serde_yaml_ng::Mapping,
    query: Option<&[QueryParameter]>,
    path: Option<&[QueryParameter]>,
) {
    let key = string_key("params");
    let existing = parent
        .get(&key)
        .and_then(Value::as_sequence)
        .cloned()
        .unwrap_or_default();
    let mut query = query.map(|values| values.iter().map(query_parameter_value));
    let mut path = path.map(|values| values.iter().map(path_parameter_value));
    let mut merged = Vec::new();

    for old in existing {
        let parameter_type = old
            .as_mapping()
            .and_then(|mapping| mapping.get(string_key("type")))
            .and_then(Value::as_str);
        let replacement = match parameter_type {
            Some("query") => query.as_mut().map(Iterator::next),
            Some("path") => path.as_mut().map(Iterator::next),
            _ => None,
        };
        match replacement {
            Some(Some(mut replacement)) => {
                merge_yaml(&mut replacement, old);
                merged.push(replacement);
            }
            Some(None) => {}
            None => merged.push(old),
        }
    }
    if let Some(values) = query {
        merged.extend(values);
    }
    if let Some(values) = path {
        merged.extend(values);
    }
    parent.insert(key, Value::Sequence(merged));
}

pub(super) fn request_body_value(body: &RequestBody) -> Value {
    match body {
        RequestBody::Single(body) => body_value(body),
        RequestBody::Variants(variants) => Value::Sequence(
            variants
                .iter()
                .map(|variant| build_variant_value(None, variant, |_, _| {}, body_value))
                .collect(),
        ),
    }
}

pub(super) fn graphql_body_value(body: &GraphqlBody) -> Value {
    match body {
        GraphqlBody::Single(operation) => graphql_operation_value(operation),
        GraphqlBody::Variants(variants) => Value::Sequence(
            variants
                .iter()
                .map(|variant| {
                    build_variant_value(None, variant, |_, _| {}, graphql_operation_value)
                })
                .collect(),
        ),
    }
}

pub(super) fn graphql_operation_value(operation: &GraphqlOperation) -> Value {
    let mut value = serde_yaml_ng::Mapping::new();
    apply_graphql_operation_fields(&mut value, operation);
    Value::Mapping(value)
}

fn apply_graphql_operation_fields(
    mapping: &mut serde_yaml_ng::Mapping,
    operation: &GraphqlOperation,
) {
    set_optional(mapping, "query", operation.query.clone().map(Value::String));
    set_optional(
        mapping,
        "variables",
        operation.variables.as_ref().map(|variables| {
            Value::String(serde_json::Value::Object(variables.clone()).to_string())
        }),
    );
    set_optional(
        mapping,
        "operationName",
        operation.operation_name.clone().map(Value::String),
    );
    set_optional(
        mapping,
        "extensions",
        operation.extensions.as_ref().map(|extensions| {
            Value::String(serde_json::Value::Object(extensions.clone()).to_string())
        }),
    );
}

fn merge_graphql_operation_value(existing: &mut Value, operation: &GraphqlOperation) {
    if let Value::Mapping(mapping) = existing {
        apply_graphql_operation_fields(mapping, operation);
    } else {
        *existing = graphql_operation_value(operation);
    }
}

pub(super) fn merge_http_body_value(existing: &mut Value, body: &Body) {
    let mut replacement = body_value(body);
    let same_type = existing.get("type") == replacement.get("type");
    if same_type {
        merge_yaml(&mut replacement, existing.clone());
    } else if let (Value::Mapping(new_map), Value::Mapping(old_map)) =
        (&mut replacement, existing.clone())
    {
        for (key, value) in old_map {
            if !new_map.contains_key(&key) {
                new_map.insert(key, value);
            }
        }
    }
    *existing = replacement;
}

fn is_supported_http_body(value: &Value) -> bool {
    value
        .get("type")
        .and_then(Value::as_str)
        .is_some_and(|kind| {
            matches!(
                kind,
                "json" | "text" | "xml" | "sparql" | "form-urlencoded" | "multipart-form" | "file"
            )
        })
}

fn is_supported_http_variant(value: &Value) -> bool {
    value.get("body").is_some_and(is_supported_http_body)
}

fn variant_origin_slice(
    origins: Option<&VariantOrigins>,
    variant_count: usize,
) -> Result<Option<&[Option<usize>]>, RequestProtocolError> {
    match origins {
        Some(VariantOrigins::FromVariants(list)) if list.len() != variant_count => {
            Err(RequestProtocolError::InvalidBodySelection(
                "body variant origins must match the number of variants".into(),
            ))
        }
        Some(VariantOrigins::FromVariants(list)) => Ok(Some(list)),
        _ => Ok(None),
    }
}

pub(super) fn merge_http_body_patch(
    existing: Option<&Value>,
    body: &RequestBody,
    origins: Option<&VariantOrigins>,
) -> Result<Value, RequestProtocolError> {
    let unsupported =
        |message: &str| RequestProtocolError::InvalidBodySelection(message.to_owned());
    Ok(match (existing, body) {
        (Some(Value::Sequence(existing_variants)), RequestBody::Variants(variants)) => {
            if variants.iter().any(|variant| variant.selected)
                && existing_variants.iter().any(|entry| {
                    !is_supported_http_variant(entry)
                        && entry.get("selected").and_then(Value::as_bool) == Some(true)
                })
            {
                return Err(unsupported(
                    "cannot save a body variant selection while an unsupported body variant is selected",
                ));
            }
            merge_variant_sequence(
                existing_variants,
                variants,
                variant_origin_slice(origins, variants.len())?,
                is_supported_http_variant,
                merge_http_body_value,
                body_value,
            )
        }
        (Some(existing_single @ Value::Mapping(_)), RequestBody::Variants(variants)) => {
            if !is_supported_http_body(existing_single) {
                return Err(unsupported(
                    "cannot create body variants from an unsupported HTTP body type",
                ));
            }
            let origin_slice = variant_origin_slice(origins, variants.len())?;
            Value::Sequence(
                variants
                    .iter()
                    .enumerate()
                    .map(|(index, variant)| {
                        let mut variant_mapping = serde_yaml_ng::Mapping::new();
                        variant_mapping
                            .insert(string_key("title"), Value::String(variant.title.clone()));
                        if variant.selected {
                            variant_mapping.insert(string_key("selected"), Value::Bool(true));
                        }
                        let is_origin = origin_slice
                            .and_then(|list| list[index])
                            .is_some_and(|origin| origin == 0);
                        let body_yaml = if is_origin {
                            let mut body_yaml = existing_single.clone();
                            merge_http_body_value(&mut body_yaml, &variant.body);
                            body_yaml
                        } else {
                            body_value(&variant.body)
                        };
                        variant_mapping.insert(string_key("body"), body_yaml);
                        Value::Mapping(variant_mapping)
                    })
                    .collect(),
            )
        }
        (Some(Value::Sequence(existing_variants)), RequestBody::Single(body)) => {
            if existing_variants
                .iter()
                .any(|entry| !is_supported_http_variant(entry))
            {
                return Err(unsupported(
                    "cannot convert to a single body because the list contains unsupported body variants",
                ));
            }
            let origin =
                collapsed_origin_body(existing_variants, origins, is_supported_http_variant);
            if let Some(mut body_yaml) = origin.cloned() {
                merge_http_body_value(&mut body_yaml, body);
                body_yaml
            } else {
                body_value(body)
            }
        }
        (Some(existing_single), RequestBody::Single(body)) => {
            let mut body_yaml = existing_single.clone();
            merge_http_body_value(&mut body_yaml, body);
            body_yaml
        }
        (_, body) => request_body_value(body),
    })
}

pub(super) fn merge_graphql_body_patch(
    existing: Option<&Value>,
    body: &GraphqlBody,
    origins: Option<&VariantOrigins>,
) -> Result<Value, RequestProtocolError> {
    Ok(match (existing, body) {
        (Some(Value::Sequence(existing_variants)), GraphqlBody::Variants(variants)) => {
            merge_variant_sequence(
                existing_variants,
                variants,
                variant_origin_slice(origins, variants.len())?,
                |_| true,
                merge_graphql_operation_value,
                graphql_operation_value,
            )
        }
        (Some(existing_single @ Value::Mapping(_)), GraphqlBody::Variants(variants)) => {
            let origin_slice = variant_origin_slice(origins, variants.len())?;
            Value::Sequence(
                variants
                    .iter()
                    .enumerate()
                    .map(|(index, variant)| {
                        let mut variant_mapping = serde_yaml_ng::Mapping::new();
                        variant_mapping
                            .insert(string_key("title"), Value::String(variant.title.clone()));
                        if variant.selected {
                            variant_mapping.insert(string_key("selected"), Value::Bool(true));
                        }
                        let body_yaml = if origin_slice
                            .and_then(|list| list[index])
                            .is_some_and(|origin| origin == 0)
                        {
                            let mut body_yaml = existing_single.clone();
                            merge_graphql_operation_value(&mut body_yaml, &variant.body);
                            body_yaml
                        } else {
                            graphql_operation_value(&variant.body)
                        };
                        variant_mapping.insert(string_key("body"), body_yaml);
                        Value::Mapping(variant_mapping)
                    })
                    .collect(),
            )
        }
        (Some(Value::Sequence(existing_variants)), GraphqlBody::Single(operation)) => {
            if let Some(mut body_yaml) =
                collapsed_origin_body(existing_variants, origins, |_| true).cloned()
            {
                merge_graphql_operation_value(&mut body_yaml, operation);
                body_yaml
            } else {
                graphql_operation_value(operation)
            }
        }
        (Some(existing_single), GraphqlBody::Single(operation)) => {
            let mut body_yaml = existing_single.clone();
            merge_graphql_operation_value(&mut body_yaml, operation);
            body_yaml
        }
        (_, body) => graphql_body_value(body),
    })
}

fn collapsed_origin_body<'a>(
    existing: &'a [Value],
    origins: Option<&VariantOrigins>,
    is_projected: impl Fn(&Value) -> bool,
) -> Option<&'a Value> {
    let projected: Vec<&Value> = existing
        .iter()
        .filter(|value| is_projected(value))
        .collect();
    let index = match origins {
        Some(VariantOrigins::CollapsedFrom(index)) => *index,
        _ => {
            let mut selected = projected.iter().enumerate().filter(|(_, value)| {
                value
                    .as_mapping()
                    .and_then(|mapping| mapping.get("selected"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            });
            let (first, _) = selected.next()?;
            if selected.next().is_some() {
                None
            } else {
                Some(first)
            }
        }
    }?;
    projected.get(index)?.get("body")
}

fn merge_variant_sequence<T: BodyVariantItem>(
    existing: &[Value],
    variants: &[T],
    origin_slice: Option<&[Option<usize>]>,
    is_projected: impl Fn(&Value) -> bool,
    merge_body: impl Fn(&mut Value, &T::Value),
    new_body: impl Fn(&T::Value) -> Value,
) -> Value {
    let projected_yaml_indices: Vec<usize> = existing
        .iter()
        .enumerate()
        .filter_map(|(idx, value)| is_projected(value).then_some(idx))
        .collect();
    let surviving_origins: std::collections::HashSet<usize> = origin_slice
        .into_iter()
        .flatten()
        .filter_map(|origin| *origin)
        .collect();

    let mut rendered: Vec<Value> = variants
        .iter()
        .enumerate()
        .map(|(index, variant)| {
            let origin = origin_slice
                .and_then(|list| list[index])
                .and_then(|proj_idx| projected_yaml_indices.get(proj_idx).copied())
                .and_then(|yaml_idx| existing.get(yaml_idx));
            build_variant_value(origin, variant, &merge_body, &new_body)
        })
        .collect();

    let mut rendered_iter = rendered.drain(..);
    let mut output = Vec::with_capacity(existing.len().max(variants.len()));
    let mut projected_idx = 0usize;
    let use_all_projected_slots = origin_slice.is_none();

    for entry in existing {
        if !is_projected(entry) {
            output.push(entry.clone());
            continue;
        }
        let keep_slot = use_all_projected_slots || surviving_origins.contains(&projected_idx);
        projected_idx += 1;
        if keep_slot && let Some(next) = rendered_iter.next() {
            output.push(next);
        }
    }
    output.extend(rendered_iter);
    Value::Sequence(output)
}

fn build_variant_value<T: BodyVariantItem>(
    origin: Option<&Value>,
    variant: &T,
    merge_body: impl Fn(&mut Value, &T::Value),
    new_body: impl Fn(&T::Value) -> Value,
) -> Value {
    let mut mapping = origin
        .and_then(Value::as_mapping)
        .cloned()
        .unwrap_or_default();
    mapping.insert(
        string_key("title"),
        Value::String(variant.title().to_owned()),
    );
    let selected_key = string_key("selected");
    if mapping.contains_key(&selected_key) || variant.selected() {
        mapping.insert(selected_key, Value::Bool(variant.selected()));
    }
    let body_key = string_key("body");
    match mapping.get_mut(&body_key) {
        Some(existing_body) => merge_body(existing_body, variant.value()),
        None => {
            mapping.insert(body_key, new_body(variant.value()));
        }
    }
    Value::Mapping(mapping)
}

pub(super) fn websocket_message_set_value(message: &WebSocketMessageSet) -> Value {
    match message {
        WebSocketMessageSet::Single(message) => websocket_message_value(message),
        WebSocketMessageSet::Variants(variants) => Value::Sequence(
            variants
                .iter()
                .map(|variant| {
                    map([
                        ("title", Value::String(variant.title.clone())),
                        ("selected", Value::Bool(variant.selected)),
                        ("message", websocket_message_value(&variant.message)),
                    ])
                })
                .collect(),
        ),
    }
}

pub(super) fn websocket_message_value(message: &WebSocketMessage) -> Value {
    map([
        ("type", Value::String(message.kind.as_str().to_owned())),
        ("data", Value::String(message.data.clone())),
    ])
}

pub(super) fn body_value(body: &Body) -> Value {
    match body {
        Body::Raw(body) => map([
            (
                "type",
                Value::String(
                    match body.kind {
                        RawBodyKind::Json => "json",
                        RawBodyKind::Text => "text",
                        RawBodyKind::Xml => "xml",
                        RawBodyKind::Sparql => "sparql",
                    }
                    .to_owned(),
                ),
            ),
            ("data", Value::String(body.data.clone())),
        ]),
        Body::FormUrlEncoded(fields) => map([
            ("type", Value::String("form-urlencoded".to_owned())),
            (
                "data",
                Value::Sequence(fields.iter().map(form_field_value).collect()),
            ),
        ]),
        Body::Multipart(parts) => map([
            ("type", Value::String("multipart-form".to_owned())),
            (
                "data",
                Value::Sequence(parts.iter().map(multipart_part_value).collect()),
            ),
        ]),
        Body::File(files) => map([
            ("type", Value::String("file".to_owned())),
            (
                "data",
                Value::Sequence(files.iter().map(file_reference_value).collect()),
            ),
        ]),
    }
}

pub(super) fn form_field_value(field: &FormField) -> Value {
    map([
        ("name", Value::String(field.name.clone())),
        ("value", Value::String(field.value.clone())),
        ("disabled", Value::Bool(field.disabled)),
    ])
}

pub(super) fn multipart_part_value(part: &MultipartPart) -> Value {
    let mut value = match map([
        ("name", Value::String(part.name.clone())),
        (
            "type",
            Value::String(
                match part.kind {
                    MultipartPartKind::Text => "text",
                    MultipartPartKind::File => "file",
                }
                .to_owned(),
            ),
        ),
        (
            "value",
            match &part.value {
                MultipartValue::Single(value) => Value::String(value.clone()),
                MultipartValue::Multiple(values) => {
                    Value::Sequence(values.iter().cloned().map(Value::String).collect())
                }
            },
        ),
        ("disabled", Value::Bool(part.disabled)),
    ]) {
        Value::Mapping(value) => value,
        _ => unreachable!(),
    };
    value.insert(
        string_key("contentType"),
        part.content_type
            .clone()
            .map(Value::String)
            .unwrap_or(Value::Null),
    );
    Value::Mapping(value)
}

pub(super) fn file_reference_value(file: &FileReference) -> Value {
    map([
        ("filePath", Value::String(file.file_path.clone())),
        ("contentType", Value::String(file.content_type.clone())),
        ("selected", Value::Bool(file.selected)),
    ])
}

pub(super) fn authentication_value(authentication: &Authentication) -> Value {
    if authentication.kind == AuthenticationKind::Inherit {
        return Value::String("inherit".to_owned());
    }
    let mut value = serde_yaml_ng::Mapping::new();
    value.insert(
        string_key("type"),
        Value::String(authentication.kind.as_str().to_owned()),
    );
    value.extend(
        authentication
            .properties
            .iter()
            .map(|(name, value)| (Value::String(name.clone()), auth_property_value(value))),
    );
    Value::Mapping(value)
}

pub(super) fn auth_property_value(value: &AuthenticationValue) -> Value {
    match value {
        AuthenticationValue::String(value) => Value::String(value.clone()),
        AuthenticationValue::Number(value) => {
            serde_yaml_ng::from_str(value).unwrap_or_else(|_| Value::String(value.clone()))
        }
        AuthenticationValue::Boolean(value) => Value::Bool(*value),
        AuthenticationValue::Null => Value::Null,
        AuthenticationValue::Sequence(values) => {
            Value::Sequence(values.iter().map(auth_property_value).collect())
        }
        AuthenticationValue::Object(values) => Value::Mapping(
            values
                .iter()
                .map(|(name, value)| (Value::String(name.clone()), auth_property_value(value)))
                .collect(),
        ),
    }
}

/// Serializes declarations without interpreting expressions, operators, or values.
pub(super) fn assertions_value(assertions: &[probe_core::Assertion]) -> Value {
    Value::Sequence(
        assertions
            .iter()
            .map(|assertion| {
                let mut mapping = serde_yaml_ng::Mapping::new();
                mapping.insert(
                    string_key("expression"),
                    Value::String(assertion.expression.clone()),
                );
                mapping.insert(
                    string_key("operator"),
                    Value::String(assertion.operator.clone()),
                );
                if let Some(value) = &assertion.value {
                    mapping.insert(string_key("value"), Value::String(value.clone()));
                }
                if let Some(disabled) = assertion.disabled {
                    mapping.insert(string_key("disabled"), Value::Bool(disabled));
                }
                if let Some(description) = &assertion.description {
                    mapping.insert(string_key("description"), documentation_value(description));
                }
                Value::Mapping(mapping)
            })
            .collect(),
    )
}
