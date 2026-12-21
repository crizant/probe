use std::io::Read;

use probe_core::{
    Body, BodyVariant, BodyVariantItem, BodyVariantSelector, FieldPatch, GraphqlBody,
    GraphqlBodyVariant, GraphqlOperation, GraphqlUpdate, Request, RequestBody, RequestKind,
    RequestProtocol, RequestProtocolError, RequestUpdate, VariantOrigins, VariantSelectionState,
    add_variant_to_list, default_http_variant_body, delete_variant_entry, duplicate_variant_entry,
    http_body_type_label, promote_to_variants, rename_variant_entry, reorder_variant_entry,
    resolve_variant_index, select_variant_entry, selected_variant_index_for,
    variant_selection_state,
};
use serde_json::json;

use crate::{
    CliError, CommandOutput, WorkspaceInput, load,
    presentation::{
        body_json, graphql_json, raw_body_kind,
        table::{self, Column},
    },
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum VariantTarget {
    Index(usize),
    Title(String),
}

impl VariantTarget {
    pub(crate) fn as_selector(&self) -> BodyVariantSelector<'_> {
        match self {
            Self::Index(index) => BodyVariantSelector::Index(*index),
            Self::Title(title) => BodyVariantSelector::Title(title),
        }
    }
}

#[derive(Debug)]
pub(crate) enum VariantAction {
    List,
    Create {
        title: String,
        http_body: Option<Body>,
        graphql_update: Option<Box<GraphqlUpdate>>,
        existing_title: Option<String>,
        index: Option<usize>,
        select: bool,
    },
    Rename {
        target: VariantTarget,
        title: String,
    },
    Duplicate {
        target: VariantTarget,
        title: Option<String>,
        select: bool,
    },
    Select {
        target: VariantTarget,
    },
    Reorder {
        target: VariantTarget,
        index: usize,
    },
    Delete {
        target: VariantTarget,
    },
    Collapse {
        target: Option<VariantTarget>,
    },
}

pub(crate) fn execute(
    input: &WorkspaceInput,
    selector: &str,
    action: VariantAction,
    stdin: &mut impl Read,
) -> Result<CommandOutput, CliError> {
    if matches!(action, VariantAction::List) {
        let loaded = load(input, stdin)?;
        let key = loaded
            .request_key(selector)
            .ok_or_else(|| CliError::request_not_found(selector))?;
        let request = loaded
            .workspace()
            .request(key)
            .expect("repository request key must resolve");
        ensure_supported_protocol(request)?;
        return Ok(variant_output(selector, request, None));
    }

    let mut loaded = load(input, stdin)?;
    let key = loaded
        .request_key(selector)
        .ok_or_else(|| CliError::request_not_found(selector))?;
    let source = loaded
        .workspace()
        .request(key)
        .expect("repository request key must resolve")
        .clone();
    ensure_supported_protocol(&source)?;

    let (operation, update) = build_variant_update(&source, action)?;
    loaded
        .update_request(selector, &update)
        .map_err(CliError::persistence)?;
    let key = loaded
        .request_key(selector)
        .expect("successfully updated selector must resolve");
    let updated = loaded
        .workspace()
        .request(key)
        .expect("repository request key must resolve");
    Ok(variant_output(selector, updated, Some(operation)))
}

fn ensure_supported_protocol(request: &Request) -> Result<(), CliError> {
    if request.kind.is_websocket() {
        Err(CliError::request_protocol(
            RequestProtocolError::UnsupportedField {
                protocol: RequestProtocol::WebSocket,
                field: "body variants",
            },
        ))
    } else {
        Ok(())
    }
}

fn build_variant_update(
    source: &Request,
    action: VariantAction,
) -> Result<(&'static str, RequestUpdate), CliError> {
    match &source.kind {
        RequestKind::Http { body } => build_http_update(body.as_ref(), action),
        RequestKind::Graphql { body } => build_graphql_update(body.as_ref(), action),
        RequestKind::WebSocket { .. } => unreachable!("WebSocket rejected above"),
    }
}

