#[cfg(target_os = "windows")]
use crate::components::IconButtonHint as _;
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    ops::ControlFlow,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gpui_kit::base::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::base::{
    AutoScroll, Button, Input, POPUP_PRIORITY, Popover, Positioner, Scrollbar, ScrollbarMode, Tab,
    Tabs, ToastStack,
};
use gpui_kit::{
    Action, Anchor, App, AppContext as _, Axis, Bounds, Context, CursorStyle, DragMoveEvent,
    ElementId, FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyBinding,
    MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, PathPromptOptions, Pixels,
    Point, Render, ScrollHandle, ScrollStrategy, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Task, TitlebarOptions, UniformListScrollHandle, Window, WindowBounds,
    WindowControlArea, WindowOptions, deferred, div, img, point, prelude::FluentBuilder as _, px,
    relative, size, transparent_black, uniform_list,
};
#[cfg(target_os = "macos")]
use gpui_kit::{Menu, MenuItem, OsAction, SystemMenuType};
use probe_core::{
    AuthenticationKind, Body, Environment, EnvironmentVariable, FileReference, FormField, Header,
    ItemKind, MultipartPart, MultipartPartKind, MultipartValue, QueryParameter, RawBodyKind,
    Request, RequestBody, RequestKey, SecretVariable, Variable, VariableValue, VariableValueSet,
    WorkspaceItemRef, add_path_parameter, ensure_path_parameters_from_url,
    remove_path_parameter_at, rename_path_parameter_at, resolve_environment,
};
use probe_http::{ExecutionOptions, HttpError, HttpResponse};
use probe_opencollection::{
    CompletedEnvironmentDelete, LoadedWorkspace, StructureOperation, StructureResult,
    create_bundled_workspace, load_workspace,
};
mod active_certificate;
mod certificates;
mod chrome;
use certificates::{CertificateEditor, EnvironmentTab};
mod curl_import;
mod detached_requests;
mod dialogs;
mod documentation;
mod environments;
mod imports;
mod interactions;
mod postman_environment_import;
mod presentation;
mod render;
mod response;
mod secrets;
mod session_state;
mod structure;
mod tabs;
mod transient;
mod tree;
mod user_config;
mod websocket;
mod workspace;
mod workspace_writes;

use detached_requests::DetachedRequests;
#[cfg(test)]
pub(crate) use dialogs::IMPORT_DIAGNOSTIC_GROUP_LIMIT;
use dialogs::{
    ApplicationDialog, ApplicationDialogAction, CANCEL_DIALOG_ACTION, DesktopMenu,
    DesktopMenuDefinition, DesktopMenuItem, DesktopSubmenu, DialogActionSpec,
    EnvironmentManagerDialog, PendingClose, SecretUiStatus, StoredSecretRename,
    format_import_diagnostics, suggested_collection_filename,
};
use documentation::OverviewTarget;
use imports::{ImportConversion, ImportSource};
use presentation::{
    InspectListRow, PrettyRevealState, ShellSelectors, inspect_list_rows, inspect_row_index,
    inspect_row_label, placeholder_message, request_method_options, response_status_color,
};
use tabs::TabDrag;
use transient::TransientSurfaces;
use tree::{
    TreeDrag, TreeRow, TreeRowContent, TreeRowElement, TreeRowSpec, flatten_visible_tree_rows,
    tree_level_indent, tree_row,
};

use crate::{
    components,
    execution::{
        ExecutionInput, ExecutionService, ExecutionState, ResponseState, SavedResponseBody,
        body_file_path_for_storage, download_directory, format_duration, format_size,
        format_transfer_progress, read_response_page, response_cache, save_response_body,
        suggested_request_filename, suggested_response_filename,
    },
    filesystem::{
        WATCH_DEBOUNCE, WorkspaceWatcher, events_reload_workspace, rename_hints,
        workspace_base_directory,
    },
    persistence::PersistenceState,
    request_editor::{
        BodyEditorKind, EditorSection, RequestEditorState, apply_url_bar_value, auth_label,
        auth_value, body_kind, raw_body_mut, set_auth_property, set_authentication, url_bar_value,
    },
    response_inspector::{
        InspectSelection, inspect_json_file, inspect_response_body, inspect_xml_file,
        inspection_detail_text,
    },
    response_viewer::{
        PageDirection, PreparedDocument, RESPONSE_PAGE_BYTES, RawBodyView, ResponseBodySyntax,
        ResponseImagePreview, ResponseViewerState, ResponseViewerTab, encode_base64, encode_hex,
        prepare_document, pretty_body,
    },
    session::{SessionState, SessionStore},
    shell::{PaneLayout, ResizePane, ShellState},
    structure_editor::{
        DropIndicator, DropReject, ROOT_PARENT, SaveDestinationRow, StructureDialog,
        StructureDialogMode, TreeDropIntent, descendant_requests, drop_intent, drop_zone,
        folder_ancestor_selectors, hovered_row_index, item_position, save_destination_rows,
        structure_operation_for_drop, validate_tree_drop, would_duplicate_path,
    },
    synchronization::{
        LocalRequestState, ReconcileResult, ReconciledWorkspace, SynchronizationConflict, reconcile,
    },
    theme::{Theme, appearance_override},
    toast::{ToastCenter, ToastId, ToastIntent, toast_stack_motion},
    tree_search::{TreeSearchMatches, matching_tree_items},
    user_config::{LoadedUserConfig, ThemeMode, UserConfig},
};

