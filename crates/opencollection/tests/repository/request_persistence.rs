use super::*;

#[test]
fn creates_a_bundled_workspace_from_a_domain_collection_without_overwriting() {
    let path = temporary_path("domain-import.yml");
    let collection = Collection {
        metadata: CollectionMetadata {
            name: Some("Imported Pets".to_owned()),
            ..CollectionMetadata::default()
        },
        items: vec![CollectionItem::Request(Request {
            metadata: ItemMetadata {
                name: Some("List pets".to_owned()),
                ..ItemMetadata::default()
            },
            method: Some("GET".to_owned()),
            url: Some("https://example.com/pets".to_owned()),
            ..Request::default()
        })],
        ..Collection::default()
    };

    let loaded = create_bundled_workspace_from_collection(&path, &collection).unwrap();
    assert_eq!(loaded.workspace().request_count(), 1);
    assert_eq!(
        loaded.workspace().metadata().name.as_deref(),
        Some("Imported Pets")
    );
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("opencollection: 1.0.0"));
    assert!(saved.contains("name: List pets"));

    let error = create_bundled_workspace_from_collection(&path, &collection).unwrap_err();
    assert!(matches!(error, CreateError::AlreadyExists(_)));
    fs::remove_file(path).unwrap();
}

#[test]
fn loads_bundled_file_with_structural_selectors() {
    let loaded = load_workspace(fixture("phase1-bundled.yml"))
        .expect("bundled workspace fixture should load");
    let selectors: Vec<_> = loaded
        .requests()
        .iter()
        .map(|request| request.selector())
        .collect();

    assert_eq!(selectors, ["items/0/items/0", "items/1"]);
    let key = loaded
        .request_key("items/0/items/0")
        .expect("selector should resolve");
    assert_eq!(
        loaded
            .workspace()
            .request(key)
            .and_then(|request| request.metadata.name.as_deref()),
        Some("List pets")
    );
    assert_eq!(loaded.folders()[0].selector(), "items/0");
    assert_eq!(
        loaded.folder_selector(loaded.folders()[0].key()),
        Some("items/0")
    );
}

#[test]
fn loads_unbundled_directory_with_relative_path_selectors() {
    let loaded =
        load_workspace(fixture("unbundled")).expect("unbundled workspace fixture should load");
    let selectors: Vec<_> = loaded
        .requests()
        .iter()
        .map(|request| request.selector())
        .collect();

    assert_eq!(selectors, ["health.yml", "users/list-users.yml"]);
    assert_eq!(loaded.workspace().request_count(), 2);
    assert_eq!(loaded.workspace().folder_count(), 1);
    assert_eq!(loaded.folders()[0].selector(), "users");
    assert_eq!(loaded.folder_key("users"), Some(loaded.folders()[0].key()));
    assert_eq!(loaded.workspace().environments().len(), 1);
    assert_eq!(loaded.workspace().environments()[0].name, "development");
}

