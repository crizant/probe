use super::*;
use crate::app::dialogs::{VariantDialog, VariantDialogMode};
use probe_core::{
    BodyVariantItem, GraphqlBody, RequestBody, RequestKind, RequestProtocol, VariantSelectionState,
    http_body_type_label, next_default_variant_title, variant_selection_state,
};

pub(super) fn render_variant_invalid_selection_banner(
    theme: Theme,
    selection_state: VariantSelectionState,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let message = match selection_state {
        VariantSelectionState::Empty => {
            "This request has an empty body variant list. Add a variant to create one; saved variants have not been changed."
        }
        _ => {
            "Body variants require exactly one selected variant. Choose a variant to fix the selection; saved variants have not been changed."
        }
    };
    div()
        .id("body-variant-invalid-selection")
        .debug_selector(|| "body-variant-invalid-selection".into())
        .flex()
        .items_center()
        .gap(px(theme.metrics.spacing_2))
        .p(px(theme.metrics.spacing_3))
        .rounded(px(theme.metrics.radius_small))
        .border_1()
        .border_color(theme.colors.status.warning)
        .bg(theme.colors.surfaces.window)
        .text_size(px(theme.typography.caption_size))
        .text_color(theme.colors.text.primary)
        .child(components::warning_icon(theme))
        .child(message)
}

impl ProbeApp {
    pub(super) fn render_body_variant_toolbar(
        &self,
        key: RequestKey,
        request: &Request,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let variant_items: Option<(VariantSelectionState, Vec<(usize, String)>)> = match &request
            .kind
        {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => {
                let state = variant_selection_state(variants.iter().map(BodyVariantItem::selected));
                let options = variants
                    .iter()
                    .enumerate()
                    .map(|(index, variant)| {
                        (
                            index,
                            format!(
                                "{} ({})",
                                variant.title,
                                http_body_type_label(&variant.body)
                            ),
                        )
                    })
                    .collect();
                Some((state, options))
            }
            RequestKind::Graphql {
                body: Some(GraphqlBody::Variants(variants)),
            } => {
                let state = variant_selection_state(variants.iter().map(BodyVariantItem::selected));
                let options = variants
                    .iter()
                    .enumerate()
                    .map(|(index, variant)| (index, variant.title.clone()))
                    .collect();
                Some((state, options))
            }
            RequestKind::Http { .. } | RequestKind::Graphql { .. } => None,
            RequestKind::WebSocket { .. } => return div().into_any_element(),
        };

        let Some((selection_state, options)) =
            variant_items.filter(|(_, options)| !options.is_empty())
        else {
            let add_view = cx.weak_entity();
            return components::editor_add_button(
                theme,
                "body-variant-add-first",
                "Variant",
                move |_, window, cx| {
                    let _ = add_view.update(cx, |view, cx| {
                        view.open_create_variant_dialog(key, window, cx);
                    });
                },
            )
            .flex_none()
            .tooltip(move |_, cx| {
                cx.new(|_| components::ActionTooltip {
                    id: "body-variant-add-first-tooltip",
                    theme,
                    label: "Add body variant".to_owned(),
                })
                .into()
            })
            .into_any_element();
        };

        let selected = selection_state.selected_index();
        let len = options.len();
        let mut toolbar = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(theme.metrics.spacing_1));

        if len == 1 && selected.is_some() {
            toolbar = toolbar.child(
                div()
                    .id("body-variant-name")
                    .debug_selector(|| "body-variant-name".into())
                    .max_w(px(148.0))
                    .text_color(theme.colors.text.secondary)
                    .child(components::truncated_label(options[0].1.clone())),
            );
        } else {
            let view = cx.weak_entity();
            let selector = components::dropdown(
                theme,
                "body-variant-selector",
                "Body variant",
                selected,
                options,
                148.0,
                move |index, _, cx| {
                    if let Some(&index) = index {
                        let _ = view.update(cx, |view, cx| {
                            view.select_body_variant(key, index, cx);
                        });
                    }
                },
            )
            .popup_width(220.0)
            .option_hints()
            .placeholder("Select variant…");
            toolbar = toolbar.child(div().w(px(148.0)).child(selector));
        }