const APPLICATION_ID: &str = "dev.probe.desktop";
const APPLICATION_NAME: &str = "Probe";
const WORKSPACE_SWITCHER_MENU_WIDTH: f32 = 300.0;
const RESPONSE_ELAPSED_REFRESH_INTERVAL: Duration = Duration::from_millis(50);
const REQUEST_TAB_TOOLTIP_DELAY: Duration = Duration::from_millis(200);
const DEFAULT_INSPECT_LIST_WIDTH: f32 = 220.0;
const MIN_INSPECT_LIST_WIDTH: f32 = 160.0;
const MAX_INSPECT_LIST_WIDTH: f32 = 360.0;

#[cfg(test)]
use crate::filesystem::{WATCH_POLL, drain_watch_events};

gpui_kit::actions!(
    probe,
    [
        OpenWorkspace,
        NewCollection,
        ImportPostmanExport,
        ImportYaakExport,
        ImportCurl,
        SaveEditor,
        SendRequest,
        SendWebSocketMessage,
        CloseActiveTab,
        AboutProbe,
        OpenSettings,
        CloseWindow,
        MinimizeWindow,
        ZoomWindow,
        ToggleSidebar,
        UseVerticalEditorLayout,
        UseHorizontalEditorLayout,
        OpenFileMenu,
        OpenEditMenu,
        OpenViewMenu,
        OpenHelpMenu,
        HideApplication,
        HideOtherApplications,
        ShowAllApplications,
        QuitApplication,
        FocusNextControl,
        FocusPreviousControl,
        TabOrIndent,
        ShiftTabOrOutdent,
        NewRequest,
        NewGraphqlRequest,
        NewFolder,
        DuplicateRequest,
        DuplicateEnvironment,
        RenameTreeItem,
        DeleteTreeItem,
        MoveTreeItemUp,
        MoveTreeItemDown,
        SelectPreviousTreeItem,
        SelectNextTreeItem,
        CollapseTreeItem,
        ExpandTreeItem,
        ActivateTreeItem,
        ActivateSaveDestination,
        SubmitSaveFolderDialog,
        CancelSaveFolderDialog,
        OpenImportSubmenu,
        CloseImportSubmenu,
        SubmitStructureDialog,
        SubmitCreateEnvironmentDialog,
        SubmitVariantDialog,
        SubmitEnvironmentManagerDialog,
        SubmitSecretValueDialog,
        SubmitCertificateDialog,
        CancelCertificateDialog,
        SubmitApplicationDialog,
        SubmitApplicationDialogDestructive,
        CancelStructureDialog,
        CancelCreateEnvironmentDialog,
        CancelVariantDialog,
        CancelEnvironmentManagerDialog,
        DeleteSelectedEnvironment,
        CancelApplicationDialog
    ]
);

const TREE_LIST_PADDING_Y: f32 = 2.0;

fn request_key_remaps(
    old: &LoadedWorkspace,
    new: &LoadedWorkspace,
    selector_remaps: &BTreeMap<String, String>,
) -> BTreeMap<RequestKey, RequestKey> {
    old.requests()
        .iter()
        .filter_map(|located| {
            let selector = selector_remaps.get(located.selector())?;
            new.request_key(selector)
                .map(|new_key| (located.key(), new_key))
        })
        .collect()
}

/// The item that takes the place of `removed_index` after that entry is removed.
fn neighbor_after_removal<T>(items: &[T], removed_index: usize) -> Option<&T> {
    items
        .get(removed_index)
        .or_else(|| items.get(removed_index.saturating_sub(1)))
}

#[derive(Clone, Copy)]
struct TabTooltip {
    target: TabTooltipTarget,
    position: Point<Pixels>,
    open: bool,
}

type TabTooltipTarget = crate::shell::OpenTab;

