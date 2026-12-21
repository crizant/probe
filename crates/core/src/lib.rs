//! Shared domain models and business rules for Probe.
//!
//! These models describe domain concepts and deliberately contain no YAML or
//! serialization concerns. Use-case coordination lives in `probe-application`.

#![forbid(unsafe_code)]

mod arena;
mod body_variants;
mod client_certificate;
mod collection;
mod environment;
mod environment_edit;
mod environment_model;
mod path_parameters;
mod request;
mod request_resolution;
mod secret;
mod workspace;

pub use body_variants::{
    BodyVariantItem, BodyVariantSelector, VariantOrigins, VariantSelectionState,
    add_variant_to_list, default_http_variant_body, delete_variant_entry, duplicate_variant_entry,
    http_body_type_label, infer_graphql_variant_origins, infer_http_variant_origins,
    next_default_variant_title, next_selected_after_removal, promote_to_variants,
    rename_variant_entry, reorder_variant_entry, resolve_variant_index, select_variant_entry,
    selected_variant_index_for, unique_duplicate_variant_title, validate_variant_title,
    variant_selection_state,
};
pub use client_certificate::{ClientCertificate, client_certificate_domain_matches};
pub use collection::{
    Author, Collection, CollectionItem, CollectionMetadata, CollectionUpdate, Documentation,
    Folder, FolderUpdate, ImportDiagnostic, ImportDiagnosticSeverity, ItemMetadata,
    lossy_import_diagnostic, lossy_import_diagnostic_count, nonempty_string,
    sort_import_diagnostics, warning_import_diagnostic,
};
pub use environment::{
    EffectiveEnvironmentVariable, EnvironmentResolutionError, ResolvedEnvironment, SecretRedactor,
    VariableStatus, resolve_environment, resolve_environment_for_request_with_provider,
    resolve_environment_for_templates_with_provider, resolve_environment_with_overrides,
    resolve_environment_with_provider, validate_environments, variable_status,
};
pub use environment_edit::{
    create_environment, delete_environment, effective_environment_variables, replace_environment,
    revert_created_environment, set_environment_description, set_environment_variable,
    unset_environment_variable, validate_unique_variable_names,
};
pub use environment_model::{
    Environment, EnvironmentVariable, SecretVariable, Variable, VariableValue, VariableValueSet,
    VariableValueType, VariableValueVariant,
};
pub use path_parameters::{
    PathVariableSpan, add_path_parameter, apply_path_parameters, ensure_path_parameters_from_url,
    path_variable_ranges, path_variable_spans, remove_path_parameter_at, rename_path_parameter_at,
    synchronize_path_parameters,
};
pub use request::{
    Assertion, Authentication, AuthenticationKind, AuthenticationValue, Body, BodyVariant,
    FieldPatch, FileReference, FormField, GraphqlBody, GraphqlBodyVariant, GraphqlOperation,
    GraphqlUpdate, Header, MultipartPart, MultipartPartKind, MultipartValue, PreparedHttpRequest,
    QueryParameter, RawBody, RawBodyKind, Request, RequestBody, RequestDiffError, RequestKind,
    RequestProtocol, RequestProtocolError, RequestRuntime, RequestSettings, RequestUpdate,
    WebSocketMessage, WebSocketMessageKind, WebSocketMessageSet, WebSocketMessageVariant,
};
pub use request_resolution::{
    RequestVariableInfo, VariableUsage, discover_request_variables, request_secret_usages,
    resolve_request, resolve_request_for_presentation, resolve_request_strict,
};
pub use secret::{SecretContext, SecretError, SecretProvider, SecretValue};
pub use workspace::{
    FolderKey, ItemKind, RequestKey, Workspace, WorkspaceEditError, WorkspaceFolder,
    WorkspaceItemRef, WorkspaceParent,
};
