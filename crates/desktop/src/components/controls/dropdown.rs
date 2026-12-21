use super::*;

#[derive(Clone)]
struct DropdownAction {
    label: String,
    disabled: bool,
    on_activate: DropdownActionHandler,
}

#[derive(Debug)]
struct DropdownState {
    open: bool,
    highlighted: usize,
}

#[derive(Clone)]
struct DropdownController {
    state: Entity<DropdownState>,
    parent: EntityId,
    trigger_focus: FocusHandle,
    selected_index: usize,
    enabled_mask: Rc<[bool]>,
}

impl DropdownController {
    fn highlighted(&self, cx: &App) -> usize {
        self.state.read(cx).highlighted
    }

    fn repaint(&self, cx: &mut App) {
        cx.notify(self.parent);
    }

    fn set_open(&self, open: bool, list_focus: &FocusHandle, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.open = open;
            if open {
                state.highlighted =
                    first_enabled_index(&self.enabled_mask, self.selected_index).unwrap_or(0);
            }
            cx.notify();
        });
        if open {
            let list_focus = list_focus.clone();
            let parent = self.parent;
            window.defer(cx, move |window, cx| {
                list_focus.focus(window, cx);
                cx.notify(parent);
            });
        } else {
            self.repaint(cx);
        }
    }

    fn toggle_open(&self, list_focus: &FocusHandle, window: &mut Window, cx: &mut App) {
        let open = !self.state.read(cx).open;
        self.set_open(open, list_focus, window, cx);
    }

    fn close(&self, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.open = false;
            cx.notify();
        });
        self.repaint(cx);
    }

    fn restore_trigger_focus(&self, window: &mut Window, cx: &mut App) {
        let trigger_focus = self.trigger_focus.clone();
        window.defer(cx, move |window, cx| trigger_focus.focus(window, cx));
    }

    fn close_and_restore_trigger(&self, window: &mut Window, cx: &mut App) {
        self.close(cx);
        self.restore_trigger_focus(window, cx);
    }

    fn move_highlight(&self, delta: i32, cx: &mut App) {
        let next = next_enabled_index(&self.enabled_mask, self.highlighted(cx), delta);
        let Some(next) = next else {
            return;
        };
        self.state.update(cx, |state, cx| {
            state.highlighted = next;
            cx.notify();
        });
        self.repaint(cx);
    }

    fn set_highlight(&self, index: usize, cx: &mut App) {
        if !self.enabled_mask.get(index).copied().unwrap_or(false) {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.highlighted = index;
            cx.notify();
        });
        self.repaint(cx);
    }
}

fn first_enabled_index(enabled: &[bool], preferred: usize) -> Option<usize> {
    if enabled.get(preferred).copied().unwrap_or(false) {
        return Some(preferred);
    }
    enabled.iter().position(|is_enabled| *is_enabled)
}

fn next_enabled_index(enabled: &[bool], current: usize, delta: i32) -> Option<usize> {
    let len = enabled.len();
    if len == 0 || delta == 0 {
        return None;
    }
    let step = if delta > 0 { 1i32 } else { -1i32 };
    let mut candidate = current.min(len - 1) as i32;
    for _ in 0..len {
        candidate = (candidate + step).rem_euclid(len as i32);
        if enabled[candidate as usize] {
            return Some(candidate as usize);
        }
    }
    None
}

struct DropdownSelection {
    index: usize,
    label: String,
    color: gpui_kit::Rgba,
}

/// Index, label, and color for the current value.
/// An empty or unmatched value keeps the first row highlighted and shows "None".
fn dropdown_selection<T: PartialEq>(
    value: Option<&T>,
    options: &[(T, String, Option<gpui_kit::Rgba>)],
    fallback_color: gpui_kit::Rgba,
) -> DropdownSelection {
    value
        .and_then(|value| {
            options
                .iter()
                .enumerate()
                .find_map(|(index, (option, label, color))| {
                    (option == value).then(|| DropdownSelection {
                        index,
                        label: label.clone(),
                        color: color.unwrap_or(fallback_color),
                    })
                })
        })
        .unwrap_or(DropdownSelection {
            index: 0,
            label: "None".to_owned(),
            color: fallback_color,
        })
}

