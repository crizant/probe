use super::*;

impl ProbeApp {
    pub(super) fn render_body_editor(
        &self,
        key: RequestKey,
        request: &Request,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let is_variants = matches!(request.http_body(), Some(RequestBody::Variants(_)));
        let selected_body = request.selected_http_body();
        let invalid_selection = is_variants && selected_body.is_err();
        let active_kind = body_kind(request);
        let choices = [
            ("None", BodyEditorKind::None),
            ("JSON", BodyEditorKind::Json),
            ("Text", BodyEditorKind::Text),
            ("XML", BodyEditorKind::Xml),
            ("SPARQL", BodyEditorKind::Sparql),
            ("Form", BodyEditorKind::Form),
            ("Multipart", BodyEditorKind::Multipart),
            ("File", BodyEditorKind::File),
        ]
        .into_iter()
        .filter(|(_, kind)| !is_variants || *kind != BodyEditorKind::None)
        .collect::<Vec<_>>();
        let choice_count = choices.len();
        let mut kind_buttons = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_wrap()
            .gap(px(theme.metrics.spacing_1));
        for (index, (label, kind)) in choices.into_iter().enumerate() {
            let kind_view = cx.weak_entity();
            kind_buttons = kind_buttons.child(
                components::editor_subtab(
                    theme,
                    ("body-kind", index),
                    label,
                    !invalid_selection && active_kind == label,
                    index + 1,
                    choice_count,
                    move |_, _, cx| {
                        let _ = kind_view.update(cx, |view, cx| {
                            view.change_body_kind(key, kind, cx);
                        });
                    },
                )
                .disabled(invalid_selection),
            );
        }
        let toolbar = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(theme.metrics.spacing_2))
            .child(kind_buttons)
            .child(self.render_body_variant_toolbar(key, request, theme, cx));

        let mut editor = div()
            .size_full()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(theme.metrics.spacing_2))
            .child(toolbar);
        let variant_id = self.request_editor.active_variant_id(key);
        let variant_suffix = variant_id.map_or_else(String::new, |id| format!("-v{id}"));
        match selected_body {
            Err(_) => {
                editor = editor.child(variants::render_variant_invalid_selection_banner(
                    theme,
                    request
                        .http_variant_selection()
                        .unwrap_or(probe_core::VariantSelectionState::NoneSelected),
                ));
            }
            Ok(Some(Body::Raw(raw))) => {
                let body_view = cx.weak_entity();
                let slot = match raw.kind {
                    RawBodyKind::Json => "body-json",
                    RawBodyKind::Xml => "body-xml",
                    RawBodyKind::Sparql => "body-sparql",
                    _ => "body-text",
                };
                editor = editor.child(
                    div()
                        .id("request-body-editor")
                        .debug_selector(|| "request-body-editor".into())
                        .flex_1()
                        .min_h(px(0.0))
                        .child(components::body_text_input(
                            theme,
                            self.request_editor.body_editor(key, variant_id, slot),
                            format!("request-body-{}-{:?}{variant_suffix}", key.slot(), raw.kind),
                            raw.data.clone(),
                            match raw.kind {
                                RawBodyKind::Json => components::BodySyntax::Json,
                                RawBodyKind::Xml => components::BodySyntax::Xml,
                                _ => components::BodySyntax::Plain,
                            },
                            self.variable_context(cx),
                            move |value, _, input_cx| {
                                let _ = body_view.update(input_cx, |view, cx| {
                                    view.edit_request(
                                        key,
                                        |request| {
                                            if let Some(data) = raw_body_mut(request) {
                                                *data = value.to_string();
                                            }
                                        },
                                        cx,
                                    );
                                });
                            },
                        )),
                );
            }
            Ok(Some(Body::FormUrlEncoded(_))) => {
                editor = editor.child(self.render_key_value_editor(
                    key,
                    request,
                    KeyValueEditorKind::Form,
                    theme,
                    None,
                    cx,
                ));
            }
            Ok(Some(Body::Multipart(parts))) => {
                editor = editor.child(self.render_multipart_body_editor(key, parts, theme, cx));
            }
            Ok(Some(Body::File(files))) => {
                editor = editor.child(self.render_file_body_editor(key, files, theme, cx));
            }
            Ok(None) => {
                editor = editor.child(placeholder_message(theme, "This request has no body."));
            }
        }
        editor.into_any_element()
    }
}