        if let Some(index) = selected {
            toolbar = toolbar.child(self.render_body_variant_actions(key, index, len, theme, cx));
        }

        toolbar.into_any_element()
    }

    fn render_body_variant_actions(
        &self,
        key: RequestKey,
        index: usize,
        len: usize,
        theme: Theme,
        cx: &Context<Self>,
    ) -> gpui_kit::Div {
        let add = cx.weak_entity();
        let rename = cx.weak_entity();
        let duplicate = cx.weak_entity();
        let collapse = cx.weak_entity();
        let size = theme.metrics.control_height;
        let mut menu = components::dropdown::<()>(
            theme,
            "body-variant-actions",
            "Body variant actions",
            None,
            Vec::new(),
            size,
            |_, _, _| {},
        )
        .overflow_trigger()
        .popup_width(210.0)
        .with_action("Add Variant…", move |window, cx| {
            let _ = add.update(cx, |view, cx| {
                view.open_create_variant_dialog(key, window, cx);
            });
        })
        .with_action("Rename…", move |window, cx| {
            let _ = rename.update(cx, |view, cx| {
                view.open_rename_variant_dialog(key, index, window, cx);
            });
        })
        .with_action("Duplicate", move |_, cx| {
            let _ = duplicate.update(cx, |view, cx| {
                view.duplicate_body_variant(key, index, cx);
            });
        });

        if index > 0 {
            let view = cx.weak_entity();
            menu = menu.with_action("Move Up", move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.reorder_body_variant(key, index, index - 1, cx);
                });
            });
        }
        if index + 1 < len {
            let view = cx.weak_entity();
            menu = menu.with_action("Move Down", move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.reorder_body_variant(key, index, index + 1, cx);
                });
            });
        }

        menu = menu.with_action("Convert to Single Body…", move |window, cx| {
            let _ = collapse.update(cx, |view, cx| {
                view.request_collapse_body_variants(key, window, cx);
            });
        });
        if len > 1 {
            let view = cx.weak_entity();
            menu = menu.with_action("Delete…", move |window, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.request_delete_body_variant(key, index, window, cx);
                });
            });
        }

        div().w(px(size)).child(menu)
    }

    pub(in crate::app) fn open_create_variant_dialog(
        &mut self,
        key: RequestKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_active_modal() {
            return;
        }
        let Some(request) = self
            .loaded_workspace
            .as_ref()
            .and_then(|loaded| loaded.workspace().request(key))
        else {
            return;
        };
        let (existing_single_title, default_title) = match &request.kind {
            RequestKind::Http { body: None } => (None, "Variant 1".to_owned()),
            RequestKind::Http {
                body: Some(RequestBody::Single(single)),
            } => (
                Some(http_body_type_label(single).to_owned()),
                "Variant 2".to_owned(),
            ),
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => {
                if !variants.is_empty()
                    && !variant_selection_state(variants.iter().map(BodyVariantItem::selected))
                        .is_valid()
                {
                    self.show_toast(
                        ToastIntent::Warning,
                        "Select a variant before adding a new one.",
                        cx,
                    );
                    return;
                }
                (
                    None,
                    next_default_variant_title(
                        variants.iter().map(BodyVariantItem::title),
                        variants.len() + 1,
                    ),
                )
            }
            RequestKind::Graphql { body: None } => (None, "Variant 1".to_owned()),
            RequestKind::Graphql {
                body: Some(GraphqlBody::Single(_)),
            } => (Some("Default".to_owned()), "Variant 2".to_owned()),
            RequestKind::Graphql {
                body: Some(GraphqlBody::Variants(variants)),
            } => {
                if !variants.is_empty()
                    && !variant_selection_state(variants.iter().map(BodyVariantItem::selected))
                        .is_valid()
                {
                    self.show_toast(
                        ToastIntent::Warning,
                        "Select a variant before adding a new one.",
                        cx,
                    );
                    return;
                }
                (
                    None,
                    next_default_variant_title(
                        variants.iter().map(BodyVariantItem::title),
                        variants.len() + 1,
                    ),
                )
            }
            RequestKind::WebSocket { .. } => return,
        };
        self.dismiss_transient_surfaces();
        self.variant_dialog = Some(VariantDialog {
            key,
            mode: VariantDialogMode::Create {
                existing_single_title,
            },
            title: default_title,
            error: None,
        });
        self.variant_dialog_focus.focus(window, cx);
        cx.notify();
    }

    pub(in crate::app) fn open_rename_variant_dialog(
        &mut self,
        key: RequestKey,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_active_modal() {
            return;
        }
        let Some(request) = self
            .loaded_workspace
            .as_ref()
            .and_then(|loaded| loaded.workspace().request(key))
        else {
            return;
        };
        let current_title = match &request.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => variants.get(index).map(|variant| variant.title.clone()),
            RequestKind::Graphql {
                body: Some(GraphqlBody::Variants(variants)),
            } => variants.get(index).map(|variant| variant.title.clone()),
            _ => None,
        };
        let Some(current_title) = current_title else {
            return;
        };
        self.dismiss_transient_surfaces();
        self.variant_dialog = Some(VariantDialog {
            key,
            mode: VariantDialogMode::Rename { index },
            title: current_title,
            error: None,
        });
        self.variant_dialog_focus.focus(window, cx);
        cx.notify();
    }

    pub(in crate::app) fn submit_variant_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dialog) = self.variant_dialog.as_ref() else {
            return;
        };
        let key = dialog.key;
        let mode = dialog.mode.clone();
        let title = dialog.title.clone();
        let Some(request) = self
            .loaded_workspace
            .as_mut()
            .and_then(|loaded| loaded.request_mut(key))
        else {
            self.variant_dialog = None;
            return;
        };
        let result = match mode {
            VariantDialogMode::Create { .. } => self
                .request_editor
                .create_body_variant(key, request, &title),
            VariantDialogMode::Rename { index } => self
                .request_editor
                .rename_body_variant(key, request, index, &title),
        };
        match result {
            Ok(()) => {
                self.variant_dialog = None;
                self.persistence.edited(key);
                self.focus_handle.focus(window, cx);
            }
            Err(error) => {
                if let Some(dialog) = self.variant_dialog.as_mut() {
                    dialog.error = Some(error.to_string());
                }
            }
        }
        cx.notify();
    }

    pub(in crate::app) fn close_variant_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.variant_dialog = None;
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(in crate::app) fn select_body_variant(
        &mut self,
        key: RequestKey,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self
            .loaded_workspace
            .as_mut()
            .and_then(|loaded| loaded.request_mut(key))
        else {
            return;
        };
        if let Err(error) = self.request_editor.select_body_variant(key, request, index) {
            self.show_toast(ToastIntent::Error, error.to_string(), cx);
            return;
        }
        self.persistence.edited(key);
        cx.notify();
    }

    pub(in crate::app) fn duplicate_body_variant(
        &mut self,
        key: RequestKey,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self
            .loaded_workspace
            .as_mut()
            .and_then(|loaded| loaded.request_mut(key))
        else {
            return;
        };
        if let Err(error) = self
            .request_editor
            .duplicate_body_variant(key, request, index)
        {
            self.show_toast(ToastIntent::Error, error.to_string(), cx);
            return;
        }
        self.persistence.edited(key);
        cx.notify();
    }

    pub(in crate::app) fn reorder_body_variant(
        &mut self,
        key: RequestKey,
        from: usize,
        to: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self
            .loaded_workspace
            .as_mut()
            .and_then(|loaded| loaded.request_mut(key))
        else {
            return;
        };
        if let Err(error) = self
            .request_editor
            .reorder_body_variant(key, request, from, to)
        {
            self.show_toast(ToastIntent::Error, error.to_string(), cx);
            return;
        }
        self.persistence.edited(key);
        cx.notify();
    }

    pub(in crate::app) fn request_delete_body_variant(
        &mut self,
        key: RequestKey,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self
            .loaded_workspace
            .as_ref()
            .and_then(|loaded| loaded.workspace().request(key))
        else {
            return;
        };
        let (len, title) = match &request.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => (
                variants.len(),
                variants.get(index).map(|variant| variant.title.clone()),
            ),
            RequestKind::Graphql {
                body: Some(GraphqlBody::Variants(variants)),
            } => (
                variants.len(),
                variants.get(index).map(|variant| variant.title.clone()),
            ),
            _ => return,
        };
        if len <= 1 {
            self.show_toast(
                ToastIntent::Warning,
                "Cannot delete the last variant. Convert back to a single body instead.",
                cx,
            );
            return;
        }
        let Some(title) = title else {
            return;
        };
        self.show_application_dialog(
            ApplicationDialog::DeleteBodyVariant {
                key,
                index,
                title,
                detail: "This variant will be removed from the request draft. Save the request to update the collection file.".to_owned(),
            },
            window,
            cx,
        );
    }

    pub(in crate::app) fn confirm_delete_body_variant(
        &mut self,
        key: RequestKey,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self
            .loaded_workspace
            .as_mut()
            .and_then(|loaded| loaded.request_mut(key))
        else {
            return;
        };
        if let Err(error) = self.request_editor.delete_body_variant(key, request, index) {
            self.show_toast(ToastIntent::Error, error.to_string(), cx);
            return;
        }
        self.persistence.edited(key);
        cx.notify();
    }

    pub(in crate::app) fn request_collapse_body_variants(
        &mut self,
        key: RequestKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self
            .loaded_workspace
            .as_ref()
            .and_then(|loaded| loaded.workspace().request(key))
        else {
            return;
        };
        let (title, removed_count, protocol) = match &request.kind {
            RequestKind::Http {
                body: Some(RequestBody::Variants(variants)),
            } => {
                let Some(selected) =
                    variant_selection_state(variants.iter().map(BodyVariantItem::selected))
                        .selected_index()
                else {
                    self.show_toast(
                        ToastIntent::Warning,
                        "Select a variant before converting to a single body.",
                        cx,
                    );
                    return;
                };
                (
                    variants[selected].title.clone(),
                    variants.len().saturating_sub(1),
                    RequestProtocol::Http,
                )
            }
            RequestKind::Graphql {
                body: Some(GraphqlBody::Variants(variants)),
            } => {
                let Some(selected) =
                    variant_selection_state(variants.iter().map(BodyVariantItem::selected))
                        .selected_index()
                else {
                    self.show_toast(
                        ToastIntent::Warning,
                        "Select a variant before converting to a single body.",
                        cx,
                    );
                    return;
                };
                (
                    variants[selected].title.clone(),
                    variants.len().saturating_sub(1),
                    RequestProtocol::Graphql,
                )
            }
            _ => return,
        };
        let noun = if removed_count == 1 {
            "other variant"
        } else {
            "other variants"
        };
        let detail = if removed_count == 0 {
            format!(
                "“{title}” will become the single {} body.",
                protocol.label()
            )
        } else {
            format!(
                "“{title}” will become the single {} body, and {removed_count} {noun} will be removed when saved.",
                protocol.label()
            )
        };
        self.show_application_dialog(
            ApplicationDialog::CollapseBodyVariants { key, detail },
            window,
            cx,
        );
    }

    pub(in crate::app) fn confirm_collapse_body_variants(
        &mut self,
        key: RequestKey,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self
            .loaded_workspace
            .as_mut()
            .and_then(|loaded| loaded.request_mut(key))
        else {
            return;
        };
        if let Err(error) = self.request_editor.collapse_body_variants(key, request) {
            self.show_toast(ToastIntent::Error, error.to_string(), cx);
            return;
        }
        self.persistence.edited(key);
        cx.notify();
    }

    pub(in crate::app) fn render_variant_dialog(
        &self,
        theme: Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let Some(dialog) = self.variant_dialog.as_ref() else {
            return div().into_any_element();
        };
        let is_create = matches!(dialog.mode, VariantDialogMode::Create { .. });
        let preserved_note = match &dialog.mode {
            VariantDialogMode::Create {
                existing_single_title: Some(name),
            } => Some(format!(
                "The existing body will be preserved as variant “{name}”."
            )),
            _ => None,
        };
        let title_view = cx.weak_entity();
        let enter_view = cx.weak_entity();
        let cancel_view = cx.weak_entity();
        let submit_view = cx.weak_entity();
        let disabled = dialog.title.trim().is_empty();
        let mut content =
            components::dialog_surface(theme, "variant-dialog", components::COMPACT_DIALOG_WIDTH)
                .child(components::dialog_title(
                    theme,
                    if is_create {
                        "New Body Variant"
                    } else {
                        "Rename Body Variant"
                    },
                ));
        if let Some(note) = preserved_note {
            content = content
                .child(components::dialog_description(theme, note).mt(px(theme.metrics.spacing_2)));
        }
        content = content
            .child(
                div()
                    .mt(px(theme.metrics.spacing_4))
                    .flex()
                    .flex_col()
                    .gap(px(theme.metrics.spacing_2))
                    .child(components::dialog_field(
                        theme,
                        "Title",
                        components::dialog_text_input(
                            theme,
                            "variant-dialog-title",
                            dialog.title.clone(),
                            "Variant title",
                            true,
                            move |value, _, cx| {
                                let _ = title_view.update(cx, |view, cx| {
                                    if let Some(dialog) = view.variant_dialog.as_mut() {
                                        dialog.title = value.to_string();
                                        dialog.error = None;
                                    }
                                    cx.notify();
                                });
                            },
                            move |value, window, cx| {
                                let _ = enter_view.update(cx, |view, cx| {
                                    if let Some(dialog) = view.variant_dialog.as_mut() {
                                        dialog.title = value.to_string();
                                    }
                                    view.submit_variant_dialog(window, cx);
                                });
                            },
                        ),
                    ))
                    .when_some(dialog.error.clone(), |col, error| {
                        col.child(
                            div()
                                .text_size(px(theme.typography.caption_size))
                                .text_color(theme.colors.status.error)
                                .child(error),
                        )
                    }),
            )
            .child(
                components::dialog_actions(theme)
                    .child(components::dialog_action_button(
                        theme,
                        "variant-dialog-cancel",
                        "Cancel",
                        components::DialogActionStyle::Secondary,
                        None,
                        false,
                        move |_, window, cx| {
                            let _ = cancel_view.update(cx, |view, cx| {
                                view.close_variant_dialog(window, cx);
                            });
                        },
                    ))
                    .child(components::dialog_action_button(
                        theme,
                        "variant-dialog-submit",
                        if is_create { "Add Variant" } else { "Rename" },
                        components::DialogActionStyle::Primary,
                        components::shortcut_label_for_action_in_context(
                            window,
                            &SubmitVariantDialog,
                            "VariantDialog",
                        ),
                        disabled,
                        move |_, window, cx| {
                            let _ = submit_view.update(cx, |view, cx| {
                                view.submit_variant_dialog(window, cx);
                            });
                        },
                    )),
            );

        components::dialog_layer(theme, &self.variant_dialog_focus, "VariantDialog", content)
            .into_any_element()
    }
}