fn dropdown_row(
    theme: Theme,
    row_id: String,
    index: usize,
    highlighted: bool,
    color: gpui_kit::Rgba,
    controller: DropdownController,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let disabled = !controller.enabled_mask[index];
    let highlight_background = theme.colors.selection.inactive_background;
    let debug_id = row_id.clone();
    div()
        .id(row_id)
        .role(Role::ListBoxOption)
        .when(highlighted && !disabled, |item| {
            item.aria_active_descendant()
        })
        .w_full()
        .h(px(theme.metrics.control_height))
        .px(px(theme.metrics.spacing_2))
        .flex()
        .items_center()
        .gap(px(theme.metrics.spacing_1))
        .overflow_hidden()
        .rounded(px(theme.metrics.radius_small))
        .text_color(color)
        .when(!disabled, |item| item.cursor_pointer())
        .debug_selector(move || debug_id)
        .when(highlighted && !disabled, |item| {
            item.bg(highlight_background)
                .border_1()
                .border_color(theme.colors.borders.focused)
        })
        .when(!highlighted || disabled, |item| {
            item.border_1().border_color(transparent_black())
        })
        .when(!disabled, |item| {
            item.hover(move |item| item.bg(theme.colors.surfaces.sidebar))
                .on_hover(move |hovered, _, cx| {
                    if *hovered {
                        controller.set_highlight(index, cx);
                    }
                })
        })
}

#[derive(IntoElement)]
struct DropdownOption<T: Clone + Eq + 'static> {
    theme: Theme,
    id: &'static str,
    index: usize,
    value: T,
    label: String,
    color: gpui_kit::Rgba,
    selected: bool,
    highlighted: bool,
    controller: DropdownController,
    hint: bool,
    on_value_change: DropdownChangeHandler<T>,
}

impl<T: Clone + Eq + 'static> RenderOnce for DropdownOption<T> {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = self.id;
        let index = self.index;
        dropdown_row(
            self.theme,
            format!("{id}-item-{index}"),
            index,
            self.highlighted,
            self.color,
            self.controller.clone(),
        )
        .aria_selected(self.selected)
        .when(self.hint, |row| row.hint(self.theme, self.label.clone()))
        .on_click({
            let controller = self.controller;
            let value = self.value;
            let on_value_change = self.on_value_change;
            move |_, window, cx| {
                on_value_change(Some(&value), window, cx);
                controller.close_and_restore_trigger(window, cx);
            }
        })
        .child(
            div()
                .flex_none()
                .w(px(14.0))
                .when(!self.selected, |marker| marker.invisible())
                .child("✓"),
        )
        .child(truncated_label(self.label).min_w(px(0.0)).flex_1())
    }
}

#[derive(IntoElement)]
struct DropdownActionItem {
    theme: Theme,
    id: &'static str,
    index: usize,
    action_index: usize,
    label: String,
    disabled: bool,
    highlighted: bool,
    controller: DropdownController,
    on_activate: DropdownActionHandler,
}

impl RenderOnce for DropdownActionItem {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = self.id;
        let action_index = self.action_index;
        let disabled = self.disabled;
        let row = dropdown_row(
            self.theme,
            format!("{id}-action-{action_index}"),
            self.index,
            self.highlighted,
            if disabled {
                self.theme.colors.actions.disabled_foreground
            } else {
                self.theme.colors.text.primary
            },
            self.controller.clone(),
        );
        let row = if disabled {
            row.cursor_default()
        } else {
            row.on_click({
                let controller = self.controller;
                let on_activate = self.on_activate;
                move |_, window, cx| {
                    controller.close(cx);
                    // Actions may open dialogs; restore focus before invoking them.
                    controller.trigger_focus.focus(window, cx);
                    on_activate(window, cx);
                }
            })
        };
        let row = row
            .child(div().flex_none().w(px(14.0)))
            .child(truncated_label(self.label).min_w(px(0.0)).flex_1());
        if disabled {
            row.a11y_disabled(true).into_any_element()
        } else {
            row.into_any_element()
        }
    }
}