fn invalid_index(message: impl Into<String>) -> CliError {
    CliError {
        category: "invalid_index",
        message: message.into(),
        exit_code: crate::INVALID_ARGUMENTS_EXIT_CODE,
        details: None,
    }
}

fn validate_title_arg(title: &str) -> Result<String, CliError> {
    probe_core::validate_variant_title(title)
        .map_err(|error| CliError::invalid_arguments(error.to_string()))
}

fn validate_insert_index(index: Option<usize>, len: usize) -> Result<(), CliError> {
    if let Some(index) = index
        && index > len
    {
        return Err(invalid_index(format!(
            "body variant index {index} is out of bounds"
        )));
    }
    Ok(())
}

fn validate_reorder_index(index: usize, len: usize) -> Result<(), CliError> {
    if index >= len {
        return Err(invalid_index(format!(
            "body variant index {index} is out of bounds"
        )));
    }
    Ok(())
}

fn build_http_update(
    existing: Option<&RequestBody>,
    action: VariantAction,
) -> Result<(&'static str, RequestUpdate), CliError> {
    match action {
        VariantAction::List => unreachable!("list handled before mutation"),
        VariantAction::Create {
            title,
            http_body,
            graphql_update,
            existing_title,
            index,
            select,
        } => {
            if graphql_update.is_some() {
                return Err(CliError::request_protocol(RequestProtocolError::NotGraphql));
            }
            let title = validate_title_arg(&title)?;
            let (next_variants, origins) = match existing {
                None => {
                    if existing_title.is_some() {
                        return Err(CliError::invalid_arguments(
                            "--existing-title applies only when converting a single body to variants",
                        ));
                    }
                    validate_insert_index(index, 0)?;
                    let value = http_body.unwrap_or_else(|| default_http_variant_body(None));
                    let (variants, _, _) =
                        promote_to_variants::<BodyVariant>(None, "", &title, value, index, true)
                            .map_err(CliError::request_protocol)?;
                    (variants, vec![None])
                }
                Some(RequestBody::Single(single)) => {
                    let preserved_title = existing_title
                        .as_deref()
                        .unwrap_or_else(|| http_body_type_label(single));
                    let preserved_title = validate_title_arg(preserved_title)?;
                    validate_insert_index(index, 1)?;
                    let value =
                        http_body.unwrap_or_else(|| default_http_variant_body(Some(single)));
                    let (variants, inserted, _) = promote_to_variants::<BodyVariant>(
                        Some(single.clone()),
                        &preserved_title,
                        &title,
                        value,
                        index,
                        select,
                    )
                    .map_err(CliError::request_protocol)?;
                    let mut origins = vec![Some(0)];
                    origins.insert(inserted, None);
                    (variants, origins)
                }
                Some(RequestBody::Variants(variants)) => {
                    if existing_title.is_some() {
                        return Err(CliError::invalid_arguments(
                            "--existing-title applies only when converting a single body to variants",
                        ));
                    }
                    let value = if variants.is_empty() {
                        http_body.unwrap_or_else(|| default_http_variant_body(None))
                    } else {
                        let selected_index = selected_variant_index_for(
                            "request body variants",
                            variants.iter().map(BodyVariantItem::selected),
                        )
                        .map_err(CliError::request_protocol)?;
                        http_body.unwrap_or_else(|| {
                            default_http_variant_body(Some(&variants[selected_index].body))
                        })
                    };
                    validate_insert_index(index, variants.len())?;
                    let mut next = variants.clone();
                    let inserted = add_variant_to_list(&mut next, &title, value, index, select)
                        .map_err(CliError::request_protocol)?;
                    let mut origins: Vec<Option<usize>> = (0..variants.len()).map(Some).collect();
                    origins.insert(inserted, None);
                    (next, origins)
                }
            };
            Ok((
                "create",
                RequestUpdate {
                    body: FieldPatch::Set(RequestBody::Variants(next_variants)),
                    body_variant_origins: Some(VariantOrigins::FromVariants(origins)),
                    ..RequestUpdate::default()
                },
            ))
        }
        action => {
            let edit = edit_variant_list(
                require_http_variants(existing)?,
                action,
                "request body variants",
            )?;
            let body = match edit.body {
                EditedBody::Variants(variants) => RequestBody::Variants(variants),
                EditedBody::Single(body) => RequestBody::Single(body),
            };
            Ok((
                edit.operation,
                RequestUpdate {
                    body: FieldPatch::Set(body),
                    body_variant_origins: Some(edit.origins),
                    ..RequestUpdate::default()
                },
            ))
        }
    }
}

