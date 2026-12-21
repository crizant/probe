use probe_core::{FieldPatch, GraphqlUpdate, RequestProtocol};
use probe_opencollection::StructureOperation;

use super::*;

#[gpui_kit::test]
fn graphql_request_creation_and_persistence(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let window = cx.open_window(size(px(900.0), px(640.0)), |window, cx| {
        ProbeApp::new(window, cx)
    });
    let fixture = writable_bundled_fixture("graphql-create-persist");
    let workspace = probe_opencollection::load_workspace(&fixture).unwrap();

    window
        .update(cx, |view, window, cx| {
            view.session_store = None;
            view.set_workspace(fixture.clone(), workspace);
            view.apply_structure(
                StructureOperation::CreateRequest {
                    parent: None,
                    index: None,
                    name: "GraphQL Query".to_owned(),
                    method: Some("POST".to_owned()),
                    url: Some("https://api.example.com/graphql".to_owned()),
                    settings: None,
                    protocol: RequestProtocol::Graphql,
                    graphql: Some(GraphqlUpdate {
                        query: FieldPatch::Set("query { viewer { login } }".to_owned()),
                        variables: FieldPatch::Unchanged,
                        operation_name: FieldPatch::Unchanged,
                        extensions: FieldPatch::Unchanged,
                    }),
                    update: None,
                },
                window,
                cx,
            );
        })
        .unwrap();
    cx.run_until_parked();

    let key = window
        .update(cx, |view, _, _| {
            let loaded = view.loaded_workspace.as_ref().unwrap();
            loaded.requests().last().unwrap().key()
        })
        .unwrap();

    cx.run_until_parked();
    {
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("request-protocol-label").is_some());
        assert!(visual.debug_bounds("request-tree-protocol-label").is_some());
        assert!(visual.debug_bounds("request-breadcrumb-protocol").is_none());
    }

    // Verify the request was created with GraphQL protocol
    window
        .update(cx, |view, _, _| {
            let loaded = view.loaded_workspace.as_ref().unwrap();
            let request = loaded.workspace().request(key).unwrap();
            assert!(request.kind.is_graphql());
            let operation = request.selected_graphql().unwrap().unwrap();
            assert_eq!(
                operation.query.as_deref(),
                Some("query { viewer { login } }")
            );
            assert!(
                view.request_editor
                    .section(key)
                    .available_for(RequestProtocol::Graphql),
                "created GraphQL request should leave a GraphQL-available section selected"
            );
        })
        .unwrap();

    // Edit the GraphQL query
    window
        .update(cx, |view, _, cx| {
            let request = view
                .loaded_workspace
                .as_mut()
                .unwrap()
                .request_mut(key)
                .unwrap();
            request
                .apply_graphql_update(&GraphqlUpdate {
                    query: FieldPatch::Set("query { user(id: 1) { name } }".to_owned()),
                    ..GraphqlUpdate::default()
                })
                .unwrap();
            view.persistence.edited(key);
            cx.notify();
        })
        .unwrap();

    // Verify the edit
    window
        .update(cx, |view, _, _| {
            let loaded = view.loaded_workspace.as_ref().unwrap();
            let request = loaded.workspace().request(key).unwrap();
            let operation = request.selected_graphql().unwrap().unwrap();
            assert_eq!(
                operation.query.as_deref(),
                Some("query { user(id: 1) { name } }")
            );
        })
        .unwrap();

    // Save
    window
        .update(cx, |view, window, cx| {
            view.save_active_editor(window, cx);
        })
        .unwrap();
    cx.run_until_parked();

    // Verify saved
    let reloaded = probe_opencollection::load_workspace(&fixture).unwrap();
    let request = reloaded
        .workspace()
        .request(reloaded.requests().last().unwrap().key())
        .unwrap();
    assert!(request.kind.is_graphql());
    let operation = request.selected_graphql().unwrap().unwrap();
    assert_eq!(
        operation.query.as_deref(),
        Some("query { user(id: 1) { name } }")
    );

    fs::remove_file(fixture).unwrap();
}