pub(crate) fn dropdown<T: Clone + Eq + 'static>(
    theme: Theme,
    id: &'static str,
    aria_label: &'static str,
    value: Option<T>,
    options: Vec<(T, String)>,
    width: f32,
    on_value_change: impl Fn(Option<&T>, &mut Window, &mut App) + 'static,
) -> ProbeDropdown<T> {
    ProbeDropdown {
        theme,
        id,
        aria_label,
        value,
        options: options
            .into_iter()
            .map(|(value, label)| (value, label, None))
            .collect(),
        width,
        popup_width: None,
        actions: Vec::new(),
        disabled: false,
        placeholder: "None",
        option_hints: false,
        overflow_trigger: false,
        on_value_change: Rc::new(on_value_change),
    }
}

pub(crate) fn dropdown_with_option_colors<T: Clone + Eq + 'static>(
    theme: Theme,
    id: &'static str,
    aria_label: &'static str,
    value: Option<T>,
    options: Vec<(T, String, Option<gpui_kit::Rgba>)>,
    width: f32,
    on_value_change: impl Fn(Option<&T>, &mut Window, &mut App) + 'static,
) -> ProbeDropdown<T> {
    ProbeDropdown {
        theme,
        id,
        aria_label,
        value,
        options,
        width,
        popup_width: None,
        actions: Vec::new(),
        disabled: false,
        placeholder: "None",
        option_hints: false,
        overflow_trigger: false,
        on_value_change: Rc::new(on_value_change),
    }
}

#[derive(IntoElement)]
pub(crate) struct ProbeDropdown<T: Clone + Eq + 'static> {
    theme: Theme,
    id: &'static str,
    aria_label: &'static str,
    value: Option<T>,
    options: Vec<(T, String, Option<gpui_kit::Rgba>)>,
    width: f32,
    popup_width: Option<f32>,
    actions: Vec<DropdownAction>,
    disabled: bool,
    placeholder: &'static str,
    option_hints: bool,
    overflow_trigger: bool,
    on_value_change: DropdownChangeHandler<T>,
}