struct PositionedContextMenu<T> {
    target: T,
    position: Point<Pixels>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EnvironmentDialogErrorResolution {
    ManagerDraftValid,
    CreateNameValid,
    ManagerClean,
    SavesIdle,
    Manual,
}

struct EnvironmentDialogError {
    toast_id: ToastId,
    resolution: EnvironmentDialogErrorResolution,
}

impl EnvironmentDialogError {
    fn new(toast_id: ToastId, resolution: EnvironmentDialogErrorResolution) -> Self {
        Self {
            toast_id,
            resolution,
        }
    }
}

pub(crate) struct ProbeApp {
    focus_handle: FocusHandle,
    tree_focus_handle: FocusHandle,
    structure_dialog_focus: FocusHandle,
    save_folder_dialog_focus: FocusHandle,
    create_environment_dialog_focus: FocusHandle,
    variant_dialog_focus: FocusHandle,
    environment_manager_dialog_focus: FocusHandle,
    application_dialog_focus: FocusHandle,
    toast_focus_handle: FocusHandle,
    loaded_workspace: Option<LoadedWorkspace>,
    detached_requests: DetachedRequests,
    workspace_path: Option<PathBuf>,
    shell: ShellState,
    loading: bool,
    session_store: Option<SessionStore>,
    user_config: UserConfig,
    saving_user_config: bool,
    session: SessionState,
    session_save_task: Option<Task<()>>,
    request_save_task: Option<Task<()>>,
    documentation_save_task: Option<Task<()>>,
    overview_drafts: BTreeMap<OverviewTarget, documentation::OverviewDraft>,
    overview_editors:
        std::cell::RefCell<BTreeMap<OverviewTarget, [components::RetainedEditorState; 2]>>,
    pending_documentation_saves: std::collections::VecDeque<OverviewTarget>,
    environment_save_task: Option<Task<()>>,
    environment_save_workspace_path: Option<PathBuf>,
    environment_manager_close_after_save: bool,
    pending_environment_saves: BTreeSet<(String, String)>,
    // Failed keys stay pending for reload/close protection, but require a new
    // edit before they can be attempted again automatically.
    failed_environment_saves: BTreeSet<(String, String)>,
    structure_task: Option<Task<()>>,
    curl_parse_task: Option<Task<()>>,
    filesystem_watcher: Option<notify::RecommendedWatcher>,
    filesystem_watch_task: Option<Task<()>>,
    persistence: PersistenceState,
    pending_close: Option<PendingClose>,
    transient: TransientSurfaces,
    visible_tree_rows: Vec<TreeRow>,
    tree_search: String,
    tree_search_matches: Option<TreeSearchMatches>,
    selected_tree_item: Option<WorkspaceItemRef>,
    tree_drag_source: Option<WorkspaceItemRef>,
    tree_drop_target: Option<TreeDropIntent>,
    tree_list_bounds: Option<Bounds<Pixels>>,
    tree_row_height: f32,
    tree_auto_scroll: AutoScroll,
    // Keep has_active_modal() in sync when adding modal dialog state.
    structure_dialog: Option<StructureDialog>,
    create_environment_dialog: Option<String>,
    variant_dialog: Option<dialogs::VariantDialog>,
    active_certificate: active_certificate::ActiveCertificate,
    environment_manager_dialog: Option<EnvironmentManagerDialog>,
    secret_value_dialog: Option<secrets::SecretValueDialog>,
    secret_write_in_progress: bool,
    credential_store: Arc<dyn crate::credentials::CredentialStore>,
    environment_dialog_error: Option<EnvironmentDialogError>,
    application_dialog: Option<ApplicationDialog>,
    pending_application_dialogs: VecDeque<ApplicationDialog>,
    toasts: ToastCenter,
    request_editor: RequestEditorState,
    execution: ExecutionState,
    websocket: crate::websocket::WebSocketState,
    execution_service: Option<ExecutionService>,
    response_cache: probe_http::ResponseCache,
    response_viewer: ResponseViewerState,
    destination_scroll: ScrollHandle,
    revealed_destination: Option<String>,
    tree_scroll: UniformListScrollHandle,
    environment_variables_scroll: UniformListScrollHandle,
    request_list_scroll: components::ListScroll,
    environment_list_scroll: components::ListScroll,
    send_and_save_generation: u64,
    send_and_save_targets: BTreeMap<u64, RequestKey>,
    inspector_list_width: f32,
    inspector_resize_start: Option<(f32, f32)>,
    pending_inspector_reveal: Cell<Option<InspectSelection>>,
    pretty_reveal: Cell<Option<PrettyRevealState>>,
    tab_bar_scroll: ScrollHandle,
    tab_auto_scroll: AutoScroll,
    tab_drag_source: Option<crate::shell::OpenTab>,
    tab_drop_target: Option<(crate::shell::OpenTab, bool)>,
    pending_tab_reveal: bool,
    frame_variable_context: Option<components::VariableContext>,
    #[cfg(test)]
    environment_import_credentials_gate: Option<tokio::sync::oneshot::Receiver<()>>,
    #[cfg(test)]
    filesystem_reload_gate: Option<(
        tokio::sync::oneshot::Sender<()>,
        tokio::sync::oneshot::Receiver<()>,
    )>,
    #[cfg(test)]
    variable_context_frames: Cell<usize>,
    #[cfg(test)]
    environment_resolution_count: Cell<usize>,
    #[cfg(test)]
    rendered_sidebar_rows: usize,
    #[cfg(test)]
    rendered_response_rows: usize,
    #[cfg(test)]
    rendered_environment_variable_rows: usize,
    _response_elapsed_refresh: Task<()>,
    _quit_subscription: gpui_kit::Subscription,
}

impl ProbeApp {
    /// Whether a modal currently blocks workspace actions.
    fn has_active_modal(&self) -> bool {
        self.application_dialog.is_some()
            || self.structure_dialog.is_some()
            || self.create_environment_dialog.is_some()
            || self.variant_dialog.is_some()
            || self.environment_manager_dialog.is_some()
            || self.secret_value_dialog.is_some()
    }