fn build_graphql_update(
    existing: Option<&GraphqlBody>,
    action: VariantAction,
) -> Result<(&'static str, RequestUpdate), CliError> {
    match action {
        VariantAction::List => unreachable!("list handled before mutation"),
        VariantAction::Create {
            title,
            http_body,
            graphql_update,
            existing_title,
            index,
            select,
        } => {
            if http_body.is_some() {
                return Err(CliError::request_protocol(RequestProtocolError::NotHttp));
            }
            let title = validate_title_arg(&title)?;
            let mut value = GraphqlOperation::default();
            if let Some(update) = graphql_update {
                update.apply(&mut value);
            }
            let (next_variants, origins) = match existing {
                None => {
                    if existing_title.is_some() {
                        return Err(CliError::invalid_arguments(
                            "--existing-title applies only when converting a single body to variants",
                        ));
                    }
                    validate_insert_index(index, 0)?;
                    let (variants, _, _) = promote_to_variants::<GraphqlBodyVariant>(
                        None, "", &title, value, index, true,
                    )
                    .map_err(CliError::request_protocol)?;
                    (variants, vec![None])
                }
                Some(GraphqlBody::Single(single)) => {
                    let preserved_title = existing_title.as_deref().unwrap_or("Default");
                    let preserved_title = validate_title_arg(preserved_title)?;
                    validate_insert_index(index, 1)?;
                    let (variants, inserted, _) = promote_to_variants::<GraphqlBodyVariant>(
                        Some(single.clone()),
                        &preserved_title,
                        &title,
                        value,
                        index,
                        select,
                    )
                    .map_err(CliError::request_protocol)?;
                    let mut origins = vec![Some(0)];
                    origins.insert(inserted, None);
                    (variants, origins)
                }
                Some(GraphqlBody::Variants(variants)) => {
                    if existing_title.is_some() {
                        return Err(CliError::invalid_arguments(
                            "--existing-title applies only when converting a single body to variants",
                        ));
                    }
                    if !variants.is_empty() {
                        selected_variant_index_for(
                            "GraphQL body variants",
                            variants.iter().map(BodyVariantItem::selected),
                        )
                        .map_err(CliError::request_protocol)?;
                    }
                    validate_insert_index(index, variants.len())?;
                    let mut next = variants.clone();
                    let inserted = add_variant_to_list(&mut next, &title, value, index, select)
                        .map_err(CliError::request_protocol)?;
                    let mut origins: Vec<Option<usize>> = (0..variants.len()).map(Some).collect();
                    origins.insert(inserted, None);
                    (next, origins)
                }
            };
            Ok((
                "create",
                RequestUpdate {
                    graphql_body: FieldPatch::Set(GraphqlBody::Variants(next_variants)),
                    graphql_variant_origins: Some(VariantOrigins::FromVariants(origins)),
                    ..RequestUpdate::default()
                },
            ))
        }
        action => {
            let edit = edit_variant_list(
                require_graphql_variants(existing)?,
                action,
                "GraphQL body variants",
            )?;
            let body = match edit.body {
                EditedBody::Variants(variants) => GraphqlBody::Variants(variants),
                EditedBody::Single(body) => GraphqlBody::Single(body),
            };
            Ok((
                edit.operation,
                RequestUpdate {
                    graphql_body: FieldPatch::Set(body),
                    graphql_variant_origins: Some(edit.origins),
                    ..RequestUpdate::default()
                },
            ))
        }
    }
}