impl<T: Clone + Eq + 'static> ProbeDropdown<T> {
    pub(crate) fn option_hints(mut self) -> Self {
        self.option_hints = true;
        self
    }

    pub(crate) fn placeholder(mut self, label: &'static str) -> Self {
        self.placeholder = label;
        self
    }

    pub(crate) fn popup_width(mut self, width: f32) -> Self {
        self.popup_width = Some(width);
        self
    }

    pub(crate) fn overflow_trigger(mut self) -> Self {
        self.overflow_trigger = true;
        self
    }

    pub(crate) fn with_action(
        self,
        label: impl Into<String>,
        on_activate: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.with_action_disabled(label, false, on_activate)
    }

    pub(crate) fn with_action_disabled(
        mut self,
        label: impl Into<String>,
        disabled: bool,
        on_activate: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.actions.push(DropdownAction {
            label: label.into(),
            disabled,
            on_activate: Rc::new(on_activate),
        });
        self
    }

    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl<T: Clone + Eq + 'static> RenderOnce for ProbeDropdown<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let DropdownSelection {
            index: selected_index,
            label: mut selected_label,
            color: selected_color,
        } = dropdown_selection(
            self.value.as_ref(),
            &self.options,
            theme.colors.text.primary,
        );
        if !self
            .options
            .iter()
            .any(|(value, _, _)| Some(value) == self.value.as_ref())
        {
            selected_label = self.placeholder.to_owned();
        }
        let state =
            window.use_keyed_state(ElementId::from(format!("{}-state", self.id)), cx, |_, _| {
                DropdownState {
                    open: false,
                    highlighted: selected_index,
                }
            });
        let enabled_mask: Rc<[bool]> = self
            .options
            .iter()
            .map(|_| true)
            .chain(self.actions.iter().map(|action| !action.disabled))
            .collect();
        state.update(cx, |state, _| {
            let item_count = enabled_mask.len();
            if item_count == 0 {
                state.highlighted = 0;
            } else if state.highlighted >= item_count || !enabled_mask[state.highlighted] {
                state.highlighted = first_enabled_index(&enabled_mask, selected_index).unwrap_or(0);
            }
        });

        let id = self.id;
        let open = state.read(cx).open;
        let highlighted_index = state.read(cx).highlighted;
        let parent = window.current_view();
        let trigger_focus = window
            .use_keyed_state(format!("{id}-trigger-focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let list_focus = window
            .use_keyed_state(format!("{id}-list-focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let controller = DropdownController {
            state: state.clone(),
            parent,
            trigger_focus: trigger_focus.clone(),
            selected_index,
            enabled_mask,
        };

        let option_count = self.options.len();
        let on_value_change = self.on_value_change.clone();
        let selected_value = self.value;
        let options = self.options;
        let actions = self.actions;
        let list = div()
            .id(format!("{id}-list"))
            .track_focus(&list_focus)
            .role(Role::ListBox)
            .key_context("Select")
            .on_action({
                let controller = controller.clone();
                move |_: &SelectDown, _, cx| controller.move_highlight(1, cx)
            })
            .on_action({
                let controller = controller.clone();
                move |_: &SelectUp, _, cx| controller.move_highlight(-1, cx)
            })
            .on_action({
                let controller = controller.clone();
                let on_value_change = on_value_change.clone();
                let options = options.clone();
                let actions = actions.clone();
                move |_: &Confirm, window, cx| {
                    let index = controller.highlighted(cx);
                    if let Some((value, _, _)) = options.get(index) {
                        on_value_change(Some(value), window, cx);
                        controller.close_and_restore_trigger(window, cx);
                    } else if let Some(action) = actions.get(index.saturating_sub(options.len()))
                        && !action.disabled
                    {
                        controller.close(cx);
                        controller.trigger_focus.focus(window, cx);
                        (action.on_activate)(window, cx);
                    }
                }
            })
            .flex()
            .flex_col()
            .w(px(self
                .popup_width
                .unwrap_or_else(|| self.width.max(160.0))))
            .p(px(theme.metrics.spacing_1))
            .rounded(px(theme.metrics.radius_medium))
            .bg(theme.colors.surfaces.overlay)
            .border_1()
            .border_color(theme.colors.borders.standard)
            .children(
                options
                    .into_iter()
                    .enumerate()
                    .map(|(index, (value, label, color))| {
                        let selected = selected_value.as_ref() == Some(&value);
                        DropdownOption {
                            theme,
                            id,
                            index,
                            value,
                            label,
                            color: color.unwrap_or(theme.colors.text.primary),
                            selected,
                            highlighted: index == highlighted_index,
                            controller: controller.clone(),
                            hint: self.option_hints,
                            on_value_change: on_value_change.clone(),
                        }
                        .into_any_element()
                    }),
            )
            .when(option_count > 0 && !actions.is_empty(), |list| {
                list.child(
                    div()
                        .my(px(theme.metrics.spacing_1))
                        .mx(px(theme.metrics.spacing_2))
                        .flex_none()
                        .h(px(1.0))
                        .bg(theme.colors.borders.standard),
                )
            })
            .children(
                actions
                    .into_iter()
                    .enumerate()
                    .map(|(action_index, action)| {
                        let index = option_count + action_index;
                        DropdownActionItem {
                            theme,
                            id,
                            index,
                            action_index,
                            label: action.label,
                            disabled: action.disabled,
                            highlighted: index == highlighted_index,
                            controller: controller.clone(),
                            on_activate: action.on_activate,
                        }
                        .into_any_element()
                    }),
            );

        let popup_content = div()
            .occlude()
            .key_context("Select")
            .on_action({
                let controller = controller.clone();
                move |_: &Cancel, window, cx| {
                    cx.stop_propagation();
                    controller.close_and_restore_trigger(window, cx);
                }
            })
            .on_mouse_down_out({
                let controller = controller.clone();
                move |_, _, cx| controller.close(cx)
            })
            .child(list);

        let trigger = Button::new(format!("{id}-trigger"))
            .track_focus(&trigger_focus)
            .accessibility_label(self.aria_label)
            .selected(open)
            .w_full()
            .h(px(theme.metrics.control_height))
            .px(px(theme.metrics.spacing_2))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(theme.metrics.spacing_1))
            .overflow_hidden()
            .line_height(relative(1.25))
            .rounded(px(theme.metrics.radius_small))
            .bg(theme.colors.surfaces.raised)
            .border_1()
            .border_color(theme.colors.borders.standard)
            .text_color(if self.disabled {
                theme.colors.actions.disabled_foreground
            } else {
                selected_color
            })
            .debug_selector(move || format!("{id}-trigger"))
            .when(!self.disabled, |trigger| {
                trigger.hover(move |trigger| trigger.bg(theme.colors.selection.inactive_background))
            })
            .focus_visible(move |trigger| trigger.border_color(theme.colors.borders.focused))
            .disabled(self.disabled)
            .on_click({
                let controller = controller.clone();
                let list_focus = list_focus.clone();
                let disabled = self.disabled;
                move |_, window, cx| {
                    if disabled {
                        return;
                    }
                    controller.toggle_open(&list_focus, window, cx)
                }
            })
            .when(self.overflow_trigger, |trigger| {
                trigger
                    .justify_center()
                    .px(px(0.0))
                    .child(div().text_size(px(theme.typography.body_size)).child("⋯"))
            })
            .when(!self.overflow_trigger, |trigger| {
                trigger
                    .child(truncated_label(selected_label).min_w(px(0.0)).flex_1())
                    .child(chevron_icon(theme, open))
            });

        let select_root = Select::new(format!("{id}-select"))
            .open(open && !self.disabled)
            .accessibility_label(self.aria_label)
            .focus_handle(&trigger_focus)
            .content_focus_handle(&list_focus)
            .on_open_change({
                let controller = controller.clone();
                let list_focus = list_focus.clone();
                move |next, window, cx| controller.set_open(next, &list_focus, window, cx)
            })
            .child(trigger);

        Popup::new(format!("{id}-popup"), select_root)
            .when(open, |popup| popup.content(popup_content))
    }
}

