//! Pure helpers for HTTP and native GraphQL request body variants.

use std::collections::HashSet;

use crate::{
    Body, BodyVariant, GraphqlBody, GraphqlBodyVariant, GraphqlOperation, RawBody, RawBodyKind,
    Request, RequestBody, RequestKind, RequestProtocolError,
};

/// Selection status for a request body variant list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VariantSelectionState {
    /// The variant sequence has no entries.
    Empty,
    /// No variant is marked `selected: true`.
    NoneSelected,
    /// Exactly one variant is selected.
    Selected(usize),
    /// More than one variant is marked `selected: true`.
    MultipleSelected(usize),
}

impl VariantSelectionState {
    /// Returns the single selected index when the selection is valid.
    #[must_use]
    pub const fn selected_index(self) -> Option<usize> {
        match self {
            Self::Selected(index) => Some(index),
            Self::Empty | Self::NoneSelected | Self::MultipleSelected(_) => None,
        }
    }

    /// Returns whether exactly one variant is selected.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        matches!(self, Self::Selected(_))
    }

    /// Returns a stable machine-readable issue code when invalid.
    #[must_use]
    pub const fn issue_code(self) -> Option<&'static str> {
        match self {
            Self::Selected(_) => None,
            Self::Empty => Some("empty"),
            Self::NoneSelected => Some("none_selected"),
            Self::MultipleSelected(_) => Some("multiple_selected"),
        }
    }
}

/// How an updated request body relates to the previously saved YAML body,
/// allowing repositories to preserve unknown YAML properties across renames,
/// reorders, duplicates, deletions, and single/variant conversions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum VariantOrigins {
    /// Entry `i` came from saved projected index `origins[i]` (or `0` when
    /// converting from a single body), or `None` for a newly created variant.
    FromVariants(Vec<Option<usize>>),
    /// A variant list was explicitly collapsed back to the body at this saved
    /// projected index, or a newly created variant with no saved source.
    CollapsedFrom(Option<usize>),
}

/// Identifies one body variant for CLI or application operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyVariantSelector<'a> {
    /// Zero-based index in the projected variant list.
    Index(usize),
    /// Exact variant title (must match exactly one variant).
    Title(&'a str),
}

/// Shared interface for HTTP and native GraphQL variant records.
pub trait BodyVariantItem: Clone {
    /// Inner payload stored by this variant.
    type Value: Clone + PartialEq;

    /// Returns the variant title.
    fn title(&self) -> &str;
    /// Replaces the variant title.
    fn set_title(&mut self, title: String);
    /// Returns whether this variant is selected.
    fn selected(&self) -> bool;
    /// Updates whether this variant is selected.
    fn set_selected(&mut self, selected: bool);
    /// Returns a reference to the variant payload.
    fn value(&self) -> &Self::Value;
    /// Returns a mutable reference to the variant payload.
    fn value_mut(&mut self) -> &mut Self::Value;
    /// Constructs a variant from its OpenCollection fields.
    fn from_parts(title: String, selected: bool, value: Self::Value) -> Self;
}

impl BodyVariantItem for BodyVariant {
    type Value = Body;

    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: String) {
        self.title = title;
    }

    fn selected(&self) -> bool {
        self.selected
    }

    fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }

    fn value(&self) -> &Self::Value {
        &self.body
    }

    fn value_mut(&mut self) -> &mut Self::Value {
        &mut self.body
    }

    fn from_parts(title: String, selected: bool, value: Self::Value) -> Self {
        Self {
            title,
            selected,
            body: value,
        }
    }
}

impl BodyVariantItem for GraphqlBodyVariant {
    type Value = GraphqlOperation;

    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: String) {
        self.title = title;
    }

    fn selected(&self) -> bool {
        self.selected
    }

    fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }

    fn value(&self) -> &Self::Value {
        &self.body
    }

    fn value_mut(&mut self) -> &mut Self::Value {
        &mut self.body
    }

    fn from_parts(title: String, selected: bool, value: Self::Value) -> Self {
        Self {
            title,
            selected,
            body: value,
        }
    }
}