#[test]
fn unbundled_loader_preserves_valid_dot_probe_items() {
    let root = temporary_path("dot-probe-items");
    copy_directory(&fixture("phase16-unbundled"), &root);
    let folder = root.join(".probe-visible");
    fs::create_dir(&folder).unwrap();
    fs::write(
        folder.join("folder.yml"),
        "info: { name: Visible folder, type: folder }\n",
    )
    .unwrap();
    fs::write(
        root.join(".probe-visible.yml"),
        "info: { name: Visible request, type: http }\nhttp: { method: GET }\n",
    )
    .unwrap();

    let loaded = load_workspace(&root).unwrap();

    assert_eq!(loaded.workspace().folder_count(), 2);
    assert_eq!(loaded.workspace().request_count(), 4);
    assert!(loaded.folder_key(".probe-visible").is_some());
    assert!(loaded.request_key(".probe-visible.yml").is_some());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn bundled_selectors_include_native_graphql_requests() {
    let loaded = load_workspace(fixture("phase3-bundled-selectors.yml"))
        .expect("bundled selector fixture should load");

    assert_eq!(loaded.requests().len(), 2);
    assert_eq!(loaded.requests()[0].selector(), "items/0");
    assert_eq!(loaded.requests()[1].selector(), "items/1");
}

#[test]
fn loads_bundled_workspace_from_yaml_source() {
    let source = std::fs::read_to_string(fixture("phase1-bundled.yml")).unwrap();
    let loaded = load_workspace_from_str(&source).expect("source workspace should load");

    let selectors: Vec<_> = loaded
        .requests()
        .iter()
        .map(|request| request.selector())
        .collect();
    assert_eq!(selectors, ["items/0/items/0", "items/1"]);
}

#[test]
fn bundled_update_save_reload_preserves_unknown_fields() {
    let path = temporary_path("bundled.yml");
    fs::copy(fixture("phase1-round-trip.yml"), &path).unwrap();
    let mut loaded = load_workspace(&path).expect("workspace should load");

    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                method: FieldPatch::Set("PUT".to_owned()),
                url: FieldPatch::Set("https://api.example.com/pets/42".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .expect("request should save");
    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                name: Some("Replace pet".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .expect("a second update should use the refreshed source snapshot");

    let reloaded = load_workspace(&path).expect("saved workspace should reload");
    let key = reloaded.request_key("items/0").unwrap();
    let request = reloaded.workspace().request(key).unwrap();
    assert_eq!(request.metadata.name.as_deref(), Some("Replace pet"));
    assert_eq!(request.method.as_deref(), Some("PUT"));
    assert_eq!(
        request.url.as_deref(),
        Some("https://api.example.com/pets/42")
    );

    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("vendor.example"));
    assert!(saved.contains("description: Creates a pet"));
    assert!(saved.contains("runtime:"));
    assert!(saved.contains("encodeUrl: true"));
    fs::remove_file(path).unwrap();
}

#[test]
fn supported_edit_preserves_unsupported_projection_and_diagnostics() {
    let path = temporary_path("unsupported-projection.yml");
    fs::copy(fixture("unsupported-projection.yml"), &path).unwrap();
    let mut expected: serde_yaml_ng::Value =
        serde_yaml_ng::from_slice(&fs::read(&path).unwrap()).unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    let diagnostics = loaded.diagnostics().to_vec();
    assert_eq!(diagnostics.len(), 5);

    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                url: FieldPatch::Set("https://example.com/new".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    assert_eq!(loaded.diagnostics(), diagnostics);

    let reloaded = load_workspace(&path).unwrap();
    assert_eq!(reloaded.diagnostics(), diagnostics);
    assert_eq!(reloaded.workspace().request_count(), 2);
    let key = reloaded.request_key("items/0").unwrap();
    assert_eq!(
        reloaded.workspace().request(key).unwrap().url.as_deref(),
        Some("https://example.com/new")
    );
    let saved: serde_yaml_ng::Value = serde_yaml_ng::from_slice(&fs::read(&path).unwrap()).unwrap();
    expected["items"][0]["http"]["url"] =
        serde_yaml_ng::Value::String("https://example.com/new".to_owned());
    assert_eq!(saved, expected);
    fs::remove_file(path).unwrap();
}

#[test]
fn request_saves_refresh_diagnostics_before_reloading() {
    let bundled = temporary_path("unsupported-body-bundled.yml");
    fs::copy(fixture("unsupported-projection.yml"), &bundled).unwrap();
    let mut loaded = load_workspace(&bundled).unwrap();
    assert!(
        loaded
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.path == "items/1/http/body/type")
    );
    loaded
        .update_request(
            "items/1",
            &RequestUpdate {
                body: FieldPatch::Clear,
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    assert!(
        !loaded
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.path == "items/1/http/body/type")
    );
    assert_eq!(
        loaded.diagnostics(),
        load_workspace(&bundled).unwrap().diagnostics()
    );
    fs::remove_file(bundled).unwrap();

    let root = temporary_path("unsupported-prepared-unbundled");
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("opencollection.yml"),
        "opencollection: 1.0.0\ninfo:\n  name: Future collection\nbundled: false\n",
    )
    .unwrap();
    fs::write(root.join("future.yml"), "info:\n  name: Future request\n  type: http\nhttp:\n  method: POST\n  url: https://example.com\n  body:\n    type: binary-stream\n    data: opaque\n  auth:\n    type: bearer\n    token: available\n    futureProperty: retained\n").unwrap();
    let mut loaded = load_workspace(&root).unwrap();
    assert_eq!(loaded.diagnostics().len(), 2);
    let prepared = loaded
        .prepare_request_save(
            "future.yml",
            RequestUpdate {
                body: FieldPatch::Clear,
                authentication: FieldPatch::Clear,
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    loaded
        .complete_request_save(prepared.execute().unwrap())
        .unwrap();
    assert!(loaded.diagnostics().is_empty());
    assert_eq!(
        loaded.diagnostics(),
        load_workspace(&root).unwrap().diagnostics()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unbundled_diagnostics_use_workspace_relative_paths() {
    let root = temporary_path("unsupported-unbundled");
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("opencollection.yml"),
        "opencollection: 1.0.0\ninfo:\n  name: Future collection\nbundled: false\n",
    )
    .unwrap();
    fs::write(
        root.join("future.yml"),
        "info:\n  name: Future item\n  type: grpc\ngrpc:\n  url: grpc://example.com\n",
    )
    .unwrap();

    let loaded = load_workspace(&root).unwrap();
    assert_eq!(loaded.workspace().request_count(), 0);
    assert_eq!(loaded.diagnostics().len(), 1);
    assert_eq!(loaded.diagnostics()[0].path, "future.yml/item/info/type");
    assert_eq!(
        loaded.diagnostics()[0].item_name.as_deref(),
        Some("Future item")
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn bundled_graphql_update_save_reload_remains_native() {
    let path = temporary_path("graphql-bundled.yml");
    fs::copy(fixture("graphql-http.yml"), &path).unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    let variables = serde_json::json!({"includeName": true})
        .as_object()
        .cloned()
        .unwrap();

    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                graphql: Some(probe_core::GraphqlUpdate {
                    query: FieldPatch::Set("query Viewer { viewer { login } }".to_owned()),
                    variables: FieldPatch::Set(variables.clone()),
                    operation_name: FieldPatch::Set("Viewer".to_owned()),
                    ..probe_core::GraphqlUpdate::default()
                }),
                ..RequestUpdate::default()
            },
        )
        .unwrap();

    let reloaded = load_workspace(&path).unwrap();
    let request = reloaded
        .workspace()
        .request(reloaded.request_key("items/0").unwrap())
        .unwrap();
    let graphql = request.selected_graphql().unwrap().unwrap();
    assert_eq!(graphql.variables.as_ref(), Some(&variables));
    assert_eq!(graphql.operation_name.as_deref(), Some("Viewer"));
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("type: graphql"));
    assert!(saved.contains("graphql:"));
    assert!(!saved.contains("type: http"));
    fs::remove_file(path).unwrap();
}

#[test]
fn bundled_graphql_optional_fields_clear_on_save_and_reload() {
    let path = temporary_path("graphql-clears.yml");
    fs::copy(fixture("graphql-http.yml"), &path).unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                method: FieldPatch::Clear,
                url: FieldPatch::Clear,
                graphql: Some(probe_core::GraphqlUpdate {
                    query: FieldPatch::Clear,
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
    let reloaded = load_workspace(&path).unwrap();
    let request = reloaded
        .workspace()
        .request(reloaded.request_key("items/0").unwrap())
        .unwrap();
    assert_eq!(request.method, None);
    assert_eq!(request.url, None);
    assert_eq!(request.selected_graphql().unwrap().unwrap().query, None);
    fs::remove_file(path).unwrap();
}

#[test]
fn unbundled_graphql_update_save_reload_preserves_extensions() {
    let root = temporary_path("graphql-unbundled");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("opencollection.yml"),
        "opencollection: 1.0.0\ninfo: { name: GraphQL }\nbundled: false\n",
    )
    .unwrap();
    fs::write(
        root.join("viewer.yml"),
        concat!(
            "info: { name: Viewer, type: graphql }\ngraphql:\n  method: POST\n  body:\n",
            "    query: 'query Viewer { viewer { login } }'\n",
            "    variables: '{\"old\":true}'\n",
            "x-vendor: preserved\n",
        ),
    )
    .unwrap();
    let mut loaded = load_workspace(&root).unwrap();
    let extensions = serde_json::json!({"persistedQuery": {"version": 1}})
        .as_object()
        .cloned()
        .unwrap();
    loaded
        .update_request(
            "viewer.yml",
            &RequestUpdate {
                graphql: Some(probe_core::GraphqlUpdate {
                    operation_name: FieldPatch::Set("Viewer".to_owned()),
                    extensions: FieldPatch::Set(extensions.clone()),
                    ..probe_core::GraphqlUpdate::default()
                }),
                ..RequestUpdate::default()
            },
        )
        .unwrap();

    let reloaded = load_workspace(&root).unwrap();
    let request = reloaded
        .workspace()
        .request(reloaded.request_key("viewer.yml").unwrap())
        .unwrap();
    let graphql = request.selected_graphql().unwrap().unwrap();
    assert_eq!(graphql.operation_name.as_deref(), Some("Viewer"));
    assert_eq!(graphql.extensions.as_ref(), Some(&extensions));
    let saved = fs::read_to_string(root.join("viewer.yml")).unwrap();
    assert!(saved.contains("x-vendor: preserved"));
    assert!(saved.contains("type: graphql"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn desktop_editable_fields_survive_a_prepared_save_and_reload() {
    let path = temporary_path("desktop-fields.yml");
    fs::copy(fixture("phase1-round-trip.yml"), &path).unwrap();
    let mut loaded = load_workspace(&path).expect("workspace should load");
    let mut properties = std::collections::BTreeMap::new();
    properties.insert(
        "username".to_owned(),
        AuthenticationValue::String("probe".to_owned()),
    );
    let update = RequestUpdate {
        method: FieldPatch::Set("PATCH".to_owned()),
        url: FieldPatch::Set("https://api.example.com/pets/42".to_owned()),
        headers: Some(vec![Header {
            name: "X-Probe".to_owned(),
            value: "desktop".to_owned(),
            disabled: true,
        }]),
        query_parameters: Some(vec![QueryParameter {
            name: "preview".to_owned(),
            value: "true".to_owned(),
            disabled: false,
        }]),
        path_parameters: Some(vec![QueryParameter {
            name: "petId".to_owned(),
            value: "42".to_owned(),
            disabled: false,
        }]),
        body: FieldPatch::Set(RequestBody::Single(Body::FormUrlEncoded(vec![FormField {
            name: "name".to_owned(),
            value: "Milo".to_owned(),
            disabled: false,
        }]))),
        authentication: FieldPatch::Set(Authentication {
            kind: AuthenticationKind::Basic,
            properties,
        }),
        ..RequestUpdate::default()
    };

    let prepared = loaded
        .prepare_request_save("items/0", update)
        .expect("save should prepare");
    let completed = prepared.execute().expect("save should execute");
    loaded.complete_request_save(completed).unwrap();

    let reloaded = load_workspace(&path).expect("saved workspace should reload");
    let request = reloaded
        .workspace()
        .request(reloaded.request_key("items/0").unwrap())
        .unwrap();
    assert_eq!(request.method.as_deref(), Some("PATCH"));
    assert_eq!(request.headers[0].name, "X-Probe");
    assert!(request.headers[0].disabled);
    assert_eq!(request.query_parameters[0].name, "preview");
    assert_eq!(request.path_parameters[0].name, "petId");
    assert_eq!(request.path_parameters[0].value, "42");
    assert!(matches!(
        request.http_body(),
        Some(RequestBody::Single(Body::FormUrlEncoded(_)))
    ));
    assert_eq!(
        request.authentication.as_ref().map(|auth| &auth.kind),
        Some(&AuthenticationKind::Basic)
    );

    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("vendor.example"));
    assert!(saved.contains("description: Payload media type"));
    fs::remove_file(path).unwrap();
}

#[test]
fn clearing_body_and_authentication_preserves_unrelated_yaml() {
    let path = temporary_path("clear-body-auth.yml");
    fs::copy(fixture("phase1-round-trip.yml"), &path).unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    let saved = loaded
        .prepare_request_save(
            "items/0",
            RequestUpdate {
                body: FieldPatch::Clear,
                authentication: FieldPatch::Clear,
                ..RequestUpdate::default()
            },
        )
        .unwrap()
        .execute()
        .unwrap();
    loaded.complete_request_save(saved).unwrap();

    let reloaded = load_workspace(&path).unwrap();
    let request = reloaded
        .workspace()
        .request(reloaded.request_key("items/0").unwrap())
        .unwrap();
    assert!(request.http_body().is_none());
    assert!(request.authentication.is_none());
    let yaml = fs::read_to_string(&path).unwrap();
    assert!(yaml.contains("vendor.example"));
    assert!(yaml.contains("Request origin"));
    assert!(yaml.contains("expect(res.status)"));
    fs::remove_file(path).unwrap();
}

#[test]
fn every_supported_body_and_authentication_shape_survives_desktop_style_saves() {
    let path = temporary_path("desktop-body-shapes.yml");
    fs::copy(fixture("phase1-bodies-auth-environments.yml"), &path).unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    let snapshots: Vec<_> = loaded
        .requests()
        .iter()
        .map(|located| {
            (
                located.selector().to_owned(),
                loaded.workspace().request(located.key()).unwrap().clone(),
            )
        })
        .collect();

    for (selector, request) in &snapshots {
        let update = RequestUpdate {
            method: FieldPatch::from_optional(request.method.clone()),
            url: FieldPatch::from_optional(request.url.clone()),
            headers: Some(request.headers.clone()),
            query_parameters: Some(request.query_parameters.clone()),
            path_parameters: Some(request.path_parameters.clone()),
            body: FieldPatch::from_optional(request.http_body().cloned()),
            authentication: FieldPatch::from_optional(request.authentication.clone()),
            ..RequestUpdate::default()
        };
        let saved = loaded
            .prepare_request_save(selector, update)
            .unwrap()
            .execute()
            .unwrap();
        loaded.complete_request_save(saved).unwrap();
    }

    let reloaded = load_workspace(&path).unwrap();
    for (selector, expected) in snapshots {
        let actual = reloaded
            .workspace()
            .request(reloaded.request_key(&selector).unwrap())
            .unwrap();
        assert_eq!(actual, &expected, "request {selector} changed after save");
    }
    fs::remove_file(path).unwrap();
}

#[test]
fn updates_a_nested_bundled_request_by_structural_locator() {
    let path = temporary_path("nested-bundled.yml");
    fs::copy(fixture("phase1-bundled.yml"), &path).unwrap();
    let mut loaded = load_workspace(&path).expect("workspace should load");

    loaded
        .update_request(
            "items/0/items/0",
            &RequestUpdate {
                url: FieldPatch::Set("https://api.example.com/v2/pets".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .expect("nested request should save");

    let reloaded = load_workspace(&path).expect("saved workspace should reload");
    let key = reloaded.request_key("items/0/items/0").unwrap();
    assert_eq!(
        reloaded
            .workspace()
            .request(key)
            .and_then(|request| request.url.as_deref()),
        Some("https://api.example.com/v2/pets")
    );
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("name: ownerId"));
    assert!(saved.contains("type: path"));
    fs::remove_file(path).unwrap();
}

#[test]
fn unbundled_update_preserves_request_extensions() {
    let root = temporary_path("unbundled");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("opencollection.yml"),
        "opencollection: 1.0.0\ninfo:\n  name: Persistence\nbundled: false\n",
    )
    .unwrap();
    fs::write(
        root.join("health.yml"),
        concat!(
            "info:\n  name: Health\n  type: http\n",
            "http:\n  method: GET\n  url: https://example.com/health\n",
            "extensions:\n  vendor.example:\n    color: blue\n",
        ),
    )
    .unwrap();
    let mut loaded = load_workspace(&root).expect("workspace should load");

    loaded
        .update_request(
            "health.yml",
            &RequestUpdate {
                url: FieldPatch::Set("https://example.com/ready".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .expect("request should save");

    let reloaded = load_workspace(&root).expect("saved workspace should reload");
    let key = reloaded.request_key("health.yml").unwrap();
    assert_eq!(
        reloaded
            .workspace()
            .request(key)
            .and_then(|request| request.url.as_deref()),
        Some("https://example.com/ready")
    );
    let saved = fs::read_to_string(root.join("health.yml")).unwrap();
    assert!(saved.contains("vendor.example"));
    assert!(saved.contains("color: blue"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_to_overwrite_an_externally_modified_document() {
    let path = temporary_path("conflict.yml");
    fs::copy(fixture("phase1-round-trip.yml"), &path).unwrap();
    let mut loaded = load_workspace(&path).expect("workspace should load");
    let mut external = fs::read_to_string(&path).unwrap();
    external.push_str("external: true\n");
    fs::write(&path, &external).unwrap();

    let error = loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                url: FieldPatch::Set("https://should-not-be-written.example".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .expect_err("external modification should be rejected");

    assert!(matches!(error, SaveError::ConcurrentModification(_)));
    assert_eq!(fs::read_to_string(&path).unwrap(), external);
    let key = loaded.request_key("items/0").unwrap();
    assert_eq!(
        loaded
            .workspace()
            .request(key)
            .and_then(|request| request.url.as_deref()),
        Some("https://should-not-be-written.example")
    );
    fs::remove_file(path).unwrap();
}

#[test]
fn independently_loaded_writers_detect_the_first_save() {
    let path = temporary_path("two-writers.yml");
    fs::copy(fixture("phase1-round-trip.yml"), &path).unwrap();
    let mut first = load_workspace(&path).unwrap();
    let mut second = load_workspace(&path).unwrap();

    first
        .update_request(
            "items/0",
            &RequestUpdate {
                name: Some("First writer".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let error = second
        .update_request(
            "items/0",
            &RequestUpdate {
                name: Some("Second writer".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap_err();

    assert!(matches!(error, SaveError::ConcurrentModification(_)));
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("name: First writer")
    );
    fs::remove_file(path).unwrap();
}

#[cfg(unix)]
#[test]
fn bundled_update_preserves_a_symlink_and_updates_its_target() {
    use std::os::unix::fs::symlink;

    let target = temporary_path("symlink-target.yml");
    let link = temporary_path("symlink.yml");
    fs::copy(fixture("phase1-round-trip.yml"), &target).unwrap();
    symlink(&target, &link).unwrap();
    let mut loaded = load_workspace(&link).unwrap();

    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                name: Some("Updated through symlink".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap();

    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(
        fs::read_to_string(&target)
            .unwrap()
            .contains("name: Updated through symlink")
    );
    fs::remove_file(link).unwrap();
    fs::remove_file(target).unwrap();
}

#[test]
fn rejects_a_bundled_flag_that_disagrees_with_the_source_kind() {
    let error = load_workspace_from_str(
        "opencollection: 1.0.0\ninfo: { name: Wrong mode }\nbundled: false\n",
    )
    .unwrap_err();

    assert!(matches!(
        error,
        probe_opencollection::LoadError::InvalidMode { .. }
    ));
}

#[test]
fn request_completion_rejects_reloaded_workspace() {
    let path = temporary_path("request-completion-reload.yml");
    fs::copy(fixture("phase1-round-trip.yml"), &path).unwrap();
    let loaded = load_workspace(&path).unwrap();
    let saved = loaded
        .prepare_request_save(
            "items/0",
            RequestUpdate {
                method: FieldPatch::Set("PATCH".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap()
        .execute()
        .unwrap();
    let mut reloaded = load_workspace(&path).unwrap();
    let before = reloaded.diagnostics().to_vec();
    assert!(matches!(
        reloaded.complete_request_save(saved),
        Err(SaveError::CommittedButNotIntegrated)
    ));
    assert_eq!(reloaded.diagnostics(), before);
    fs::remove_file(path).unwrap();
}

#[test]
fn request_completion_cannot_replace_newer_retained_baseline() {
    let path = temporary_path("request-completion-baseline");
    copy_directory(&fixture("unbundled"), &path);
    let mut loaded = load_workspace(&path).unwrap();
    let first = loaded
        .prepare_request_save(
            "health.yml",
            RequestUpdate {
                method: FieldPatch::Set("PATCH".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let second = loaded
        .prepare_request_save(
            "users/list-users.yml",
            RequestUpdate {
                method: FieldPatch::Set("POST".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    loaded
        .complete_request_save(second.execute().unwrap())
        .unwrap();
    let original = fs::read(path.join("health.yml")).unwrap();
    assert!(matches!(first.execute(), Err(SaveError::StaleCompletion)));
    assert_eq!(fs::read(path.join("health.yml")).unwrap(), original);
    assert!(
        loaded
            .prepare_request_save(
                "users/list-users.yml",
                RequestUpdate {
                    method: FieldPatch::Set("PUT".to_owned()),
                    ..RequestUpdate::default()
                },
            )
            .unwrap()
            .execute()
            .is_ok()
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn request_write_committed_before_baseline_advance_is_reported_as_committed() {
    let path = temporary_path("request-committed-before-completion");
    copy_directory(&fixture("unbundled"), &path);
    let mut loaded = load_workspace(&path).unwrap();
    let first = loaded
        .prepare_request_save(
            "health.yml",
            RequestUpdate {
                method: FieldPatch::Set("PATCH".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let second = loaded
        .prepare_request_save(
            "users/list-users.yml",
            RequestUpdate {
                method: FieldPatch::Set("POST".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let committed = first.execute().unwrap();
    loaded
        .complete_request_save(second.execute().unwrap())
        .unwrap();
    assert!(matches!(
        loaded.complete_request_save(committed),
        Err(SaveError::CommittedButNotIntegrated)
    ));
    assert!(
        fs::read_to_string(path.join("health.yml"))
            .unwrap()
            .contains("PATCH")
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn request_save_rejects_a_replaced_workspace_before_writing() {
    let path = temporary_path("request-replaced-before-write");
    copy_directory(&fixture("unbundled"), &path);
    let loaded = load_workspace(&path).unwrap();
    let prepared = loaded
        .prepare_request_save(
            "health.yml",
            RequestUpdate {
                method: FieldPatch::Set("PATCH".to_owned()),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let before = fs::read(path.join("health.yml")).unwrap();
    drop(loaded);
    assert!(matches!(
        prepared.execute(),
        Err(SaveError::StaleCompletion)
    ));
    assert_eq!(fs::read(path.join("health.yml")).unwrap(), before);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn http_body_content_keeps_variant_titles_and_unprojected_siblings() {
    let path = temporary_path("body-content-variants.yml");
    fs::write(
        &path,
        concat!(
            "opencollection: 1.0.0\ninfo: { name: Variants }\nbundled: true\nitems:\n",
            "  - info: { name: Variant body, type: http }\n    http:\n      method: POST\n",
            "      url: https://example.com/variants\n      body:\n",
            "        - title: JSON\n          selected: true\n          body:\n",
            "              type: json\n              data: '{\"enabled\":true}'\n",
            "              x-vendor: keep\n",
            "        - title: Future\n          body:\n",
            "              type: not-real\n              data: keep-future\n",
            "        - title: Text\n          body:\n              type: text\n              data: enabled\n",
        ),
    )
    .unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                body_content: FieldPatch::Set(Body::Raw(probe_core::RawBody {
                    kind: probe_core::RawBodyKind::Text,
                    data: "replaced".to_owned(),
                })),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("title: JSON"));
    assert!(saved.contains("title: Future"));
    assert!(saved.contains("title: Text"));
    assert!(saved.contains("x-vendor: keep"));
    assert!(saved.contains("data: keep-future"));
    assert!(saved.contains("data: enabled"));
    assert!(saved.contains("data: replaced"));
    assert!(!saved.contains("{\"enabled\":true}"));
    let reloaded = load_workspace(&path).unwrap();
    let request = reloaded
        .workspace()
        .request(reloaded.request_key("items/0").unwrap())
        .unwrap();
    let RequestBody::Variants(variants) = request.http_body().unwrap() else {
        panic!("supported variants should reload");
    };
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0].title, "JSON");
    assert!(variants[0].selected);
    assert_eq!(
        variants[0].body,
        Body::Raw(probe_core::RawBody {
            kind: probe_core::RawBodyKind::Text,
            data: "replaced".to_owned(),
        })
    );
    assert_eq!(variants[1].title, "Text");
    assert!(!variants[1].selected);

    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                body_content: FieldPatch::Clear,
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let cleared = fs::read_to_string(&path).unwrap();
    assert!(!cleared.contains("title: JSON"));
    assert!(!cleared.contains("x-vendor: keep"));
}

#[test]
fn http_body_content_refuses_ambiguous_yaml_selection_without_writing() {
    let path = temporary_path("body-content-ambiguous.yml");
    let source = concat!(
        "opencollection: 1.0.0\ninfo: { name: Variants }\nbundled: true\nitems:\n",
        "  - info: { name: Variant body, type: http }\n    http:\n      method: POST\n",
        "      body:\n        - title: JSON\n          selected: true\n",
        "          body: { type: json, data: '{}' }\n",
        "        - title: Future\n          selected: true\n",
        "          body: { type: not-real, data: keep }\n",
    );
    fs::write(&path, source).unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    let error = loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                body_content: FieldPatch::Set(Body::Raw(probe_core::RawBody {
                    kind: probe_core::RawBodyKind::Text,
                    data: "nope".to_owned(),
                })),
                ..RequestUpdate::default()
            },
        )
        .unwrap_err();
    assert!(error.to_string().contains("multiple selected values"));
    assert_eq!(fs::read_to_string(&path).unwrap(), source);
}

#[test]
fn http_body_variant_structural_edits_preserve_unknown_yaml_and_unprojected_siblings() {
    let path = temporary_path("http-variant-structural.yml");
    fs::write(
        &path,
        concat!(
            "opencollection: 1.0.0\ninfo: { name: Variants }\nbundled: true\nitems:\n",
            "  - info: { name: Single, type: http }\n    http:\n      method: POST\n",
            "      url: https://example.com/single\n      body:\n",
            "        type: json\n        data: '{\"orig\":1}'\n        x-single-extra: keep-single\n",
            "  - info: { name: Multi, type: http }\n    http:\n      method: POST\n",
            "      url: https://example.com/multi\n      body:\n",
            "        - title: JSON\n          selected: true\n          x-variant-a: keep-a\n",
            "          body:\n            type: json\n            data: '{\"a\":1}'\n",
            "            x-body-a: keep-body-a\n",
            "        - title: Future\n          body:\n",
            "            type: future-kind\n            data: keep-future\n",
            "        - title: Text\n          x-variant-b: keep-b\n",
            "          body:\n            type: text\n            data: hello\n",
            "            x-body-b: keep-body-b\n",
        ),
    )
    .unwrap();
    let mut loaded = load_workspace(&path).unwrap();

    // Promote single body -> variants, preserving x-single-extra on variant 0.
    let single_body = loaded
        .workspace()
        .request(loaded.request_key("items/0").unwrap())
        .unwrap()
        .selected_http_body()
        .unwrap()
        .unwrap()
        .clone();
    let (promoted_variants, _, _) = probe_core::promote_to_variants::<probe_core::BodyVariant>(
        Some(single_body),
        "JSON",
        "Form",
        Body::FormUrlEncoded(vec![probe_core::FormField {
            name: "k".into(),
            value: "v".into(),
            disabled: false,
        }]),
        None,
        true,
    )
    .unwrap();
    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                body: FieldPatch::Set(RequestBody::Variants(promoted_variants)),
                body_variant_origins: Some(probe_core::VariantOrigins::FromVariants(vec![
                    Some(0),
                    None,
                ])),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let promoted_yaml = fs::read_to_string(&path).unwrap();
    assert!(promoted_yaml.contains("x-single-extra: keep-single"));
    assert!(promoted_yaml.contains("title: Form"));

    // Rename + reorder + change body type on multi while keeping unprojected Future variant.
    let mut variants = match loaded
        .workspace()
        .request(loaded.request_key("items/1").unwrap())
        .unwrap()
        .http_body()
        .unwrap()
    {
        RequestBody::Variants(variants) => variants.clone(),
        _ => unreachable!(),
    };
    probe_core::rename_variant_entry(&mut variants, 0, "JSON Renamed").unwrap();
    variants[0].body = Body::File(vec![probe_core::FileReference {
        file_path: "./payload.bin".into(),
        content_type: "application/octet-stream".into(),
        selected: true,
    }]);
    probe_core::reorder_variant_entry(&mut variants, 1, 0).unwrap();
    loaded
        .update_request(
            "items/1",
            &RequestUpdate {
                body: FieldPatch::Set(RequestBody::Variants(variants)),
                body_variant_origins: Some(probe_core::VariantOrigins::FromVariants(vec![
                    Some(1),
                    Some(0),
                ])),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    let parsed: serde_yaml_ng::Value = serde_yaml_ng::from_str(&saved).unwrap();
    let multi_body = parsed["items"][1]["http"]["body"].as_sequence().unwrap();
    assert_eq!(multi_body.len(), 3);
    assert_eq!(multi_body[0]["title"], "Text");
    assert_eq!(multi_body[0]["x-variant-b"], "keep-b");
    assert_eq!(multi_body[0]["body"]["x-body-b"], "keep-body-b");
    assert_eq!(multi_body[1]["title"], "Future");
    assert_eq!(multi_body[1]["body"]["type"], "future-kind");
    assert_eq!(multi_body[1]["body"]["data"], "keep-future");
    assert_eq!(multi_body[2]["title"], "JSON Renamed");
    assert_eq!(multi_body[2]["x-variant-a"], "keep-a");
    assert_eq!(multi_body[2]["body"]["x-body-a"], "keep-body-a");
    assert_eq!(multi_body[2]["body"]["type"], "file");

    // A collapse cannot silently discard a sibling the editor could not display.
    let collapsed_body = loaded
        .workspace()
        .request(loaded.request_key("items/1").unwrap())
        .unwrap()
        .selected_http_body()
        .unwrap()
        .unwrap()
        .clone();
    let error = loaded
        .update_request(
            "items/1",
            &RequestUpdate {
                body: FieldPatch::Set(RequestBody::Single(collapsed_body)),
                body_variant_origins: Some(probe_core::VariantOrigins::CollapsedFrom(Some(1))),
                ..RequestUpdate::default()
            },
        )
        .unwrap_err();
    assert!(error.to_string().contains("unsupported body variants"));
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);

    let mut loaded = load_workspace(&path).unwrap();
    let RequestBody::Variants(variants) = loaded
        .workspace()
        .request(loaded.request_key("items/0").unwrap())
        .unwrap()
        .http_body()
        .unwrap()
    else {
        panic!("promoted variants should reload");
    };
    let original_body = variants[0].body.clone();
    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                body: FieldPatch::Set(RequestBody::Single(original_body)),
                body_variant_origins: Some(probe_core::VariantOrigins::CollapsedFrom(Some(0))),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let collapsed: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(collapsed["items"][0]["http"]["body"]["type"], "json");
    assert_eq!(
        collapsed["items"][0]["http"]["body"]["x-single-extra"],
        "keep-single"
    );
}

#[test]
fn creating_body_variants_refuses_to_replace_unsupported_selected_bodies() {
    let path = temporary_path("http-variant-unsupported-selected.yml");
    let source = concat!(
        "opencollection: 1.0.0\ninfo: { name: Variants }\nbundled: true\nitems:\n",
        "  - info: { name: OpaqueSingle, type: http }\n    http:\n      method: POST\n",
        "      url: https://example.com/single\n",
        "      body: { type: future-kind, data: preserve }\n",
        "  - info: { name: OpaqueSelected, type: http }\n    http:\n      method: POST\n",
        "      url: https://example.com/variants\n      body:\n",
        "        - title: Future\n          selected: true\n",
        "          body: { type: future-kind, data: preserve }\n",
    );
    fs::write(&path, source).unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    let update = RequestUpdate {
        body: FieldPatch::Set(RequestBody::Variants(vec![probe_core::BodyVariant {
            title: "Supported".into(),
            selected: true,
            body: Body::Raw(probe_core::RawBody {
                kind: probe_core::RawBodyKind::Text,
                data: "new body".into(),
            }),
        }])),
        body_variant_origins: Some(probe_core::VariantOrigins::FromVariants(vec![None])),
        ..RequestUpdate::default()
    };
    for selector in ["items/0", "items/1"] {
        let save = loaded
            .prepare_request_save(selector, update.clone())
            .unwrap();
        let error = save.execute().unwrap_err();
        assert!(error.to_string().contains("unsupported"), "{error}");
        assert_eq!(fs::read_to_string(&path).unwrap(), source);
        let error = loaded.update_request(selector, &update).unwrap_err();
        assert!(error.to_string().contains("unsupported"), "{error}");
        assert_eq!(fs::read_to_string(&path).unwrap(), source);
    }
}

#[test]
fn graphql_variant_structural_edits_preserve_unknown_yaml_and_clear_optional_fields() {
    let path = temporary_path("graphql-variant-structural.yml");
    fs::write(
        &path,
        concat!(
            "opencollection: 1.0.0\ninfo: { name: GraphQL Variants }\nbundled: true\nitems:\n",
            "  - info: { name: Viewer, type: graphql }\n    graphql:\n      method: POST\n",
            "      url: https://example.com/graphql\n      body:\n",
            "        - title: One\n          selected: true\n          x-gql-v1: keep-v1\n",
            "          body:\n            query: 'query One { one }'\n",
            "            variables: '{\"id\":1}'\n            operationName: One\n",
            "            x-gql-b1: keep-b1\n",
            "        - title: Two\n          x-gql-v2: keep-v2\n",
            "          body:\n            query: 'query Two { two }'\n",
            "            x-gql-b2: keep-b2\n",
        ),
    )
    .unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    let mut variants = match loaded
        .workspace()
        .request(loaded.request_key("items/0").unwrap())
        .unwrap()
        .graphql()
        .unwrap()
    {
        probe_core::GraphqlBody::Variants(variants) => variants.clone(),
        _ => unreachable!(),
    };
    probe_core::rename_variant_entry(&mut variants, 0, "Primary").unwrap();
    variants[0].body.variables = None;
    variants[0].body.operation_name = None;
    probe_core::reorder_variant_entry(&mut variants, 1, 0).unwrap();
    probe_core::select_variant_entry(&mut variants, 0).unwrap();
    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                graphql_body: FieldPatch::Set(probe_core::GraphqlBody::Variants(variants)),
                graphql_variant_origins: Some(probe_core::VariantOrigins::FromVariants(vec![
                    Some(1),
                    Some(0),
                ])),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let saved: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let body = saved["items"][0]["graphql"]["body"].as_sequence().unwrap();
    assert_eq!(body[0]["title"], "Two");
    assert_eq!(body[0]["selected"], true);
    assert_eq!(body[0]["x-gql-v2"], "keep-v2");
    assert_eq!(body[0]["body"]["x-gql-b2"], "keep-b2");
    assert_eq!(body[1]["title"], "Primary");
    assert_eq!(body[1]["selected"], false);
    assert_eq!(body[1]["x-gql-v1"], "keep-v1");
    assert_eq!(body[1]["body"]["x-gql-b1"], "keep-b1");
    assert!(body[1]["body"].get("variables").is_none());
    assert!(body[1]["body"].get("operationName").is_none());

    // Collapse to selected variant ("Two", projected index 0).
    let kept = loaded
        .workspace()
        .request(loaded.request_key("items/0").unwrap())
        .unwrap()
        .selected_graphql()
        .unwrap()
        .unwrap()
        .clone();
    loaded
        .update_request(
            "items/0",
            &RequestUpdate {
                graphql_body: FieldPatch::Set(probe_core::GraphqlBody::Single(kept)),
                graphql_variant_origins: Some(probe_core::VariantOrigins::CollapsedFrom(Some(0))),
                ..RequestUpdate::default()
            },
        )
        .unwrap();
    let collapsed: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        collapsed["items"][0]["graphql"]["body"]["x-gql-b2"],
        "keep-b2"
    );
    assert_eq!(
        collapsed["items"][0]["graphql"]["body"]["query"],
        "query Two { two }"
    );
}

#[test]
fn invalid_imported_variant_selections_load_and_allow_unrelated_updates_without_rewriting() {
    let path = temporary_path("invalid-variant-selection.yml");
    let source = concat!(
        "opencollection: 1.0.0\ninfo: { name: Invalid }\nbundled: true\nitems:\n",
        "  - info: { name: Empty, type: http }\n    http:\n      method: POST\n",
        "      url: https://example.com/empty\n      body: []\n",
        "  - info: { name: NoneSelected, type: graphql }\n    graphql:\n      method: POST\n",
        "      url: https://example.com/none\n      body:\n",
        "        - title: One\n          body: { query: 'query { one }' }\n",
        "        - title: Two\n          body: { query: 'query { two }' }\n",
        "  - info: { name: MultiSelected, type: graphql }\n    graphql:\n      method: POST\n",
        "      url: https://example.com/multi\n      body:\n",
        "        - title: One\n          selected: true\n          body: { query: 'query { one }' }\n",
        "        - title: Two\n          selected: true\n          body: { query: 'query { two }' }\n",
    );
    fs::write(&path, source).unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    assert_eq!(
        loaded
            .workspace()
            .request(loaded.request_key("items/0").unwrap())
            .unwrap()
            .http_variant_selection(),
        Some(probe_core::VariantSelectionState::Empty)
    );
    assert_eq!(
        loaded
            .workspace()
            .request(loaded.request_key("items/1").unwrap())
            .unwrap()
            .graphql_variant_selection(),
        Some(probe_core::VariantSelectionState::NoneSelected)
    );
    assert_eq!(
        loaded
            .workspace()
            .request(loaded.request_key("items/2").unwrap())
            .unwrap()
            .graphql_variant_selection(),
        Some(probe_core::VariantSelectionState::MultipleSelected(2))
    );
    // Loading must not touch the file.
    assert_eq!(fs::read_to_string(&path).unwrap(), source);

    // Updating an unrelated field via RequestUpdate::between preserves broken variants verbatim.
    let base = loaded
        .workspace()
        .request(loaded.request_key("items/2").unwrap())
        .unwrap()
        .clone();
    let mut updated = base.clone();
    updated.url = Some("https://example.com/multi-updated".into());
    let patch = probe_core::RequestUpdate::between(Some(&base), &updated).unwrap();
    loaded.update_request("items/2", &patch).unwrap();
    let saved: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let body = saved["items"][2]["graphql"]["body"].as_sequence().unwrap();
    assert_eq!(body.len(), 2);
    assert_eq!(body[0]["selected"], true);
    assert_eq!(body[1]["selected"], true);
}

#[test]
fn locator_lookup_preserves_traversal_and_rejects_foreign_and_detached_keys() {
    for fixture_name in ["phase1-bundled.yml", "breadcrumbs.yml", "unbundled"] {
        let older = load_workspace(fixture(fixture_name)).unwrap();
        let mut loaded = load_workspace(fixture(fixture_name)).unwrap();
        let newer = load_workspace(fixture(fixture_name)).unwrap();
        for located in loaded.requests() {
            assert_eq!(loaded.request_key(located.selector()), Some(located.key()));
            assert_eq!(
                loaded.request_selector(located.key()),
                Some(located.selector())
            );
            assert!(loaded.folder_key(located.selector()).is_none());
        }
        for located in loaded.folders() {
            assert_eq!(loaded.folder_key(located.selector()), Some(located.key()));
            assert_eq!(
                loaded.folder_selector(located.key()),
                Some(located.selector())
            );
            assert!(loaded.request_key(located.selector()).is_none());
        }
        for foreign in [&older, &newer] {
            for located in foreign.requests() {
                assert!(loaded.request_selector(located.key()).is_none());
                assert!(loaded.remove_detached_request(located.key()).is_none());
            }
            for located in foreign.folders() {
                assert!(loaded.folder_selector(located.key()).is_none());
            }
        }
        assert!(loaded.request_key("missing").is_none());
        assert!(loaded.folder_key("missing").is_none());
        let repository_key = loaded.requests()[0].key();
        assert!(loaded.remove_detached_request(repository_key).is_none());
        let draft = loaded.add_detached_request(Request::default());
        assert!(loaded.request_selector(draft).is_none());
        assert!(loaded.remove_detached_request(draft).is_some());
        let replacement = loaded.add_detached_request(Request::default());
        assert_eq!(draft.slot(), replacement.slot());
        assert_ne!(draft.generation(), replacement.generation());
        assert!(loaded.request_selector(draft).is_none());
        assert!(loaded.request_selector(replacement).is_none());
        assert!(loaded.remove_detached_request(draft).is_none());
        assert!(loaded.remove_detached_request(replacement).is_some());
        assert!(loaded.request_selector(repository_key).is_some());
    }
}

#[test]
fn first_body_variant_save_preserves_native_graphql_metadata_and_serializes_bodyless_http() {
    let path = temporary_path("first-body-variant-save.yml");
    fs::write(&path, concat!(
        "opencollection: 1.0.0\ninfo: { name: Variants }\nbundled: true\nitems:\n",
        "  - info: { name: Native, type: graphql }\n    graphql:\n      method: POST\n",
        "      url: https://example.test/graphql\n      body: { query: 'query { a }', x-extra: original }\n",
        "  - info: { name: HTTP, type: http }\n    http:\n      method: POST\n",
        "      url: https://example.test/http\n",
    )).unwrap();
    let loaded = load_workspace(&path).unwrap();
    let original = loaded
        .workspace()
        .request(loaded.request_key("items/0").unwrap())
        .unwrap();
    let mut draft = original.clone();
    let (variants, _, _) = probe_core::promote_to_variants::<probe_core::GraphqlBodyVariant>(
        original.selected_graphql().unwrap().cloned(),
        "Original",
        "Alternate",
        probe_core::GraphqlOperation {
            query: Some("query { b }".into()),
            ..Default::default()
        },
        Some(0),
        true,
    )
    .unwrap();
    draft.kind = probe_core::RequestKind::Graphql {
        body: Some(probe_core::GraphqlBody::Variants(variants)),
    };
    let update = RequestUpdate::between(Some(original), &draft).unwrap();
    let disk_before = fs::read(&path).unwrap();
    let wrong_protocol = loaded
        .prepare_request_save("items/1", update.clone())
        .unwrap();
    assert!(matches!(
        wrong_protocol.execute(),
        Err(SaveError::Protocol(
            probe_core::RequestProtocolError::NotGraphql
        ))
    ));
    assert_eq!(fs::read(&path).unwrap(), disk_before);
    let invalid = RequestUpdate {
        graphql_variant_origins: Some(probe_core::VariantOrigins::FromVariants(vec![Some(0)])),
        ..update.clone()
    };
    let saved = loaded.prepare_request_save("items/0", invalid).unwrap();
    assert!(
        saved
            .execute()
            .unwrap_err()
            .to_string()
            .contains("number of variants")
    );
    assert_eq!(fs::read(&path).unwrap(), disk_before);
    loaded
        .prepare_request_save("items/0", update)
        .unwrap()
        .execute()
        .unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    let body = RequestBody::Variants(vec![probe_core::BodyVariant {
        title: "First".into(),
        selected: true,
        body: Body::Raw(probe_core::RawBody {
            kind: probe_core::RawBodyKind::Text,
            data: "payload".into(),
        }),
    }]);
    loaded
        .update_request(
            "items/1",
            &RequestUpdate {
                body: FieldPatch::Set(body.clone()),
                ..Default::default()
            },
        )
        .unwrap();
    let yaml: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let graphql = &yaml["items"][0]["graphql"]["body"];
    assert!(graphql[0]["body"]["x-extra"].is_null());
    assert_eq!(graphql[1]["body"]["x-extra"], "original");
    let reloaded = load_workspace(&path).unwrap();
    assert_eq!(
        reloaded
            .workspace()
            .request(reloaded.request_key("items/1").unwrap())
            .unwrap()
            .http_body(),
        Some(&body)
    );
    fs::remove_file(path).unwrap();
}

#[test]
fn deleting_a_variant_keeps_opaque_sibling_order_and_nested_form_properties() {
    let path = temporary_path("variant-delete-opaque-siblings.yml");
    fs::write(
        &path,
        concat!(
            "opencollection: 1.0.0\ninfo: { name: Variants }\nbundled: true\nitems:\n",
            "  - info: { name: HTTP, type: http }\n    http:\n      method: POST\n",
            "      url: https://example.test/http\n      body:\n",
            "        - { title: Remove, body: { type: text, data: remove } }\n",
            "        - { title: Opaque A, body: { type: future-a, data: keep-a } }\n",
            "        - title: Form\n          selected: true\n          body:\n",
            "            type: form-urlencoded\n",
            "            data: [{ name: query, value: old, x-extra: keep-field }]\n",
            "        - { title: Opaque B, body: { type: future-b, data: keep-b } }\n",
            "        - { title: Text, body: { type: text, data: keep-text } }\n",
        ),
    )
    .unwrap();
    let mut loaded = load_workspace(&path).unwrap();
    let original = loaded
        .workspace()
        .request(loaded.request_key("items/0").unwrap())
        .unwrap();
    let mut draft = original.clone();
    let Some(RequestBody::Variants(variants)) = draft.http_body_mut() else {
        panic!("expected HTTP variants");
    };
    probe_core::delete_variant_entry(variants, 0).unwrap();
    let Body::FormUrlEncoded(fields) = &mut variants[0].body else {
        panic!("expected form fields");
    };
    fields[0].value = "edited".into();
    let update = RequestUpdate::between(Some(original), &draft).unwrap();
    loaded.update_request("items/0", &update).unwrap();
    let yaml: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let sequence = yaml["items"][0]["http"]["body"].as_sequence().unwrap();
    let titles: Vec<_> = sequence
        .iter()
        .map(|entry| entry["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Opaque A", "Form", "Opaque B", "Text"]);
    assert_eq!(sequence[1]["body"]["data"][0]["value"], "edited");
    assert_eq!(sequence[1]["body"]["data"][0]["x-extra"], "keep-field");
    fs::remove_file(path).unwrap();
}