    #[cfg(test)]
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_user_config(UserConfig::default(), window, cx)
    }

    fn with_user_config(
        user_config: UserConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.user_config.theme == ThemeMode::System {
                Theme::sync_theme(this.theme(window), cx);
                window.refresh();
            }
        })
        .detach();
        Theme::sync_theme(
            Theme::for_preference(user_config.theme, window.appearance()),
            cx,
        );
        let quit_subscription = cx.on_app_quit(|view, cx| {
            view.websocket.clear();
            view.capture_session();
            let store = view.session_store.clone();
            let state = view.session.clone();
            let executor = cx.background_executor().clone();
            async move {
                if let Some(store) = store {
                    let _ = executor.spawn(async move { store.save(&state) }).await;
                }
            }
        });
        let close_view = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            close_view
                .update(cx, |view, cx| view.request_close_window(window, cx))
                .unwrap_or(true)
        });
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let tree_focus_handle = cx.focus_handle();
        let structure_dialog_focus = cx.focus_handle();
        let save_folder_dialog_focus = cx.focus_handle();
        let create_environment_dialog_focus = cx.focus_handle();
        let variant_dialog_focus = cx.focus_handle();
        let environment_manager_dialog_focus = cx.focus_handle();
        let application_dialog_focus = cx.focus_handle();
        let toast_focus_handle = cx.focus_handle();
        let response_cache = response_cache();
        let initializing_response_cache = response_cache.clone();
        cx.background_spawn(async move {
            let _ = initializing_response_cache.initialize();
        })
        .detach();

        Self {
            focus_handle,
            tree_focus_handle,
            structure_dialog_focus,
            save_folder_dialog_focus,
            create_environment_dialog_focus,
            variant_dialog_focus,
            environment_manager_dialog_focus,
            application_dialog_focus,
            toast_focus_handle,
            loaded_workspace: None,
            detached_requests: DetachedRequests::default(),
            workspace_path: None,
            shell: ShellState::default(),
            loading: false,
            session_store: SessionStore::for_application(),
            user_config,
            saving_user_config: false,
            session: SessionState::default(),
            session_save_task: None,
            request_save_task: None,
            documentation_save_task: None,
            overview_drafts: BTreeMap::new(),
            overview_editors: Default::default(),
            pending_documentation_saves: std::collections::VecDeque::new(),
            environment_save_task: None,
            environment_save_workspace_path: None,
            environment_manager_close_after_save: false,
            pending_environment_saves: BTreeSet::new(),
            failed_environment_saves: BTreeSet::new(),
            structure_task: None,
            curl_parse_task: None,
            filesystem_watcher: None,
            filesystem_watch_task: None,
            persistence: PersistenceState::default(),
            pending_close: None,
            transient: TransientSurfaces::new(cx),
            visible_tree_rows: Vec::new(),
            tree_search: String::new(),
            tree_search_matches: None,
            selected_tree_item: None,
            tree_drag_source: None,
            tree_drop_target: None,
            tree_list_bounds: None,
            tree_row_height: 28.0,
            tree_auto_scroll: AutoScroll::default(),
            structure_dialog: None,
            create_environment_dialog: None,
            variant_dialog: None,
            active_certificate: Default::default(),
            environment_manager_dialog: None,
            secret_value_dialog: None,
            secret_write_in_progress: false,
            credential_store: secrets::default_credential_store(),
            environment_dialog_error: None,
            application_dialog: None,
            pending_application_dialogs: VecDeque::new(),
            toasts: ToastCenter::default(),
            request_editor: RequestEditorState::default(),
            execution: ExecutionState::default(),
            websocket: crate::websocket::WebSocketState::default(),
            execution_service: None,
            response_cache,
            response_viewer: ResponseViewerState::default(),
            destination_scroll: ScrollHandle::new(),
            revealed_destination: None,
            tree_scroll: UniformListScrollHandle::new(),
            environment_variables_scroll: UniformListScrollHandle::new(),
            request_list_scroll: cx.new(|_| components::ListScrollState::default()),
            environment_list_scroll: cx.new(|_| components::ListScrollState::default()),
            send_and_save_generation: 0,
            send_and_save_targets: BTreeMap::new(),
            inspector_list_width: DEFAULT_INSPECT_LIST_WIDTH,
            inspector_resize_start: None,
            pending_inspector_reveal: Cell::new(None),
            pretty_reveal: Cell::new(None),
            tab_bar_scroll: ScrollHandle::new(),
            tab_auto_scroll: AutoScroll::default(),
            tab_drag_source: None,
            tab_drop_target: None,
            pending_tab_reveal: false,
            frame_variable_context: None,
            #[cfg(test)]
            environment_import_credentials_gate: None,
            #[cfg(test)]
            filesystem_reload_gate: None,
            #[cfg(test)]
            variable_context_frames: Cell::new(0),
            #[cfg(test)]
            environment_resolution_count: Cell::new(0),
            #[cfg(test)]
            rendered_sidebar_rows: 0,
            #[cfg(test)]
            rendered_response_rows: 0,
            #[cfg(test)]
            rendered_environment_variable_rows: 0,
            _response_elapsed_refresh: Self::spawn_response_elapsed_refresh(cx),
            _quit_subscription: quit_subscription,
        }
    }

    fn spawn_response_elapsed_refresh(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            // Twenty HTTP refresh ticks give WebSocket elapsed time a one-second cadence.
            for tick in (1..=20).cycle() {
                cx.background_executor()
                    .timer(RESPONSE_ELAPSED_REFRESH_INTERVAL)
                    .await;
                if this
                    .update(cx, |view, cx| {
                        if view
                            .shell
                            .active_tab()
                            .and_then(|key| view.execution.response(key))
                            .is_some_and(ResponseState::is_running)
                            || tick == 20
                                && view
                                    .shell
                                    .active_tab()
                                    .and_then(|key| view.websocket.sessions.get(&key))
                                    .is_some_and(|s| {
                                        s.state == crate::websocket::ConnectionState::Connected
                                    })
                        {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
    }

    fn show_toast(
        &mut self,
        intent: ToastIntent,
        message: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> ToastId {
        let now = cx.background_executor().now();
        let id = self.toasts.push(intent, message, now);
        self.schedule_toast_lifecycle(cx);
        cx.notify();
        id
    }

    fn dismiss_toast(&mut self, id: ToastId, cx: &mut Context<Self>) {
        if self
            .environment_dialog_error
            .as_ref()
            .is_some_and(|error| error.toast_id == id)
        {
            self.environment_dialog_error = None;
        }
        if self.toasts.dismiss(id, cx.background_executor().now()) {
            self.schedule_toast_lifecycle(cx);
            cx.notify();
        }
    }

    fn clear_environment_dialog_error(&mut self, cx: &mut Context<Self>) {
        if let Some(error) = self.environment_dialog_error.take() {
            self.dismiss_toast(error.toast_id, cx);
        }
    }

    fn clear_toasts(&mut self) {
        self.toasts.clear();
    }

    fn schedule_toast_lifecycle(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if self.toasts.sync_pause(now) {
            cx.notify();
        }
        let Some((delay, generation)) = self.toasts.schedule_wake(now) else {
            return;
        };
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(delay).await;
            let _ = view.update(cx, |view, cx| {
                let now = cx.background_executor().now();
                let Some(changed) = view.toasts.wake(generation, now) else {
                    return;
                };
                if changed {
                    cx.notify();
                }
                view.schedule_toast_lifecycle(cx);
            });
        })
        .detach();
    }

    fn workspace_name(&self) -> String {
        if let Some(name) = self
            .loaded_workspace
            .as_ref()
            .and_then(|loaded| loaded.workspace().metadata().name.as_deref())
        {
            return name.to_owned();
        }
        self.workspace_path
            .as_deref()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
            .unwrap_or("No collection open")
            .to_owned()
    }
}

#[cfg(target_os = "windows")]
fn render_windows_controls(theme: Theme) -> gpui_kit::Div {
    let control = move |id: &'static str,
                        label: &'static str,
                        hint: &'static str,
                        area,
                        destructive: bool,
                        action: fn(&mut Window)| {
        Button::new(id)
            .hint(theme, hint)
            .accessibility_label(hint)
            .focusable(false)
            .tab_stop(false)
            .w(px(44.0))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .window_control_area(area)
            .hover(move |control| {
                if destructive {
                    control
                        .bg(theme.colors.status.error)
                        .text_color(theme.colors.text.inverse)
                } else {
                    control.bg(theme.colors.surfaces.sidebar)
                }
            })
            .on_click(move |_, window, _| action(window))
            .child(label)
    };

    div()
        .h_full()
        .flex()
        .child(control(
            "window-minimize",
            "—",
            "Minimize window",
            WindowControlArea::Min,
            false,
            |window| window.minimize_window(),
        ))
        .child(control(
            "window-maximize",
            "□",
            "Maximize or restore window",
            WindowControlArea::Max,
            false,
            |window| window.zoom_window(),
        ))
        .child(control(
            "window-close",
            "×",
            "Close window",
            WindowControlArea::Close,
            true,
            Window::remove_window,
        ))
}

#[cfg(not(target_os = "windows"))]
fn render_windows_controls(_: Theme) -> gpui_kit::Div {
    div()
}

pub fn run() {
    #[cfg(feature = "startup-benchmark")]
    let benchmark = crate::startup_benchmark::StartupBenchmark::from_environment();
    // The theme has to be known before the window exists. This file is small,
    // so read it once here instead of after the first frame on a background task.
    let startup = LoadedUserConfig::load();
    let app = gpui_kit::application();
    let reopen_startup = startup.clone();
    app.on_reopen(move |cx| {
        if cx.windows().is_empty() {
            let startup = cx
                .try_global::<LoadedUserConfig>()
                .cloned()
                .unwrap_or_else(|| reopen_startup.clone());
            open_probe_window(startup, cx);
        } else if let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
    });
    app.run(move |cx: &mut App| {
        #[cfg(feature = "startup-benchmark")]
        if let Some(benchmark) = benchmark {
            cx.set_global(benchmark);
        }
        cx.set_app_identity(APPLICATION_ID, APPLICATION_NAME);
        cx.set_global(startup.clone());
        Theme::init(cx);
        bind_platform_hotkeys(cx);
        install_system_menu(cx);

        open_probe_window(startup, cx);
        cx.activate(true);
    });
}

fn open_probe_window(startup: LoadedUserConfig, cx: &mut App) {
    let LoadedUserConfig { config, error } = startup;
    // Set native chrome before the window exists. On macOS this controls the
    // titlebar; other platforms ignore it. Content tokens are applied below.
    cx.set_window_appearance(appearance_override(config.theme));
    match config.theme {
        ThemeMode::Light => Theme::sync_theme(Theme::light(), cx),
        ThemeMode::Dark => Theme::sync_theme(Theme::dark(), cx),
        ThemeMode::System => {}
    }
    let bounds = Bounds::centered(None, size(px(1180.0), px(780.0)), cx);
    let open = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: None,
                appears_transparent: cfg!(any(target_os = "macos", target_os = "windows")),
                traffic_light_position: if cfg!(target_os = "macos") {
                    Some(point(px(9.0), px(11.0)))
                } else {
                    None
                },
            }),
            app_owns_titlebar_drag: cfg!(target_os = "macos"),
            window_min_size: Some(size(px(760.0), px(560.0))),
            app_id: Some(APPLICATION_ID.to_owned()),
            ..Default::default()
        },
        move |window, cx| {
            let view = cx.new(|cx| ProbeApp::with_user_config(config, window, cx));
            view.update(cx, |view, cx| {
                if let Some(message) = error {
                    view.show_toast(ToastIntent::Error, message, cx);
                }
                view.restore_session(window, cx);
            });
            view
        },
    );
    cx.spawn(async move |_cx| {
        open.await
            .expect("failed to open Probe's application window");
    })
    .detach();
}