#[cfg(test)]
mod tests {
    use super::{dropdown_selection, first_enabled_index, next_enabled_index};
    use gpui_kit::rgba;

    #[test]
    fn keyboard_highlight_skips_disabled_actions_and_wraps() {
        // One option (enabled), two disabled actions, one enabled action.
        let mask = [true, false, false, true];
        assert_eq!(first_enabled_index(&mask, 0), Some(0));
        assert_eq!(first_enabled_index(&mask, 1), Some(0));
        assert_eq!(next_enabled_index(&mask, 0, 1), Some(3));
        assert_eq!(next_enabled_index(&mask, 3, 1), Some(0));
        assert_eq!(next_enabled_index(&mask, 0, -1), Some(3));
        assert_eq!(next_enabled_index(&mask, 3, -1), Some(0));

        // Empty options where the first enabled item is an action.
        let empty_options = [false, true, false];
        assert_eq!(first_enabled_index(&empty_options, 0), Some(1));
        assert_eq!(next_enabled_index(&empty_options, 1, 1), Some(1));

        // All disabled items produce no highlight transition.
        let all_disabled = [false, false];
        assert_eq!(first_enabled_index(&all_disabled, 0), None);
        assert_eq!(next_enabled_index(&all_disabled, 0, 1), None);
    }

    #[test]
    fn selected_option_resolves_index_label_and_color_together() {
        let fallback = rgba(0x111111ff);
        let blue = rgba(0x2244aaff);
        let options = vec![
            ("GET".to_owned(), "GET".to_owned(), None),
            ("POST".to_owned(), "Send".to_owned(), Some(blue)),
        ];

        let missing = dropdown_selection(None, &options, fallback);
        assert_eq!(missing.index, 0);
        assert_eq!(missing.label, "None");
        assert_eq!(missing.color, fallback);

        let unknown = dropdown_selection(Some(&"PUT".to_owned()), &options, fallback);
        assert_eq!(unknown.index, 0);
        assert_eq!(unknown.label, "None");
        assert_eq!(unknown.color, fallback);

        let plain = dropdown_selection(Some(&"GET".to_owned()), &options, fallback);
        assert_eq!(plain.index, 0);
        assert_eq!(plain.label, "GET");
        assert_eq!(plain.color, fallback);

        let colored = dropdown_selection(Some(&"POST".to_owned()), &options, fallback);
        assert_eq!(colored.index, 1);
        assert_eq!(colored.label, "Send");
        assert_eq!(colored.color, blue);
    }
}