#[gpui_kit::test]
fn graphql_variables_extensions_and_operation_name_persist(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let window = cx.open_window(size(px(900.0), px(640.0)), |window, cx| {
        ProbeApp::new(window, cx)
    });
    let fixture = writable_bundled_fixture("graphql-variables-extensions");
    let workspace = probe_opencollection::load_workspace(&fixture).unwrap();

    window
        .update(cx, |view, window, cx| {
            view.session_store = None;
            view.set_workspace(fixture.clone(), workspace);
            view.apply_structure(
                StructureOperation::CreateRequest {
                    parent: None,
                    index: None,
                    name: "GraphQL with Variables".to_owned(),
                    method: Some("POST".to_owned()),
                    url: Some("https://api.example.com/graphql".to_owned()),
                    settings: None,
                    protocol: RequestProtocol::Graphql,
                    graphql: Some(GraphqlUpdate {
                        query: FieldPatch::Set(
                            "query GetUser($id: Int!) { user(id: $id) { name } }".to_owned(),
                        ),
                        variables: FieldPatch::Set(serde_json::from_str(r#"{"id": 1}"#).unwrap()),
                        operation_name: FieldPatch::Set("GetUser".to_owned()),
                        extensions: FieldPatch::Set(
                            serde_json::from_str(r#"{"persistedQuery":{"version":1}}"#).unwrap(),
                        ),
                    }),
                    update: None,
                },
                window,
                cx,
            );
        })
        .unwrap();
    cx.run_until_parked();

    let key = window
        .update(cx, |view, _, _| {
            let loaded = view.loaded_workspace.as_ref().unwrap();
            loaded.requests().last().unwrap().key()
        })
        .unwrap();

    window
        .update(cx, |view, _, _| {
            let loaded = view.loaded_workspace.as_ref().unwrap();
            let request = loaded.workspace().request(key).unwrap();
            let operation = request.selected_graphql().unwrap().unwrap();
            assert_eq!(operation.operation_name.as_deref(), Some("GetUser"));
            assert_eq!(
                operation
                    .variables
                    .as_ref()
                    .and_then(|vars| vars.get("id"))
                    .and_then(|v| v.as_i64()),
                Some(1)
            );
            assert_eq!(
                operation
                    .extensions
                    .as_ref()
                    .and_then(|ext| ext.get("persistedQuery"))
                    .and_then(|v| v.get("version"))
                    .and_then(|v| v.as_i64()),
                Some(1)
            );
        })
        .unwrap();

    window
        .update(cx, |view, window, cx| {
            view.save_active_editor(window, cx);
        })
        .unwrap();
    cx.run_until_parked();

    let reloaded = probe_opencollection::load_workspace(&fixture).unwrap();
    let request = reloaded
        .workspace()
        .request(reloaded.requests().last().unwrap().key())
        .unwrap();
    let operation = request.selected_graphql().unwrap().unwrap();
    assert_eq!(operation.operation_name.as_deref(), Some("GetUser"));
    assert_eq!(
        operation
            .variables
            .as_ref()
            .and_then(|vars| vars.get("id"))
            .and_then(|v| v.as_i64()),
        Some(1)
    );
    assert_eq!(
        operation
            .extensions
            .as_ref()
            .and_then(|ext| ext.get("persistedQuery"))
            .and_then(|v| v.get("version"))
            .and_then(|v| v.as_i64()),
        Some(1)
    );

    fs::remove_file(fixture).unwrap();
}

fn http_and_graphql_requests(
    cx: &mut TestAppContext,
    fixture: &std::path::Path,
) -> (
    gpui_kit::WindowHandle<ProbeApp>,
    probe_core::RequestKey,
    probe_core::RequestKey,
) {
    cx.update(Theme::init);
    let window = cx.open_window(size(px(900.0), px(640.0)), |window, cx| {
        ProbeApp::new(window, cx)
    });
    let workspace = probe_opencollection::load_workspace(fixture).unwrap();

    window
        .update(cx, |view, _, _| {
            view.session_store = None;
            view.set_workspace(fixture.to_path_buf(), workspace);
        })
        .unwrap();
    for (name, method, url, protocol) in [
        (
            "HTTP",
            "GET",
            "https://api.example.com",
            RequestProtocol::Http,
        ),
        (
            "GraphQL",
            "POST",
            "https://api.example.com/graphql",
            RequestProtocol::Graphql,
        ),
    ] {
        window
            .update(cx, |view, window, cx| {
                view.apply_structure(
                    StructureOperation::CreateRequest {
                        parent: None,
                        index: None,
                        name: name.to_owned(),
                        method: Some(method.to_owned()),
                        url: Some(url.to_owned()),
                        settings: None,
                        protocol,
                        graphql: None,
                        update: None,
                    },
                    window,
                    cx,
                );
            })
            .unwrap();
        cx.run_until_parked();
    }

    let (http_key, graphql_key) = window
        .update(cx, |view, _, _| {
            let requests = view.loaded_workspace.as_ref().unwrap().requests();
            (
                requests[requests.len() - 2].key(),
                requests.last().unwrap().key(),
            )
        })
        .unwrap();

    (window, http_key, graphql_key)
}

#[gpui_kit::test]
fn selecting_request_resets_unavailable_editor_section(cx: &mut TestAppContext) {
    let fixture = writable_bundled_fixture("graphql-section-remap");
    let (window, http_key, graphql_key) = http_and_graphql_requests(cx, &fixture);

    window
        .update(cx, |view, _, cx| {
            view.request_editor
                .set_section(http_key, EditorSection::Body);
            view.select_request(graphql_key, cx);
            assert_eq!(
                view.request_editor
                    .section(view.shell.active_tab().unwrap()),
                EditorSection::Path
            );

            view.request_editor
                .set_section(graphql_key, EditorSection::GraphqlExtensions);
            view.select_request(http_key, cx);
            assert_eq!(
                view.request_editor
                    .section(view.shell.active_tab().unwrap()),
                EditorSection::Body
            );
            view.select_request(graphql_key, cx);
            assert_eq!(
                view.request_editor.section(graphql_key),
                EditorSection::GraphqlExtensions
            );
        })
        .unwrap();

    fs::remove_file(fixture).unwrap();
}

#[gpui_kit::test]
fn closing_graphql_tab_resets_unavailable_editor_section(cx: &mut TestAppContext) {
    let fixture = writable_bundled_fixture("graphql-section-remap-close-tab");
    let (window, http_key, graphql_key) = http_and_graphql_requests(cx, &fixture);

    window
        .update(cx, |view, _, cx| {
            view.select_request(http_key, cx);
            view.select_request(graphql_key, cx);
            view.request_editor
                .set_section(graphql_key, EditorSection::GraphqlVariables);
            assert_eq!(view.shell.active_tab(), Some(graphql_key));

            view.close_tab_now(graphql_key, cx);
            assert_eq!(view.shell.active_tab(), Some(http_key));
            assert_eq!(
                view.request_editor
                    .section(view.shell.active_tab().unwrap()),
                EditorSection::Path
            );

            view.select_request(graphql_key, cx);
            view.request_editor
                .set_section(graphql_key, EditorSection::GraphqlExtensions);
            view.close_other_tabs_now(http_key, cx);
            assert_eq!(view.shell.active_tab(), Some(http_key));
            assert_eq!(
                view.request_editor
                    .section(view.shell.active_tab().unwrap()),
                EditorSection::Path
            );
        })
        .unwrap();

    fs::remove_file(fixture).unwrap();
}

#[gpui_kit::test]
fn desktop_body_variants_preserve_edits_save_unknown_yaml_and_handle_invalid_selection(
    cx: &mut TestAppContext,
) {
    cx.update(Theme::init);
    cx.update(bind_platform_hotkeys);
    let window = cx.open_window(size(px(1100.0), px(720.0)), |window, cx| {
        ProbeApp::new(window, cx)
    });
    let fixture = writable_bundled_fixture("desktop-body-variants");
    fs::write(
        &fixture,
        concat!(
            "opencollection: 1.0.0\ninfo: { name: Variants }\nbundled: true\nitems:\n",
            "  - info: { name: HttpReq, type: http }\n    http:\n      method: POST\n",
            "      url: https://example.com/http\n      body:\n",
            "        type: json\n        data: '{\"orig\":1}'\n        x-single: keep\n",
            "  - info: { name: GraphqlReq, type: graphql }\n    graphql:\n      method: POST\n",
            "      url: https://example.com/graphql\n      body:\n",
            "        - title: One\n          selected: true\n          body: { query: 'query One { one }' }\n",
            "        - title: Two\n          selected: true\n          body: { query: 'query Two { two }' }\n",
        ),
    )
    .unwrap();
    let workspace = probe_opencollection::load_workspace(&fixture).unwrap();
    let (http_key, graphql_key) = window
        .update(cx, |view, _, cx| {
            view.session_store = None;
            let http = workspace.requests()[0].key();
            let gql = workspace.requests()[1].key();
            view.set_workspace(fixture.clone(), workspace);
            view.select_request(http, cx);
            view.request_editor.set_section(http, EditorSection::Body);
            cx.notify();
            (http, gql)
        })
        .unwrap();
    cx.run_until_parked();

    // Single-body HTTP request keeps the Add Variant button visible and no variant selector.
    {
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("body-variant-add-first").is_some());
        assert!(
            visual
                .debug_bounds("body-variant-selector-trigger")
                .is_none()
        );
    }

    // Create first variant through dialog, preserving original single body as "JSON".
    window
        .update(cx, |view, window, cx| {
            view.open_create_variant_dialog(http_key, window, cx);
            view.variant_dialog.as_mut().unwrap().title = "Payload Text".into();
            view.submit_variant_dialog(window, cx);
            view.change_body_kind(http_key, BodyEditorKind::Text, cx);
            view.edit_request(
                http_key,
                |request| {
                    *crate::request_editor::raw_body_mut(request).unwrap() = "unsaved-text".into();
                },
                cx,
            );
            // Switch back to preserved variant 0 and verify unsaved edit in variant 1 survives.
            view.select_body_variant(http_key, 0, cx);
            view.select_body_variant(http_key, 1, cx);
            view.save_active_editor(window, cx);
        })
        .unwrap();
    cx.run_until_parked();

    // Reload and verify order, titles, body types, content, and unknown YAML survived.
    let saved = fs::read_to_string(&fixture).unwrap();
    assert!(saved.contains("x-single: keep"));
    let reloaded = probe_opencollection::load_workspace(&fixture).unwrap();
    let http_req = reloaded
        .workspace()
        .request(reloaded.request_key("items/0").unwrap())
        .unwrap();
    let probe_core::RequestBody::Variants(variants) = http_req.http_body().unwrap() else {
        panic!("expected variants after reload");
    };
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0].title, "JSON");
    assert!(!variants[0].selected);
    assert_eq!(variants[1].title, "Payload Text");
    assert!(variants[1].selected);
    assert_eq!(
        http_req.selected_http_body().unwrap(),
        Some(&probe_core::Body::Raw(probe_core::RawBody {
            kind: probe_core::RawBodyKind::Text,
            data: "unsaved-text".into(),
        }))
    );

    {
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        let selector = visual
            .debug_bounds("body-variant-selector-trigger")
            .unwrap();
        visual.simulate_click(selector.center(), Modifiers::default());
        visual.run_until_parked();
        assert!(
            visual
                .debug_bounds("body-variant-selector-item-1")
                .is_some()
        );
        assert!(
            visual
                .debug_bounds("body-variant-selector-action-0")
                .is_none()
        );
    }
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    {
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("body-variant-add-first").is_none());
        let actions = visual.debug_bounds("body-variant-actions-trigger").unwrap();
        visual.simulate_click(actions.center(), Modifiers::default());
        visual.run_until_parked();
        assert!(
            visual
                .debug_bounds("body-variant-selector-item-1")
                .is_none()
        );
        let add = visual
            .debug_bounds("body-variant-actions-action-0")
            .unwrap();
        visual.simulate_click(add.center(), Modifiers::default());
        visual.run_until_parked();
    }
    window
        .update(cx, |view, window, cx| {
            assert!(matches!(
                view.variant_dialog.as_ref().map(|dialog| &dialog.mode),
                Some(crate::app::dialogs::VariantDialogMode::Create { .. })
            ));
            view.close_variant_dialog(window, cx);
            view.request_delete_body_variant(http_key, 1, window, cx);
            view.submit_application_dialog_destructive(window, cx);
        })
        .unwrap();
    cx.run_until_parked();
    {
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        assert!(
            visual
                .debug_bounds("body-variant-selector-trigger")
                .is_none()
        );
        assert!(visual.debug_bounds("body-variant-name").is_some());
        assert!(
            visual
                .debug_bounds("body-variant-actions-trigger")
                .is_some()
        );
    }
    assert_eq!(fs::read_to_string(&fixture).unwrap(), saved);

    // Invalid imported GraphQL selection renders warning banner without modifying saved YAML.
    let before_gql = fs::read_to_string(&fixture).unwrap();
    window
        .update(cx, |view, _, cx| {
            view.select_request(graphql_key, cx);
            view.request_editor
                .set_section(graphql_key, EditorSection::GraphqlQuery);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    {
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        assert!(
            visual
                .debug_bounds("body-variant-invalid-selection")
                .is_some()
        );
        assert!(
            visual
                .debug_bounds("body-variant-selector-trigger")
                .is_some()
        );
    }
    assert_eq!(fs::read_to_string(&fixture).unwrap(), before_gql);

    // Selecting a variant explicitly fixes the selection and dismisses the warning banner.
    window
        .update(cx, |view, window, cx| {
            view.select_body_variant(graphql_key, 1, cx);
            view.save_active_editor(window, cx);
        })
        .unwrap();
    cx.run_until_parked();
    {
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        assert!(
            visual
                .debug_bounds("body-variant-invalid-selection")
                .is_none()
        );
    }
    let reloaded_after_fix = probe_opencollection::load_workspace(&fixture).unwrap();
    let gql_req = reloaded_after_fix
        .workspace()
        .request(reloaded_after_fix.request_key("items/1").unwrap())
        .unwrap();
    assert_eq!(
        gql_req
            .selected_graphql()
            .unwrap()
            .unwrap()
            .query
            .as_deref(),
        Some("query Two { two }")
    );

    fs::remove_file(fixture).unwrap();
}

#[gpui_kit::test]
fn reordering_equal_variants_saves_their_yaml_metadata_order(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    cx.update(bind_platform_hotkeys);
    let window = cx.open_window(size(px(1100.0), px(720.0)), |window, cx| {
        ProbeApp::new(window, cx)
    });
    let fixture = writable_bundled_fixture("desktop-equal-variants");
    fs::write(
        &fixture,
        concat!(
            "opencollection: 1.0.0\ninfo: { name: Variants }\nbundled: true\nitems:\n",
            "  - info: { name: GraphqlReq, type: graphql }\n    graphql:\n      method: POST\n",
            "      url: https://example.com/graphql\n      body:\n",
            "        - { title: Active, selected: true, body: { query: 'query { a }' } }\n",
            "        - { title: Alternate, x-extra: first, body: { query: 'query { b }' } }\n",
            "        - { title: Alternate, x-extra: second, body: { query: 'query { b }' } }\n",
        ),
    )
    .unwrap();
    let workspace = probe_opencollection::load_workspace(&fixture).unwrap();
    let key = workspace.request_key("items/0").unwrap();
    window
        .update(cx, |view, window, cx| {
            view.session_store = None;
            view.set_workspace(fixture.clone(), workspace);
            view.select_request(key, cx);
            view.reorder_body_variant(key, 1, 2, cx);
            assert_eq!(view.dirty_keys(), vec![key]);
            view.save_active_editor(window, cx);
        })
        .unwrap();
    cx.run_until_parked();

    let saved = fs::read_to_string(&fixture).unwrap();
    assert!(saved.find("x-extra: second").unwrap() < saved.find("x-extra: first").unwrap());
    window
        .update(cx, |view, _, _| assert!(!view.request_is_dirty(key)))
        .unwrap();
    fs::remove_file(fixture).unwrap();
}

#[gpui_kit::test]
fn desktop_variant_hygiene_restore_discard_reload_and_empty_recovery(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    cx.update(bind_platform_hotkeys);
    let window = cx.open_window(size(px(1100.0), px(720.0)), |window, cx| {
        ProbeApp::new(window, cx)
    });
    let fixture = writable_bundled_fixture("desktop-variant-hygiene");
    fs::write(
        &fixture,
        concat!(
            "opencollection: 1.0.0\ninfo: { name: Hygiene }\nbundled: true\nitems:\n",
            "  - info: { name: GqlVariants, type: graphql }\n    graphql:\n      method: POST\n",
            "      url: https://example.com/graphql\n      body:\n",
            "        - title: One\n          selected: true\n          body:\n            query: 'query One { one }'\n            variables: '{\"a\":1}'\n",
            "        - title: Two\n          body:\n            query: 'query Two { two }'\n            variables: '{\"b\":2}'\n",
            "  - info: { name: EmptyHttp, type: http }\n    http:\n      method: POST\n",
            "      url: https://example.com/empty\n      body: []\n",
        ),
    )
    .unwrap();
    let workspace = probe_opencollection::load_workspace(&fixture).unwrap();

    // 1. Session restore initializes active_variant_id without calling select_request,
    //    and incomplete GraphQL variables JSON survives switching variants and back.
    let gql_key = window
        .update(cx, |view, _, cx| {
            view.session_store = None;
            let gql = workspace.request_key("items/0").unwrap();
            let ws_state = crate::session::WorkspaceSessionState {
                ordered_tabs: Some(vec![crate::session::TabLocator::Request(
                    "items/0".to_owned(),
                )]),
                active_open_tab: Some(crate::session::TabLocator::Request("items/0".to_owned())),
                ..Default::default()
            };
            view.session.workspaces.insert(fixture.clone(), ws_state);
            view.set_workspace(fixture.clone(), workspace);
            view.restore_shell_state(cx);
            assert!(view.request_editor.active_variant_id(gql).is_some());
            view.request_editor
                .set_section(gql, EditorSection::GraphqlVariables);
            cx.notify();
            gql
        })
        .unwrap();
    cx.run_until_parked();

    let vars_editor = window
        .update(cx, |view, window, cx| {
            let editor = view
                .request_editor
                .editor(gql_key, "graphql-variables")
                .editor(cx);
            editor.update(cx, |e, cx| e.focus(window, cx));
            editor
        })
        .unwrap();
    cx.simulate_input(window.into(), "{incomplete");
    cx.run_until_parked();
    let typed = vars_editor.read_with(cx, |e, _| e.value());
    assert!(typed.contains("{incomplete"));
    window
        .update(cx, |view, _, cx| {
            view.select_body_variant(gql_key, 1, cx);
            view.select_body_variant(gql_key, 0, cx);
        })
        .unwrap();
    cx.run_until_parked();
    let restored = window
        .update(cx, |view, _, cx| {
            view.request_editor
                .editor(gql_key, "graphql-variables")
                .editor(cx)
                .read(cx)
                .value()
        })
        .unwrap();
    assert_eq!(restored, typed);

    // 2. Discard resets variant_tracks, origins, and editors back to saved baseline.
    window
        .update(cx, |view, _, cx| {
            let req = view
                .loaded_workspace
                .as_mut()
                .unwrap()
                .request_mut(gql_key)
                .unwrap();
            view.request_editor
                .reorder_body_variant(gql_key, req, 1, 0)
                .unwrap();
            view.discard_dirty_requests(&[gql_key]);
            let saved = view.persistence.saved_request(gql_key).unwrap().clone();
            let update = probe_core::RequestUpdate {
                graphql_body: probe_core::FieldPatch::Set(saved.graphql().unwrap().clone()),
                ..Default::default()
            };
            let (_, origins) = view
                .request_editor
                .variant_origins_for_update(gql_key, &update);
            assert_eq!(
                origins,
                Some(probe_core::VariantOrigins::FromVariants(vec![
                    Some(0),
                    Some(1),
                ]))
            );
            cx.notify();
        })
        .unwrap();

    // 3. Reload remaps confirmation dialogs on unchanged body and dismisses on body change.
    window
        .update(cx, |view, window, cx| {
            view.open_create_variant_dialog(gql_key, window, cx);
            assert!(view.variant_dialog.is_some());
            view.show_application_dialog(
                ApplicationDialog::DeleteBodyVariant {
                    key: gql_key,
                    index: 0,
                    title: "One".into(),
                    detail: "test".into(),
                },
                window,
                cx,
            );
            // Opening an ApplicationDialog must close VariantDialog rather than stacking.
            assert!(view.variant_dialog.is_none());
            view.enqueue_application_dialog(ApplicationDialog::CollapseBodyVariants {
                key: gql_key,
                detail: "test".into(),
            });
            let fresh = probe_opencollection::load_workspace(&fixture).unwrap();
            let expected_new = fresh.request_key("items/0").unwrap();
            view.apply_reconciled_workspace(reconciled_workspace(fresh), cx);
            assert!(matches!(
                view.application_dialog,
                Some(ApplicationDialog::DeleteBodyVariant { key, .. }) if key == expected_new
            ));
            assert!(matches!(
                view.pending_application_dialogs.front(),
                Some(ApplicationDialog::CollapseBodyVariants { key, .. }) if *key == expected_new
            ));

            // Changed variant structure dismisses stale confirmation dialogs.
            let mut changed = probe_opencollection::load_workspace(&fixture).unwrap();
            let new_key = changed.request_key("items/0").unwrap();
            changed.request_mut(new_key).unwrap().kind = probe_core::RequestKind::Graphql {
                body: Some(probe_core::GraphqlBody::Single(
                    probe_core::GraphqlOperation::default(),
                )),
            };
            view.apply_reconciled_workspace(reconciled_workspace(changed), cx);
            assert!(view.application_dialog.is_none());
            assert!(view.pending_application_dialogs.is_empty());
        })
        .unwrap();

    // 4. Empty variant list (`body: []`) can be recovered via the Create Variant dialog.
    window
        .update(cx, |view, _, cx| {
            let empty_key = view
                .loaded_workspace
                .as_ref()
                .unwrap()
                .request_key("items/1")
                .unwrap();
            view.select_request(empty_key, cx);
            view.request_editor
                .set_section(empty_key, EditorSection::Body);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    {
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        let add = visual.debug_bounds("body-variant-add-first").unwrap();
        visual.simulate_click(add.center(), Modifiers::default());
        visual.run_until_parked();
    }
    window
        .update(cx, |view, window, cx| {
            assert!(view.variant_dialog.is_some());
            view.variant_dialog.as_mut().unwrap().title = "First".into();
            view.submit_variant_dialog(window, cx);
            view.save_active_editor(window, cx);
        })
        .unwrap();
    cx.run_until_parked();
    let reloaded = probe_opencollection::load_workspace(&fixture).unwrap();
    let empty_req = reloaded
        .workspace()
        .request(reloaded.request_key("items/1").unwrap())
        .unwrap();
    let probe_core::RequestBody::Variants(recovered) = empty_req.http_body().unwrap() else {
        panic!("expected recovered HTTP variants");
    };
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].title, "First");
    assert!(recovered[0].selected);

    fs::remove_file(fixture).unwrap();
}
