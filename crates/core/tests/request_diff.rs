use probe_core::{
    Body, BodyVariant, Documentation, FieldPatch, GraphqlBody, GraphqlBodyVariant,
    GraphqlOperation, ItemMetadata, RawBody, RawBodyKind, Request, RequestBody, RequestDiffError,
    RequestKind, RequestProtocolError, RequestUpdate,
};

#[test]
fn diff_round_trips_optional_field_clears() {
    let base = Request {
        method: Some("POST".into()),
        url: Some("https://example.test/graphql".into()),
        kind: RequestKind::Graphql {
            body: Some(GraphqlBody::Single(GraphqlOperation {
                query: Some("query { viewer }".into()),
                ..GraphqlOperation::default()
            })),
        },
        ..Request::default()
    };
    assert!(
        RequestUpdate::between(Some(&base), &base)
            .unwrap()
            .is_empty()
    );
    let mut current = base.clone();
    current.method = None;
    current.url = None;
    if let RequestKind::Graphql {
        body: Some(GraphqlBody::Single(operation)),
    } = &mut current.kind
    {
        operation.query = None;
    } else {
        unreachable!();
    }

    let update = RequestUpdate::between(Some(&base), &current).unwrap();
    assert_eq!(update.method, FieldPatch::Clear);
    assert_eq!(update.url, FieldPatch::Clear);
    assert_eq!(update.graphql.as_ref().unwrap().query, FieldPatch::Clear);
    let mut restored = base;
    update.apply(&mut restored).unwrap();
    assert_eq!(restored, current);
}

#[test]
fn diff_keeps_description_objects_and_request_docs_until_they_change() {
    let base = Request {
        metadata: ItemMetadata {
            description: Some(Documentation::Content {
                content: "Create a pet".into(),
                media_type: "text/markdown".into(),
            }),
            ..ItemMetadata::default()
        },
        docs: Some("See the guide".into()),
        ..Request::default()
    };

    let unchanged = RequestUpdate::between(Some(&base), &base).unwrap();
    assert!(unchanged.is_empty());
    assert!(unchanged.description.is_unchanged());
    assert!(unchanged.docs.is_unchanged());

    let mut only_description = base.clone();
    only_description.metadata.description = Some(Documentation::Text("plain".into()));
    assert!(
        !RequestUpdate::between(Some(&base), &only_description)
            .unwrap()
            .is_empty()
    );
    let mut only_docs = base.clone();
    only_docs.docs = Some("other".into());
    assert!(
        !RequestUpdate::between(Some(&base), &only_docs)
            .unwrap()
            .is_empty()
    );

    let mut current = base.clone();
    current.metadata.description = Some(Documentation::Text("plain".into()));
    current.docs = Some("Updated guide".into());
    let update = RequestUpdate::between(Some(&base), &current).unwrap();
    assert_eq!(
        update.description,
        FieldPatch::Set(Documentation::Text("plain".into()))
    );
    assert_eq!(update.docs, FieldPatch::Set("Updated guide".into()));
    let mut restored = base;
    update.apply(&mut restored).unwrap();
    assert_eq!(restored, current);
}

#[test]
fn diff_rejects_changes_without_persistence_support() {
    let base = Request::default();
    let cases = [
        (
            "request protocol",
            Request {
                kind: RequestKind::Graphql { body: None },
                ..base.clone()
            },
        ),
        (
            "request settings",
            Request {
                settings: probe_core::RequestSettings {
                    follow_redirects: Some(false),
                    ..Default::default()
                },
                ..base.clone()
            },
        ),
        (
            "request sequence",
            Request {
                metadata: probe_core::ItemMetadata {
                    sequence: Some(2.0),
                    ..Default::default()
                },
                ..base.clone()
            },
        ),
    ];
    for (field, current) in cases {
        assert_eq!(
            RequestUpdate::between(Some(&base), &current),
            Err(RequestDiffError::UnsupportedChange(field))
        );
    }
    let mut named = base.clone();
    named.metadata.name = Some("name".into());
    assert_eq!(
        RequestUpdate::between(Some(&named), &base),
        Err(RequestDiffError::UnsupportedChange("request name removal"))
    );
}