/// Inspects a sequence of `selected` flags without modifying them.
#[must_use]
pub fn variant_selection_state(flags: impl IntoIterator<Item = bool>) -> VariantSelectionState {
    let mut len = 0usize;
    let mut first = None;
    let mut count = 0usize;
    for selected in flags {
        if selected {
            if first.is_none() {
                first = Some(len);
            }
            count += 1;
        }
        len += 1;
    }
    if len == 0 {
        VariantSelectionState::Empty
    } else if count == 0 {
        VariantSelectionState::NoneSelected
    } else if count == 1 {
        VariantSelectionState::Selected(first.expect("count is 1"))
    } else {
        VariantSelectionState::MultipleSelected(count)
    }
}

/// Returns the single selected variant index or an error using Probe's stable
/// selection diagnostic wording for `label`.
pub fn selected_variant_index_for(
    label: &str,
    flags: impl IntoIterator<Item = bool>,
) -> Result<usize, RequestProtocolError> {
    match variant_selection_state(flags) {
        VariantSelectionState::Selected(index) => Ok(index),
        VariantSelectionState::Empty | VariantSelectionState::NoneSelected => Err(
            RequestProtocolError::InvalidBodySelection(format!("{label} have no selected value")),
        ),
        VariantSelectionState::MultipleSelected(_) => {
            Err(RequestProtocolError::InvalidBodySelection(format!(
                "{label} have multiple selected values"
            )))
        }
    }
}

/// Validates and trims a variant title.
pub fn validate_variant_title(title: &str) -> Result<String, RequestProtocolError> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(RequestProtocolError::InvalidBodySelection(
            "variant title must not be empty".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

/// Resolves a variant index by explicit index or exact unique title.
pub fn resolve_variant_index<T: BodyVariantItem>(
    variants: &[T],
    selector: BodyVariantSelector<'_>,
) -> Result<usize, RequestProtocolError> {
    match selector {
        BodyVariantSelector::Index(index) => {
            if index < variants.len() {
                Ok(index)
            } else {
                Err(RequestProtocolError::InvalidBodySelection(format!(
                    "body variant index {index} is out of bounds"
                )))
            }
        }
        BodyVariantSelector::Title(title) => {
            let mut matches = variants
                .iter()
                .enumerate()
                .filter(|(_, variant)| variant.title() == title);
            let Some((index, _)) = matches.next() else {
                return Err(RequestProtocolError::InvalidBodySelection(format!(
                    "body variant not found: {title}"
                )));
            };
            if matches.next().is_some() {
                return Err(RequestProtocolError::InvalidBodySelection(format!(
                    "body variant title is ambiguous: {title}; specify an index instead"
                )));
            }
            Ok(index)
        }
    }
}

/// Computes the adjacent selection index after deleting the selected variant.
#[must_use]
pub fn next_selected_after_removal(len_after: usize, removed_index: usize) -> Option<usize> {
    if len_after == 0 {
        None
    } else if removed_index < len_after {
        Some(removed_index)
    } else {
        Some(len_after - 1)
    }
}

/// Generates a non-colliding numbered variant title such as `"Variant 2"`.
#[must_use]
pub fn next_default_variant_title<'a>(
    existing_titles: impl IntoIterator<Item = &'a str>,
    start: usize,
) -> String {
    let existing: HashSet<&str> = existing_titles.into_iter().collect();
    let mut n = start.max(1);
    loop {
        let candidate = format!("Variant {n}");
        if !existing.contains(candidate.as_str()) {
            return candidate;
        }
        n += 1;
    }
}

/// Generates a non-colliding duplicate title such as `"JSON copy"` or `"JSON copy 2"`.
#[must_use]
pub fn unique_duplicate_variant_title<'a>(
    source_title: &str,
    existing_titles: impl IntoIterator<Item = &'a str>,
) -> String {
    let existing: HashSet<&str> = existing_titles.into_iter().collect();
    let first = format!("{source_title} copy");
    if !existing.contains(first.as_str()) {
        return first;
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{source_title} copy {n}");
        if !existing.contains(candidate.as_str()) {
            return candidate;
        }
        n += 1;
    }
}

/// Returns the short UI/default label for an HTTP body variant type.
#[must_use]
pub const fn http_body_type_label(body: &Body) -> &'static str {
    match body {
        Body::Raw(raw) => match raw.kind {
            RawBodyKind::Json => "JSON",
            RawBodyKind::Text => "Text",
            RawBodyKind::Xml => "XML",
            RawBodyKind::Sparql => "SPARQL",
        },
        Body::FormUrlEncoded(_) => "Form",
        Body::Multipart(_) => "Multipart",
        Body::File(_) => "File",
    }
}