enum EditedBody<T: BodyVariantItem> {
    Variants(Vec<T>),
    Single(T::Value),
}

struct VariantEdit<T: BodyVariantItem> {
    operation: &'static str,
    body: EditedBody<T>,
    origins: VariantOrigins,
}

fn edit_variant_list<T: BodyVariantItem>(
    variants: &[T],
    action: VariantAction,
    label: &str,
) -> Result<VariantEdit<T>, CliError> {
    let resolve = |target: VariantTarget| {
        resolve_variant_index(variants, target.as_selector()).map_err(CliError::request_protocol)
    };
    let selected = || {
        selected_variant_index_for(label, variants.iter().map(BodyVariantItem::selected))
            .map_err(CliError::request_protocol)
    };
    let mut next = variants.to_vec();
    let mut origins: Vec<Option<usize>> = (0..variants.len()).map(Some).collect();
    let operation = match action {
        VariantAction::Rename { target, title } => {
            let title = validate_title_arg(&title)?;
            rename_variant_entry(&mut next, resolve(target)?, &title)
                .map_err(CliError::request_protocol)?;
            "rename"
        }
        VariantAction::Duplicate {
            target,
            title,
            select,
        } => {
            let title = title.as_deref().map(validate_title_arg).transpose()?;
            selected()?;
            let source = resolve(target)?;
            let inserted = duplicate_variant_entry(&mut next, source, title.as_deref(), select)
                .map_err(CliError::request_protocol)?;
            origins.insert(inserted, Some(source));
            "duplicate"
        }
        VariantAction::Select { target } => {
            select_variant_entry(&mut next, resolve(target)?)
                .map_err(CliError::request_protocol)?;
            "select"
        }
        VariantAction::Reorder { target, index } => {
            let source = resolve(target)?;
            validate_reorder_index(index, next.len())?;
            reorder_variant_entry(&mut next, source, index).map_err(CliError::request_protocol)?;
            let moved = origins.remove(source);
            origins.insert(index, moved);
            "reorder"
        }
        VariantAction::Delete { target } => {
            if next.len() == 1 {
                return Err(CliError::invalid_arguments(
                    "cannot delete the last body variant; use 'probe request variant collapse' to convert back to a single body",
                ));
            }
            selected()?;
            let removed = resolve(target)?;
            delete_variant_entry(&mut next, removed).map_err(CliError::request_protocol)?;
            origins.remove(removed);
            "delete"
        }
        VariantAction::Collapse { target } => {
            let selected = selected()?;
            let index = target.map(resolve).transpose()?.unwrap_or(selected);
            return Ok(VariantEdit {
                operation: "collapse",
                body: EditedBody::Single(variants[index].value().clone()),
                origins: VariantOrigins::CollapsedFrom(Some(index)),
            });
        }
        VariantAction::List | VariantAction::Create { .. } => {
            unreachable!("list and create are handled before editing")
        }
    };
    Ok(VariantEdit {
        operation,
        body: EditedBody::Variants(next),
        origins: VariantOrigins::FromVariants(origins),
    })
}

fn require_http_variants(existing: Option<&RequestBody>) -> Result<&[BodyVariant], CliError> {
    match existing {
        Some(RequestBody::Variants(variants)) => Ok(variants),
        _ => Err(CliError::request_protocol(
            RequestProtocolError::InvalidBodySelection(
                "request does not have body variants".to_owned(),
            ),
        )),
    }
}

fn require_graphql_variants(
    existing: Option<&GraphqlBody>,
) -> Result<&[GraphqlBodyVariant], CliError> {
    match existing {
        Some(GraphqlBody::Variants(variants)) => Ok(variants),
        _ => Err(CliError::request_protocol(
            RequestProtocolError::InvalidBodySelection(
                "request does not have body variants".to_owned(),
            ),
        )),
    }
}