#[test]
fn diff_round_trips_graphql_variant_metadata_changes_and_rejects_invalid_selection() {
    let base = Request {
        kind: RequestKind::Graphql {
            body: Some(GraphqlBody::Variants(vec![GraphqlBodyVariant {
                title: "first".into(),
                selected: true,
                body: GraphqlOperation {
                    query: Some("query { viewer }".into()),
                    ..Default::default()
                },
            }])),
        },
        ..Default::default()
    };
    let mut current = base.clone();
    if let RequestKind::Graphql {
        body: Some(GraphqlBody::Variants(variants)),
    } = &mut current.kind
    {
        variants[0].title = "renamed".into();
    }
    let update = RequestUpdate::between(Some(&base), &current).unwrap();
    assert_eq!(update.graphql, None);
    assert_eq!(
        update.graphql_variant_origins,
        Some(probe_core::VariantOrigins::FromVariants(vec![Some(0)]))
    );
    let mut reconstructed = base.clone();
    update.apply(&mut reconstructed).unwrap();
    assert_eq!(reconstructed, current);

    if let RequestKind::Graphql {
        body: Some(GraphqlBody::Variants(variants)),
    } = &mut current.kind
    {
        variants[0].selected = false;
    }
    assert!(matches!(
        RequestUpdate::between(Some(&base), &current),
        Err(RequestDiffError::Protocol(
            probe_core::RequestProtocolError::InvalidBodySelection(_)
        ))
    ));
    assert!(matches!(
        RequestUpdate::between(None, &current),
        Err(RequestDiffError::Protocol(
            probe_core::RequestProtocolError::InvalidBodySelection(_)
        ))
    ));

    // Unrelated edits on an already-invalid variant list must not fail or rewrite variants.
    let mut url_edited = current.clone();
    url_edited.url = Some("https://example.test/graphql".into());
    let url_update = RequestUpdate::between(Some(&current), &url_edited).unwrap();
    assert!(url_update.graphql_body.is_unchanged());
    assert_eq!(url_update.graphql, None);
    assert_eq!(
        url_update.url,
        FieldPatch::Set("https://example.test/graphql".into())
    );
}

#[test]
fn body_variant_helpers_cover_lifecycle_and_execution_override() {
    let json_body = Body::Raw(RawBody {
        kind: RawBodyKind::Json,
        data: r#"{"a":1}"#.into(),
    });
    let (mut variants, inserted, promoted) = probe_core::promote_to_variants::<BodyVariant>(
        Some(json_body.clone()),
        "JSON",
        "Text",
        text_body("hello"),
        None,
        true,
    )
    .unwrap();
    assert!(promoted);
    assert_eq!(inserted, 1);
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0].title, "JSON");
    assert!(!variants[0].selected);
    assert_eq!(variants[0].body, json_body);
    assert_eq!(variants[1].title, "Text");
    assert!(variants[1].selected);

    probe_core::rename_variant_entry(&mut variants, 0, "  Primary  ").unwrap();
    assert_eq!(variants[0].title, "Primary");
    assert!(probe_core::rename_variant_entry(&mut variants, 0, "   ").is_err());

    let dup_index = probe_core::duplicate_variant_entry(&mut variants, 0, None, false).unwrap();
    assert_eq!(dup_index, 1);
    assert_eq!(variants[1].title, "Primary copy");
    assert!(!variants[1].selected);
    assert!(variants[2].selected);

    let req = Request {
        kind: RequestKind::Http {
            body: Some(RequestBody::Variants(variants.clone())),
        },
        ..Default::default()
    };
    let overridden = req
        .with_selected_body_variant(probe_core::BodyVariantSelector::Title("Primary"))
        .unwrap();
    assert_eq!(overridden.selected_http_body().unwrap(), Some(&json_body));
    assert_eq!(req.selected_http_body().unwrap(), Some(&text_body("hello")));

    let mut duplicate_titles = variants.clone();
    duplicate_titles[1].title = "Primary".into();
    let dup_req = Request {
        kind: RequestKind::Http {
            body: Some(RequestBody::Variants(duplicate_titles)),
        },
        ..Default::default()
    };
    assert!(
        dup_req
            .with_selected_body_variant(probe_core::BodyVariantSelector::Title("Primary"))
            .is_err()
    );
    assert_eq!(
        dup_req
            .with_selected_body_variant(probe_core::BodyVariantSelector::Index(1))
            .unwrap()
            .selected_http_body()
            .unwrap(),
        Some(&json_body)
    );

    probe_core::reorder_variant_entry(&mut variants, 2, 0).unwrap();
    assert_eq!(variants[0].title, "Text");
    assert!(variants[0].selected);

    // Deleting the selected first variant selects the next sibling.
    probe_core::delete_variant_entry(&mut variants, 0).unwrap();
    assert_eq!(variants.len(), 2);
    assert!(variants[0].selected);
    assert_eq!(variants[0].title, "Primary");

    // Deleting the selected last variant selects the previous sibling.
    probe_core::select_variant_entry(&mut variants, 1).unwrap();
    probe_core::delete_variant_entry(&mut variants, 1).unwrap();
    assert_eq!(variants.len(), 1);
    assert!(variants[0].selected);

    // Deleting the final variant is refused.
    assert!(probe_core::delete_variant_entry(&mut variants, 0).is_err());

    // WebSocket and single-body requests reject body variant overrides.
    let single = Request {
        kind: RequestKind::Http {
            body: Some(RequestBody::Single(json_body)),
        },
        ..Default::default()
    };
    assert!(
        single
            .with_selected_body_variant(probe_core::BodyVariantSelector::Index(0))
            .is_err()
    );
    let ws = Request {
        kind: RequestKind::WebSocket { message: None },
        ..Default::default()
    };
    assert!(matches!(
        ws.with_selected_body_variant(probe_core::BodyVariantSelector::Index(0)),
        Err(RequestProtocolError::UnsupportedField { .. })
    ));
}