/// Returns a sensible empty HTTP body for a newly created variant.
#[must_use]
pub fn default_http_variant_body(existing: Option<&Body>) -> Body {
    match existing {
        Some(Body::Raw(raw)) => Body::Raw(RawBody {
            kind: raw.kind.clone(),
            data: String::new(),
        }),
        Some(Body::FormUrlEncoded(_)) => Body::FormUrlEncoded(Vec::new()),
        Some(Body::Multipart(_)) => Body::Multipart(Vec::new()),
        Some(Body::File(_)) => Body::File(Vec::new()),
        None => Body::Raw(RawBody {
            kind: RawBodyKind::Json,
            data: String::new(),
        }),
    }
}

/// Selects exactly `target_index` in `variants`, clearing all other flags.
pub fn select_variant_entry<T: BodyVariantItem>(
    variants: &mut [T],
    target_index: usize,
) -> Result<(), RequestProtocolError> {
    if target_index >= variants.len() {
        return Err(RequestProtocolError::InvalidBodySelection(format!(
            "body variant index {target_index} is out of bounds"
        )));
    }
    for (index, variant) in variants.iter_mut().enumerate() {
        variant.set_selected(index == target_index);
    }
    Ok(())
}

/// Renames `variants[target_index]` to the validated title.
pub fn rename_variant_entry<T: BodyVariantItem>(
    variants: &mut [T],
    target_index: usize,
    title: &str,
) -> Result<(), RequestProtocolError> {
    let title = validate_variant_title(title)?;
    let variant = variants.get_mut(target_index).ok_or_else(|| {
        RequestProtocolError::InvalidBodySelection(format!(
            "body variant index {target_index} is out of bounds"
        ))
    })?;
    variant.set_title(title);
    Ok(())
}

/// Duplicates `variants[target_index]` immediately after it.
/// Returns the inserted index.
pub fn duplicate_variant_entry<T: BodyVariantItem>(
    variants: &mut Vec<T>,
    target_index: usize,
    title: Option<&str>,
    select_duplicate: bool,
) -> Result<usize, RequestProtocolError> {
    let source = variants.get(target_index).cloned().ok_or_else(|| {
        RequestProtocolError::InvalidBodySelection(format!(
            "body variant index {target_index} is out of bounds"
        ))
    })?;
    let next_title = match title {
        Some(title) => validate_variant_title(title)?,
        None => unique_duplicate_variant_title(
            source.title(),
            variants.iter().map(BodyVariantItem::title),
        ),
    };
    let duplicate = T::from_parts(next_title, false, source.value().clone());
    let inserted_index = target_index + 1;
    variants.insert(inserted_index, duplicate);
    if select_duplicate {
        select_variant_entry(variants, inserted_index)?;
    }
    Ok(inserted_index)
}

/// Moves `variants[from_index]` to `to_index`, preserving every `selected` flag.
pub fn reorder_variant_entry<T: BodyVariantItem>(
    variants: &mut Vec<T>,
    from_index: usize,
    to_index: usize,
) -> Result<(), RequestProtocolError> {
    if from_index >= variants.len() {
        return Err(RequestProtocolError::InvalidBodySelection(format!(
            "body variant index {from_index} is out of bounds"
        )));
    }
    if to_index >= variants.len() {
        return Err(RequestProtocolError::InvalidBodySelection(format!(
            "body variant index {to_index} is out of bounds"
        )));
    }
    if from_index == to_index {
        return Ok(());
    }
    let item = variants.remove(from_index);
    variants.insert(to_index, item);
    Ok(())
}

/// Deletes `variants[target_index]`. Refuses to delete the last remaining variant;
/// callers must explicitly collapse a variant list back to a single body.
/// If the deleted variant was selected, selects an adjacent variant.
pub fn delete_variant_entry<T: BodyVariantItem>(
    variants: &mut Vec<T>,
    target_index: usize,
) -> Result<(), RequestProtocolError> {
    if target_index >= variants.len() {
        return Err(RequestProtocolError::InvalidBodySelection(format!(
            "body variant index {target_index} is out of bounds"
        )));
    }
    if variants.len() <= 1 {
        return Err(RequestProtocolError::InvalidBodySelection(
            "cannot delete the last body variant; convert back to a single body instead".to_owned(),
        ));
    }
    let was_selected = variants[target_index].selected();
    variants.remove(target_index);
    if was_selected && let Some(next) = next_selected_after_removal(variants.len(), target_index) {
        select_variant_entry(variants, next)?;
    }
    Ok(())
}

