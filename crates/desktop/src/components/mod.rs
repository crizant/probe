//! Probe-styled compositions over headless Longbridge gpui-base behavior.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    rc::Rc,
    sync::{Arc, LazyLock},
    time::Duration,
};

use crate::response_viewer::join_header_lines;
use crate::shell::PaneLayout;
use crate::theme::Theme;
use gpui_kit::base::{
    A11yDisabledExt as _, Align, Button, Editor, ElementExt as _, FocusTrapElement as _, Input,
    InputBase, POPUP_PRIORITY, Placement, Popover, Popup, Positioner, Select, Switch, SwitchThumb,
    SwitchTrack, Toggle, ToggleGroup,
    actions::{Cancel, Confirm, SelectDown, SelectUp},
    input::{
        Copy, Cut, EditorState, Escape, InputContextMenuCapabilities, InputEditorStyle, InputEvent,
        InputState, Paste, Search, SelectAll, TextDecoration, TextDecorationCollection,
    },
};
use gpui_kit::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, AppContext as _, Bounds, BoxShadow,
    ClickEvent, ContentMask, Context, Edges, Element, ElementId, Entity, EntityId, FocusHandle,
    Focusable, FontWeight, GlobalElementId, HighlightStyle, HitboxBehavior, Hsla,
    InspectorElementId, InteractiveElement as _, IntoElement, LayoutId, MouseButton,
    ParentElement as _, Pixels, Point, Render, RenderOnce, Role, ScrollEvent, ScrollHandle,
    ShapedLine, SharedString, StatefulInteractiveElement as _, Style, Styled as _, Subscription,
    Task, TextAlign, TextRun, TransformationMatrix, Window, canvas, deferred, div, point,
    prelude::FluentBuilder as _, px, relative, size, transparent_black,
};
use probe_core::path_variable_spans;

mod buttons;
mod controls;
mod editor;
use controls::{EditorInsets, TextContextMenuExtraAction, VisibleRangeHandler, text_input_base};
pub(crate) use controls::{
    FieldInput, ListScroll, ListScrollState, ResponseBodyInputOptions, browse_file_button,
    compact_icon_button, dialog_text_input, dropdown, dropdown_with_option_colors,
    editor_action_button, editor_add_button, editor_button, editor_key_value_row, editor_subtab,
    icon_button, icon_button_with_disabled, list_scroll_region, remove_row_button,
    remove_row_button_with_disabled, sidebar_search_input, text_tab, url_text_input,
    variable_text_input,
};

mod icons;
#[cfg(test)]
use editor::ProbeEditor;
#[cfg(test)]
use editor::SecretTooltipState;
pub(crate) use editor::editor_paint_style;
pub(crate) use editor::{
    BodySyntax, body_text_input, curl_command_input, documentation_text_input, response_body_input,
    response_headers_input, response_inspector_input, single_line, websocket_composer,
};
use editor::{VariableTooltipPresentation, input_variable_ranges, variable_input_overlay};
mod menus;
mod splitter;
mod surfaces;
mod toasts;
#[cfg(test)]
use surfaces::clipboard_has_pasteable_text;
use surfaces::{
    DropdownActionHandler, DropdownChangeHandler, EditorMouseDownHandler, InputChangeHandler,
    TextContextActionHandler, TextContextEnableHandler, TextContextMenuState, VariableHoverState,
    temporary_surface_shadow, text_context_menu_id, variable_tooltip_popup, with_text_context_menu,
};
pub(crate) use surfaces::{
    VariableContext, breadcrumb_header, context_menu_surface, dialog_actions, dialog_description,
    dialog_field, dialog_field_label, dialog_layer, dialog_surface, dialog_title, popup_surface,
    truncated_label,
};

pub(crate) use buttons::{
    ActionTooltip, DialogActionStyle, DropdownButton, IconButtonHint, dialog_action_button,
    dialog_choice_button, primary_button, primary_button_with_disabled, secondary_button,
    secondary_menu_trigger, text_button,
};
use icons::{CHECK_SVG, CHEVRON_RIGHT_SVG, SEARCH_SVG, folder_open_icon, library_icon};
pub(crate) use icons::{
    RequestIcon, add_menu_button, add_menu_button_with_id, assertion_status_icon,
    certificate_details_icon, certificate_icon, certificate_validation_icon, chevron_icon,
    clear_icon, close_icon, collection_icon, copy_icon, disconnect_severity_mark, download_icon,
    edit_icon, eye_icon, field_copy_icon, home_button, hover_fill, locate_icon, lock_icon,
    menu_curl_import_icon, menu_folder_icon, open_dialog_icon, plus_icon, reorder_icon,
    request_icon, save_icon, sidebar_toggle, trash_icon, tree_disclosure_icon, tree_folder_icon,
    tree_icon_slot, warning_icon,
};
use menus::{MenuButtonContent, MenuButtonStyle, context_menu_separator, menu_button_with_style};
pub(crate) use menus::{
    app_menu_trigger, cascading_menu, checked_menu_button, destructive_menu_button,
    import_submenu_menu_button, menu_button, menu_button_with_enabled, menu_button_with_leading,
    menu_separator, pane_layout_toggle, positioned_cascading_menu, shortcut_label_for_action,
    shortcut_label_for_action_in_context, switch,
};
pub(crate) use splitter::pane_splitter;
pub(crate) use toasts::{TOAST_STACK_WIDTH, toast};

/// Minimum width for compact standalone action buttons.
pub(crate) const COMPACT_ACTION_BUTTON_WIDTH: f32 = 72.0;
/// Minimum width for the primary segment of a compact split button.
pub(crate) const COMPACT_SPLIT_ACTION_BUTTON_WIDTH: f32 = 60.0;
pub(crate) const COMPACT_DIALOG_WIDTH: f32 = 420.0;
pub(crate) const WIDE_DIALOG_WIDTH: f32 = 520.0;

pub(crate) fn menu_leading_slot(width: f32, content: impl IntoElement) -> gpui_kit::Div {
    div()
        .w(px(width))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(content)
}

#[cfg(test)]
mod components_tests;

pub(crate) use editor::RetainedEditorState;