fn text_body(data: &str) -> Body {
    Body::Raw(RawBody {
        kind: RawBodyKind::Text,
        data: data.to_owned(),
    })
}

#[test]
fn body_content_updates_only_the_selected_http_variant() {
    let variants = || {
        RequestBody::Variants(vec![
            BodyVariant {
                title: "JSON".to_owned(),
                selected: true,
                body: text_body("old"),
            },
            BodyVariant {
                title: "Text".to_owned(),
                selected: false,
                body: text_body("kept"),
            },
        ])
    };
    let content_update = RequestUpdate {
        body_content: FieldPatch::Set(text_body("replaced")),
        ..RequestUpdate::default()
    };
    assert!(RequestUpdate::default().is_empty());
    assert!(!content_update.is_empty());
    assert!(
        !RequestUpdate {
            body: FieldPatch::Clear,
            ..RequestUpdate::default()
        }
        .is_empty()
    );
    let mut request = Request {
        kind: RequestKind::Http {
            body: Some(variants()),
        },
        ..Request::default()
    };
    content_update.apply(&mut request).unwrap();
    let RequestBody::Variants(variants) = request.http_body().unwrap() else {
        panic!("variant list should remain");
    };
    assert_eq!(variants[0].title, "JSON");
    assert!(variants[0].selected);
    assert_eq!(variants[0].body, text_body("replaced"));
    assert_eq!(variants[1].title, "Text");
    assert!(!variants[1].selected);
    assert_eq!(variants[1].body, text_body("kept"));

    let mut unselected = Request {
        kind: RequestKind::Http {
            body: Some(variants_without_selection()),
        },
        method: Some("POST".to_owned()),
        ..Request::default()
    };
    let original = unselected.clone();
    let error = RequestUpdate {
        name: Some("renamed".to_owned()),
        body_content: FieldPatch::Set(text_body("nope")),
        ..RequestUpdate::default()
    }
    .apply(&mut unselected)
    .unwrap_err();
    assert_eq!(
        error,
        RequestProtocolError::InvalidBodySelection(
            "request body variants have no selected value".to_owned()
        )
    );
    assert_eq!(unselected, original);

    let mut ambiguous = Request {
        kind: RequestKind::Http {
            body: Some(RequestBody::Variants(vec![
                BodyVariant {
                    title: "One".to_owned(),
                    selected: true,
                    body: text_body("a"),
                },
                BodyVariant {
                    title: "Two".to_owned(),
                    selected: true,
                    body: text_body("b"),
                },
            ])),
        },
        ..Request::default()
    };
    assert_eq!(
        RequestUpdate {
            body_content: FieldPatch::Set(text_body("nope")),
            ..RequestUpdate::default()
        }
        .apply(&mut ambiguous)
        .unwrap_err(),
        RequestProtocolError::InvalidBodySelection(
            "request body variants have multiple selected values".to_owned()
        )
    );

    let mut graphql = Request {
        kind: RequestKind::Graphql { body: None },
        ..Request::default()
    };
    assert_eq!(
        RequestUpdate {
            body_content: FieldPatch::Set(text_body("nope")),
            ..RequestUpdate::default()
        }
        .apply(&mut graphql),
        Err(RequestProtocolError::NotHttp)
    );
}