/// Adds a variant to a list, returning the inserted index and whether the
/// existing single body was preserved as variant 0.
pub fn add_variant_to_list<T: BodyVariantItem>(
    variants: &mut Vec<T>,
    title: &str,
    value: T::Value,
    insert_index: Option<usize>,
    select_new: bool,
) -> Result<usize, RequestProtocolError> {
    let title = validate_variant_title(title)?;
    let index = match insert_index {
        Some(index) if index <= variants.len() => index,
        Some(index) => {
            return Err(RequestProtocolError::InvalidBodySelection(format!(
                "body variant index {index} is out of bounds"
            )));
        }
        None => variants.len(),
    };
    let should_select = select_new || variants.is_empty();
    let variant = T::from_parts(title, should_select, value);
    variants.insert(index, variant);
    if should_select {
        select_variant_entry(variants, index)?;
    }
    Ok(index)
}

/// Converts a single optional value into a variant list containing the preserved
/// existing value (when present) and the new variant.
pub fn promote_to_variants<T: BodyVariantItem>(
    existing: Option<T::Value>,
    existing_title: &str,
    new_title: &str,
    new_value: T::Value,
    insert_index: Option<usize>,
    select_new: bool,
) -> Result<(Vec<T>, usize, bool), RequestProtocolError> {
    let mut variants = Vec::with_capacity(if existing.is_some() { 2 } else { 1 });
    let promoted = existing.is_some();
    if let Some(existing) = existing {
        let existing_title = validate_variant_title(existing_title)?;
        variants.push(T::from_parts(existing_title, !select_new, existing));
    }
    let inserted = add_variant_to_list(
        &mut variants,
        new_title,
        new_value,
        insert_index,
        select_new,
    )?;
    Ok((variants, inserted, promoted))
}

/// Infers saved YAML origin indices when diffing two HTTP body definitions.
#[must_use]
pub fn infer_http_variant_origins(
    base: Option<&RequestBody>,
    current: Option<&RequestBody>,
) -> Option<VariantOrigins> {
    match (base, current) {
        (Some(RequestBody::Variants(base)), Some(RequestBody::Variants(current))) => {
            Some(VariantOrigins::FromVariants(infer_origins(base, current)))
        }
        (Some(RequestBody::Single(base)), Some(RequestBody::Variants(current))) => Some(
            VariantOrigins::FromVariants(infer_single_to_variants(base, current)),
        ),
        (Some(RequestBody::Variants(base)), Some(RequestBody::Single(current))) => {
            infer_variants_to_single(base, current)
                .map(|index| VariantOrigins::CollapsedFrom(Some(index)))
        }
        _ => None,
    }
}

/// Infers saved YAML origin indices when diffing two GraphQL body definitions.
#[must_use]
pub fn infer_graphql_variant_origins(
    base: Option<&GraphqlBody>,
    current: Option<&GraphqlBody>,
) -> Option<VariantOrigins> {
    match (base, current) {
        (Some(GraphqlBody::Variants(base)), Some(GraphqlBody::Variants(current))) => {
            Some(VariantOrigins::FromVariants(infer_origins(base, current)))
        }
        (Some(GraphqlBody::Single(base)), Some(GraphqlBody::Variants(current))) => Some(
            VariantOrigins::FromVariants(infer_single_to_variants(base, current)),
        ),
        (Some(GraphqlBody::Variants(base)), Some(GraphqlBody::Single(current))) => {
            infer_variants_to_single(base, current)
                .map(|index| VariantOrigins::CollapsedFrom(Some(index)))
        }
        _ => None,
    }
}

fn infer_single_to_variants<T: BodyVariantItem>(
    base: &T::Value,
    current: &[T],
) -> Vec<Option<usize>> {
    let mut matched = false;
    current
        .iter()
        .map(|variant| {
            if !matched && variant.value() == base {
                matched = true;
                Some(0)
            } else {
                None
            }
        })
        .collect()
}

fn infer_variants_to_single<T: BodyVariantItem>(base: &[T], current: &T::Value) -> Option<usize> {
    if let Some(selected) = base.iter().position(|variant| variant.selected())
        && base[selected].value() == current
    {
        return Some(selected);
    }
    base.iter().position(|variant| variant.value() == current)
}