fn variant_output(selector: &str, request: &Request, operation: Option<&str>) -> CommandOutput {
    let (mode, selection_state, json_variants, rows) = match &request.kind {
        RequestKind::Http { body: None } | RequestKind::Graphql { body: None } => {
            ("none", None, Vec::new(), Vec::new())
        }
        RequestKind::Http {
            body: Some(RequestBody::Single(_)),
        }
        | RequestKind::Graphql {
            body: Some(GraphqlBody::Single(_)),
        } => ("single", None, Vec::new(), Vec::new()),
        RequestKind::Http {
            body: Some(RequestBody::Variants(variants)),
        } => {
            let state = variant_selection_state(variants.iter().map(BodyVariantItem::selected));
            let json_variants = variants
                .iter()
                .enumerate()
                .map(|(index, variant)| {
                    json!({
                        "index": index,
                        "title": variant.title,
                        "selected": variant.selected,
                        "body": body_json(&variant.body),
                    })
                })
                .collect();
            let rows = variants
                .iter()
                .enumerate()
                .map(|(index, variant)| {
                    let kind = match &variant.body {
                        Body::Raw(raw) => raw_body_kind(&raw.kind),
                        Body::FormUrlEncoded(_) => "form-urlencoded",
                        Body::Multipart(_) => "multipart-form",
                        Body::File(_) => "file",
                    };
                    [
                        index.to_string(),
                        if variant.selected { "*" } else { "" }.to_owned(),
                        variant.title.clone(),
                        kind.to_owned(),
                    ]
                })
                .collect();
            ("variants", Some(state), json_variants, rows)
        }
        RequestKind::Graphql {
            body: Some(GraphqlBody::Variants(variants)),
        } => {
            let state = variant_selection_state(variants.iter().map(BodyVariantItem::selected));
            let json_variants = variants
                .iter()
                .enumerate()
                .map(|(index, variant)| {
                    json!({
                        "index": index,
                        "title": variant.title,
                        "selected": variant.selected,
                        "graphql": graphql_json(&variant.body),
                    })
                })
                .collect();
            let rows = variants
                .iter()
                .enumerate()
                .map(|(index, variant)| {
                    let summary = variant
                        .body
                        .operation_name
                        .clone()
                        .unwrap_or_else(|| "graphql".to_owned());
                    [
                        index.to_string(),
                        if variant.selected { "*" } else { "" }.to_owned(),
                        variant.title.clone(),
                        summary,
                    ]
                })
                .collect();
            ("variants", Some(state), json_variants, rows)
        }
        RequestKind::WebSocket { .. } => unreachable!("WebSocket rejected before formatting"),
    };

    let valid_selection = selection_state.is_none_or(VariantSelectionState::is_valid);
    let selection_issue = selection_state.and_then(VariantSelectionState::issue_code);
    let selected_index = selection_state.and_then(VariantSelectionState::selected_index);

    let mut human = String::new();
    if let Some(operation) = operation {
        human.push_str(&format!("Updated variants ({operation}): {selector}\n"));
    }
    if mode != "variants" {
        human.push_str(&format!("Mode: {mode}\n"));
    } else {
        if let Some(issue) = selection_issue {
            human.push_str(&format!("Selection: invalid ({issue})\n"));
        }
        if rows.is_empty() {
            human.push_str("  (none)\n");
        } else {
            human.push_str(&table::render_terminal(
                &[
                    Column::compact("INDEX"),
                    Column::compact("SELECTED"),
                    Column::text("TITLE", 36),
                    Column::remaining("TYPE"),
                ],
                &rows,
            ));
        }
    }

    let mut value = json!({
        "selector": selector,
        "type": request.kind.as_str(),
        "mode": mode,
        "validSelection": valid_selection,
        "selectionIssue": selection_issue,
        "selectedIndex": selected_index,
        "variants": json_variants,
    });
    if let Some(operation) = operation {
        value["operation"] = json!(operation);
    }

    CommandOutput { human, json: value }
}