#[test]
fn failed_http_body_apply_leaves_the_request_unchanged() {
    let mut request = Request {
        metadata: ItemMetadata {
            name: Some("Original".to_owned()),
            description: Some(Documentation::Text("keep description".to_owned())),
            ..ItemMetadata::default()
        },
        docs: Some("keep docs".to_owned()),
        method: Some("POST".to_owned()),
        url: Some("https://example.test/pets".to_owned()),
        kind: RequestKind::Http {
            body: Some(RequestBody::Single(text_body("original"))),
        },
        ..Request::default()
    };
    let original = request.clone();
    let cases = [
        (
            RequestBody::Variants(vec![
                BodyVariant {
                    title: "Only".to_owned(),
                    selected: false,
                    body: text_body("kept"),
                },
                BodyVariant {
                    title: "Other".to_owned(),
                    selected: false,
                    body: text_body("also"),
                },
            ]),
            "request body variants have no selected value",
        ),
        (
            RequestBody::Variants(vec![
                BodyVariant {
                    title: "One".to_owned(),
                    selected: true,
                    body: text_body("a"),
                },
                BodyVariant {
                    title: "Two".to_owned(),
                    selected: true,
                    body: text_body("b"),
                },
            ]),
            "request body variants have multiple selected values",
        ),
    ];
    for (variants, message) in cases {
        let error = RequestUpdate {
            name: Some("Renamed".to_owned()),
            description: FieldPatch::Set(Documentation::Text("changed description".to_owned())),
            docs: FieldPatch::Set("changed docs".to_owned()),
            method: FieldPatch::Set("PUT".to_owned()),
            url: FieldPatch::Set("https://changed.example".to_owned()),
            body: FieldPatch::Set(variants),
            body_content: FieldPatch::Set(text_body("nope")),
            ..RequestUpdate::default()
        }
        .apply(&mut request)
        .unwrap_err();
        assert_eq!(
            error,
            RequestProtocolError::InvalidBodySelection(message.to_owned())
        );
        assert_eq!(request, original);
    }
}

fn variants_without_selection() -> RequestBody {
    RequestBody::Variants(vec![BodyVariant {
        title: "Only".to_owned(),
        selected: false,
        body: text_body("kept"),
    }])
}