#[cfg(target_os = "macos")]
fn install_system_menu(cx: &mut App) {
    cx.on_action(|_: &HideApplication, cx| cx.hide());
    cx.on_action(|_: &HideOtherApplications, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAllApplications, cx| cx.unhide_other_apps());

    cx.set_menus(system_menus(PaneLayout::Vertical));
}

#[cfg(target_os = "macos")]
fn system_menus(pane_layout: PaneLayout) -> [Menu; 5] {
    [
        Menu::new(APPLICATION_NAME).items([
            MenuItem::action("About Probe", AboutProbe),
            MenuItem::separator(),
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Probe", HideApplication),
            MenuItem::action("Hide Others", HideOtherApplications),
            MenuItem::action("Show All", ShowAllApplications),
            MenuItem::separator(),
            MenuItem::action("Quit Probe", QuitApplication),
        ]),
        Menu::new("File").items([
            MenuItem::action("New Collection…", NewCollection),
            MenuItem::action("Open Collection…", OpenWorkspace),
            MenuItem::submenu(Menu::new("Import From…").items([
                MenuItem::action("Postman Collection…", ImportPostmanExport),
                MenuItem::action("Yaak Export…", ImportYaakExport),
                MenuItem::action("cURL…", ImportCurl),
            ])),
            MenuItem::separator(),
            MenuItem::action("Save", SaveEditor),
            MenuItem::separator(),
            MenuItem::action("Close Tab", CloseActiveTab),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::separator(),
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
        ]),
        Menu::new("View").items([
            MenuItem::action("Show/Hide Sidebar", ToggleSidebar),
            MenuItem::submenu(
                Menu::new("Editor Layout").items([
                    MenuItem::action("Vertical", UseVerticalEditorLayout)
                        .checked(pane_layout == PaneLayout::Vertical),
                    MenuItem::action("Horizontal", UseHorizontalEditorLayout)
                        .checked(pane_layout == PaneLayout::Horizontal),
                ]),
            ),
            MenuItem::separator(),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", MinimizeWindow),
            MenuItem::action("Zoom", ZoomWindow),
            MenuItem::separator(),
        ]),
    ]
}

