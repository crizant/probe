use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
};

use probe_core::{
    Authentication, AuthenticationKind, AuthenticationValue, Body, QueryParameter, RawBody,
    RawBodyKind, Request, RequestBody, RequestKey, RequestKind, synchronize_path_parameters,
};

pub(crate) const ASSERTION_OPERATORS: [&str; 8] = [
    "equals",
    "notEquals",
    "contains",
    "notContains",
    "greaterThan",
    "lessThan",
    "isNull",
    "isNotNull",
];

#[derive(Clone, Copy)]
pub(crate) enum AssertionField {
    Expression,
    Operator,
    Value,
    Description,
}

impl AssertionField {
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Expression => "assertion-expression",
            Self::Operator => "assertion-operator-value",
            Self::Value => "assertion-value",
            Self::Description => "assertion-description",
        }
    }
}

pub(crate) enum AssertionEdit {
    Add,
    Remove(usize),
    Enabled(usize, bool),
    Text(usize, AssertionField, String),
}

impl AssertionEdit {
    pub(crate) fn apply(self, request: &mut Request) {
        if request.kind.is_websocket() {
            return;
        }
        if matches!(self, Self::Add) {
            request
                .runtime
                .assertions
                .get_or_insert_default()
                .push(probe_core::Assertion {
                    expression: "response.status".into(),
                    operator: "equals".into(),
                    value: Some("200".into()),
                    disabled: None,
                    description: None,
                });
            return;
        }
        let Some(rows) = request.runtime.assertions.as_mut() else {
            return;
        };
        match self {
            Self::Add => unreachable!(),
            Self::Remove(index) => {
                if index < rows.len() {
                    rows.remove(index);
                }
            }
            Self::Enabled(index, enabled) => {
                if let Some(row) = rows.get_mut(index)
                    && (row.disabled != Some(true)) != enabled
                {
                    row.disabled = Some(!enabled);
                }
            }
            Self::Text(index, field, text) => {
                let Some(row) = rows.get_mut(index) else {
                    return;
                };
                match field {
                    AssertionField::Expression => row.expression = text,
                    AssertionField::Operator => row.operator = text,
                    AssertionField::Value => {
                        if row.value.as_deref().unwrap_or_default() != text {
                            row.value = Some(text);
                        }
                    }
                    AssertionField::Description => match &mut row.description {
                        Some(probe_core::Documentation::Content { content, .. }) => *content = text,
                        Some(probe_core::Documentation::Text(value)) => *value = text,
                        _ if !text.is_empty() => {
                            row.description = Some(probe_core::Documentation::Text(text))
                        }
                        _ => {}
                    },
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum EditorSection {
    #[default]
    Path,
    Query,
    Headers,
    Body,
    Authentication,
    Docs,
    Assertions,
    GraphqlQuery,
    GraphqlVariables,
    GraphqlOperationName,
    GraphqlExtensions,
    WebSocketMessage,
}

impl EditorSection {
    pub(crate) const ALL_HTTP: [Self; 7] = [
        Self::Path,
        Self::Query,
        Self::Headers,
        Self::Body,
        Self::Authentication,
        Self::Docs,
        Self::Assertions,
    ];

    pub(crate) const ALL_GRAPHQL: [Self; 10] = [
        Self::Path,
        Self::Query,
        Self::Headers,
        Self::GraphqlQuery,
        Self::GraphqlVariables,
        Self::GraphqlOperationName,
        Self::GraphqlExtensions,
        Self::Authentication,
        Self::Docs,
        Self::Assertions,
    ];

    pub(crate) const ALL_WEBSOCKET: [Self; 4] = [
        Self::WebSocketMessage,
        Self::Headers,
        Self::Authentication,
        Self::Docs,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Query => "Query",
            Self::Path => "Path",
            Self::Headers => "Headers",
            Self::Body => "Body",
            Self::Authentication => "Authentication",
            Self::Docs => "Documentation",
            Self::Assertions => "Assertions",
            Self::GraphqlQuery => "Document",
            Self::GraphqlVariables => "Variables",
            Self::GraphqlOperationName => "Operation name",
            Self::GraphqlExtensions => "Extensions",
            Self::WebSocketMessage => "Message",
        }
    }

    pub(crate) const fn is_graphql(self) -> bool {
        matches!(
            self,
            Self::GraphqlQuery
                | Self::GraphqlVariables
                | Self::GraphqlOperationName
                | Self::GraphqlExtensions
        )
    }

    pub(crate) fn available_for(self, protocol: probe_core::RequestProtocol) -> bool {
        Self::for_protocol(protocol).contains(&self)
    }

    pub(crate) fn for_protocol(protocol: probe_core::RequestProtocol) -> &'static [Self] {
        match protocol {
            probe_core::RequestProtocol::Graphql => &Self::ALL_GRAPHQL,
            probe_core::RequestProtocol::Http => &Self::ALL_HTTP,
            probe_core::RequestProtocol::WebSocket => &Self::ALL_WEBSOCKET,
        }
    }
}

pub(crate) fn url_bar_value(request: &Request) -> String {
    let url = request.url.as_deref().unwrap_or_default();
    let query = request
        .query_parameters
        .iter()
        .filter(|parameter| !parameter.disabled)
        .map(|parameter| {
            format!(
                "{}={}",
                encode_query_component(&parameter.name),
                encode_query_component(&parameter.value)
            )
        })
        .collect::<Vec<_>>()
        .join("&");
    if query.is_empty() {
        return url.to_owned();
    }
    let (before_fragment, fragment) = url.split_once('#').unwrap_or((url, ""));
    let separator = if before_fragment.contains('?') {
        '&'
    } else {
        '?'
    };
    let fragment_separator = if fragment.is_empty() { "" } else { "#" };
    format!("{before_fragment}{separator}{query}{fragment_separator}{fragment}")
}

pub(crate) fn apply_url_bar_value(request: &mut Request, value: &str) {
    if request.kind.is_websocket() {
        request.url = Some(value.to_owned());
        return;
    }
    let (without_fragment, fragment) = value.split_once('#').unwrap_or((value, ""));
    let (url, query) = without_fragment
        .split_once('?')
        .unwrap_or((without_fragment, ""));
    request.url = Some(if fragment.is_empty() {
        url.to_owned()
    } else {
        format!("{url}#{fragment}")
    });
    let disabled = request
        .query_parameters
        .iter()
        .filter(|parameter| parameter.disabled)
        .cloned();
    let enabled = query
        .split('&')
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            let (name, value) = entry.split_once('=').unwrap_or((entry, ""));
            QueryParameter {
                name: decode_query_component(name),
                value: decode_query_component(value),
                disabled: false,
            }
        });
    request.query_parameters = enabled.chain(disabled).collect();
    synchronize_path_parameters(request);
}

fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'{' | b'}') {
            encoded.push(char::from(byte));
        } else {
            use std::fmt::Write as _;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn decode_query_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2]))
        {
            decoded.push(high * 16 + low);
            index += 3;
        } else {
            decoded.push(if bytes[index] == b'+' {
                b' '
            } else {
                bytes[index]
            });
            index += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

const fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct VariantTrack {
    id: u64,
    origin: Option<usize>,
    source_id: Option<u64>,
}

#[derive(Debug)]
pub(crate) enum VariantSaveSnapshot {
    Variants(Vec<VariantTrack>),
    Single(u64),
    None,
}

fn is_variant_scoped_slot(slot: &str) -> bool {
    matches!(
        slot,
        "body-json"
            | "body-text"
            | "body-xml"
            | "body-sparql"
            | "graphql-query"
            | "graphql-variables"
            | "graphql-extensions"
    )
}

#[derive(Debug, Default)]
pub(crate) struct RequestEditorState {
    sections: HashMap<RequestKey, EditorSection>,
    editors: RefCell<BTreeMap<(RequestKey, &'static str), crate::components::RetainedEditorState>>,
    variant_editors:
        RefCell<BTreeMap<(RequestKey, u64, &'static str), crate::components::RetainedEditorState>>,
    scrolls: RefCell<BTreeMap<(RequestKey, EditorSection), gpui_kit::ScrollHandle>>,
    assertion_focus: Cell<Option<(RequestKey, usize)>>,
    body_drafts: BTreeMap<(RequestKey, Option<u64>, BodyEditorKind), RequestBody>,
    next_variant_id: u64,
    variant_tracks: HashMap<RequestKey, Vec<VariantTrack>>,
    active_variant_ids: HashMap<RequestKey, u64>,
    collapsed_origins: HashMap<RequestKey, VariantTrack>,
}

impl RequestEditorState {
    pub(crate) fn editor(
        &self,
        key: RequestKey,
        slot: &'static str,
    ) -> crate::components::RetainedEditorState {
        if is_variant_scoped_slot(slot)
            && let Some(&variant_id) = self.active_variant_ids.get(&key)
        {
            return self.body_editor(key, Some(variant_id), slot);
        }
        self.editors
            .borrow_mut()
            .entry((key, slot))
            .or_default()
            .clone()
    }

    pub(crate) fn body_editor(
        &self,
        key: RequestKey,
        variant_id: Option<u64>,
        slot: &'static str,
    ) -> crate::components::RetainedEditorState {
        match variant_id {
            Some(id) => self
                .variant_editors
                .borrow_mut()
                .entry((key, id, slot))
                .or_default()
                .clone(),
            None => self
                .editors
                .borrow_mut()
                .entry((key, slot))
                .or_default()
                .clone(),
        }
    }

    fn alloc_variant_id(&mut self) -> u64 {
        let id = self.next_variant_id;
        self.next_variant_id = self.next_variant_id.wrapping_add(1);
        id
    }

    pub(crate) fn active_variant_id(&self, key: RequestKey) -> Option<u64> {
        self.active_variant_ids.get(&key).copied()
    }

    pub(crate) fn sync_variant_tracks(&mut self, key: RequestKey, request: &Request) {
        let variant_info = match &request.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => Some((
                variants.len(),
                probe_core::variant_selection_state(variants.iter().map(|v| v.selected))
                    .selected_index(),
            )),
            RequestKind::Graphql {
                body: Some(probe_core::GraphqlBody::Variants(variants)),
            } => Some((
                variants.len(),
                probe_core::variant_selection_state(variants.iter().map(|v| v.selected))
                    .selected_index(),
            )),
            _ => None,
        };
        let Some((len, selected_index)) = variant_info else {
            self.variant_tracks.remove(&key);
            self.active_variant_ids.remove(&key);
            return;
        };
        let needs_rebuild = self
            .variant_tracks
            .get(&key)
            .is_none_or(|tracks| tracks.len() != len);
        if needs_rebuild {
            let tracks = (0..len)
                .map(|index| VariantTrack {
                    id: self.alloc_variant_id(),
                    origin: Some(index),
                    source_id: None,
                })
                .collect();
            self.variant_tracks.insert(key, tracks);
        }
        if let Some(selected) = selected_index
            && let Some(track) = self
                .variant_tracks
                .get(&key)
                .and_then(|tracks| tracks.get(selected))
        {
            self.active_variant_ids.insert(key, track.id);
        } else {
            self.active_variant_ids.remove(&key);
        }
    }

    pub(crate) fn variant_order_changed(&self, key: RequestKey) -> bool {
        self.variant_tracks.get(&key).is_some_and(|tracks| {
            tracks
                .iter()
                .enumerate()
                .any(|(index, track)| track.origin != Some(index))
        })
    }

    pub(crate) fn variant_origins_for_update(
        &self,
        key: RequestKey,
        update: &probe_core::RequestUpdate,
    ) -> (
        Option<probe_core::VariantOrigins>,
        Option<probe_core::VariantOrigins>,
    ) {
        let http = match &update.body {
            probe_core::FieldPatch::Set(RequestBody::Variants(_)) => self
                .variant_tracks
                .get(&key)
                .map(|tracks| {
                    probe_core::VariantOrigins::FromVariants(
                        tracks.iter().map(|track| track.origin).collect(),
                    )
                })
                .or_else(|| update.body_variant_origins.clone()),
            probe_core::FieldPatch::Set(RequestBody::Single(_)) => self
                .collapsed_origins
                .get(&key)
                .map(|track| probe_core::VariantOrigins::CollapsedFrom(track.origin))
                .or_else(|| update.body_variant_origins.clone()),
            _ => None,
        };
        let graphql = match &update.graphql_body {
            probe_core::FieldPatch::Set(probe_core::GraphqlBody::Variants(_)) => self
                .variant_tracks
                .get(&key)
                .map(|tracks| {
                    probe_core::VariantOrigins::FromVariants(
                        tracks.iter().map(|track| track.origin).collect(),
                    )
                })
                .or_else(|| update.graphql_variant_origins.clone()),
            probe_core::FieldPatch::Set(probe_core::GraphqlBody::Single(_)) => self
                .collapsed_origins
                .get(&key)
                .map(|track| probe_core::VariantOrigins::CollapsedFrom(track.origin))
                .or_else(|| update.graphql_variant_origins.clone()),
            _ => None,
        };
        (http, graphql)
    }

    pub(crate) fn snapshot_variant_save(
        &mut self,
        key: RequestKey,
        request: &Request,
    ) -> VariantSaveSnapshot {
        if let Some(tracks) = self.variant_tracks.get_mut(&key) {
            let saved = tracks.clone();
            for track in tracks {
                track.source_id = None;
            }
            return VariantSaveSnapshot::Variants(saved);
        }
        let single = matches!(
            &request.kind,
            RequestKind::Http {
                body: Some(RequestBody::Single(_))
            } | RequestKind::Graphql {
                body: Some(probe_core::GraphqlBody::Single(_))
            }
        );
        if single {
            let track = if let Some(track) = self.collapsed_origins.get(&key) {
                *track
            } else {
                let track = VariantTrack {
                    id: self.alloc_variant_id(),
                    origin: Some(0),
                    source_id: None,
                };
                self.collapsed_origins.insert(key, track);
                track
            };
            if let Some(current) = self.collapsed_origins.get_mut(&key) {
                current.source_id = None;
            }
            VariantSaveSnapshot::Single(track.id)
        } else {
            VariantSaveSnapshot::None
        }
    }

    pub(crate) fn acknowledge_saved_variants(
        &mut self,
        key: RequestKey,
        snapshot: &VariantSaveSnapshot,
    ) {
        let rebase = |track: &mut VariantTrack| {
            track.origin = match snapshot {
                VariantSaveSnapshot::Variants(saved) => saved
                    .iter()
                    .position(|old| old.id == track.id)
                    .or_else(|| {
                        track
                            .source_id
                            .and_then(|id| saved.iter().position(|old| old.id == id))
                    })
                    .or_else(|| {
                        track.origin.and_then(|origin| {
                            saved.iter().position(|old| old.origin == Some(origin))
                        })
                    }),
                VariantSaveSnapshot::Single(id) => {
                    (track.id == *id || track.source_id == Some(*id)).then_some(0)
                }
                VariantSaveSnapshot::None => None,
            };
            track.source_id = None;
        };
        if let Some(track) = self.collapsed_origins.get_mut(&key) {
            rebase(track);
        }
        if let Some(tracks) = self.variant_tracks.get_mut(&key) {
            for track in tracks {
                rebase(track);
            }
        }
    }

    pub(crate) fn create_body_variant(
        &mut self,
        key: RequestKey,
        request: &mut Request,
        title: &str,
    ) -> Result<(), probe_core::RequestProtocolError> {
        let (inserted, promoted) = match &mut request.kind {
            RequestKind::Http { body } => match body.clone() {
                None => {
                    let (variants, inserted, promoted) =
                        probe_core::promote_to_variants::<probe_core::BodyVariant>(
                            None,
                            "",
                            title,
                            probe_core::default_http_variant_body(None),
                            None,
                            true,
                        )?;
                    *body = Some(RequestBody::Variants(variants));
                    (inserted, promoted)
                }
                Some(RequestBody::Single(single)) => {
                    let preserved = probe_core::http_body_type_label(&single);
                    let new_body = probe_core::default_http_variant_body(Some(&single));
                    let (variants, inserted, promoted) =
                        probe_core::promote_to_variants::<probe_core::BodyVariant>(
                            Some(single),
                            preserved,
                            title,
                            new_body,
                            None,
                            true,
                        )?;
                    *body = Some(RequestBody::Variants(variants));
                    (inserted, promoted)
                }
                Some(RequestBody::Variants(mut variants)) => {
                    let new_body = if variants.is_empty() {
                        probe_core::default_http_variant_body(None)
                    } else {
                        let selected_index = probe_core::selected_variant_index_for(
                            "request body variants",
                            variants.iter().map(|variant| variant.selected),
                        )?;
                        probe_core::default_http_variant_body(Some(&variants[selected_index].body))
                    };
                    let inserted = probe_core::add_variant_to_list(
                        &mut variants,
                        title,
                        new_body,
                        None,
                        true,
                    )?;
                    *body = Some(RequestBody::Variants(variants));
                    (inserted, false)
                }
            },
            RequestKind::Graphql { body } => match body.clone() {
                None => {
                    let (variants, inserted, promoted) =
                        probe_core::promote_to_variants::<probe_core::GraphqlBodyVariant>(
                            None,
                            "",
                            title,
                            probe_core::GraphqlOperation::default(),
                            None,
                            true,
                        )?;
                    *body = Some(probe_core::GraphqlBody::Variants(variants));
                    (inserted, promoted)
                }
                Some(probe_core::GraphqlBody::Single(single)) => {
                    let (variants, inserted, promoted) =
                        probe_core::promote_to_variants::<probe_core::GraphqlBodyVariant>(
                            Some(single),
                            "Default",
                            title,
                            probe_core::GraphqlOperation::default(),
                            None,
                            true,
                        )?;
                    *body = Some(probe_core::GraphqlBody::Variants(variants));
                    (inserted, promoted)
                }
                Some(probe_core::GraphqlBody::Variants(mut variants)) => {
                    if !variants.is_empty() {
                        probe_core::selected_variant_index_for(
                            "GraphQL body variants",
                            variants.iter().map(|variant| variant.selected),
                        )?;
                    }
                    let inserted = probe_core::add_variant_to_list(
                        &mut variants,
                        title,
                        probe_core::GraphqlOperation::default(),
                        None,
                        true,
                    )?;
                    *body = Some(probe_core::GraphqlBody::Variants(variants));
                    (inserted, false)
                }
            },
            RequestKind::WebSocket { .. } => {
                return Err(probe_core::RequestProtocolError::UnsupportedField {
                    protocol: probe_core::RequestProtocol::WebSocket,
                    field: "body variants",
                });
            }
        };
        let new_id = self.alloc_variant_id();
        if promoted {
            let collapsed = self.collapsed_origins.remove(&key);
            let promoted_id = collapsed
                .map(|track| track.id)
                .unwrap_or_else(|| self.alloc_variant_id());
            // Move single-body retained editors and drafts to the preserved variant
            // so undo history and unsaved drafts remain intact across promotion.
            for slot in [
                "body-json",
                "body-text",
                "body-xml",
                "body-sparql",
                "graphql-query",
                "graphql-variables",
                "graphql-extensions",
            ] {
                if let Some(editor) = self.editors.get_mut().remove(&(key, slot)) {
                    self.variant_editors
                        .get_mut()
                        .insert((key, promoted_id, slot), editor);
                }
            }
            let single_drafts: Vec<_> = self
                .body_drafts
                .iter()
                .filter_map(|((owner, vid, kind), body)| {
                    (*owner == key && vid.is_none()).then_some((*kind, body.clone()))
                })
                .collect();
            for (kind, body) in single_drafts {
                self.body_drafts.remove(&(key, None, kind));
                self.body_drafts
                    .insert((key, Some(promoted_id), kind), body);
            }
            let mut tracks = vec![VariantTrack {
                id: promoted_id,
                origin: collapsed.map_or(Some(0), |track| track.origin),
                source_id: collapsed.and_then(|track| track.source_id),
            }];
            tracks.insert(
                inserted,
                VariantTrack {
                    id: new_id,
                    origin: None,
                    source_id: None,
                },
            );
            self.collapsed_origins.remove(&key);
            self.variant_tracks.insert(key, tracks);
        } else {
            self.collapsed_origins.remove(&key);
            let tracks = self.variant_tracks.entry(key).or_default();
            tracks.insert(
                inserted.min(tracks.len()),
                VariantTrack {
                    id: new_id,
                    origin: None,
                    source_id: None,
                },
            );
        }
        self.active_variant_ids.insert(key, new_id);
        Ok(())
    }

    pub(crate) fn select_body_variant(
        &mut self,
        key: RequestKey,
        request: &mut Request,
        index: usize,
    ) -> Result<(), probe_core::RequestProtocolError> {
        self.sync_variant_tracks(key, request);
        match &mut request.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => probe_core::select_variant_entry(variants, index)?,
            RequestKind::Graphql {
                body: Some(probe_core::GraphqlBody::Variants(variants)),
            } => probe_core::select_variant_entry(variants, index)?,
            _ => {
                return Err(probe_core::RequestProtocolError::InvalidBodySelection(
                    "request does not have body variants".to_owned(),
                ));
            }
        }
        if let Some(track) = self
            .variant_tracks
            .get(&key)
            .and_then(|tracks| tracks.get(index))
        {
            self.active_variant_ids.insert(key, track.id);
        }
        Ok(())
    }

    pub(crate) fn rename_body_variant(
        &mut self,
        key: RequestKey,
        request: &mut Request,
        index: usize,
        title: &str,
    ) -> Result<(), probe_core::RequestProtocolError> {
        self.sync_variant_tracks(key, request);
        match &mut request.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => probe_core::rename_variant_entry(variants, index, title),
            RequestKind::Graphql {
                body: Some(probe_core::GraphqlBody::Variants(variants)),
            } => probe_core::rename_variant_entry(variants, index, title),
            _ => Err(probe_core::RequestProtocolError::InvalidBodySelection(
                "request does not have body variants".to_owned(),
            )),
        }
    }

    pub(crate) fn duplicate_body_variant(
        &mut self,
        key: RequestKey,
        request: &mut Request,
        index: usize,
    ) -> Result<usize, probe_core::RequestProtocolError> {
        self.sync_variant_tracks(key, request);
        let inserted = match &mut request.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => probe_core::duplicate_variant_entry(variants, index, None, true)?,
            RequestKind::Graphql {
                body: Some(probe_core::GraphqlBody::Variants(variants)),
            } => probe_core::duplicate_variant_entry(variants, index, None, true)?,
            _ => {
                return Err(probe_core::RequestProtocolError::InvalidBodySelection(
                    "request does not have body variants".to_owned(),
                ));
            }
        };
        let new_id = self.alloc_variant_id();
        let source = self
            .variant_tracks
            .get(&key)
            .and_then(|tracks| tracks.get(index))
            .copied();
        let origin = source.and_then(|track| track.origin);
        let source_id = source.map(|track| track.source_id.unwrap_or(track.id));
        self.variant_tracks.entry(key).or_default().insert(
            inserted,
            VariantTrack {
                id: new_id,
                origin,
                source_id,
            },
        );
        self.active_variant_ids.insert(key, new_id);
        Ok(inserted)
    }

    pub(crate) fn reorder_body_variant(
        &mut self,
        key: RequestKey,
        request: &mut Request,
        from: usize,
        to: usize,
    ) -> Result<(), probe_core::RequestProtocolError> {
        self.sync_variant_tracks(key, request);
        match &mut request.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => probe_core::reorder_variant_entry(variants, from, to)?,
            RequestKind::Graphql {
                body: Some(probe_core::GraphqlBody::Variants(variants)),
            } => probe_core::reorder_variant_entry(variants, from, to)?,
            _ => {
                return Err(probe_core::RequestProtocolError::InvalidBodySelection(
                    "request does not have body variants".to_owned(),
                ));
            }
        }
        if let Some(tracks) = self.variant_tracks.get_mut(&key)
            && from < tracks.len()
            && to < tracks.len()
            && from != to
        {
            let moved = tracks.remove(from);
            tracks.insert(to, moved);
        }
        Ok(())
    }

    pub(crate) fn delete_body_variant(
        &mut self,
        key: RequestKey,
        request: &mut Request,
        index: usize,
    ) -> Result<(), probe_core::RequestProtocolError> {
        self.sync_variant_tracks(key, request);
        let next_selected = match &mut request.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => {
                probe_core::delete_variant_entry(variants, index)?;
                probe_core::variant_selection_state(variants.iter().map(|v| v.selected))
                    .selected_index()
            }
            RequestKind::Graphql {
                body: Some(probe_core::GraphqlBody::Variants(variants)),
            } => {
                probe_core::delete_variant_entry(variants, index)?;
                probe_core::variant_selection_state(variants.iter().map(|v| v.selected))
                    .selected_index()
            }
            _ => {
                return Err(probe_core::RequestProtocolError::InvalidBodySelection(
                    "request does not have body variants".to_owned(),
                ));
            }
        };
        let removed_id = self
            .variant_tracks
            .get_mut(&key)
            .and_then(|tracks| (index < tracks.len()).then(|| tracks.remove(index).id));
        if let Some(removed_id) = removed_id {
            self.variant_editors
                .get_mut()
                .retain(|(owner, vid, _), _| !(*owner == key && *vid == removed_id));
            self.body_drafts
                .retain(|(owner, vid, _), _| !(*owner == key && *vid == Some(removed_id)));
        }
        if let Some(selected) = next_selected
            && let Some(track) = self
                .variant_tracks
                .get(&key)
                .and_then(|tracks| tracks.get(selected))
        {
            self.active_variant_ids.insert(key, track.id);
        } else {
            self.active_variant_ids.remove(&key);
        }
        Ok(())
    }

    pub(crate) fn collapse_body_variants(
        &mut self,
        key: RequestKey,
        request: &mut Request,
    ) -> Result<(), probe_core::RequestProtocolError> {
        self.sync_variant_tracks(key, request);
        let selected_index = match &mut request.kind {
            RequestKind::Http { body } => {
                let Some(RequestBody::Variants(variants)) = body.clone() else {
                    return Err(probe_core::RequestProtocolError::InvalidBodySelection(
                        "request does not have body variants".to_owned(),
                    ));
                };
                match probe_core::selected_variant_index_for(
                    "request body variants",
                    variants.iter().map(|variant| variant.selected),
                ) {
                    Ok(selected_index) => {
                        let chosen = variants[selected_index].body.clone();
                        *body = Some(RequestBody::Single(chosen));
                        selected_index
                    }
                    Err(error) => {
                        *body = Some(RequestBody::Variants(variants));
                        return Err(error);
                    }
                }
            }
            RequestKind::Graphql { body } => {
                let Some(probe_core::GraphqlBody::Variants(variants)) = body.clone() else {
                    return Err(probe_core::RequestProtocolError::InvalidBodySelection(
                        "request does not have body variants".to_owned(),
                    ));
                };
                match probe_core::selected_variant_index_for(
                    "GraphQL body variants",
                    variants.iter().map(|variant| variant.selected),
                ) {
                    Ok(selected_index) => {
                        let chosen = variants[selected_index].body.clone();
                        *body = Some(probe_core::GraphqlBody::Single(chosen));
                        selected_index
                    }
                    Err(error) => {
                        *body = Some(probe_core::GraphqlBody::Variants(variants));
                        return Err(error);
                    }
                }
            }
            RequestKind::WebSocket { .. } => {
                return Err(probe_core::RequestProtocolError::UnsupportedField {
                    protocol: probe_core::RequestProtocol::WebSocket,
                    field: "body variants",
                });
            }
        };
        let tracks = self.variant_tracks.remove(&key).unwrap_or_default();
        let kept_track = tracks.get(selected_index).copied();
        self.active_variant_ids.remove(&key);
        if let Some(track) = kept_track {
            self.collapsed_origins.insert(key, track);
            for slot in [
                "body-json",
                "body-text",
                "body-xml",
                "body-sparql",
                "graphql-query",
                "graphql-variables",
                "graphql-extensions",
            ] {
                if let Some(editor) = self
                    .variant_editors
                    .get_mut()
                    .remove(&(key, track.id, slot))
                {
                    self.editors.get_mut().insert((key, slot), editor);
                }
            }
        }
        self.variant_editors
            .get_mut()
            .retain(|(owner, _, _), _| *owner != key);
        if let Some(track) = kept_track {
            let drafts: Vec<_> = self
                .body_drafts
                .iter()
                .filter_map(|(&(owner, vid, kind), body)| {
                    (owner == key && vid == Some(track.id)).then_some((kind, body.clone()))
                })
                .collect();
            self.body_drafts
                .retain(|(owner, vid, _), _| *owner != key || vid.is_some());
            for (kind, body) in drafts {
                self.body_drafts.insert((key, None, kind), body);
            }
        }
        self.body_drafts
            .retain(|(owner, vid, _), _| !(*owner == key && vid.is_some()));
        Ok(())
    }

    pub(crate) fn invalidate_editors(&mut self, key: RequestKey) {
        self.editors.get_mut().retain(|(owner, _), _| *owner != key);
        self.variant_editors
            .get_mut()
            .retain(|(owner, _, _), _| *owner != key);
    }

    pub(crate) fn discard_request_edits(&mut self, key: RequestKey, saved: &Request) {
        self.invalidate_editors(key);
        self.body_drafts.retain(|(owner, _, _), _| *owner != key);
        self.variant_tracks.remove(&key);
        self.active_variant_ids.remove(&key);
        self.collapsed_origins.remove(&key);
        self.sync_variant_tracks(key, saved);
    }

    pub(crate) fn invalidate_changed_editors(
        &mut self,
        key: RequestKey,
        previous: &Request,
        current: &Request,
    ) {
        if previous.kind != current.kind {
            for slot in [
                "body-json",
                "body-text",
                "body-xml",
                "body-sparql",
                "graphql-query",
                "graphql-variables",
                "graphql-extensions",
                "websocket-message",
            ] {
                self.editors.get_mut().remove(&(key, slot));
            }
            self.body_drafts.retain(|(owner, _, _), _| *owner != key);
            self.variant_tracks.remove(&key);
            self.active_variant_ids.remove(&key);
            self.collapsed_origins.remove(&key);
            self.variant_editors
                .get_mut()
                .retain(|(owner, _, _), _| *owner != key);
        }
    }

    pub(crate) fn scroll(&self, key: RequestKey, section: EditorSection) -> gpui_kit::ScrollHandle {
        self.scrolls
            .borrow_mut()
            .entry((key, section))
            .or_default()
            .clone()
    }

    pub(crate) fn clear(&mut self) {
        self.editors.get_mut().clear();
        self.variant_editors.get_mut().clear();
        self.scrolls.get_mut().clear();
        self.sections.clear();
        self.assertion_focus.set(None);
        self.body_drafts.clear();
        self.variant_tracks.clear();
        self.active_variant_ids.clear();
        self.collapsed_origins.clear();
    }

    pub(crate) fn focus_assertion(&mut self, key: RequestKey, index: usize) {
        self.set_section(key, EditorSection::Assertions);
        self.assertion_focus.set(Some((key, index)));
    }
    pub(crate) fn take_assertion_focus(&self, key: RequestKey, index: usize) -> bool {
        if self.assertion_focus.get() != Some((key, index)) {
            return false;
        }
        self.assertion_focus.set(None);
        true
    }
    pub(crate) fn assertion_removed(&mut self) {
        self.assertion_focus.set(None);
    }

    pub(crate) fn section(&self, key: RequestKey) -> EditorSection {
        self.sections.get(&key).copied().unwrap_or_default()
    }

    pub(crate) fn set_section(&mut self, key: RequestKey, section: EditorSection) {
        self.sections.insert(key, section);
    }

    pub(crate) fn remove(&mut self, key: RequestKey) {
        self.invalidate_editors(key);
        self.scrolls.get_mut().retain(|(owner, _), _| *owner != key);
        self.sections.remove(&key);
        if self
            .assertion_focus
            .get()
            .is_some_and(|(target, _)| target == key)
        {
            self.assertion_focus.set(None);
        }
    }

    pub(crate) fn ensure_available_section(
        &mut self,
        key: RequestKey,
        protocol: probe_core::RequestProtocol,
    ) {
        if self.section(key).available_for(protocol) {
            return;
        }
        self.set_section(
            key,
            match protocol {
                probe_core::RequestProtocol::Graphql => EditorSection::GraphqlQuery,
                probe_core::RequestProtocol::Http => EditorSection::Body,
                probe_core::RequestProtocol::WebSocket => EditorSection::WebSocketMessage,
            },
        );
    }

    pub(crate) fn remap_requests(&mut self, keys: &BTreeMap<RequestKey, RequestKey>) {
        *self.editors.get_mut() = std::mem::take(self.editors.get_mut())
            .into_iter()
            .filter_map(|((key, slot), editor)| keys.get(&key).map(|new| ((*new, slot), editor)))
            .collect();
        *self.variant_editors.get_mut() = std::mem::take(self.variant_editors.get_mut())
            .into_iter()
            .filter_map(|((key, vid, slot), editor)| {
                keys.get(&key).map(|new| ((*new, vid, slot), editor))
            })
            .collect();
        *self.scrolls.get_mut() = std::mem::take(self.scrolls.get_mut())
            .into_iter()
            .filter_map(|((key, section), scroll)| {
                keys.get(&key).map(|new| ((*new, section), scroll))
            })
            .collect();
        self.assertion_focus.set(
            self.assertion_focus
                .get()
                .and_then(|(key, index)| keys.get(&key).map(|new| (*new, index))),
        );
        self.sections = std::mem::take(&mut self.sections)
            .into_iter()
            .filter_map(|(old_key, section)| keys.get(&old_key).map(|new_key| (*new_key, section)))
            .collect();
        self.body_drafts = std::mem::take(&mut self.body_drafts)
            .into_iter()
            .filter_map(|((old_key, vid, kind), body)| {
                keys.get(&old_key)
                    .copied()
                    .map(|new_key| ((new_key, vid, kind), body))
            })
            .collect();
        self.variant_tracks = std::mem::take(&mut self.variant_tracks)
            .into_iter()
            .filter_map(|(old_key, tracks)| keys.get(&old_key).map(|new_key| (*new_key, tracks)))
            .collect();
        self.active_variant_ids = std::mem::take(&mut self.active_variant_ids)
            .into_iter()
            .filter_map(|(old_key, id)| keys.get(&old_key).map(|new_key| (*new_key, id)))
            .collect();
        self.collapsed_origins = std::mem::take(&mut self.collapsed_origins)
            .into_iter()
            .filter_map(|(old_key, origin)| keys.get(&old_key).map(|new_key| (*new_key, origin)))
            .collect();
    }

    pub(crate) fn switch_body_kind(
        &mut self,
        key: RequestKey,
        request: &mut Request,
        next_kind: BodyEditorKind,
    ) {
        self.sync_variant_tracks(key, request);
        let variant_id = self.active_variant_id(key);
        let is_variants = matches!(request.http_body(), Some(RequestBody::Variants(_)));
        if is_variants && next_kind == BodyEditorKind::None {
            return;
        }
        let Ok(current_slot) = request.selected_http_body_mut() else {
            return;
        };
        let previous_body = current_slot.cloned();
        let previous_kind = previous_body.as_ref().and_then(BodyEditorKind::from_value);
        if previous_kind == Some(next_kind) {
            return;
        }
        if let (Some(previous_kind), Some(previous_body)) = (previous_kind, previous_body.as_ref())
        {
            self.body_drafts.insert(
                (key, variant_id, previous_kind),
                RequestBody::Single(previous_body.clone()),
            );
        }

        let next_body = match next_kind {
            BodyEditorKind::None => None,
            _ => self
                .body_drafts
                .remove(&(key, variant_id, next_kind))
                .and_then(|body| match body {
                    RequestBody::Single(body) => Some(body),
                    RequestBody::Variants(_) => None,
                })
                .or_else(|| new_body_for_kind(next_kind, previous_body.as_ref())),
        };
        if let RequestKind::Http { body } = &mut request.kind {
            match body {
                Some(RequestBody::Variants(variants)) => {
                    if let (Some(next_body), Ok(index)) = (
                        next_body,
                        probe_core::selected_variant_index_for(
                            "request body variants",
                            variants.iter().map(|variant| variant.selected),
                        ),
                    ) {
                        variants[index].body = next_body;
                    }
                }
                slot => {
                    *slot = next_body.map(RequestBody::Single);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum BodyEditorKind {
    None,
    Json,
    Text,
    Xml,
    Sparql,
    Form,
    Multipart,
    File,
}

impl BodyEditorKind {
    fn from_value(body: &Body) -> Option<Self> {
        Some(match body {
            Body::Raw(raw) => match raw.kind {
                RawBodyKind::Json => Self::Json,
                RawBodyKind::Text => Self::Text,
                RawBodyKind::Xml => Self::Xml,
                RawBodyKind::Sparql => Self::Sparql,
            },
            Body::FormUrlEncoded(_) => Self::Form,
            Body::Multipart(_) => Self::Multipart,
            Body::File(_) => Self::File,
        })
    }
}

fn new_body_for_kind(kind: BodyEditorKind, previous_body: Option<&Body>) -> Option<Body> {
    let previous_raw_data = match previous_body {
        Some(Body::Raw(raw)) => raw.data.clone(),
        _ => String::new(),
    };
    Some(match kind {
        BodyEditorKind::None => return None,
        BodyEditorKind::Json => Body::Raw(RawBody {
            kind: RawBodyKind::Json,
            data: previous_raw_data,
        }),
        BodyEditorKind::Text => Body::Raw(RawBody {
            kind: RawBodyKind::Text,
            data: previous_raw_data,
        }),
        BodyEditorKind::Xml => Body::Raw(RawBody {
            kind: RawBodyKind::Xml,
            data: previous_raw_data,
        }),
        BodyEditorKind::Sparql => Body::Raw(RawBody {
            kind: RawBodyKind::Sparql,
            data: previous_raw_data,
        }),
        BodyEditorKind::Form => Body::FormUrlEncoded(Vec::new()),
        BodyEditorKind::Multipart => Body::Multipart(Vec::new()),
        BodyEditorKind::File => Body::File(Vec::new()),
    })
}

pub(crate) fn body_kind(request: &Request) -> &'static str {
    match request.selected_http_body() {
        Ok(None) => "None",
        Ok(Some(body)) => probe_core::http_body_type_label(body),
        Err(_) => "",
    }
}

pub(crate) fn set_websocket_message(
    request: &mut Request,
    kind: Option<probe_core::WebSocketMessageKind>,
    data: Option<String>,
) {
    use probe_core::{WebSocketMessage, WebSocketMessageSet};
    let RequestKind::WebSocket { message } = &mut request.kind else {
        return;
    };
    match message {
        Some(WebSocketMessageSet::Variants(variants)) => {
            if variants.iter().filter(|v| v.selected).count() != 1 {
                return;
            }
            let Some(kind) = kind else {
                return;
            };
            let selected = variants.iter_mut().find(|v| v.selected).unwrap();
            selected.message.kind = kind;
            if let Some(data) = data {
                selected.message.data = data;
            }
        }
        other => {
            let previous = match other {
                Some(WebSocketMessageSet::Single(m)) => m.data.clone(),
                _ => String::new(),
            };
            *other = kind.map(|kind| {
                WebSocketMessageSet::Single(WebSocketMessage {
                    kind,
                    data: data.unwrap_or(previous),
                })
            });
        }
    }
}

pub(crate) fn raw_body_mut(request: &mut Request) -> Option<&mut String> {
    match request.selected_http_body_mut().ok().flatten() {
        Some(Body::Raw(raw)) => Some(&mut raw.data),
        _ => None,
    }
}

pub(crate) fn auth_label(kind: &AuthenticationKind) -> &'static str {
    match kind {
        AuthenticationKind::Inherit => "Inherit",
        AuthenticationKind::Basic => "Basic",
        AuthenticationKind::Bearer => "Bearer",
        AuthenticationKind::ApiKey => "API Key",
        AuthenticationKind::OAuth1 => "OAuth 1",
        AuthenticationKind::OAuth2 => "OAuth 2",
        AuthenticationKind::AwsV4 => "AWS v4",
        AuthenticationKind::Wsse => "WSSE",
        AuthenticationKind::Digest => "Digest",
        AuthenticationKind::Ntlm => "NTLM",
        AuthenticationKind::Other(_) => "Other",
    }
}

pub(crate) fn set_authentication(request: &mut Request, kind: Option<AuthenticationKind>) {
    if request.authentication.as_ref().map(|auth| &auth.kind) == kind.as_ref() {
        return;
    }
    request.authentication = kind.map(|kind| {
        let fields: &[(&str, &str)] = match kind {
            AuthenticationKind::Basic => &[("password", "")],
            AuthenticationKind::ApiKey => &[("placement", "header")],
            _ => &[],
        };
        let properties = fields
            .iter()
            .map(|(name, value)| {
                (
                    (*name).to_owned(),
                    AuthenticationValue::String((*value).to_owned()),
                )
            })
            .collect();
        Authentication { kind, properties }
    });
}

pub(crate) fn set_auth_property(request: &mut Request, name: String, value: String) {
    let Some(authentication) = request.authentication.as_mut() else {
        return;
    };
    authentication
        .properties
        .insert(name, AuthenticationValue::String(value));
}

pub(crate) fn auth_value(value: &AuthenticationValue) -> String {
    match value {
        AuthenticationValue::String(value) | AuthenticationValue::Number(value) => value.clone(),
        AuthenticationValue::Boolean(value) => value.to_string(),
        AuthenticationValue::Null => String::new(),
        AuthenticationValue::Sequence(_) => "[complex value]".to_owned(),
        AuthenticationValue::Object(_) => "{complex value}".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use probe_core::{
        AuthenticationKind, Body, QueryParameter, RawBodyKind, Request, RequestBody, RequestKind,
    };

    use super::{
        BodyEditorKind, EditorSection, RequestEditorState, apply_url_bar_value, raw_body_mut,
        set_auth_property, set_authentication, url_bar_value,
    };

    #[test]
    fn url_bar_includes_enabled_query_values_before_the_fragment() {
        let request = Request {
            url: Some("https://api.example.com/users/:userId#results".to_owned()),
            query_parameters: vec![
                QueryParameter {
                    name: "search".to_owned(),
                    value: "hello world".to_owned(),
                    disabled: false,
                },
                QueryParameter {
                    name: "hidden".to_owned(),
                    value: "no".to_owned(),
                    disabled: true,
                },
            ],
            ..Request::default()
        };

        assert_eq!(
            url_bar_value(&request),
            "https://api.example.com/users/:userId?search=hello%20world#results"
        );
    }

    #[test]
    fn editing_the_url_bar_updates_query_values_without_losing_disabled_rows() {
        let mut request = Request {
            query_parameters: vec![QueryParameter {
                name: "hidden".to_owned(),
                value: "no".to_owned(),
                disabled: true,
            }],
            ..Request::default()
        };

        apply_url_bar_value(
            &mut request,
            "https://api.example.com/users/:userId?search=hello%20world#results",
        );

        assert_eq!(
            request.url.as_deref(),
            Some("https://api.example.com/users/:userId#results")
        );
        assert_eq!(request.query_parameters.len(), 2);
        assert_eq!(request.query_parameters[0].name, "search");
        assert_eq!(request.query_parameters[0].value, "hello world");
        assert!(request.query_parameters[1].disabled);
        assert_eq!(request.path_parameters.len(), 1);
        assert_eq!(request.path_parameters[0].name, "userId");
        assert_eq!(request.path_parameters[0].value, "");
    }

    #[test]
    fn url_bar_path_variables_reuse_values_deduplicate_and_remove_stale_rows() {
        let mut request = Request {
            path_parameters: vec![
                QueryParameter {
                    name: "userId".to_owned(),
                    value: "42".to_owned(),
                    disabled: false,
                },
                QueryParameter {
                    name: "stale".to_owned(),
                    value: "old".to_owned(),
                    disabled: false,
                },
                QueryParameter {
                    name: "saved".to_owned(),
                    value: "later".to_owned(),
                    disabled: true,
                },
            ],
            ..Request::default()
        };

        apply_url_bar_value(
            &mut request,
            "https://api.example.com/users/:userId/posts/:postId/:userId",
        );

        assert_eq!(request.path_parameters.len(), 3);
        assert_eq!(request.path_parameters[0].name, "userId");
        assert_eq!(request.path_parameters[0].value, "42");
        assert_eq!(request.path_parameters[1].name, "postId");
        assert_eq!(request.path_parameters[1].value, "");
        assert_eq!(request.path_parameters[2].name, "saved");
        assert!(request.path_parameters[2].disabled);
    }

    #[test]
    fn raw_body_edits_update_the_request_immediately() {
        let mut request = Request::default();
        RequestEditorState::default().switch_body_kind(
            request_key(),
            &mut request,
            BodyEditorKind::Json,
        );
        raw_body_mut(&mut request)
            .unwrap()
            .push_str("{\"ok\":true}");
        let Some(RequestBody::Single(Body::Raw(body))) = request.http_body() else {
            panic!("expected a raw body");
        };
        assert_eq!(body.kind, RawBodyKind::Json);
        assert_eq!(body.data, "{\"ok\":true}");
    }

    #[test]
    fn authentication_defaults_apply_only_when_switching_types() {
        use probe_core::AuthenticationValue::String as Text;

        let mut request = Request::default();
        set_authentication(&mut request, Some(AuthenticationKind::ApiKey));
        assert_eq!(
            request.authentication.as_ref().unwrap().properties,
            BTreeMap::from([("placement".to_owned(), Text("header".to_owned()))])
        );
        set_auth_property(&mut request, "placement".to_owned(), "query".to_owned());
        set_authentication(&mut request, Some(AuthenticationKind::ApiKey));
        assert_eq!(
            request.authentication.as_ref().unwrap().properties["placement"],
            Text("query".to_owned())
        );
        set_authentication(&mut request, Some(AuthenticationKind::Basic));
        assert_eq!(
            request.authentication.as_ref().unwrap().properties,
            BTreeMap::from([("password".to_owned(), Text(String::new()))])
        );
        set_authentication(&mut request, None);
        assert!(request.authentication.is_none());
        // Existing configurations without placement must not acquire a default.
        request.authentication = Some(probe_core::Authentication {
            kind: AuthenticationKind::ApiKey,
            properties: BTreeMap::new(),
        });
        set_authentication(&mut request, Some(AuthenticationKind::ApiKey));
        assert!(request.authentication.unwrap().properties.is_empty());
    }

    #[test]
    fn untouched_authentication_is_rejected_but_basic_allows_an_empty_password() {
        use probe_http::{ExecutionOptions, HttpEngine, HttpError};

        let engine = HttpEngine::new().unwrap();
        let options = ExecutionOptions::default();
        let mut request = Request {
            method: Some("GET".to_owned()),
            url: Some("https://example.com".to_owned()),
            ..Request::default()
        };
        for (kind, scheme, property) in [
            (AuthenticationKind::Basic, "basic", "username"),
            (AuthenticationKind::Bearer, "bearer", "token"),
        ] {
            set_authentication(&mut request, Some(kind));
            assert!(matches!(
                engine.curl_command(&request.clone().into_http().unwrap(), &options),
                Err(HttpError::MissingAuthenticationProperty { scheme: actual_scheme, property: actual_property })
                    if actual_scheme == scheme && actual_property == property
            ));
        }
        set_authentication(&mut request, Some(AuthenticationKind::Basic));
        set_auth_property(&mut request, "username".to_owned(), "alice".to_owned());
        let command = engine
            .curl_command(&request.into_http().unwrap(), &options)
            .unwrap();
        assert!(command.contains("--user 'alice:'"));
    }

    #[test]
    fn structured_body_modes_are_created_without_replacing_the_active_mode() {
        let mut request = Request::default();
        let mut editor = RequestEditorState::default();
        editor.switch_body_kind(request_key(), &mut request, BodyEditorKind::Form);
        assert!(matches!(
            request.http_body(),
            Some(RequestBody::Single(Body::FormUrlEncoded(_)))
        ));
        editor.switch_body_kind(request_key(), &mut request, BodyEditorKind::Multipart);
        assert!(matches!(
            request.http_body(),
            Some(RequestBody::Single(Body::Multipart(_)))
        ));
        editor.switch_body_kind(request_key(), &mut request, BodyEditorKind::File);
        assert!(matches!(
            request.http_body(),
            Some(RequestBody::Single(Body::File(_)))
        ));
    }

    #[test]
    fn switching_body_kinds_restores_each_kinds_content() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        let mut request = Request::default();
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Json);
        raw_body_mut(&mut request)
            .unwrap()
            .push_str("{\"json\":true}");
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Form);
        let Some(RequestBody::Single(Body::FormUrlEncoded(fields))) = request.http_body_mut()
        else {
            panic!("expected form body");
        };
        fields.push(probe_core::FormField {
            name: "name".to_owned(),
            value: "value".to_owned(),
            disabled: false,
        });

        editor.switch_body_kind(key, &mut request, BodyEditorKind::Json);
        assert_eq!(raw_body_mut(&mut request).unwrap(), "{\"json\":true}");
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Form);
        let Some(RequestBody::Single(Body::FormUrlEncoded(fields))) = request.http_body() else {
            panic!("expected restored form body");
        };
        assert_eq!(fields[0].value, "value");
    }

    #[test]
    fn collapsing_variants_keeps_selected_body_kind_drafts() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        let mut request = Request::default();
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Json);
        raw_body_mut(&mut request)
            .unwrap()
            .push_str("selected draft");
        editor
            .create_body_variant(key, &mut request, "Other")
            .unwrap();
        editor.select_body_variant(key, &mut request, 0).unwrap();
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Form);
        editor.collapse_body_variants(key, &mut request).unwrap();
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Json);
        assert_eq!(raw_body_mut(&mut request).unwrap(), "selected draft");
    }

    #[test]
    fn body_drafts_follow_remapped_runtime_keys() {
        let old_key = request_key();
        let new_key = replacement_request_key();
        let mut editor = RequestEditorState::default();
        let mut request = Request::default();
        editor.switch_body_kind(old_key, &mut request, BodyEditorKind::Json);
        raw_body_mut(&mut request)
            .unwrap()
            .push_str("{\"draft\":true}");
        editor.switch_body_kind(old_key, &mut request, BodyEditorKind::Form);
        editor.remap_requests(&BTreeMap::from([(old_key, new_key)]));

        let mut reloaded = Request::default();
        editor.switch_body_kind(new_key, &mut reloaded, BodyEditorKind::Json);
        assert_eq!(raw_body_mut(&mut reloaded).unwrap(), "{\"draft\":true}");
    }

    #[test]
    fn closing_a_tab_preserves_its_unsaved_body_kind_drafts() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        let mut request = Request::default();
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Json);
        raw_body_mut(&mut request)
            .unwrap()
            .push_str("{\"draft\":true}");
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Form);
        editor.set_section(key, EditorSection::Body);

        editor.remove(key);
        assert_eq!(editor.section(key), EditorSection::Path);
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Json);
        assert_eq!(raw_body_mut(&mut request).unwrap(), "{\"draft\":true}");
    }

    #[test]
    fn ensure_available_section_resets_http_only_sections_for_graphql() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        editor.set_section(key, EditorSection::Body);
        editor.ensure_available_section(key, probe_core::RequestProtocol::Graphql);
        assert_eq!(editor.section(key), EditorSection::GraphqlQuery);
    }

    #[test]
    fn ensure_available_section_resets_graphql_only_sections_for_http() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        editor.set_section(key, EditorSection::GraphqlVariables);
        editor.ensure_available_section(key, probe_core::RequestProtocol::Http);
        assert_eq!(editor.section(key), EditorSection::Body);
    }

    #[test]
    fn websocket_requests_offer_only_shared_sections_and_keep_raw_urls() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        for section in [
            EditorSection::Body,
            EditorSection::Query,
            EditorSection::Path,
        ] {
            editor.set_section(key, section);
            editor.ensure_available_section(key, probe_core::RequestProtocol::WebSocket);
            assert_eq!(editor.section(key), EditorSection::WebSocketMessage);
        }
        editor.set_section(key, EditorSection::Authentication);
        editor.ensure_available_section(key, probe_core::RequestProtocol::WebSocket);
        assert_eq!(editor.section(key), EditorSection::Authentication);

        let mut request = Request {
            kind: probe_core::RequestKind::WebSocket { message: None },
            ..Request::default()
        };
        let url = "wss://{{host}}/rooms/:room?token={{token}}#live";
        apply_url_bar_value(&mut request, url);
        assert_eq!(request.url.as_deref(), Some(url));
        assert!(request.query_parameters.is_empty());
        assert!(request.path_parameters.is_empty());
        assert_eq!(url_bar_value(&request), url);
    }

    #[test]
    fn ensure_available_section_keeps_shared_sections() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        editor.set_section(key, EditorSection::Headers);
        editor.ensure_available_section(key, probe_core::RequestProtocol::Graphql);
        assert_eq!(editor.section(key), EditorSection::Headers);
        editor.ensure_available_section(key, probe_core::RequestProtocol::Http);
        assert_eq!(editor.section(key), EditorSection::Headers);
        editor.set_section(key, EditorSection::Docs);
        editor.ensure_available_section(key, probe_core::RequestProtocol::Graphql);
        editor.ensure_available_section(key, probe_core::RequestProtocol::Http);
        assert_eq!(editor.section(key), EditorSection::Docs);
    }

    #[test]
    fn sections_follow_open_request_keys_and_clear_on_close() {
        let first = request_key();
        let second = replacement_request_key();
        let mut editor = RequestEditorState::default();
        editor.set_section(first, EditorSection::Headers);
        editor.set_section(second, EditorSection::Query);
        assert_eq!(editor.section(first), EditorSection::Headers);
        assert_eq!(editor.section(second), EditorSection::Query);

        editor.remap_requests(&BTreeMap::from([(first, second)]));
        assert_eq!(editor.section(second), EditorSection::Headers);
        editor.remove(second);
        assert_eq!(editor.section(second), EditorSection::Path);
    }

    #[test]
    fn websocket_message_edits_preserve_variants_and_invalid_selection() {
        use probe_core::{
            RequestKind, WebSocketMessage, WebSocketMessageKind as Kind, WebSocketMessageSet,
            WebSocketMessageVariant,
        };
        let mut request = Request {
            kind: RequestKind::WebSocket { message: None },
            ..Default::default()
        };
        for kind in [Kind::Text, Kind::Json, Kind::Xml, Kind::Binary] {
            super::set_websocket_message(&mut request, Some(kind), Some("{{token}}".into()));
            assert_eq!(
                request.selected_websocket_message().unwrap().unwrap().kind,
                kind
            );
            assert_eq!(
                request.selected_websocket_message().unwrap().unwrap().data,
                "{{token}}"
            );
        }
        super::set_websocket_message(&mut request, Some(Kind::Text), None);
        assert_eq!(
            request.selected_websocket_message().unwrap().unwrap().data,
            "{{token}}",
            "changing message type preserves configured content"
        );
        super::set_websocket_message(&mut request, None, None);
        assert!(request.websocket_message().is_none());
        request.kind = RequestKind::WebSocket {
            message: Some(WebSocketMessageSet::Variants(vec![
                WebSocketMessageVariant {
                    title: "First".into(),
                    selected: false,
                    message: WebSocketMessage {
                        kind: Kind::Text,
                        data: "untouched".into(),
                    },
                },
                WebSocketMessageVariant {
                    title: "Selected".into(),
                    selected: true,
                    message: WebSocketMessage {
                        kind: Kind::Xml,
                        data: "<ping/>".into(),
                    },
                },
            ])),
        };
        let saved = request.clone();
        super::set_websocket_message(&mut request, Some(Kind::Json), Some("{}".into()));
        let patch = probe_core::RequestUpdate::between(Some(&saved), &request).unwrap();
        let mut persisted = saved.clone();
        patch.apply(&mut persisted).unwrap();
        assert_eq!(persisted, request);
        super::set_websocket_message(&mut request, None, None);
        assert_eq!(request, persisted, "None cannot delete a variant set");
        let RequestKind::WebSocket {
            message: Some(WebSocketMessageSet::Variants(variants)),
        } = &mut request.kind
        else {
            panic!();
        };
        variants[0].selected = true;
        let invalid = request.clone();
        super::set_websocket_message(&mut request, Some(Kind::Text), Some("destructive".into()));
        assert_eq!(request, invalid);
        assert!(request.selected_websocket_message().is_err());
    }

    #[test]
    fn websocket_message_dirty_patch_round_trips_native_yaml() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/opencollection/websocket.yml");
        let directory = tempfile::TempDir::new().unwrap();
        let path = directory.path().join("collection.yml");
        std::fs::copy(fixture, &path).unwrap();
        let mut loaded = probe_opencollection::load_workspace(&path).unwrap();
        let selector = loaded.requests()[1].selector().to_owned();
        let key = loaded.requests()[1].key();
        let saved = loaded.workspace().request(key).unwrap().clone();
        let mut edited = saved.clone();
        super::set_websocket_message(
            &mut edited,
            Some(probe_core::WebSocketMessageKind::Json),
            Some("{\"changed\":true}".into()),
        );
        let patch = probe_core::RequestUpdate::between(Some(&saved), &edited).unwrap();
        assert!(!patch.is_empty());
        loaded.update_request(&selector, &patch).unwrap();
        let reloaded = probe_opencollection::load_workspace(&path).unwrap();
        assert_eq!(
            reloaded
                .workspace()
                .request(reloaded.request_key(&selector).unwrap())
                .unwrap(),
            &edited
        );
        let yaml = std::fs::read_to_string(path).unwrap();
        assert!(yaml.contains("title: Greeting"));
        assert!(yaml.contains("title: Payload"));
        assert!(yaml.contains("title: Future"));
        assert!(yaml.contains("type: cbor"));
        assert!(yaml.contains("x-vendor: retained"));
    }

    #[test]
    fn assertion_edits_preserve_absence_optional_values_and_description_structure() {
        use super::{AssertionEdit as Edit, AssertionField as Field};
        use probe_core::{Assertion, Documentation};
        let mut request = Request::default();
        Edit::Text(0, Field::Value, String::new()).apply(&mut request);
        Edit::Remove(0).apply(&mut request);
        assert_eq!(request.runtime.assertions, None);
        request.runtime.assertions = Some(Vec::new());
        Edit::Remove(0).apply(&mut request);
        assert_eq!(request.runtime.assertions, Some(Vec::new()));
        let description = Documentation::Content {
            content: "original".into(),
            media_type: "text/markdown".into(),
        };
        request.runtime.assertions = Some(vec![Assertion {
            expression: "response.status".into(),
            operator: "futureOperator".into(),
            value: None,
            disabled: None,
            description: Some(description.clone()),
        }]);
        let original = request.clone();
        Edit::Enabled(0, true).apply(&mut request);
        Edit::Text(0, Field::Value, String::new()).apply(&mut request);
        assert_eq!(request, original);
        Edit::Text(0, Field::Expression, "response.body.value".into()).apply(&mut request);
        let row = &request.runtime.assertions.as_ref().unwrap()[0];
        assert_eq!(row.operator, "futureOperator");
        assert_eq!(row.description, Some(description));
        Edit::Text(0, Field::Value, "{{retained}}".into()).apply(&mut request);
        Edit::Text(0, Field::Operator, "isNull".into()).apply(&mut request);
        Edit::Text(0, Field::Description, "changed".into()).apply(&mut request);
        let row = &request.runtime.assertions.as_ref().unwrap()[0];
        assert_eq!(row.value.as_deref(), Some("{{retained}}"));
        assert!(
            matches!(&row.description, Some(Documentation::Content { content, media_type }) if content == "changed" && media_type == "text/markdown")
        );
        request.kind = probe_core::RequestKind::WebSocket { message: None };
        let websocket = request.clone();
        Edit::Add.apply(&mut request);
        Edit::Remove(0).apply(&mut request);
        assert_eq!(request, websocket);
        assert!(
            !super::EditorSection::Assertions.available_for(probe_core::RequestProtocol::WebSocket)
        );
    }

    #[test]
    fn assertion_remove_respects_index_bounds_and_retains_order() {
        use super::{AssertionEdit as Edit, AssertionField as Field};
        let mut request = Request::default();
        Edit::Add.apply(&mut request);
        Edit::Text(0, Field::Expression, "first".into()).apply(&mut request);
        Edit::Add.apply(&mut request);
        Edit::Text(1, Field::Expression, "second".into()).apply(&mut request);
        Edit::Add.apply(&mut request);
        Edit::Text(2, Field::Expression, "third".into()).apply(&mut request);
        let original = request.clone();
        for edit in [Edit::Remove(3), Edit::Remove(usize::MAX)] {
            edit.apply(&mut request);
            assert_eq!(request, original);
        }
        Edit::Remove(1).apply(&mut request);
        let rows = request.runtime.assertions.as_ref().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].expression, "first");
        assert_eq!(rows[1].expression, "third");
    }

    #[test]
    fn assertion_plain_text_descriptions_can_be_replaced_and_cleared() {
        use super::{AssertionEdit as Edit, AssertionField as Field};
        let mut request = Request::default();
        Edit::Add.apply(&mut request);
        request.runtime.assertions.as_mut().unwrap()[0].description =
            Some(probe_core::Documentation::Text("original".into()));
        for text in ["edited {{ordinaryText}}", ""] {
            Edit::Text(0, Field::Description, text.into()).apply(&mut request);
            assert_eq!(
                request.runtime.assertions.as_ref().unwrap()[0].description,
                Some(probe_core::Documentation::Text(text.into()))
            );
        }
    }

    #[test]
    fn blank_assertion_descriptions_preserve_absence_until_text_is_entered() {
        use super::{AssertionEdit as Edit, AssertionField as Field};
        use probe_core::Documentation;

        for original in [None, Some(Documentation::Null)] {
            let mut request = Request::default();
            Edit::Add.apply(&mut request);
            request.runtime.assertions.as_mut().unwrap()[0].description = original.clone();
            Edit::Text(0, Field::Description, String::new()).apply(&mut request);
            assert_eq!(
                request.runtime.assertions.as_ref().unwrap()[0].description,
                original
            );
            Edit::Text(0, Field::Description, "New description".into()).apply(&mut request);
            assert_eq!(
                request.runtime.assertions.as_ref().unwrap()[0].description,
                Some(Documentation::Text("New description".into()))
            );
        }
    }

    #[test]
    fn assertions_section_is_named_and_selectable_for_http_and_graphql() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        for protocol in [
            probe_core::RequestProtocol::Http,
            probe_core::RequestProtocol::Graphql,
        ] {
            editor.set_section(key, EditorSection::Assertions);
            editor.ensure_available_section(key, protocol);
            assert_eq!(editor.section(key), EditorSection::Assertions);
            assert_eq!(editor.section(key).label(), "Assertions");
        }
    }

    #[test]
    fn variant_state_preserves_unsaved_edits_drafts_and_origins_across_operations() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        let mut request = Request {
            kind: probe_core::RequestKind::Http {
                body: Some(RequestBody::Single(Body::Raw(probe_core::RawBody {
                    kind: RawBodyKind::Json,
                    data: r#"{"orig":1}"#.into(),
                }))),
            },
            ..Default::default()
        };

        // Promoting a single body preserves it as named variant 0 with origin Some(0).
        editor
            .create_body_variant(key, &mut request, "Form Variant")
            .unwrap();
        let RequestBody::Variants(variants) = request.http_body().unwrap() else {
            panic!("expected variants");
        };
        assert_eq!(variants.len(), 2);
        assert_eq!(variants[0].title, "JSON");
        assert!(!variants[0].selected);
        assert_eq!(variants[1].title, "Form Variant");
        assert!(variants[1].selected);

        // Switching body kind on variant 1 must not disturb variant 0.
        editor.switch_body_kind(key, &mut request, BodyEditorKind::Form);
        if let Some(Body::FormUrlEncoded(fields)) = request.selected_http_body_mut().unwrap() {
            fields.push(probe_core::FormField {
                name: "k".into(),
                value: "v".into(),
                disabled: false,
            });
        }
        let v1_id = editor.active_variant_id(key).unwrap();

        // Switch back to variant 0, edit its raw JSON, switch to variant 1: both edits persist.
        editor.select_body_variant(key, &mut request, 0).unwrap();
        let v0_id = editor.active_variant_id(key).unwrap();
        assert_ne!(v0_id, v1_id);
        super::raw_body_mut(&mut request).unwrap().push(' ');
        editor.select_body_variant(key, &mut request, 1).unwrap();
        assert_eq!(super::body_kind(&request), "Form");

        // Duplicate, reorder, acknowledge in-flight save while a newer variant is added.
        let dup_idx = editor.duplicate_body_variant(key, &mut request, 1).unwrap();
        assert_eq!(dup_idx, 2);
        let saved_ids = editor.snapshot_variant_save(key, &request);
        editor
            .create_body_variant(key, &mut request, "Added While Saving")
            .unwrap();
        editor.acknowledge_saved_variants(key, &saved_ids);
        let update = probe_core::RequestUpdate {
            body: probe_core::FieldPatch::Set(request.http_body().unwrap().clone()),
            ..Default::default()
        };
        let (origins, _) = editor.variant_origins_for_update(key, &update);
        assert_eq!(
            origins,
            Some(probe_core::VariantOrigins::FromVariants(vec![
                Some(0),
                Some(1),
                Some(2),
                None,
            ]))
        );

        // Collapse records the kept variant's origin.
        editor.select_body_variant(key, &mut request, 1).unwrap();
        editor.collapse_body_variants(key, &mut request).unwrap();
        assert!(matches!(
            request.http_body(),
            Some(RequestBody::Single(Body::FormUrlEncoded(_)))
        ));
        let collapse_update = probe_core::RequestUpdate {
            body: probe_core::FieldPatch::Set(request.http_body().unwrap().clone()),
            ..Default::default()
        };
        let (collapse_origins, _) = editor.variant_origins_for_update(key, &collapse_update);
        assert_eq!(
            collapse_origins,
            Some(probe_core::VariantOrigins::CollapsedFrom(Some(1)))
        );
    }

    #[test]
    fn collapse_and_repromotion_keep_unsaved_variant_lineage() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        let mut request = Request {
            kind: probe_core::RequestKind::Http {
                body: Some(RequestBody::Single(Body::Raw(probe_core::RawBody {
                    kind: RawBodyKind::Json,
                    data: "original".into(),
                }))),
            },
            ..Request::default()
        };
        editor
            .create_body_variant(key, &mut request, "new")
            .unwrap();
        let ids = editor.snapshot_variant_save(key, &request);
        editor.collapse_body_variants(key, &mut request).unwrap();
        let update = probe_core::RequestUpdate {
            body: probe_core::FieldPatch::Set(request.http_body().unwrap().clone()),
            ..Default::default()
        };
        assert_eq!(
            editor.variant_origins_for_update(key, &update).0,
            Some(probe_core::VariantOrigins::CollapsedFrom(None))
        );
        editor.acknowledge_saved_variants(key, &ids);
        assert_eq!(
            editor.variant_origins_for_update(key, &update).0,
            Some(probe_core::VariantOrigins::CollapsedFrom(Some(1)))
        );
        editor
            .create_body_variant(key, &mut request, "another")
            .unwrap();
        let update = probe_core::RequestUpdate {
            body: probe_core::FieldPatch::Set(request.http_body().unwrap().clone()),
            ..Default::default()
        };
        assert_eq!(
            editor.variant_origins_for_update(key, &update).0,
            Some(probe_core::VariantOrigins::FromVariants(vec![
                Some(1),
                None
            ]))
        );
    }

    #[test]
    fn failed_variant_creation_keeps_the_original_body() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        let mut request = Request {
            kind: RequestKind::Http {
                body: Some(RequestBody::Single(Body::Raw(probe_core::RawBody {
                    kind: RawBodyKind::Json,
                    data: "original".into(),
                }))),
            },
            ..Default::default()
        };
        let original = request.clone();
        assert!(editor.create_body_variant(key, &mut request, "").is_err());
        assert_eq!(request, original);
        assert!(editor.collapse_body_variants(key, &mut request).is_err());
        assert_eq!(request, original);
    }

    #[test]
    fn in_flight_save_rebases_duplicate_and_repromoted_single() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        let mut request = Request {
            kind: RequestKind::Http {
                body: Some(RequestBody::Single(Body::Raw(probe_core::RawBody {
                    kind: RawBodyKind::Json,
                    data: "original".into(),
                }))),
            },
            ..Default::default()
        };
        editor
            .create_body_variant(key, &mut request, "new")
            .unwrap();
        let snapshot = editor.snapshot_variant_save(key, &request);
        editor.duplicate_body_variant(key, &mut request, 1).unwrap();
        editor.acknowledge_saved_variants(key, &snapshot);
        assert_eq!(editor.variant_tracks[&key][2].origin, Some(1));
        editor.collapse_body_variants(key, &mut request).unwrap();
        let snapshot = editor.snapshot_variant_save(key, &request);
        editor
            .create_body_variant(key, &mut request, "later")
            .unwrap();
        editor.acknowledge_saved_variants(key, &snapshot);
        assert_eq!(editor.variant_tracks[&key][0].origin, Some(0));
        assert_eq!(editor.variant_tracks[&key][1].origin, None);
    }

    #[test]
    fn discard_and_reload_clear_stale_variant_tracks_origins_and_http_drafts() {
        let key = request_key();
        let mut editor = RequestEditorState::default();
        let saved = Request {
            kind: probe_core::RequestKind::Http {
                body: Some(RequestBody::Variants(vec![
                    probe_core::BodyVariant {
                        title: "A".into(),
                        selected: true,
                        body: Body::Raw(probe_core::RawBody {
                            kind: RawBodyKind::Json,
                            data: "{}".into(),
                        }),
                    },
                    probe_core::BodyVariant {
                        title: "B".into(),
                        selected: false,
                        body: Body::Raw(probe_core::RawBody {
                            kind: RawBodyKind::Text,
                            data: "hi".into(),
                        }),
                    },
                ])),
            },
            ..Default::default()
        };
        editor.sync_variant_tracks(key, &saved);
        let mut draft = saved.clone();
        // Reorder [B, A] then discard back to saved [A, B].
        editor.reorder_body_variant(key, &mut draft, 1, 0).unwrap();
        editor.switch_body_kind(key, &mut draft, BodyEditorKind::Form);
        editor.collapse_body_variants(key, &mut draft).unwrap();
        editor.discard_request_edits(key, &saved);
        let update = probe_core::RequestUpdate {
            body: probe_core::FieldPatch::Set(saved.http_body().unwrap().clone()),
            ..Default::default()
        };
        let (origins, _) = editor.variant_origins_for_update(key, &update);
        assert_eq!(
            origins,
            Some(probe_core::VariantOrigins::FromVariants(vec![
                Some(0),
                Some(1),
            ]))
        );

        // Single-body HTTP editor slots and drafts are cleared when request kind changes.
        let single_http = Request {
            kind: probe_core::RequestKind::Http {
                body: Some(RequestBody::Single(Body::Raw(probe_core::RawBody {
                    kind: RawBodyKind::Json,
                    data: r#"{"draft":1}"#.into(),
                }))),
            },
            ..Default::default()
        };
        editor.discard_request_edits(key, &single_http);
        let _ = editor.editor(key, "body-json");
        let mut single_mut = single_http.clone();
        editor.switch_body_kind(key, &mut single_mut, BodyEditorKind::Form);
        let changed = Request {
            kind: probe_core::RequestKind::Http {
                body: Some(RequestBody::Single(Body::Raw(probe_core::RawBody {
                    kind: RawBodyKind::Text,
                    data: "external".into(),
                }))),
            },
            ..Default::default()
        };
        editor.invalidate_changed_editors(key, &single_http, &changed);
        assert!(editor.editors.borrow().get(&(key, "body-json")).is_none());
        let mut check_draft = changed;
        editor.switch_body_kind(key, &mut check_draft, BodyEditorKind::Json);
        assert_eq!(super::raw_body_mut(&mut check_draft).unwrap(), "external");

        // Empty variant lists can be recovered by creating a first variant.
        let mut empty = Request {
            kind: probe_core::RequestKind::Http {
                body: Some(RequestBody::Variants(Vec::new())),
            },
            ..Default::default()
        };
        editor
            .create_body_variant(key, &mut empty, "Recovered")
            .unwrap();
        let Some(RequestBody::Variants(recovered)) = empty.http_body() else {
            panic!("expected recovered variants");
        };
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].title, "Recovered");
        assert!(recovered[0].selected);
        assert!(editor.active_variant_id(key).is_some());
    }

    #[test]
    fn assertion_focus_follows_remapping_and_close() {
        let old = request_key();
        let new = replacement_request_key();
        let mut state = RequestEditorState::default();
        state.focus_assertion(old, 2);
        state.assertion_removed();
        assert!(!state.take_assertion_focus(old, 2));
        state.focus_assertion(old, 1);
        state.remap_requests(&BTreeMap::from([(old, new)]));
        assert_eq!(state.section(new), EditorSection::Assertions);
        assert!(state.take_assertion_focus(new, 1));
        assert!(!state.take_assertion_focus(new, 1));
        state.remove(new);
        state.focus_assertion(new, 0);
        state.clear();
        assert!(!state.take_assertion_focus(new, 0));
    }

    fn request_key() -> probe_core::RequestKey {
        let workspace = probe_core::Workspace::from_collection(probe_core::Collection {
            items: vec![probe_core::CollectionItem::Request(Request::default())],
            ..probe_core::Collection::default()
        });
        let [probe_core::WorkspaceItemRef::Request(key)] = workspace.root_items() else {
            panic!("fixture should contain one request");
        };
        *key
    }

    fn replacement_request_key() -> probe_core::RequestKey {
        let mut workspace = probe_core::Workspace::from_collection(probe_core::Collection {
            items: vec![probe_core::CollectionItem::Request(Request::default())],
            ..probe_core::Collection::default()
        });
        let [probe_core::WorkspaceItemRef::Request(old_key)] = workspace.root_items() else {
            panic!("fixture should contain one request");
        };
        let old_key = *old_key;
        workspace.remove_request(old_key).unwrap();
        workspace.add_root_request(Request::default())
    }
}
