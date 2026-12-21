use std::{borrow::Cow, collections::BTreeMap, path::PathBuf};

use gpui_kit::Action;
use probe_core::{Environment, ImportDiagnostic, ImportDiagnosticSeverity, ItemKind, RequestKey};
use probe_yaak::{YaakImportPreview, YaakWorkspaceSummary};

use crate::{components, session::SessionState, user_config::ThemeMode};

use super::{
    documentation::OverviewTarget,
    imports::{ImportConversion, ImportSource, import_source_label},
};

pub(crate) const IMPORT_DIAGNOSTIC_GROUP_LIMIT: usize = 8;

#[derive(Clone, Debug)]
pub(crate) struct EnvironmentManagerDialog {
    pub(crate) original_name: String,
    pub(crate) tab: super::EnvironmentTab,
    pub(crate) certificate_editor: Option<super::CertificateEditor>,
    pub(crate) certificates_scroll: gpui_kit::ScrollHandle,
    pub(crate) certificate_metadata: Option<Vec<probe_http::CertificateInspection>>,
    pub(crate) certificate_metadata_refresh_pending: bool,
    pub(crate) certificate_generation: std::rc::Rc<()>,
    draft: Environment,
    pub(crate) secret_statuses: BTreeMap<String, SecretUiStatus>,
    pub(crate) variable_row_ids: Vec<u64>,
    pub(crate) next_variable_row_id: u64,
    // Invalidated by draft edits and workspace reconciliation; secret presence is rendered separately.
    effective_rows: std::cell::OnceCell<std::rc::Rc<Vec<probe_core::EffectiveEnvironmentVariable>>>,
    #[cfg(test)]
    pub(crate) effective_row_builds: std::cell::Cell<usize>,
    pub(crate) active_field: Option<(
        EnvironmentVariableRowId,
        EnvironmentFieldKind,
        gpui_kit::Entity<components::FieldInput>,
    )>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum EnvironmentVariableRowId {
    Direct(u64),
    Inherited { defined_in: String, name: String },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EnvironmentFieldKind {
    Name,
    Value,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SecretUiStatus {
    Loading,
    Stored,
    /// A trusted operation learned that the credential is not stored.
    NotStored,
    /// Probe has not learned whether the credential exists.
    Unknown,
}

impl EnvironmentManagerDialog {
    pub(crate) fn new(environment: &Environment) -> Self {
        let next_variable_row_id = environment.variables.len() as u64;
        Self {
            original_name: environment.name.clone(),
            tab: super::EnvironmentTab::default(),
            certificate_editor: None,
            certificates_scroll: gpui_kit::ScrollHandle::new(),
            certificate_metadata: None,
            certificate_metadata_refresh_pending: false,
            certificate_generation: std::rc::Rc::new(()),
            draft: environment.clone(),
            secret_statuses: BTreeMap::new(),
            variable_row_ids: (0..next_variable_row_id).collect(),
            next_variable_row_id,
            effective_rows: std::cell::OnceCell::new(),
            #[cfg(test)]
            effective_row_builds: std::cell::Cell::new(0),
            active_field: None,
        }
    }

    pub(crate) fn with_tab(environment: &Environment, tab: super::EnvironmentTab) -> Self {
        Self {
            tab,
            ..Self::new(environment)
        }
    }

    /// Rebuild row state after an acknowledged save or unchanged reload.
    /// The caller must also ensure inherited resolution inputs are unchanged.
    pub(crate) fn refreshed(&self, environment: &Environment) -> Self {
        let mut refreshed = Self::with_tab(environment, self.tab);
        if self.draft() == environment {
            refreshed.certificate_metadata = self.certificate_metadata.clone();
        }
        refreshed
    }

    pub(crate) fn draft(&self) -> &Environment {
        &self.draft
    }

    /// Invalidate before exposing mutable access, including edits outside the app adapter.
    pub(crate) fn draft_mut(&mut self) -> &mut Environment {
        self.invalidate_derived_environment_state();
        &mut self.draft
    }

    /// `draft_mut` clears previews and bumps the generation. Callers reject an
    /// unused index before this runs, then realign any cached rows for the edit.
    pub(crate) fn edit_client_certificates(
        &mut self,
        update: impl FnOnce(
            &mut Vec<probe_core::ClientCertificate>,
            &mut Option<Vec<probe_http::CertificateInspection>>,
        ),
    ) {
        let mut metadata = self.certificate_metadata.take();
        update(&mut self.draft_mut().client_certificates, &mut metadata);
        self.certificate_metadata = metadata;
    }

    pub(crate) fn remove_certificate(&mut self, index: usize) {
        if index >= self.draft.client_certificates.len() {
            return;
        }
        self.edit_client_certificates(|certificates, metadata| {
            certificates.remove(index);
            if let Some(rows) = metadata
                && index < rows.len()
            {
                rows.remove(index);
            }
        });
    }

    pub(crate) fn swap_certificates(&mut self, first: usize, second: usize) {
        let count = self.draft.client_certificates.len();
        if first >= count || second >= count || first == second {
            return;
        }
        self.edit_client_certificates(|certificates, metadata| {
            certificates.swap(first, second);
            if let Some(rows) = metadata
                && first < rows.len()
                && second < rows.len()
            {
                rows.swap(first, second);
            }
        });
    }

    pub(crate) fn set_certificate_enabled(&mut self, index: usize, enabled: bool) {
        if index >= self.draft.client_certificates.len() {
            return;
        }
        self.edit_client_certificates(|certificates, _metadata| match &mut certificates[index] {
            probe_core::ClientCertificate::Pem { disabled, .. }
            | probe_core::ClientCertificate::Pkcs12 { disabled, .. } => *disabled = !enabled,
        });
    }

    pub(crate) fn effective_rows(
        &self,
        environments: &[Environment],
    ) -> std::rc::Rc<Vec<probe_core::EffectiveEnvironmentVariable>> {
        self.effective_rows
            .get_or_init(|| {
                #[cfg(test)]
                {
                    self.effective_row_builds
                        .set(self.effective_row_builds.get() + 1);
                }
                std::rc::Rc::new(probe_core::effective_environment_variables(
                    environments,
                    &self.draft,
                ))
            })
            .clone()
    }

    /// Inherited rows depend on the workspace even when the direct draft is retained.
    pub(crate) fn rebind_workspace(&mut self) {
        self.invalidate_derived_environment_state();
    }

    fn invalidate_derived_environment_state(&mut self) {
        self.effective_rows.take();
        self.certificate_metadata = None;
        self.certificate_metadata_refresh_pending = false;
        self.certificate_generation = std::rc::Rc::new(());
        if let Some(editor) = self.certificate_editor.as_mut() {
            editor.invalidate_inspection();
        }
    }

    #[cfg(test)]
    pub(crate) fn cached_effective_rows(
        &self,
    ) -> Option<std::rc::Rc<Vec<probe_core::EffectiveEnvironmentVariable>>> {
        self.effective_rows.get().cloned()
    }

    pub(crate) fn add_variable(&mut self, variable: probe_core::EnvironmentVariable) {
        self.draft_mut().variables.push(variable);
        self.variable_row_ids.push(self.next_variable_row_id);
        self.next_variable_row_id += 1;
    }

    pub(crate) fn sync_variable_row_ids(&mut self) {
        while self.variable_row_ids.len() < self.draft.variables.len() {
            self.variable_row_ids.push(self.next_variable_row_id);
            self.next_variable_row_id += 1;
        }
    }

    pub(crate) fn remove_variable(&mut self, index: usize) {
        if index < self.draft.variables.len() {
            if self.active_field.as_ref().is_some_and(|(id, _, _)| {
                *id == EnvironmentVariableRowId::Direct(self.variable_row_ids[index])
            }) {
                self.active_field = None;
            }
            self.draft_mut().variables.remove(index);
            self.variable_row_ids.remove(index);
        }
    }
}

pub(crate) enum PendingClose {
    Tab(RequestKey),
    Overview(OverviewTarget),
    OtherTabs {
        keep: crate::shell::OpenTab,
    },
    Workspace,
    Window,
    Quit,
    Open {
        path: PathBuf,
        restored_state: Option<Box<SessionState>>,
    },
    Create {
        path: PathBuf,
    },
    Import(ImportSource),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum StoredSecretRename {
    Environment,
    Variable { from: String, to: String },
    Variables,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum VariantDialogMode {
    Create {
        existing_single_title: Option<String>,
    },
    Rename {
        index: usize,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct VariantDialog {
    pub(crate) key: RequestKey,
    pub(crate) mode: VariantDialogMode,
    pub(crate) title: String,
    pub(crate) error: Option<String>,
}

pub(crate) enum ApplicationDialog {
    About,
    Settings {
        theme: ThemeMode,
    },
    Unsaved {
        keys: Vec<RequestKey>,
        documentation: bool,
        pending: PendingClose,
    },
    Delete {
        kind: ItemKind,
        selector: String,
        name: String,
        detail: String,
    },
    DeleteEnvironment {
        name: String,
        detail: String,
    },
    DeleteStoredSecret {
        name: String,
        environment: String,
        detail: String,
    },
    DeleteBodyVariant {
        key: RequestKey,
        index: usize,
        title: String,
        detail: String,
    },
    CollapseBodyVariants {
        key: RequestKey,
        detail: String,
    },
    RenameStoredSecrets {
        kind: StoredSecretRename,
    },
    UnsavedEnvironment,
    FilesystemConflict {
        path: Option<PathBuf>,
        detail: String,
    },
    SelectYaakWorkspace {
        preview: Box<YaakImportPreview>,
        workspaces: Vec<YaakWorkspaceSummary>,
    },
    SelectCollectionFile {
        candidates: Vec<PathBuf>,
    },
    ConfirmPostmanEnvironmentImport {
        import: Box<super::postman_environment_import::PostmanEnvironmentImport>,
        workspace_path: Option<PathBuf>,
        baseline: probe_opencollection::WorkspaceBaseline,
        detail: String,
    },
    ConfirmPartialImport {
        conversion: ImportConversion,
        detail: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DesktopMenu {
    File,
    Edit,
    View,
    Help,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DesktopSubmenu {
    Import,
    EditorLayout,
}

pub(crate) struct DesktopMenuDefinition {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) width: f32,
    pub(crate) items: Vec<DesktopMenuItem>,
}

pub(crate) enum DesktopMenuItem {
    Action(&'static str, Box<dyn Action>, Option<bool>),
    Submenu(&'static str, DesktopSubmenu, DesktopMenuDefinition),
    Separator,
}

impl DesktopMenuItem {
    pub(crate) fn action(label: &'static str, action: impl Action + 'static) -> Self {
        Self::Action(label, Box::new(action), None)
    }

    pub(crate) fn checked_action(
        label: &'static str,
        checked: bool,
        action: impl Action + 'static,
    ) -> Self {
        Self::Action(label, Box::new(action), Some(checked))
    }

    pub(crate) fn submenu(
        label: &'static str,
        state: DesktopSubmenu,
        popup: DesktopMenuDefinition,
    ) -> Self {
        Self::Submenu(label, state, popup)
    }
}

impl ApplicationDialog {
    pub(crate) fn title(&self) -> Cow<'_, str> {
        match self {
            Self::Settings { .. } => Cow::Borrowed("Settings"),
            Self::About => Cow::Borrowed("Probe"),
            Self::Unsaved {
                keys,
                documentation: true,
                ..
            } if !keys.is_empty() => Cow::Borrowed("Save request and documentation changes?"),
            Self::Unsaved { keys, .. } if keys.is_empty() => {
                Cow::Borrowed("Save documentation changes?")
            }
            Self::Unsaved { keys, .. } => {
                let noun = if keys.len() == 1 {
                    "request"
                } else {
                    "requests"
                };
                Cow::Owned(format!("Save changes to {} {noun}?", keys.len()))
            }
            Self::UnsavedEnvironment => Cow::Borrowed("Save changes to this environment?"),
            Self::Delete { name, .. } | Self::DeleteEnvironment { name, .. } => {
                Cow::Owned(format!("Delete “{name}”?"))
            }
            Self::DeleteBodyVariant { title, .. } => {
                Cow::Owned(format!("Delete variant “{title}”?"))
            }
            Self::CollapseBodyVariants { .. } => Cow::Borrowed("Convert to single body?"),
            Self::DeleteStoredSecret { .. } => Cow::Borrowed("Delete stored value?"),
            Self::RenameStoredSecrets {
                kind: StoredSecretRename::Environment,
            } => Cow::Borrowed("Rename environment?"),
            Self::RenameStoredSecrets {
                kind: StoredSecretRename::Variable { .. },
            } => Cow::Borrowed("Rename secret variable?"),
            Self::RenameStoredSecrets {
                kind: StoredSecretRename::Variables,
            } => Cow::Borrowed("Rename secret variables?"),
            Self::FilesystemConflict { .. } => {
                Cow::Borrowed("Collection changes conflict with local edits")
            }
            Self::ConfirmPostmanEnvironmentImport { .. } => {
                Cow::Borrowed("Import environment with warnings?")
            }
            Self::SelectYaakWorkspace { .. } => Cow::Borrowed("Select a Yaak workspace"),
            Self::SelectCollectionFile { .. } => Cow::Borrowed("Select a collection"),
            Self::ConfirmPartialImport { conversion, .. } => Cow::Owned(format!(
                "Some {} data cannot be represented",
                import_source_label(conversion.source())
            )),
        }
    }

    pub(crate) fn description(&self) -> Cow<'_, str> {
        match self {
            Self::Settings { .. } => Cow::Borrowed(""),
            Self::About => Cow::Borrowed("A fast, native, local-first API client."),
            Self::Unsaved { .. } | Self::UnsavedEnvironment => {
                Cow::Borrowed("Unsaved changes will be lost if you discard them.")
            }
            Self::Delete { detail, .. }
            | Self::DeleteEnvironment { detail, .. }
            | Self::DeleteBodyVariant { detail, .. }
            | Self::CollapseBodyVariants { detail, .. }
            | Self::DeleteStoredSecret { detail, .. }
            | Self::FilesystemConflict { detail, .. }
            | Self::ConfirmPartialImport { detail, .. }
            | Self::ConfirmPostmanEnvironmentImport { detail, .. } => Cow::Borrowed(detail),
            Self::RenameStoredSecrets {
                kind: StoredSecretRename::Environment,
            } => Cow::Borrowed(ENVIRONMENT_SECRET_RENAME_DETAIL),
            Self::RenameStoredSecrets {
                kind: StoredSecretRename::Variables,
            } => Cow::Borrowed(SECRET_VARIABLES_RENAME_DETAIL),
            Self::RenameStoredSecrets {
                kind: StoredSecretRename::Variable { from, to },
            } => Cow::Owned(format!(
                "Stored secret values are associated with the variable name.\nAfter renaming {from} to {to}, its value will need to be stored again."
            )),
            Self::SelectYaakWorkspace { .. } => {
                Cow::Borrowed("Choose the workspace to import into a new Probe collection.")
            }
            Self::SelectCollectionFile { .. } => Cow::Borrowed(
                "This folder contains multiple bundled OpenCollection files. Choose one to open.",
            ),
        }
    }

    pub(crate) const fn width(&self) -> f32 {
        match self {
            Self::About | Self::Settings { .. } => 380.0,
            Self::SelectYaakWorkspace { .. }
            | Self::SelectCollectionFile { .. }
            | Self::ConfirmPartialImport { .. }
            | Self::ConfirmPostmanEnvironmentImport { .. } => components::WIDE_DIALOG_WIDTH,
            _ => components::COMPACT_DIALOG_WIDTH,
        }
    }

    pub(crate) const fn action_specs(&self) -> Option<&'static [DialogActionSpec]> {
        match self {
            Self::Settings { .. } => Some(SETTINGS_DIALOG_ACTIONS),
            Self::About => Some(ABOUT_DIALOG_ACTIONS),
            Self::Unsaved { .. } | Self::UnsavedEnvironment => Some(UNSAVED_DIALOG_ACTIONS),
            Self::Delete { .. }
            | Self::DeleteEnvironment { .. }
            | Self::DeleteBodyVariant { .. } => Some(DELETE_DIALOG_ACTIONS),
            Self::CollapseBodyVariants { .. } => Some(COLLAPSE_VARIANTS_DIALOG_ACTIONS),
            Self::DeleteStoredSecret { .. } => Some(DELETE_STORED_VALUE_DIALOG_ACTIONS),
            Self::RenameStoredSecrets { .. } => Some(RENAME_STORED_SECRETS_DIALOG_ACTIONS),
            Self::FilesystemConflict { .. } => Some(FILESYSTEM_CONFLICT_DIALOG_ACTIONS),
            Self::SelectYaakWorkspace { .. } => None,
            Self::SelectCollectionFile { .. } => None,
            Self::ConfirmPartialImport { .. } => Some(PARTIAL_IMPORT_DIALOG_ACTIONS),
            Self::ConfirmPostmanEnvironmentImport { .. } => Some(ENVIRONMENT_IMPORT_DIALOG_ACTIONS),
        }
    }

    pub(crate) fn primary_action(&self) -> Option<ApplicationDialogAction> {
        self.action_specs()?.iter().find_map(|spec| {
            (spec.style == components::DialogActionStyle::Primary).then_some(spec.action)
        })
    }

    pub(crate) fn destructive_action(&self) -> Option<ApplicationDialogAction> {
        self.action_specs()?.iter().find_map(|spec| {
            (spec.style == components::DialogActionStyle::Destructive).then_some(spec.action)
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ApplicationDialogAction {
    Cancel,
    Save,
    Discard,
    Delete,
    CollapseBodyVariants,
    UseDisk,
    KeepLocal,
    Rename,
    SelectWorkspace(usize),
    SelectCollectionFile(usize),
    ImportSupportedData,
    ImportEnvironment,
}

#[derive(Clone, Copy)]
pub(crate) struct DialogActionSpec {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) style: components::DialogActionStyle,
    pub(crate) action: ApplicationDialogAction,
}

impl DialogActionSpec {
    const fn new(
        id: &'static str,
        label: &'static str,
        style: components::DialogActionStyle,
        action: ApplicationDialogAction,
    ) -> Self {
        Self {
            id,
            label,
            style,
            action,
        }
    }
}

pub(crate) const CANCEL_DIALOG_ACTION: DialogActionSpec = DialogActionSpec::new(
    "application-dialog-cancel",
    "Cancel",
    components::DialogActionStyle::Secondary,
    ApplicationDialogAction::Cancel,
);
const SETTINGS_DIALOG_ACTIONS: &[DialogActionSpec] = &[
    CANCEL_DIALOG_ACTION,
    DialogActionSpec::new(
        "settings-dialog-save",
        "Save",
        components::DialogActionStyle::Primary,
        ApplicationDialogAction::Save,
    ),
];
const ABOUT_DIALOG_ACTIONS: &[DialogActionSpec] = &[DialogActionSpec::new(
    "application-dialog-done",
    "Done",
    components::DialogActionStyle::Primary,
    ApplicationDialogAction::Cancel,
)];
const UNSAVED_DIALOG_ACTIONS: &[DialogActionSpec] = &[
    CANCEL_DIALOG_ACTION,
    DialogActionSpec::new(
        "application-dialog-discard",
        "Discard",
        components::DialogActionStyle::Destructive,
        ApplicationDialogAction::Discard,
    ),
    DialogActionSpec::new(
        "application-dialog-save",
        "Save",
        components::DialogActionStyle::Primary,
        ApplicationDialogAction::Save,
    ),
];
const ENVIRONMENT_SECRET_RENAME_DETAIL: &str = "Stored secret values are associated with the environment name.\nAfter renaming, affected secrets will need to be stored again.\n\nThe existing stored credentials will not be migrated.";
const SECRET_VARIABLES_RENAME_DETAIL: &str = "Stored secret values are associated with the variable name.\nAfter renaming, affected secrets will need to be stored again.\n\nThe existing stored credentials will not be migrated.";
const RENAME_STORED_SECRETS_DIALOG_ACTIONS: &[DialogActionSpec] = &[
    CANCEL_DIALOG_ACTION,
    DialogActionSpec::new(
        "application-dialog-rename",
        "Rename",
        components::DialogActionStyle::Primary,
        ApplicationDialogAction::Rename,
    ),
];
const DELETE_DIALOG_ACTIONS: &[DialogActionSpec] = &[
    CANCEL_DIALOG_ACTION,
    DialogActionSpec::new(
        "application-dialog-delete",
        "Delete",
        components::DialogActionStyle::Destructive,
        ApplicationDialogAction::Delete,
    ),
];
const COLLAPSE_VARIANTS_DIALOG_ACTIONS: &[DialogActionSpec] = &[
    CANCEL_DIALOG_ACTION,
    DialogActionSpec::new(
        "application-dialog-collapse-variants",
        "Convert to Single Body",
        components::DialogActionStyle::Destructive,
        ApplicationDialogAction::CollapseBodyVariants,
    ),
];
const DELETE_STORED_VALUE_DIALOG_ACTIONS: &[DialogActionSpec] = &[
    CANCEL_DIALOG_ACTION,
    DialogActionSpec::new(
        "application-dialog-delete-stored-value",
        "Delete Stored Value",
        components::DialogActionStyle::Destructive,
        ApplicationDialogAction::Delete,
    ),
];
const FILESYSTEM_CONFLICT_DIALOG_ACTIONS: &[DialogActionSpec] = &[
    DialogActionSpec::new(
        "application-dialog-keep-local",
        "Keep Local",
        components::DialogActionStyle::Secondary,
        ApplicationDialogAction::KeepLocal,
    ),
    DialogActionSpec::new(
        "application-dialog-use-disk",
        "Use Disk",
        components::DialogActionStyle::Destructive,
        ApplicationDialogAction::UseDisk,
    ),
];
const ENVIRONMENT_IMPORT_DIALOG_ACTIONS: &[DialogActionSpec] = &[
    CANCEL_DIALOG_ACTION,
    DialogActionSpec::new(
        "application-dialog-import-environment",
        "Import Anyway",
        components::DialogActionStyle::Primary,
        ApplicationDialogAction::ImportEnvironment,
    ),
];
const PARTIAL_IMPORT_DIALOG_ACTIONS: &[DialogActionSpec] = &[
    CANCEL_DIALOG_ACTION,
    DialogActionSpec::new(
        "application-dialog-import-supported",
        "Import Supported Data",
        components::DialogActionStyle::Primary,
        ApplicationDialogAction::ImportSupportedData,
    ),
];

pub(crate) fn suggested_collection_filename(name: &str) -> String {
    let stem = name
        .trim()
        .chars()
        .map(|character| {
            if matches!(character, '/' | '\\' | ':' | '\0') {
                '-'
            } else {
                character
            }
        })
        .collect::<String>();
    let stem = stem.trim_matches([' ', '.', '-']);
    format!("{}.yml", if stem.is_empty() { "Imported" } else { stem })
}

pub(crate) fn format_import_diagnostics(diagnostics: &[ImportDiagnostic]) -> String {
    if diagnostics.is_empty() {
        return "No compatibility issues found.".to_owned();
    }

    let lossy_count = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == ImportDiagnosticSeverity::Lossy)
        .count();
    let warning_count = diagnostics.len() - lossy_count;
    let mut groups = BTreeMap::new();
    for diagnostic in diagnostics {
        *groups
            .entry((
                diagnostic.severity,
                diagnostic.resource_type.as_str(),
                diagnostic.field.as_deref(),
                diagnostic.code,
                diagnostic.message.as_str(),
            ))
            .or_insert(0_usize) += 1;
    }

    let mut lines = vec![format!(
        "Found {} compatibility issue(s): {lossy_count} lossy, {warning_count} warning(s).",
        diagnostics.len()
    )];
    lines.push(String::new());
    for ((severity, resource_type, field, _, message), count) in
        groups.iter().take(IMPORT_DIAGNOSTIC_GROUP_LIMIT)
    {
        let resource = field
            .map(|field| format!("{resource_type}.{field}"))
            .unwrap_or_else(|| (*resource_type).to_owned());
        lines.push(format!(
            "• {count} {} — {resource}: {message}",
            severity.as_str()
        ));
    }
    if groups.len() > IMPORT_DIAGNOSTIC_GROUP_LIMIT {
        let hidden_group_count = groups.len() - IMPORT_DIAGNOSTIC_GROUP_LIMIT;
        let hidden_issue_count = groups
            .values()
            .skip(IMPORT_DIAGNOSTIC_GROUP_LIMIT)
            .sum::<usize>();
        lines.push(format!(
            "• {hidden_issue_count} more issue(s) across {hidden_group_count} additional type(s)"
        ));
    }
    if lossy_count > 0 {
        lines.push(String::new());
        lines.push(
            "Import Supported Data will omit or change the lossy fields listed above.".to_owned(),
        );
    }
    lines.join("\n")
}