fn infer_origins<T: BodyVariantItem>(base: &[T], current: &[T]) -> Vec<Option<usize>> {
    let mut used = vec![false; base.len()];
    let mut origins = vec![None; current.len()];

    // Pass 1: exact (title, value) match.
    for (ci, cur) in current.iter().enumerate() {
        if let Some(bi) = base.iter().enumerate().position(|(bi, old)| {
            !used[bi] && old.title() == cur.title() && old.value() == cur.value()
        }) {
            used[bi] = true;
            origins[ci] = Some(bi);
        }
    }
    // Pass 2: exact title match (content edit or selection change).
    for (ci, cur) in current.iter().enumerate() {
        if origins[ci].is_some() {
            continue;
        }
        if let Some(bi) = base
            .iter()
            .enumerate()
            .position(|(bi, old)| !used[bi] && old.title() == cur.title())
        {
            used[bi] = true;
            origins[ci] = Some(bi);
        }
    }
    // Pass 3: exact value match (rename or reorder).
    for (ci, cur) in current.iter().enumerate() {
        if origins[ci].is_some() {
            continue;
        }
        if let Some(bi) = base
            .iter()
            .enumerate()
            .position(|(bi, old)| !used[bi] && old.value() == cur.value())
        {
            used[bi] = true;
            origins[ci] = Some(bi);
        }
    }
    origins
}

impl Request {
    /// Returns the selection state of HTTP body variants, or `None` when not in variant mode.
    #[must_use]
    pub fn http_variant_selection(&self) -> Option<VariantSelectionState> {
        match self.http_body() {
            Some(RequestBody::Variants(variants)) => Some(variant_selection_state(
                variants.iter().map(BodyVariantItem::selected),
            )),
            _ => None,
        }
    }

    /// Returns the selection state of GraphQL body variants, or `None` when not in variant mode.
    #[must_use]
    pub fn graphql_variant_selection(&self) -> Option<VariantSelectionState> {
        match self.graphql() {
            Some(GraphqlBody::Variants(variants)) => Some(variant_selection_state(
                variants.iter().map(BodyVariantItem::selected),
            )),
            _ => None,
        }
    }

    /// Returns the active HTTP body payload (single body or the uniquely selected variant).
    pub fn selected_http_body(&self) -> Result<Option<&Body>, RequestProtocolError> {
        match self.http_body() {
            None => Ok(None),
            Some(RequestBody::Single(body)) => Ok(Some(body)),
            Some(RequestBody::Variants(variants)) => {
                let index = selected_variant_index_for(
                    "request body variants",
                    variants.iter().map(BodyVariantItem::selected),
                )?;
                Ok(Some(&variants[index].body))
            }
        }
    }

    /// Returns a mutable reference to the active HTTP body payload.
    pub fn selected_http_body_mut(&mut self) -> Result<Option<&mut Body>, RequestProtocolError> {
        match self.http_body_mut() {
            None => Ok(None),
            Some(RequestBody::Single(body)) => Ok(Some(body)),
            Some(RequestBody::Variants(variants)) => {
                let index = selected_variant_index_for(
                    "request body variants",
                    variants.iter().map(BodyVariantItem::selected),
                )?;
                Ok(Some(&mut variants[index].body))
            }
        }
    }

    /// Returns a clone of this request with only the specified body variant selected,
    /// without mutating this request or any persisted selection.
    pub fn with_selected_body_variant(
        &self,
        selector: BodyVariantSelector<'_>,
    ) -> Result<Self, RequestProtocolError> {
        let mut cloned = self.clone();
        match &mut cloned.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => {
                let index = resolve_variant_index(variants, selector)?;
                select_variant_entry(variants, index)?;
            }
            RequestKind::Graphql {
                body: Some(GraphqlBody::Variants(variants)),
            } => {
                let index = resolve_variant_index(variants, selector)?;
                select_variant_entry(variants, index)?;
            }
            RequestKind::Http { .. } | RequestKind::Graphql { .. } => {
                return Err(RequestProtocolError::InvalidBodySelection(
                    "request does not have body variants".to_owned(),
                ));
            }
            RequestKind::WebSocket { .. } => {
                return Err(RequestProtocolError::UnsupportedField {
                    protocol: crate::RequestProtocol::WebSocket,
                    field: "body variant selection",
                });
            }
        }
        Ok(cloned)
    }

    /// Returns the default GraphQL operation when converting a single body to variants.
    #[must_use]
    pub fn empty_graphql_operation() -> GraphqlOperation {
        GraphqlOperation::default()
    }
}