#[test]
fn reconciliation_covers_every_request_field_and_preserves_conflict_order() {
    fn changed(value: &str, sequence: f64) -> Request {
        Request {
            metadata: ItemMetadata {
                name: Some(value.into()),
                sequence: Some(sequence),
                description: Some(Documentation::Text(value.into())),
            },
            docs: Some(value.into()),
            method: Some(value.into()),
            url: Some(value.into()),
            headers: vec![probe_core::Header {
                name: "header".into(),
                value: value.into(),
                disabled: false,
            }],
            query_parameters: vec![probe_core::QueryParameter {
                name: "query".into(),
                value: value.into(),
                disabled: false,
            }],
            path_parameters: vec![probe_core::QueryParameter {
                name: "path".into(),
                value: value.into(),
                disabled: false,
            }],
            kind: RequestKind::Http {
                body: Some(RequestBody::Single(Body::Raw(RawBody {
                    kind: RawBodyKind::Text,
                    data: value.into(),
                }))),
            },
            authentication: Some(probe_core::Authentication {
                kind: probe_core::AuthenticationKind::Bearer,
                properties: [(
                    "token".into(),
                    probe_core::AuthenticationValue::String(value.into()),
                )]
                .into(),
            }),
            runtime: probe_core::RequestRuntime {
                assertions: Some(vec![probe_core::Assertion {
                    expression: value.into(),
                    operator: "equals".into(),
                    value: None,
                    disabled: None,
                    description: None,
                }]),
            },
            settings: probe_core::RequestSettings {
                max_redirects: Some(sequence as usize),
                ..Default::default()
            },
        }
    }
    let baseline = Request::default();
    let local = changed("local", 1.0);
    let incoming = changed("incoming", 2.0);
    for (left, right) in [(&local, &baseline), (&baseline, &local), (&local, &local)] {
        let (merged, conflicts) = Request::reconcile(&baseline, left, right);
        assert_eq!(merged, local);
        assert!(conflicts.is_empty());
    }
    let (merged, conflicts) = Request::reconcile(&baseline, &local, &incoming);
    assert_eq!(merged, baseline);
    assert_eq!(
        conflicts,
        [
            "name",
            "sequence",
            "description",
            "docs",
            "method",
            "URL",
            "headers",
            "query parameters",
            "path parameters",
            "body",
            "authentication",
            "runtime",
            "settings",
        ]
    );

    // Every supported save change also survives reconciliation with a separate
    // incoming metadata edit. Unsupported sequence/settings edits stay incoming.
    let mut draft = local;
    draft.metadata.sequence = None;
    draft.settings = Default::default();
    let update = RequestUpdate::between(Some(&baseline), &draft).unwrap();
    let mut saved = baseline.clone();
    update.apply(&mut saved).unwrap();
    assert_eq!(saved, draft);
    let mut incoming = baseline.clone();
    incoming.metadata.sequence = Some(3.0);
    incoming.settings.follow_redirects = Some(false);
    let (merged, conflicts) = Request::reconcile(&baseline, &draft, &incoming);
    assert!(conflicts.is_empty());
    draft.metadata.sequence = incoming.metadata.sequence;
    draft.settings = incoming.settings;
    assert_eq!(merged, draft);
}

#[test]
fn reconciliation_keeps_protocol_and_graphql_body_as_one_conflict_unit() {
    let baseline = Request {
        kind: RequestKind::Graphql {
            body: Some(GraphqlBody::Single(GraphqlOperation::default())),
        },
        ..Request::default()
    };
    let mut local = baseline.clone();
    local
        .apply_graphql_update(&probe_core::GraphqlUpdate {
            query: FieldPatch::Set("query { viewer }".into()),
            ..Default::default()
        })
        .unwrap();
    let mut incoming = baseline.clone();
    incoming
        .apply_graphql_update(&probe_core::GraphqlUpdate {
            operation_name: FieldPatch::Set("Viewer".into()),
            ..Default::default()
        })
        .unwrap();
    let (merged, conflicts) = Request::reconcile(&baseline, &local, &incoming);
    assert_eq!(conflicts, ["body"]);
    assert_eq!(merged, baseline);
    incoming.kind = RequestKind::Http { body: None };
    assert_eq!(Request::reconcile(&baseline, &local, &incoming).1, ["body"]);
    assert_eq!(
        Request::reconcile(&baseline, &baseline, &incoming),
        (incoming, vec![])
    );
}