#[cfg(not(target_os = "macos"))]
fn install_system_menu(_: &mut App) {}

fn bind_platform_hotkeys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-,"
            } else {
                "ctrl-,"
            },
            OpenSettings,
            None,
        ),
        KeyBinding::new("tab", TabOrIndent, None),
        KeyBinding::new("shift-tab", ShiftTabOrOutdent, None),
        KeyBinding::new("up", SelectPreviousTreeItem, Some("RequestTree")),
        KeyBinding::new("down", SelectNextTreeItem, Some("RequestTree")),
        KeyBinding::new("left", CollapseTreeItem, Some("RequestTree")),
        KeyBinding::new("right", ExpandTreeItem, Some("RequestTree")),
        KeyBinding::new("enter", ActivateTreeItem, Some("RequestTree")),
        KeyBinding::new("space", ActivateTreeItem, Some("RequestTree")),
        KeyBinding::new("right", OpenImportSubmenu, Some("ImportSubmenuTrigger")),
        KeyBinding::new("left", CloseImportSubmenu, Some("ImportSubmenu")),
        KeyBinding::new("escape", CloseImportSubmenu, Some("ImportSubmenu")),
        KeyBinding::new("n", NewRequest, Some("RequestTree")),
        KeyBinding::new("shift-n", NewFolder, Some("RequestTree")),
        KeyBinding::new("alt-up", MoveTreeItemUp, Some("RequestTree")),
        KeyBinding::new("alt-down", MoveTreeItemDown, Some("RequestTree")),
        KeyBinding::new("enter", SubmitStructureDialog, Some("StructureDialog")),
        KeyBinding::new("escape", CancelStructureDialog, Some("CurlImportDialog")),
        KeyBinding::new("enter", ActivateSaveDestination, Some("SaveDestination")),
        KeyBinding::new("enter", SubmitSaveFolderDialog, Some("SaveFolderDialog")),
        KeyBinding::new("escape", CancelSaveFolderDialog, Some("SaveFolderDialog")),
        KeyBinding::new(
            "enter",
            SubmitCreateEnvironmentDialog,
            Some("CreateEnvironmentDialog"),
        ),
        KeyBinding::new("enter", SubmitVariantDialog, Some("VariantDialog")),
        KeyBinding::new("escape", CancelVariantDialog, Some("VariantDialog")),
        KeyBinding::new("enter", SubmitApplicationDialog, Some("ApplicationDialog")),
        KeyBinding::new("escape", CancelApplicationDialog, Some("SettingsDialog")),
        KeyBinding::new("enter", SubmitSecretValueDialog, Some("SecretValueDialog")),
        KeyBinding::new("escape", CancelCertificateDialog, Some("CertificateDialog")),
        KeyBinding::new(
            "escape",
            CancelStructureDialog,
            Some("StructureDialog || TreeStructureDialog"),
        ),
        KeyBinding::new(
            "escape",
            CancelCreateEnvironmentDialog,
            Some("CreateEnvironmentDialog"),
        ),
        KeyBinding::new(
            "escape",
            CancelEnvironmentManagerDialog,
            Some("EnvironmentManagerDialog"),
        ),
        KeyBinding::new(
            "escape",
            CancelEnvironmentManagerDialog,
            Some("SecretValueDialog"),
        ),
        KeyBinding::new("escape", CancelApplicationDialog, Some("ApplicationDialog")),
        KeyBinding::new("ctrl-tab", FocusNextControl, None),
        KeyBinding::new("ctrl-shift-tab", FocusPreviousControl, None),
    ]);

    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-o", OpenWorkspace, None),
        KeyBinding::new("cmd-n", NewCollection, None),
        KeyBinding::new("cmd-s", SaveEditor, None),
        KeyBinding::new("cmd-enter", SendRequest, Some("!WebSocketComposer")),
        KeyBinding::new(
            "cmd-enter",
            SendRequest,
            Some("Input && !WebSocketComposer"),
        ),
        KeyBinding::new(
            "cmd-enter",
            SendWebSocketMessage,
            Some("(WebSocketComposer > Input) || WebSocketComposer"),
        ),
        KeyBinding::new(
            "cmd-d",
            DuplicateEnvironment,
            Some("EnvironmentManagerDialog"),
        ),
        KeyBinding::new(
            "cmd-s",
            SubmitEnvironmentManagerDialog,
            Some("EnvironmentManagerDialog"),
        ),
        KeyBinding::new("cmd-w", CloseActiveTab, None),
        KeyBinding::new("cmd-q", QuitApplication, None),
        KeyBinding::new("cmd-shift-w", CloseWindow, None),
        KeyBinding::new("cmd-m", MinimizeWindow, None),
        KeyBinding::new("cmd-h", HideApplication, None),
        KeyBinding::new("cmd-alt-h", HideOtherApplications, None),
        KeyBinding::new("cmd-z", Undo, None),
        KeyBinding::new("cmd-shift-z", Redo, None),
        KeyBinding::new("cmd-x", Cut, None),
        KeyBinding::new("cmd-c", Copy, None),
        KeyBinding::new("cmd-v", Paste, None),
        KeyBinding::new("cmd-a", SelectAll, None),
        KeyBinding::new("cmd-d", DuplicateRequest, Some("RequestTree")),
        KeyBinding::new("cmd-e", RenameTreeItem, Some("RequestTree")),
        KeyBinding::new("backspace", DeleteTreeItem, Some("RequestTree")),
        KeyBinding::new(
            "backspace",
            DeleteSelectedEnvironment,
            Some("EnvironmentManagerDialog"),
        ),
        KeyBinding::new(
            "cmd-backspace",
            SubmitApplicationDialogDestructive,
            Some("ApplicationDialog"),
        ),
    ]);

    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("f10", OpenFileMenu, None),
        KeyBinding::new("alt-f", OpenFileMenu, None),
        KeyBinding::new("alt-e", OpenEditMenu, None),
        KeyBinding::new("alt-v", OpenViewMenu, None),
        KeyBinding::new("alt-h", OpenHelpMenu, None),
        KeyBinding::new("ctrl-z", Undo, None),
        KeyBinding::new("ctrl-shift-z", Redo, None),
        KeyBinding::new("ctrl-x", Cut, None),
        KeyBinding::new("ctrl-c", Copy, None),
        KeyBinding::new("ctrl-v", Paste, None),
        KeyBinding::new("ctrl-a", SelectAll, None),
        KeyBinding::new("ctrl-shift-w", CloseWindow, None),
        KeyBinding::new("ctrl-d", DuplicateRequest, Some("RequestTree")),
        KeyBinding::new("f2", RenameTreeItem, Some("RequestTree")),
        KeyBinding::new("delete", DeleteTreeItem, Some("RequestTree")),
        KeyBinding::new(
            "delete",
            DeleteSelectedEnvironment,
            Some("EnvironmentManagerDialog"),
        ),
        KeyBinding::new(
            "ctrl-delete",
            SubmitApplicationDialogDestructive,
            Some("ApplicationDialog"),
        ),
    ]);

    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-o", OpenWorkspace, None),
        KeyBinding::new("ctrl-n", NewCollection, None),
        KeyBinding::new("ctrl-s", SaveEditor, None),
        KeyBinding::new("ctrl-enter", SendRequest, Some("!WebSocketComposer")),
        KeyBinding::new(
            "ctrl-enter",
            SendRequest,
            Some("Input && !WebSocketComposer"),
        ),
        KeyBinding::new(
            "ctrl-enter",
            SendWebSocketMessage,
            Some("(WebSocketComposer > Input) || WebSocketComposer"),
        ),
        KeyBinding::new(
            "ctrl-d",
            DuplicateEnvironment,
            Some("EnvironmentManagerDialog"),
        ),
        KeyBinding::new(
            "ctrl-s",
            SubmitEnvironmentManagerDialog,
            Some("EnvironmentManagerDialog"),
        ),
        KeyBinding::new("ctrl-w", CloseActiveTab, None),
    ]);

    // A modal import owns command+Enter even when its multiline input is focused.
    cx.bind_keys([KeyBinding::new(
        if cfg!(target_os = "macos") {
            "cmd-enter"
        } else {
            "ctrl-enter"
        },
        SubmitStructureDialog,
        Some("(CurlImportDialog > Input) || (CurlImportDialog > SaveDestination) || CurlImportDialog"),
    )]);

    // Register after the platform send bindings so Settings owns its submit shortcut.
    cx.bind_keys([KeyBinding::new(
        if cfg!(target_os = "macos") {
            "cmd-enter"
        } else {
            "ctrl-enter"
        },
        SubmitApplicationDialog,
        Some("(SettingsDialog > Select) || SettingsDialog"),
    )]);

    // These dialogs own submission even when a text input or tree row is focused.
    let dialog_submit = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    cx.bind_keys([
        KeyBinding::new(
            dialog_submit,
            SubmitStructureDialog,
            Some("(TreeStructureDialog > Input) || (TreeStructureDialog > SaveDestination) || TreeStructureDialog"),
        ),
        KeyBinding::new(
            dialog_submit,
            SubmitVariantDialog,
            Some("(VariantDialog > Input) || VariantDialog"),
        ),
        KeyBinding::new(
            dialog_submit,
            SubmitCertificateDialog,
            Some("(CertificateDialog > Input) || CertificateDialog"),
        ),
    ]);

    #[cfg(target_os = "windows")]
    cx.bind_keys([KeyBinding::new("alt-f4", CloseWindow, None)]);

    #[cfg(target_os = "linux")]
    cx.bind_keys([KeyBinding::new("ctrl-q", QuitApplication, None)]);
}

#[cfg(test)]
mod tests;