#[test]
fn http_body_diff_tracks_variants_through_promotion_rename_reorder_and_collapse() {
    use probe_core::VariantOrigins::{CollapsedFrom, FromVariants};

    let request = |body| Request {
        kind: RequestKind::Http { body: Some(body) },
        ..Request::default()
    };
    let variant = |title: &str, data, selected| BodyVariant {
        title: title.into(),
        selected,
        body: text_body(data),
    };
    let original = request(RequestBody::Single(text_body("original")));
    let promoted = request(RequestBody::Variants(vec![
        variant("New", "new", false),
        variant("Original", "original", false),
        variant("Copy", "original", true),
        variant("Extra", "extra", false),
    ]));
    assert_eq!(
        RequestUpdate::between(Some(&original), &promoted)
            .unwrap()
            .body_variant_origins,
        Some(FromVariants(vec![None, Some(0), None, None]))
    );
    assert_eq!(
        promoted.http_variant_selection(),
        Some(probe_core::VariantSelectionState::Selected(2))
    );
    let mut draft = promoted.clone();
    *draft.selected_http_body_mut().unwrap().unwrap() = text_body("edited copy");
    assert_eq!(
        draft.selected_http_body().unwrap(),
        Some(&text_body("edited copy"))
    );
    assert_eq!(
        promoted.selected_http_body().unwrap(),
        Some(&text_body("original"))
    );

    let edited = request(RequestBody::Variants(vec![
        variant("Extra", "extra", false),
        variant("Original", "edited", false),
        variant("Copy renamed", "original", false),
        variant("Extra copy", "extra", true),
        variant("Fresh", "fresh", false),
    ]));
    assert_eq!(
        RequestUpdate::between(Some(&promoted), &edited)
            .unwrap()
            .body_variant_origins,
        Some(FromVariants(vec![Some(3), Some(1), Some(2), None, None]))
    );
    assert_eq!(
        RequestUpdate::between(Some(&promoted), &original)
            .unwrap()
            .body_variant_origins,
        Some(CollapsedFrom(Some(2)))
    );
    let nonselected_body = request(RequestBody::Single(text_body("new")));
    assert_eq!(
        RequestUpdate::between(Some(&promoted), &nonselected_body)
            .unwrap()
            .body_variant_origins,
        Some(CollapsedFrom(Some(0)))
    );
    let fresh = request(RequestBody::Single(text_body("unrelated")));
    assert_eq!(
        RequestUpdate::between(Some(&promoted), &fresh)
            .unwrap()
            .body_variant_origins,
        None
    );
}

#[test]
fn graphql_variant_lifecycle_preserves_query_and_patch_scope() {
    use probe_core::{BodyVariantSelector, GraphqlUpdate, VariantOrigins, VariantSelectionState};

    let request = |body| Request {
        kind: RequestKind::Graphql { body: Some(body) },
        ..Request::default()
    };
    let original = GraphqlOperation {
        query: Some("query { original }".into()),
        ..GraphqlOperation::default()
    };
    let alternative = GraphqlOperation {
        query: Some("query { alternate }".into()),
        ..GraphqlOperation::default()
    };
    let single = request(GraphqlBody::Single(original.clone()));
    let (mut variants, index, _) = probe_core::promote_to_variants::<GraphqlBodyVariant>(
        Some(original),
        "Original",
        "  Alternate  ",
        alternative.clone(),
        Some(1),
        true,
    )
    .unwrap();
    assert_eq!(index, 1);
    let promoted = request(GraphqlBody::Variants(variants.clone()));
    assert_eq!(
        promoted.graphql_variant_selection(),
        Some(VariantSelectionState::Selected(1))
    );
    assert_eq!(
        RequestUpdate::between(Some(&single), &promoted)
            .unwrap()
            .graphql_variant_origins,
        Some(VariantOrigins::FromVariants(vec![Some(0), None]))
    );
    assert_eq!(
        RequestUpdate::between(Some(&promoted), &request(GraphqlBody::Single(alternative)))
            .unwrap()
            .graphql_variant_origins,
        Some(VariantOrigins::CollapsedFrom(Some(1)))
    );
    assert!(probe_core::resolve_variant_index(&variants, BodyVariantSelector::Index(2)).is_err());
    assert!(
        probe_core::add_variant_to_list(
            &mut variants,
            "Outside",
            Default::default(),
            Some(3),
            false
        )
        .is_err()
    );

    let mut selected_edit = promoted.clone();
    selected_edit
        .apply_graphql_update(&GraphqlUpdate {
            query: FieldPatch::Set("query { edited }".into()),
            ..Default::default()
        })
        .unwrap();
    let patch = RequestUpdate::between(Some(&promoted), &selected_edit).unwrap();
    assert!(patch.graphql.is_some());
    assert!(patch.graphql_body.is_unchanged());
    let mut applied = promoted.clone();
    patch.apply(&mut applied).unwrap();
    assert_eq!(applied, selected_edit);

    probe_core::rename_variant_entry(&mut variants, 1, "Chosen").unwrap();
    let renamed = request(GraphqlBody::Variants(variants))
        .with_selected_body_variant(BodyVariantSelector::Title("Original"))
        .unwrap();
    let GraphqlBody::Variants(variants) = renamed.graphql().unwrap() else {
        unreachable!()
    };
    assert_eq!(variants[1].title, "Chosen");
    assert!(!variants[1].selected);
    assert_eq!(
        renamed
            .selected_graphql()
            .unwrap()
            .unwrap()
            .query
            .as_deref(),
        Some("query { original }")
    );
}

#[test]
fn variant_selection_and_names_cover_empty_invalid_and_nonfirst_entries() {
    use probe_core::{VariantSelectionState::*, variant_selection_state};

    for (flags, expected, index, issue) in [
        (&[][..], Empty, None, Some("empty")),
        (
            &[false, false][..],
            NoneSelected,
            None,
            Some("none_selected"),
        ),
        (
            &[true, true][..],
            MultipleSelected(2),
            None,
            Some("multiple_selected"),
        ),
        (&[false, false, true][..], Selected(2), Some(2), None),
    ] {
        let state = variant_selection_state(flags.iter().copied());
        assert_eq!(state, expected);
        assert_eq!(state.selected_index(), index);
        assert_eq!(state.is_valid(), index.is_some());
        assert_eq!(state.issue_code(), issue);
    }
    assert_eq!(
        probe_core::next_default_variant_title(["Variant 2", "Variant 3"], 2),
        "Variant 4"
    );
    assert_eq!(
        probe_core::unique_duplicate_variant_title("JSON", ["JSON", "JSON copy", "JSON copy 2"]),
        "JSON copy 3"
    );
    assert_eq!(
        probe_core::http_body_type_label(&text_body("payload")),
        "Text"
    );
    assert_eq!(probe_core::next_selected_after_removal(3, 1), Some(1));
    assert_eq!(probe_core::next_selected_after_removal(3, 3), Some(2));
    assert_eq!(probe_core::next_selected_after_removal(0, 0), None);
}

#[test]
fn body_variant_origins_distinguish_same_title_payloads_and_do_not_reuse_a_match() {
    let variant = |payload, selected| BodyVariant {
        title: "Repeated".into(),
        selected,
        body: text_body(payload),
    };
    let base = RequestBody::Variants(vec![variant("a", true), variant("b", false)]);
    let draft = RequestBody::Variants(vec![
        variant("b", true),
        variant("b", false),
        variant("a", false),
    ]);
    assert_eq!(
        probe_core::infer_http_variant_origins(Some(&base), Some(&draft)),
        Some(probe_core::VariantOrigins::FromVariants(vec![
            Some(1),
            None,
            Some(0)
        ]))
    );
}

#[test]
fn promoting_a_body_without_selecting_the_new_variant_keeps_the_original_selected() {
    let (variants, _, _) = probe_core::promote_to_variants::<BodyVariant>(
        Some(text_body("original")),
        "Original",
        "Alternative",
        text_body("variant"),
        None,
        false,
    )
    .unwrap();
    assert!(variants[0].selected);
    assert!(!variants[1].selected);
}

#[test]
fn unchanged_invalid_http_selection_does_not_block_metadata_edits() {
    let base = Request {
        kind: RequestKind::Http {
            body: Some(variants_without_selection()),
        },
        ..Request::default()
    };
    let mut draft = base.clone();
    draft.url = Some("https://example.test/edited".into());
    let patch = RequestUpdate::between(Some(&base), &draft).unwrap();
    assert!(patch.body.is_unchanged());
    assert_eq!(
        patch.url,
        FieldPatch::Set("https://example.test/edited".into())
    );
}

#[test]
fn full_graphql_body_patch_refuses_http_requests_atomically() {
    let mut request = Request::default();
    let patch = RequestUpdate {
        url: FieldPatch::Set("https://example.test/edited".into()),
        graphql_body: FieldPatch::Set(GraphqlBody::Single(GraphqlOperation::default())),
        ..Default::default()
    };
    assert_eq!(
        patch.apply(&mut request),
        Err(RequestProtocolError::NotGraphql)
    );
    assert_eq!(request, Request::default());
}
