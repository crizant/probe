use super::*;
use crate::app::chrome::environment_variable_text;
use gpui_kit::ScrollStrategy;
use std::rc::Rc;

#[test]
fn environment_manager_row_ids_follow_insertions_and_removals() {
    let environment = Environment {
        name: "empty".to_owned(),
        color: None,
        extends: None,
        description: None,
        dot_env_file_path: None,
        client_certificates: Vec::new(),
        variables: Vec::new(),
    };
    let variable = || {
        EnvironmentVariable::Plain(Variable {
            name: Some("name".to_owned()),
            value: None,
            disabled: false,
        })
    };
    let mut dialog = crate::app::EnvironmentManagerDialog::new(&environment);
    dialog.add_variable(variable());
    dialog.add_variable(variable());
    assert_eq!(dialog.variable_row_ids, [0, 1]);

    dialog.draft_mut().variables.push(variable());
    dialog.draft_mut().variables.push(variable());
    dialog.sync_variable_row_ids();
    assert_eq!(dialog.variable_row_ids, [0, 1, 2, 3]);
    assert_eq!(dialog.next_variable_row_id, 4);

    dialog.remove_variable(1);
    assert_eq!(dialog.variable_row_ids, [0, 2, 3]);
    assert_eq!(dialog.draft().variables.len(), 3);
    dialog.remove_variable(dialog.draft().variables.len());
    dialog.remove_variable(99);
    assert_eq!(dialog.variable_row_ids, [0, 2, 3]);
}

#[gpui_kit::test]
fn environment_switcher_is_available_without_a_request_and_offers_actions(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.update(cx, |view, _, cx| {
        assert!(view.shell.active_tab().is_none());
        cx.notify();
    });
    cx.run_until_parked();

    let mut visual = workspace.visual(cx);
    let trigger = visual
        .debug_bounds("request-environment-trigger")
        .expect("environment switcher should render without a selected request");
    visual.simulate_click(trigger.center(), Modifiers::default());
    visual.run_until_parked();
    let create = visual
        .debug_bounds("request-environment-action-0")
        .expect("environment switcher should include Create environment");
    let import = visual
        .debug_bounds("request-environment-action-1")
        .expect("environment switcher should include Import Postman environment");
    let manage = visual
        .debug_bounds("request-environment-action-2")
        .expect("environment switcher should include Manage environments last");
    assert!(create.top() < import.top() && import.top() < manage.top());
    visual.simulate_click(manage.center(), Modifiers::default());
    visual.run_until_parked();
    let add = visual.debug_bounds("environment-manager-add").unwrap();
    assert!(
        visual
            .debug_bounds("environment-manager-import-postman")
            .is_none()
    );
    visual.simulate_click(add.center(), Modifiers::default());
    visual.run_until_parked();
    let create = visual.debug_bounds("environment-manager-create").unwrap();
    let import = visual
        .debug_bounds("environment-manager-import-postman")
        .unwrap();
    assert!(create.top() < import.top());
    visual.simulate_click(create.center(), Modifiers::default());
    visual.run_until_parked();
    workspace.update(&mut visual, |view, _, _| {
        assert!(view.create_environment_dialog.is_some());
    });
}

#[gpui_kit::test]
fn environment_manager_add_menu_respects_each_actions_availability(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.open_manager(cx, "development");
    workspace.update(cx, |view, _, cx| {
        view.pending_environment_saves
            .insert(("development".into(), "host".into()));
        cx.notify();
    });
    cx.run_until_parked();
    {
        let mut visual = workspace.visual(cx);
        let add = visual.debug_bounds("environment-manager-add").unwrap();
        visual.simulate_click(add.center(), Modifiers::default());
        visual.run_until_parked();
        let import = visual
            .debug_bounds("environment-manager-import-postman")
            .expect("unavailable import should remain visible");
        visual.simulate_click(import.center(), Modifiers::default());
        visual.run_until_parked();
        assert!(!visual.did_prompt_for_paths());
        let create = visual
            .debug_bounds("environment-manager-create")
            .expect("disabled import should leave the menu open");
        visual.simulate_click(create.center(), Modifiers::default());
        visual.run_until_parked();
    }
    workspace.update(cx, |view, window, cx| {
        assert!(view.create_environment_dialog.is_some());
        view.close_create_environment_dialog(window, cx);
        view.pending_environment_saves.clear();
        view.request_save_task = Some(cx.spawn(async |_, _| std::future::pending::<()>().await));
        cx.notify();
    });
    cx.run_until_parked();
    {
        let mut visual = workspace.visual(cx);
        let add = visual.debug_bounds("environment-manager-add").unwrap();
        visual.simulate_click(add.center(), Modifiers::default());
        visual.run_until_parked();
        assert!(
            visual.debug_bounds("environment-manager-create").is_none(),
            "a workspace write should disable the add menu trigger"
        );
    }
    workspace.update(cx, |view, _, cx| {
        view.request_save_task = None;
        cx.notify();
    });
    cx.run_until_parked();
    let mut visual = workspace.visual(cx);
    let add = visual.debug_bounds("environment-manager-add").unwrap();
    visual.simulate_click(add.center(), Modifiers::default());
    visual.run_until_parked();
    visual
        .debug_bounds("environment-manager-create")
        .expect("add menu should become available after the write");
}

#[gpui_kit::test]
fn environment_manager_renders_editable_and_readonly_variable_fields(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.open_manager(cx, "base");

    {
        let mut visual = workspace.visual(cx);
        visual
            .debug_bounds("environment-manager-dialog")
            .expect("environment manager should render");
        visual
            .debug_bounds("environment-manager-parent-trigger")
            .expect("extends dropdown should render");
        visual
            .debug_bounds("environment-manager-variables")
            .expect("variable table should render");
        visual
            .debug_bounds("environment-manager-add")
            .expect("add-environment control should render");
        assert!(
            visual.debug_bounds("environment-manager-delete").is_none(),
            "delete should live in the environment context menu, not the sidebar"
        );
        visual
            .debug_bounds("environment-manager-add-variable")
            .expect("add-variable action should render");
        assert!(
            visual
                .debug_bounds("environment-manager-add-secret")
                .is_none()
        );
        visual
            .debug_bounds("environment-variable-value-host")
            .expect("string values should remain editable");
        visual
            .debug_bounds("environment-variable-variant-tenant")
            .expect("direct selectable-variant values should render as read-only");
        assert!(
            visual
                .debug_bounds("environment-variable-value-tenant")
                .is_none(),
            "direct selectable-variant values must not use an editable input"
        );
    }

    workspace.update(cx, |view, _, cx| {
        view.select_environment_manager_environment("development", cx);
        let dialog = view
            .environment_manager_dialog
            .as_mut()
            .expect("manager should remain open");
        assert_eq!(dialog.original_name, "development");
        dialog
            .draft_mut()
            .variables
            .push(EnvironmentVariable::Plain(Variable {
                name: Some("retries".to_owned()),
                value: Some(VariableValueSet::Single(VariableValue::Typed {
                    kind: probe_core::VariableValueType::Number,
                    data: "3".to_owned(),
                })),
                disabled: false,
            }));
    });
    cx.run_until_parked();

    let mut visual = workspace.visual(cx);
    visual
        .debug_bounds("environment-variable-name-host")
        .expect("direct variable names should be editable");
    assert!(
        visual
            .debug_bounds("environment-variable-name-baseUrl")
            .is_none(),
        "inherited variable names should remain read-only"
    );
    visual
        .debug_bounds("environment-variable-value-retries")
        .expect("typed single values should remain editable");
    visual
        .debug_bounds("environment-variable-variant-tenant")
        .expect("inherited selectable-variant values should render as read-only");
    assert!(
        visual
            .debug_bounds("environment-variable-value-tenant")
            .is_none(),
        "inherited selectable-variant values must not use an editable input"
    );
    visual
        .debug_bounds("environment-manager-dirty")
        .expect("unsaved environment changes should show a dirty indicator");
}

#[gpui_kit::test]
fn environment_manager_scrolls_variables_when_the_pointer_is_over_a_field(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.open_manager(cx, "base");
    workspace.add_manager_variables(cx, "scroll", 40);
    cx.run_until_parked();
    let rows_before = workspace.update(cx, |view, _, _| {
        view.environment_manager_dialog
            .as_ref()
            .unwrap()
            .cached_effective_rows()
            .unwrap()
    });
    let mut visual = workspace.visual(cx);
    for selector in [
        "environment-variable-value-host",
        "environment-variable-name-host",
    ] {
        workspace.update(cx, |view, _, cx| {
            view.environment_variables_scroll
                .0
                .borrow()
                .base_handle
                .set_offset(point(px(0.0), px(0.0)));
            cx.notify();
        });
        visual.run_until_parked();
        let field = visual.debug_bounds(selector).unwrap();
        visual.simulate_click(field.center(), Modifiers::default());
        visual.run_until_parked();
        visual.simulate_event(gpui_kit::ScrollEvent {
            position: field.center(),
            delta: gpui_kit::ScrollDelta::Pixels(point(px(2.0), px(-8.0))),
            modifiers: Modifiers::default(),
            touch_phase: gpui_kit::TouchPhase::Started,
            source: gpui_kit::ScrollSource::Pointer,
        });
        workspace.update(cx, |view, _, _| {
            assert_eq!(
                view.environment_variables_scroll
                    .0
                    .borrow()
                    .base_handle
                    .offset()
                    .y,
                px(-8.0),
                "scroll wiring for {selector}"
            );
        });
    }
    visual.run_until_parked();
    workspace.update(cx, |view, _, _| {
        assert!(
            Rc::ptr_eq(
                &rows_before,
                &view
                    .environment_manager_dialog
                    .as_ref()
                    .unwrap()
                    .cached_effective_rows()
                    .unwrap()
            ),
            "scrolling must reuse effective rows"
        );
    });
}

#[gpui_kit::test]
fn environment_manager_retains_only_the_focused_virtualized_field(cx: &mut TestAppContext) {
    for field_kind in ["name", "value"] {
        let workspace = EnvironmentWorkspace::open(cx);
        workspace.open_manager(cx, "base");
        workspace.update(cx, |_, window, _| window.activate_window());
        workspace.add_manager_variables(cx, "focus", 80);
        workspace.scroll_manager_to(cx, 4, ScrollStrategy::Top);
        cx.run_until_parked();
        let mut visual = workspace.visual(cx);
        let selector = if field_kind == "name" {
            "environment-variable-name-focus-0"
        } else {
            "environment-variable-value-focus-0"
        };
        let field = visual.debug_bounds(selector).unwrap();
        visual.simulate_click(field.center(), Modifiers::default());
        visual.run_until_parked();
        if field_kind == "value" {
            cx.simulate_input(workspace.window.into(), "before");
            visual.run_until_parked();
        }
        let (focus, controller, row_id, value_before) = workspace.update(cx, |view, window, cx| {
            let dialog = view.environment_manager_dialog.as_ref().unwrap();
            let (id, _, field) = dialog.active_field.as_ref().unwrap();
            let index = dialog
                .variable_row_ids
                .iter()
                .position(|row| crate::app::dialogs::EnvironmentVariableRowId::Direct(*row) == *id)
                .unwrap();
            let EnvironmentVariable::Plain(variable) = &dialog.draft().variables[index] else {
                panic!("plain variable")
            };
            (
                window.focused(cx).unwrap(),
                field.entity_id(),
                id.clone(),
                environment_variable_text(variable).0,
            )
        });
        workspace.scroll_manager_to(cx, 70, ScrollStrategy::Top);
        visual.run_until_parked();
        assert!(
            visual.debug_bounds(selector).is_none(),
            "active row must actually be virtualized away"
        );
        workspace.assert_manager_field_focus(cx, &focus, controller);
        workspace.update(cx, |view, _, cx| {
            // Remove a preceding row while the editor is offscreen. Its callback must follow the stable ID.
            view.apply_environment_manager_draft(cx, |dialog| dialog.remove_variable(0));
        });
        visual.run_until_parked();
        workspace.scroll_manager_to(cx, 0, ScrollStrategy::Top);
        visual.run_until_parked();
        visual.debug_bounds(selector).unwrap();
        workspace.assert_manager_field_focus(cx, &focus, controller);
        workspace.update(cx, |view, _, _| {
            let dialog = view.environment_manager_dialog.as_ref().unwrap();
            let index = dialog
                .variable_row_ids
                .iter()
                .position(|id| crate::app::dialogs::EnvironmentVariableRowId::Direct(*id) == row_id)
                .unwrap();
            let EnvironmentVariable::Plain(variable) = &dialog.draft().variables[index] else {
                panic!("plain variable")
            };
            assert_eq!(
                environment_variable_text(variable).0,
                value_before,
                "scrolling must preserve an existing draft edit"
            );
        });
        cx.simulate_input(workspace.window.into(), "edited");
        visual.run_until_parked();
        workspace.update(cx, |view, _, _| {
            let dialog = view.environment_manager_dialog.as_ref().unwrap();
            let index = dialog
                .variable_row_ids
                .iter()
                .position(|id| crate::app::dialogs::EnvironmentVariableRowId::Direct(*id) == row_id)
                .unwrap();
            let EnvironmentVariable::Plain(variable) = &dialog.draft().variables[index] else {
                panic!("plain variable")
            };
            if field_kind == "name" {
                assert!(variable.name.as_ref().unwrap().contains("edited"));
            } else {
                let value = environment_variable_text(variable).0;
                assert!(value.contains("before") && value.contains("edited"));
            }
            let EnvironmentVariable::Plain(next) = &dialog.draft().variables[index + 1] else {
                panic!("plain variable")
            };
            assert_eq!(next.name.as_deref(), Some("focus-1"));
            assert_eq!(environment_variable_text(next).0, "value-1");
        });
        workspace.scroll_manager_to(cx, 70, ScrollStrategy::Top);
        visual.run_until_parked();
        // The name may have changed, so check the value cell as the row's visibility marker.
        let updated_name = workspace.update(cx, |view, _, _| {
            let dialog = view.environment_manager_dialog.as_ref().unwrap();
            let index = dialog
                .variable_row_ids
                .iter()
                .position(|id| crate::app::dialogs::EnvironmentVariableRowId::Direct(*id) == row_id)
                .unwrap();
            let EnvironmentVariable::Plain(variable) = &dialog.draft().variables[index] else {
                panic!("plain variable")
            };
            variable.name.clone().unwrap()
        });
        let updated_selector: &'static str =
            Box::leak(format!("environment-variable-value-{updated_name}").into_boxed_str());
        assert!(visual.debug_bounds(updated_selector).is_none());
        let other = visual
            .debug_bounds("environment-variable-value-focus-68")
            .unwrap();
        visual.simulate_click(other.center(), Modifiers::default());
        visual.run_until_parked();
        let (other_focus, other_id, weak_field) = workspace.update(cx, |view, window, cx| {
            let (id, _, field) = view
                .environment_manager_dialog
                .as_ref()
                .unwrap()
                .active_field
                .as_ref()
                .unwrap();
            assert_ne!(field.entity_id(), controller);
            (window.focused(cx).unwrap(), id.clone(), field.downgrade())
        });
        workspace.scroll_manager_to(cx, 0, ScrollStrategy::Top);
        visual.run_until_parked();
        visual.debug_bounds(updated_selector).unwrap();
        workspace.update(cx, |view, window, cx| {
            assert_eq!(window.focused(cx), Some(other_focus));
            view.apply_environment_manager_draft(cx, |dialog| {
                let index = dialog
                    .variable_row_ids
                    .iter()
                    .position(|id| {
                        crate::app::dialogs::EnvironmentVariableRowId::Direct(*id) == other_id
                    })
                    .unwrap();
                dialog.remove_variable(index);
                assert!(dialog.active_field.is_none());
            });
        });
        visual.run_until_parked();
        assert!(
            weak_field.upgrade().is_none(),
            "removed offscreen field must be released"
        );
    }
}

#[gpui_kit::test]
fn environment_manager_releases_the_field_on_blur_environment_change_and_close(
    cx: &mut TestAppContext,
) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.open_manager(cx, "base");
    workspace.update(cx, |_, window, _| window.activate_window());
    workspace.add_manager_variables(cx, "cleanup", 80);
    cx.run_until_parked();
    let mut visual = workspace.visual(cx);
    let field = visual
        .debug_bounds("environment-variable-value-host")
        .unwrap();
    visual.simulate_click(field.center(), Modifiers::default());
    visual.run_until_parked();
    let blurred_field = workspace.update(cx, |view, _, _| {
        view.environment_manager_dialog
            .as_ref()
            .unwrap()
            .active_field
            .as_ref()
            .unwrap()
            .2
            .downgrade()
    });
    workspace.scroll_manager_to(cx, 70, ScrollStrategy::Top);
    visual.run_until_parked();
    workspace.update(cx, |view, window, cx| window.focus(&view.focus_handle, cx));
    visual.run_until_parked();
    workspace.update(cx, |view, _, _| {
        assert!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .active_field
                .is_none()
        )
    });
    assert!(
        blurred_field.upgrade().is_none(),
        "ending an offscreen edit must release its controller"
    );
    workspace.scroll_manager_to(cx, 0, ScrollStrategy::Top);
    visual.run_until_parked();
    let field = visual
        .debug_bounds("environment-variable-value-host")
        .unwrap();
    visual.simulate_click(field.center(), Modifiers::default());
    visual.run_until_parked();
    workspace.update(cx, |view, _, cx| {
        assert!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .active_field
                .is_some()
        );
        // Discard the test draft so switching does not open a dirty-draft prompt.
        let original = view
            .loaded_workspace
            .as_ref()
            .unwrap()
            .workspace()
            .environments()
            .iter()
            .find(|environment| environment.name == "base")
            .unwrap()
            .clone();
        *view
            .environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut() = original;
        view.select_environment_manager_environment("development", cx);
        assert!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .active_field
                .is_none()
        );
    });
    visual.run_until_parked();
    let field = visual
        .debug_bounds("environment-variable-value-host")
        .unwrap();
    visual.simulate_click(field.center(), Modifiers::default());
    visual.run_until_parked();
    workspace.update(cx, |view, window, cx| {
        assert!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .active_field
                .is_some()
        );
        view.close_environment_manager_dialog(window, cx);
        assert!(view.environment_manager_dialog.is_none());
    });
    visual.run_until_parked();
}

#[gpui_kit::test]
fn inherited_value_keeps_its_controller_when_virtualized_and_promoted_to_an_override(
    cx: &mut TestAppContext,
) {
    // Keep inherited rows below the promoted row so a wrong scroll target cannot
    // be hidden by clamping at the end of a short list.
    let extra_inherited = (0..30)
        .map(|index| format!("        - name: parent-extra-{index}\n          value: inherited\n"))
        .collect::<String>();
    let source = fs::read_to_string(environment_fixture()).unwrap().replacen(
        "    - name: development",
        &format!("{extra_inherited}    - name: development"),
        1,
    );
    let workspace = EnvironmentWorkspace::writable_source(cx, "mixed-promotion", &source);
    workspace.open_manager(cx, "development");
    workspace.update(cx, |_, window, _| window.activate_window());
    workspace.add_manager_variables(cx, "inherited-focus", 80);
    workspace.update(cx, |view, _, cx| {
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.add_variable(EnvironmentVariable::Secret(SecretVariable {
                name: Some("direct-secret".into()),
                value_type: None,
                disabled: false,
            }));
        })
    });
    let inherited_index = workspace.update(cx, |view, _, _| {
        view.environment_manager_dialog
            .as_ref()
            .unwrap()
            .draft()
            .variables
            .iter()
            .filter(|variable| !variable.is_secret())
            .count()
    });
    workspace.scroll_manager_to(cx, inherited_index, ScrollStrategy::Top);
    cx.run_until_parked();
    let mut visual = workspace.visual(cx);
    assert!(
        visual
            .debug_bounds("environment-variable-name-baseUrl")
            .is_none(),
        "inherited names stay read-only"
    );
    let field = visual
        .debug_bounds("environment-variable-value-baseUrl")
        .unwrap();
    visual.simulate_click(field.center(), Modifiers::default());
    visual.run_until_parked();
    let (focus, controller) = workspace.update(cx, |view, window, cx| {
        let active = view
            .environment_manager_dialog
            .as_ref()
            .unwrap()
            .active_field
            .as_ref()
            .expect("inherited value must retain its controller");
        assert!(matches!(&active.0, crate::app::dialogs::EnvironmentVariableRowId::Inherited { defined_in, name } if defined_in == "base" && name == "baseUrl"));
        (window.focused(cx).unwrap(), active.2.entity_id())
    });
    workspace.scroll_manager_to(cx, 0, ScrollStrategy::Top);
    visual.run_until_parked();
    assert!(
        visual
            .debug_bounds("environment-variable-value-baseUrl")
            .is_none(),
        "inherited row must leave the rendered range"
    );
    workspace.scroll_manager_to(cx, inherited_index, ScrollStrategy::Top);
    visual.run_until_parked();
    visual
        .debug_bounds("environment-variable-value-baseUrl")
        .unwrap();
    workspace.assert_manager_field_focus(cx, &focus, controller);
    cx.simulate_input(workspace.window.into(), "!");
    visual.run_until_parked();
    // The first edit changes the row's identity and makes its name directly editable.
    visual
        .debug_bounds("environment-variable-name-baseUrl")
        .unwrap();
    let promoted = visual
        .debug_bounds("environment-variable-value-baseUrl")
        .unwrap();
    let viewport = visual
        .debug_bounds("environment-manager-variables")
        .unwrap();
    assert!(
        promoted.origin.y >= viewport.origin.y
            && promoted.origin.y + promoted.size.height <= viewport.origin.y + viewport.size.height,
        "promoted variable must remain inside the visible Variables tab viewport"
    );
    workspace.assert_manager_field_focus(cx, &focus, controller);
    cx.simulate_input(workspace.window.into(), "continued");
    visual.run_until_parked();
    workspace.assert_manager_field_focus(cx, &focus, controller);
    let direct_index = workspace.update(cx, |view, _, _| {
        let dialog = view.environment_manager_dialog.as_ref().unwrap();
        let matches: Vec<_> = dialog
            .draft()
            .variables
            .iter()
            .enumerate()
            .filter_map(|(index, variable)| match variable {
                EnvironmentVariable::Plain(variable)
                    if variable.name.as_deref() == Some("baseUrl") =>
                {
                    Some((index, variable))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            matches.len(),
            1,
            "continued typing must update one override"
        );
        assert_eq!(
            dialog.active_field.as_ref().unwrap().0,
            crate::app::dialogs::EnvironmentVariableRowId::Direct(
                dialog.variable_row_ids[matches[0].0]
            )
        );
        let value = environment_variable_text(matches[0].1).0;
        assert!(
            value.contains('!') && value.contains("continued"),
            "override value: {value}"
        );

        let parent = view
            .loaded_workspace
            .as_ref()
            .unwrap()
            .workspace()
            .environments()
            .iter()
            .find(|environment| environment.name == "base")
            .unwrap();
        let parent_variable = parent
            .variables
            .iter()
            .find_map(|variable| match variable {
                EnvironmentVariable::Plain(variable)
                    if variable.name.as_deref() == Some("baseUrl") =>
                {
                    Some(variable)
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(
            environment_variable_text(parent_variable).0,
            "https://{{host}}"
        );
        matches[0].0
    });
    workspace.scroll_manager_to(cx, 0, ScrollStrategy::Top);
    visual.run_until_parked();
    assert!(
        visual
            .debug_bounds("environment-variable-value-baseUrl")
            .is_none()
    );
    assert_eq!(
        direct_index,
        inherited_index + 1,
        "full draft index includes the hidden secret"
    );
    workspace.scroll_manager_to(cx, inherited_index, ScrollStrategy::Top);
    visual.run_until_parked();
    visual
        .debug_bounds("environment-variable-value-baseUrl")
        .unwrap();
    workspace.assert_manager_field_focus(cx, &focus, controller);
}

#[gpui_kit::test]
fn environment_manager_scrolls_a_new_row_into_view(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.open_manager(cx, "base");
    workspace.update(cx, |view, _, cx| {
        view.apply_environment_manager_draft(cx, |dialog| {
            for index in 0..40 {
                dialog.add_variable(EnvironmentVariable::Plain(Variable {
                    name: Some(format!("scroll-{index}")),
                    value: Some(VariableValueSet::Single(VariableValue::String(format!(
                        "value-{index}"
                    )))),
                    disabled: false,
                }));
            }
        });
    });
    cx.run_until_parked();

    let variable_index = workspace.update(cx, |view, _, _| {
        view.environment_manager_dialog
            .as_ref()
            .unwrap()
            .draft()
            .variables
            .len()
    });
    let mut visual = workspace.visual(cx);
    let add_variable = visual
        .debug_bounds("environment-manager-add-variable")
        .expect("add variable should render");
    visual.simulate_click(add_variable.center(), Modifiers::default());
    visual.run_until_parked();
    let variable_name: &'static str =
        Box::leak(format!("environment-variable-name-{variable_index}").into_boxed_str());
    visual
        .debug_bounds(variable_name)
        .expect("the new variable row should scroll into view");
    let offset_y = workspace.update(cx, |view, _, _| {
        view.environment_variables_scroll
            .0
            .borrow()
            .base_handle
            .offset()
            .y
    });
    assert!(
        offset_y < px(0.0),
        "adding a variable below the fold should scroll the list, offset={offset_y:?}"
    );

    let secrets_tab = visual.debug_bounds("environment-tab-1").unwrap();
    visual.simulate_click(secrets_tab.center(), Modifiers::default());
    visual.run_until_parked();
    assert!(
        visual
            .debug_bounds("environment-manager-add-variable")
            .is_none()
    );
    let add_secret = visual
        .debug_bounds("environment-manager-add-secret")
        .expect("add secret should render");
    visual.simulate_click(add_secret.center(), Modifiers::default());
    visual.run_until_parked();
    let secret_name: &'static str =
        Box::leak(format!("environment-variable-name-{}", variable_index + 1).into_boxed_str());
    visual
        .debug_bounds(secret_name)
        .expect("the new secret row should scroll into view");
    workspace.update(cx, |view, _, _| {
        assert!(matches!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .draft()
                .variables
                .last(),
            Some(EnvironmentVariable::Secret(_))
        ));
    });
}

#[gpui_kit::test]
fn environment_manager_virtualizes_rows_and_resets_scroll_on_environment_change(
    cx: &mut TestAppContext,
) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.open_manager(cx, "base");
    workspace.add_manager_variables(cx, "virtual", 500);
    cx.run_until_parked();

    let mut visual = workspace.visual(cx);
    visual
        .debug_bounds("environment-variable-value-virtual-0")
        .expect("first variable should render");
    assert!(
        visual
            .debug_bounds("environment-variable-value-virtual-499")
            .is_none(),
        "offscreen rows should not render"
    );
    visual
        .debug_bounds("environment-manager-add-variable")
        .expect("add variable should stay available while the list is scrolled");
    assert!(
        visual
            .debug_bounds("environment-manager-add-secret")
            .is_none()
    );
    let rendered = workspace.update(cx, |view, _, _| view.rendered_environment_variable_rows);
    assert!(rendered > 0 && rendered < 40, "rendered {rendered} rows");

    workspace.update(cx, |view, _, cx| {
        let last_index = view
            .environment_manager_dialog
            .as_ref()
            .unwrap()
            .draft()
            .variables
            .len()
            .saturating_sub(1);
        view.environment_variables_scroll
            .scroll_to_item_strict(last_index, ScrollStrategy::Bottom);
        cx.notify();
    });
    visual.run_until_parked();
    visual
        .debug_bounds("environment-variable-value-virtual-499")
        .expect("scrolling should render the last variable");
    visual
        .debug_bounds("environment-manager-add-variable")
        .expect("add variable should stay available after scrolling to the end");
    assert!(
        visual
            .debug_bounds("environment-manager-add-secret")
            .is_none()
    );
    assert!(
        visual
            .debug_bounds("environment-variable-value-virtual-0")
            .is_none()
    );

    workspace.update(cx, |view, _, cx| {
        let original = view
            .loaded_workspace
            .as_ref()
            .unwrap()
            .workspace()
            .environments()
            .iter()
            .find(|environment| environment.name == "base")
            .unwrap()
            .clone();
        *view
            .environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut() = original;
        let previous_scroll = view.environment_variables_scroll.0.clone();
        view.select_environment_manager_environment("development", cx);
        assert_eq!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .original_name,
            "development"
        );
        assert!(!Rc::ptr_eq(
            &previous_scroll,
            &view.environment_variables_scroll.0
        ));
        assert_eq!(
            view.environment_variables_scroll
                .0
                .borrow()
                .base_handle
                .offset()
                .y,
            px(0.0)
        );
    });
}

#[gpui_kit::test]
fn environment_manager_protects_dirty_draft_and_restores_create_focus(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        assert_eq!(
            window.focused(cx),
            Some(view.environment_manager_dialog_focus.clone())
        );
        view.open_create_environment_dialog(window, cx);
        assert!(view.create_environment_dialog.is_some());
        assert_eq!(
            window.focused(cx),
            Some(view.create_environment_dialog_focus.clone())
        );
        view.close_create_environment_dialog(window, cx);
        assert!(view.create_environment_dialog.is_none());
        assert_eq!(
            window.focused(cx),
            Some(view.environment_manager_dialog_focus.clone())
        );
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "renamed-development".to_owned();
    });
    cx.run_until_parked();

    {
        let mut visual = workspace.visual(cx);
        let add = visual
            .debug_bounds("environment-manager-add")
            .expect("add-environment control should render");
        visual.simulate_click(add.center(), Modifiers::default());
        visual.run_until_parked();
    }

    workspace.update(cx, |view, window, cx| {
        let draft_name = |view: &ProbeApp| {
            view.environment_manager_dialog
                .as_ref()
                .map(|dialog| dialog.draft().name.clone())
        };
        assert!(view.create_environment_dialog.is_none());
        assert_eq!(draft_name(view).as_deref(), Some("renamed-development"));
        view.open_create_environment_dialog(window, cx);
        assert!(view.create_environment_dialog.is_none());
        assert!(
            has_active_toast(
                view,
                ToastIntent::Error,
                "Save or discard unsaved environment changes first."
            ),
            "{:?}",
            toast_debug(view)
        );
        view.create_named_environment("staging".to_owned(), window, cx);
        assert_eq!(draft_name(view).as_deref(), Some("renamed-development"));
    });
}

#[gpui_kit::test]
fn environment_manager_validation_errors_are_scoped_and_dismissible(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        view.show_toast(ToastIntent::Error, "App-level error", cx);
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "  ".to_owned();
        view.save_environment_manager_dialog(window, cx);
        assert!(
            has_active_toast(
                view,
                ToastIntent::Error,
                "Environment and variable names are required."
            ),
            "{:?}",
            toast_debug(view)
        );
        assert!(
            has_active_toast(view, ToastIntent::Error, "App-level error"),
            "{:?}",
            toast_debug(view)
        );
    });
    cx.run_until_parked();

    let mut visual = workspace.visual(cx);
    visual.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(150));
    cx.run_until_parked();
    visual.run_until_parked();
    let close = visual
        .debug_bounds("toast-close-1")
        .expect("the validation toast should expose a close action");
    visual.simulate_click(close.center(), Modifiers::default());
    visual.run_until_parked();

    workspace.update(cx, |view, _, _| {
        assert!(view.environment_dialog_error.is_none());
        assert!(
            !has_active_toast(
                view,
                ToastIntent::Error,
                "Environment and variable names are required."
            ),
            "{:?}",
            toast_debug(view)
        );
        assert!(
            has_active_toast(view, ToastIntent::Error, "App-level error"),
            "{:?}",
            toast_debug(view)
        );
        assert!(view.environment_manager_dialog.is_some());
    });
}

#[gpui_kit::test]
fn environment_manager_routes_blocked_save_and_create_failures_to_its_error(
    cx: &mut TestAppContext,
) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);

        view.pending_environment_saves
            .insert(("development".to_owned(), "host".to_owned()));
        view.save_environment_manager_dialog(window, cx);
        assert!(
            has_active_toast(
                view,
                ToastIntent::Error,
                "Wait for the current save to finish."
            ),
            "{:?}",
            toast_debug(view)
        );
        view.pending_environment_saves.clear();

        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "base".to_owned();
        view.save_environment_manager_dialog(window, cx);
        assert!(
            has_active_toast(view, ToastIntent::Error, "Could not save environment:"),
            "{:?}",
            toast_debug(view)
        );

        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "development".to_owned();
        view.open_create_environment_dialog(window, cx);
        *view
            .create_environment_dialog
            .as_mut()
            .expect("create dialog should open") = "base".to_owned();
        view.submit_create_environment_dialog(window, cx);
        assert!(view.create_environment_dialog.is_some());
        assert!(
            has_active_toast(view, ToastIntent::Error, "Could not create environment:"),
            "{:?}",
            toast_debug(view)
        );
    });
}

#[gpui_kit::test]
fn environment_dialog_auto_dismisses_errors_when_their_condition_resolves(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "  ".to_owned();
        view.save_environment_manager_dialog(window, cx);
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.draft_mut().name = "development".to_owned();
        });
    });
    cx.run_until_parked();
    workspace.update(cx, |view, _, _| {
        assert!(view.environment_dialog_error.is_none())
    });

    workspace.update(cx, |view, window, cx| {
        view.pending_environment_saves
            .insert(("development".to_owned(), "host".to_owned()));
        view.save_environment_manager_dialog(window, cx);
        view.pending_environment_saves.clear();
        cx.notify();
    });
    cx.run_until_parked();
    workspace.update(cx, |view, _, _| {
        assert!(view.environment_dialog_error.is_none())
    });

    workspace.update(cx, |view, window, cx| {
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "base".to_owned();
        view.save_environment_manager_dialog(window, cx);
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.draft_mut().name = "development".to_owned();
        });
    });
    cx.run_until_parked();
    workspace.update(cx, |view, window, cx| {
        assert!(
            has_active_toast(view, ToastIntent::Error, "Could not save environment:"),
            "{:?}",
            toast_debug(view)
        );
        view.open_create_environment_dialog(window, cx);
        view.submit_create_environment_dialog(window, cx);
        *view
            .create_environment_dialog
            .as_mut()
            .expect("create dialog should remain open") = "staging".to_owned();
        cx.notify();
    });
    cx.run_until_parked();
    workspace.update(cx, |view, _, _| {
        assert!(view.environment_dialog_error.is_none());
        assert_eq!(view.create_environment_dialog.as_deref(), Some("staging"));
    });
}

fn saved_environment(workspace: &EnvironmentWorkspace, name: &str) -> Option<Environment> {
    probe_opencollection::load_workspace(&workspace.path)
        .expect("saved environments should load")
        .workspace()
        .environments()
        .iter()
        .find(|environment| environment.name == name)
        .cloned()
}

#[gpui_kit::test]
fn environment_manager_saves_plain_variables_and_parent(cx: &mut TestAppContext) {
    let source = fs::read_to_string(environment_fixture())
        .unwrap()
        .replace("\r\n", "\n");
    let source = source.replace(
        "    - name: development",
        concat!(
            "    - name: development\n",
            "      clientCertificates:\n",
            "        - domain: dev.example.com\n",
            "          type: pem\n",
            "          certificateFilePath: ./certs/dev.pem\n",
            "          privateKeyFilePath: ./certs/dev-key.pem\n",
            "          passphrase: '{{certPassphrase}}'\n",
            "        - domain: dev.example.com\n",
            "          type: pkcs12\n",
            "          pkcs12FilePath: ./certs/dev.p12\n",
            "          disabled: true",
        ),
    );
    let workspace = EnvironmentWorkspace::writable_source(cx, "manager-save", &source);
    let certificates = saved_environment(&workspace, "development")
        .unwrap()
        .client_certificates;
    assert_eq!(certificates.len(), 2);
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        let dialog = view.environment_manager_dialog.as_mut().unwrap();
        dialog.draft_mut().extends = None;
        dialog
            .draft_mut()
            .variables
            .push(EnvironmentVariable::Plain(Variable {
                name: Some("region".to_owned()),
                value: Some(VariableValueSet::Single(VariableValue::String(
                    "ap-southeast-2".to_owned(),
                ))),
                disabled: false,
            }));
        view.save_environment_manager_dialog(window, cx);
    });
    cx.run_until_parked();

    workspace.update(cx, |view, _, _| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        assert!(
            has_active_toast(view, ToastIntent::Success, "Environment saved."),
            "{:?}",
            toast_debug(view)
        );
    });
    let development = saved_environment(&workspace, "development").unwrap();
    assert_eq!(development.extends, None);
    assert_eq!(development.client_certificates, certificates);
    assert_eq!(workspace.store.get_calls(), 0);
    workspace.update(cx, |view, _, _| {
        let loaded = view.loaded_workspace.as_ref().unwrap();
        assert_eq!(
            loaded
                .workspace()
                .environments()
                .iter()
                .find(|env| env.name == "development")
                .unwrap()
                .client_certificates,
            certificates
        );
    });
    assert!(development.variables.iter().any(|variable| matches!(
        variable,
        EnvironmentVariable::Plain(variable) if variable.name.as_deref() == Some("region")
    )));
}

#[gpui_kit::test]
fn platform_save_hotkey_saves_dirty_environment_manager(cx: &mut TestAppContext) {
    cx.update(bind_platform_hotkeys);
    let workspace = EnvironmentWorkspace::writable(cx, "manager-save-hotkey");
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.draft_mut().extends = None;
        });
        assert!(!view.environment_manager_save_disabled());
    });
    cx.run_until_parked();

    cx.simulate_keystrokes(workspace.window.into(), save_shortcut());
    cx.run_until_parked();

    workspace.update(cx, |view, _, _| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        assert!(
            has_active_toast(view, ToastIntent::Success, "Environment saved."),
            "{:?}",
            toast_debug(view)
        );
        assert!(view.environment_manager_save_disabled());
    });
    assert_eq!(
        saved_environment(&workspace, "development")
            .unwrap()
            .extends,
        None
    );
}

#[gpui_kit::test]
fn platform_save_hotkey_is_disabled_when_environment_manager_has_nothing_to_save(
    cx: &mut TestAppContext,
) {
    cx.update(bind_platform_hotkeys);
    let workspace = EnvironmentWorkspace::writable(cx, "manager-save-hotkey-clean");
    let request_key = workspace.update(cx, |view, window, cx| {
        let request_key = view.loaded_workspace.as_ref().unwrap().requests()[0].key();
        view.select_request(request_key, cx);
        view.edit_request(
            request_key,
            |request| request.url = Some("https://dirty.example".to_owned()),
            cx,
        );
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        assert!(view.environment_manager_save_disabled());
        assert!(view.request_is_dirty(request_key));
        request_key
    });
    cx.run_until_parked();

    cx.simulate_keystrokes(workspace.window.into(), save_shortcut());
    cx.run_until_parked();

    workspace.update(cx, |view, _, _| {
        assert!(view.environment_manager_dialog.is_some());
        assert!(view.environment_manager_save_disabled());
        assert!(view.request_is_dirty(request_key));
        assert!(
            !has_active_toast(view, ToastIntent::Success, "Environment saved."),
            "{:?}",
            toast_debug(view)
        );
        assert!(
            !has_active_toast(view, ToastIntent::Success, "Request saved."),
            "{:?}",
            toast_debug(view)
        );
    });
}

#[gpui_kit::test]
fn platform_save_hotkey_is_disabled_while_environment_manager_save_is_busy(
    cx: &mut TestAppContext,
) {
    cx.update(bind_platform_hotkeys);
    let workspace = EnvironmentWorkspace::writable(cx, "manager-save-hotkey-busy");
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.draft_mut().extends = None;
        });
        view.save_environment_manager_dialog(window, cx);
        assert!(view.environment_save_task.is_some());
        assert!(view.environment_manager_save_disabled());
        window.dispatch_action(Box::new(SubmitEnvironmentManagerDialog), cx);
        assert!(
            !has_active_toast(
                view,
                ToastIntent::Error,
                "Wait for the current save to finish."
            ),
            "{:?}",
            toast_debug(view)
        );
        assert!(view.environment_save_task.is_some());
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn environment_manager_save_ignores_edits_made_while_busy(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-save-busy");
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        view.save_environment_manager_dialog(window, cx);
        assert!(view.environment_save_task.is_some());
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.draft_mut().name = "hijacked".to_owned();
        });
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "hijacked".to_owned();
    });
    cx.run_until_parked();

    workspace.update(cx, |view, _, _| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        let dialog = view
            .environment_manager_dialog
            .as_ref()
            .expect("manager should rebind to the saved environment");
        assert_eq!(dialog.original_name, "development");
        assert_eq!(dialog.draft().name, "development");
    });
    assert!(saved_environment(&workspace, "development").is_some());
    assert!(saved_environment(&workspace, "hijacked").is_none());
}

fn manager_environment(view: &ProbeApp) -> Option<&str> {
    view.environment_manager_dialog
        .as_ref()
        .map(|dialog| dialog.original_name.as_str())
}

#[gpui_kit::test]
fn environment_manager_deletes_a_leaf_environment(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-delete");
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        view.delete_environment("development".to_owned(), window, cx);
    });
    cx.run_until_parked();

    workspace.update(cx, |view, window, cx| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        assert_eq!(manager_environment(view), Some("base"));
        assert_eq!(
            window.focused(cx),
            Some(view.environment_manager_dialog_focus.clone())
        );
    });
    assert!(saved_environment(&workspace, "development").is_none());
}

#[gpui_kit::test]
fn environment_manager_delete_preserves_a_dirty_draft_for_another_environment(
    cx: &mut TestAppContext,
) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-delete-other");
    workspace.update(cx, |view, window, cx| {
        view.create_named_environment("staging".to_owned(), window, cx)
    });
    cx.run_until_parked();

    workspace.update(cx, |view, window, cx| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        view.select_environment_manager_environment("development", cx);
        let dialog = view.environment_manager_dialog.as_mut().unwrap();
        assert_eq!(dialog.original_name, "development");
        dialog.draft_mut().name = "renamed-development".to_owned();
        view.delete_environment("staging".to_owned(), window, cx);
    });
    cx.run_until_parked();

    workspace.update(cx, |view, _, _| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        let dialog = view
            .environment_manager_dialog
            .as_ref()
            .expect("manager should keep the current draft");
        assert_eq!(dialog.original_name, "development");
        assert_eq!(dialog.draft().name, "renamed-development");
    });
}

#[gpui_kit::test]
fn environment_manager_delete_selects_a_neighbor(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-delete-neighbor");
    workspace.update(cx, |view, window, cx| {
        view.create_named_environment("staging".to_owned(), window, cx)
    });
    cx.run_until_parked();

    let previous_scroll = workspace.update(cx, |view, window, cx| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        view.select_environment_manager_environment("development", cx);
        let previous_scroll = view.environment_variables_scroll.0.clone();
        view.delete_environment("development".to_owned(), window, cx);
        previous_scroll
    });
    cx.run_until_parked();

    workspace.update(cx, |view, _, _| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        assert_eq!(manager_environment(view), Some("staging"));
        assert!(!Rc::ptr_eq(
            &previous_scroll,
            &view.environment_variables_scroll.0
        ));
    });
}

#[gpui_kit::test]
fn environment_manager_delete_shortcut_selects_neighbor_and_keeps_focus(cx: &mut TestAppContext) {
    cx.update(bind_platform_hotkeys);
    let workspace = EnvironmentWorkspace::writable(cx, "manager-delete-shortcut");
    workspace.open_manager(cx, "development");

    cx.simulate_keystrokes(workspace.window.into(), tree_delete_shortcut());
    cx.run_until_parked();
    workspace.update(cx, |view, _, _| {
        assert!(matches!(
            view.application_dialog.as_ref(),
            Some(ApplicationDialog::DeleteEnvironment { name, .. }) if name == "development"
        ));
    });

    cx.simulate_keystrokes(workspace.window.into(), destructive_dialog_shortcut());
    cx.run_until_parked();
    workspace.update(cx, |view, window, cx| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        assert!(view.application_dialog.is_none());
        assert_eq!(manager_environment(view), Some("base"));
        assert_eq!(
            window.focused(cx),
            Some(view.environment_manager_dialog_focus.clone())
        );
    });

    cx.simulate_keystrokes(workspace.window.into(), tree_delete_shortcut());
    cx.run_until_parked();
    workspace.update(cx, |view, _, _| {
        assert!(matches!(
            view.application_dialog.as_ref(),
            Some(ApplicationDialog::DeleteEnvironment { name, .. }) if name == "base"
        ));
    });
}

#[gpui_kit::test]
fn environment_manager_delete_of_the_last_environment_closes(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-delete-last");
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        view.delete_environment("development".to_owned(), window, cx);
    });
    cx.run_until_parked();

    workspace.update(cx, |view, window, cx| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        assert_eq!(manager_environment(view), Some("base"));
        view.delete_environment("base".to_owned(), window, cx);
    });
    cx.run_until_parked();

    workspace.update(cx, |view, window, cx| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        assert!(view.environment_manager_dialog.is_none());
        assert_eq!(window.focused(cx), Some(view.focus_handle.clone()));
    });
}

#[gpui_kit::test]
fn environment_manager_closes_when_the_workspace_resets(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    let other = http_environment_fixture().canonicalize().unwrap();
    let other_workspace = probe_opencollection::load_workspace(&other).unwrap();
    workspace.update(cx, |view, window, cx| {
        view.open_environment_manager_dialog(window, cx);
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "renamed-development".to_owned();
        view.set_workspace(other, other_workspace);
        assert!(view.environment_manager_dialog.is_none());
        let reloaded = probe_opencollection::load_workspace(&workspace.path).unwrap();
        view.set_workspace(workspace.path.clone(), reloaded);
        view.open_environment_manager_dialog(window, cx);
        view.close_workspace_now(cx);
        assert!(view.environment_manager_dialog.is_none());
    });
}

#[gpui_kit::test]
fn environment_manager_cached_rows_follow_draft_edits_and_selection(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.open_manager(cx, "development");
    let rows = |cx: &mut TestAppContext| {
        workspace.update(cx, |view, _, _| {
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .cached_effective_rows()
                .unwrap()
        })
    };
    let builds = workspace.update(cx, |view, _, _| {
        view.environment_manager_dialog
            .as_ref()
            .unwrap()
            .effective_row_builds
            .get()
    });
    workspace.update(cx, |view, _, _| {
        assert!(view.can_manage_secret("secretToken"));
        view.sync_secret_statuses_from_presence();
        assert_eq!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .effective_row_builds
                .get(),
            builds,
            "secret operations must share effective rows with the manager"
        );
    });
    let original = rows(cx);
    assert!(
        original
            .iter()
            .any(|row| row.variable.name() == Some("secretToken") && row.direct_index.is_none())
    );
    workspace.update(cx, |view, _, cx| {
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.add_variable(EnvironmentVariable::Plain(Variable {
                name: Some("baseUrl".into()),
                value: Some(VariableValueSet::Single(VariableValue::String(
                    "override".into(),
                ))),
                disabled: true,
            }));
        });
    });
    cx.run_until_parked();
    let overridden = rows(cx);
    assert!(!Rc::ptr_eq(&original, &overridden));
    let overrides = overridden
        .iter()
        .filter(|row| row.variable.name() == Some("baseUrl"))
        .collect::<Vec<_>>();
    assert_eq!(overrides.len(), 1);
    assert_eq!(overrides[0].direct_index, Some(2));
    assert!(
        matches!(&overrides[0].variable, EnvironmentVariable::Plain(variable) if variable.disabled && environment_variable_text(variable).0 == "override")
    );
    workspace.update(cx, |view, _, cx| {
        view.apply_environment_manager_draft(cx, |dialog| dialog.remove_variable(2));
    });
    cx.run_until_parked();
    assert!(
        rows(cx)
            .iter()
            .any(|row| row.variable.name() == Some("baseUrl") && row.direct_index.is_none())
    );
    workspace.update(cx, |view, _, cx| {
        view.apply_environment_manager_draft(cx, |dialog| dialog.draft_mut().extends = None);
    });
    cx.run_until_parked();
    assert!(rows(cx).iter().all(|row| row.direct_index.is_some()));
    assert!(
        !rows(cx)
            .iter()
            .any(|row| row.variable.name() == Some("secretToken"))
    );
    workspace.update(cx, |view, _, cx| {
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.draft_mut().extends = Some("base".into())
        });
        view.select_environment_manager_environment("base", cx);
    });
    cx.run_until_parked();
    let selected = rows(cx);
    assert!(
        selected
            .iter()
            .all(|row| row.defined_in == "base" && row.direct_index.is_some())
    );
    assert!(
        selected
            .iter()
            .any(|row| matches!(row.variable, EnvironmentVariable::Secret(_)))
    );
    // A future feature may edit outside apply_environment_manager_draft. The owner
    // must invalidate before lending the mutable draft, without adapter bookkeeping.
    workspace.update(cx, |view, _, cx| {
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "renamed-base".into();
        cx.notify();
    });
    cx.run_until_parked();
    let renamed = rows(cx);
    assert!(!Rc::ptr_eq(&selected, &renamed));
    assert!(renamed.iter().all(|row| row.defined_in == "renamed-base"));
}

#[gpui_kit::test]
fn environment_manager_context_menu_survives_reload_and_manual_dismissal(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-menu-reload");
    workspace.open_manager(cx, "development");
    workspace.update(cx, |view, window, cx| {
        let position = point(px(300.0), px(200.0));
        // Context target can differ from the environment being edited.
        view.open_environment_manager_context_menu("base".to_owned(), position, cx);
        let fresh = probe_opencollection::load_workspace(&workspace.path).unwrap();
        assert!(view.reconcile_filesystem_workspace(fresh, BTreeMap::new(), window, cx));
        let menu = view
            .transient
            .environment_manager_context_menu
            .as_ref()
            .unwrap();
        assert_eq!(menu.target, "base");
        assert_eq!(menu.position, position);
        view.close_environment_manager_context_menu(cx);
        let fresh = probe_opencollection::load_workspace(&workspace.path).unwrap();
        assert!(view.reconcile_filesystem_workspace(fresh, BTreeMap::new(), window, cx));
        assert!(view.transient.environment_manager_context_menu.is_none());
        view.open_environment_manager_context_menu("base".to_owned(), position, cx);
        view.close_environment_manager_dialog(window, cx);
        assert!(view.transient.environment_manager_context_menu.is_none());
    });
}

#[gpui_kit::test]
fn environment_manager_context_menu_dismisses_removed_target(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-menu-removed");
    workspace.open_manager(cx, "base");
    workspace.update(cx, |view, window, cx| {
        view.open_environment_manager_context_menu(
            "development".to_owned(),
            point(px(300.0), px(200.0)),
            cx,
        );
        let mut source = fs::read_to_string(&workspace.path)
            .unwrap()
            .replace("\r\n", "\n");
        let start = source.find("    - name: development\n").unwrap();
        let end = source.find("items:\n").unwrap();
        source.replace_range(start..end, "");
        fs::write(&workspace.path, source).unwrap();
        let fresh = probe_opencollection::load_workspace(&workspace.path).unwrap();
        assert!(view.reconcile_filesystem_workspace(fresh, BTreeMap::new(), window, cx));
        assert_eq!(manager_environment(view), Some("base"));
        assert!(view.transient.environment_manager_context_menu.is_none());
    });
}

#[gpui_kit::test]
fn environment_manager_rebinds_after_workspace_reload(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-reload");
    workspace.mark_stored(cx, &workspace.development_secret());
    let reload =
        || reconciled_workspace(probe_opencollection::load_workspace(&workspace.path).unwrap());
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        assert_eq!(
            manager_status(view, "secretToken"),
            Some(SecretUiStatus::Stored)
        );
        view.apply_reconciled_workspace(reload(), cx);
        assert_eq!(manager_environment(view), Some("development"));
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "renamed-development".to_owned();
        view.apply_reconciled_workspace(reload(), cx);
        assert_eq!(
            view.environment_manager_dialog
                .as_ref()
                .map(|dialog| dialog.draft().name.as_str()),
            Some("renamed-development")
        );
        assert_eq!(
            manager_status(view, "secretToken"),
            Some(SecretUiStatus::Stored),
            "a reload must not relabel a stored secret from the unsaved environment name"
        );
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.draft_mut().name = "development".to_owned();
        });
        assert_eq!(
            manager_status(view, "secretToken"),
            Some(SecretUiStatus::Stored)
        );
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "renamed-development".to_owned();
        assert!(view.toasts.is_empty(), "{:?}", toast_debug(view));
    });

    cx.run_until_parked();
    let previous_rows = workspace.update(cx, |view, _, _| {
        view.environment_manager_dialog
            .as_ref()
            .unwrap()
            .cached_effective_rows()
            .unwrap()
    });
    let mut parent_changed = probe_opencollection::load_workspace(&workspace.path).unwrap();
    let mut parent = parent_changed.workspace().environments()[0].clone();
    parent.variables.push(EnvironmentVariable::Plain(Variable {
        name: Some("newInherited".into()),
        value: None,
        disabled: false,
    }));
    let saved = parent_changed
        .prepare_environment_replace("base", parent)
        .unwrap()
        .execute()
        .unwrap();
    parent_changed.complete_environment_replace(saved).unwrap();
    workspace.update(cx, |view, _, cx| {
        view.apply_reconciled_workspace(reconciled_workspace(parent_changed), cx);
        let dialog = view.environment_manager_dialog.as_ref().unwrap();
        assert_eq!(dialog.draft().name, "renamed-development");
        assert!(
            dialog.cached_effective_rows().is_none(),
            "parent changes must invalidate a retained dirty draft"
        );
    });
    cx.run_until_parked();
    workspace.update(cx, |view, _, _| {
        let rows = view
            .environment_manager_dialog
            .as_ref()
            .unwrap()
            .cached_effective_rows()
            .unwrap();
        assert!(!Rc::ptr_eq(&previous_rows, &rows));
        let inherited = rows
            .iter()
            .find(|row| row.variable.name() == Some("newInherited"))
            .unwrap();
        assert_eq!(inherited.defined_in, "base");
        assert_eq!(inherited.direct_index, None);
    });
    let mut changed = probe_opencollection::load_workspace(&workspace.path).unwrap();
    let mut replacement = changed.workspace().environments()[1].clone();
    replacement.extends = None;
    let saved = changed
        .prepare_environment_replace("development", replacement)
        .unwrap()
        .execute()
        .unwrap();
    changed.complete_environment_replace(saved).unwrap();

    workspace.update(cx, |view, _, cx| {
        view.apply_reconciled_workspace(reconciled_workspace(changed), cx);
        let dialog = view
            .environment_manager_dialog
            .as_ref()
            .expect("manager should rebind to disk");
        assert_eq!(dialog.original_name, "development");
        assert_eq!(dialog.draft().name, "development");
        assert_eq!(dialog.draft().extends, None);
        assert!(
            has_active_toast(
                view,
                ToastIntent::Error,
                "This environment changed on disk. Unsaved environment edits were discarded."
            ),
            "{:?}",
            toast_debug(view)
        );
    });

    let mut remaining = probe_opencollection::load_workspace(&workspace.path).unwrap();
    let saved = remaining
        .prepare_environment_delete("development")
        .unwrap()
        .execute()
        .unwrap();
    remaining.complete_environment_delete(saved).unwrap();

    workspace.update(cx, |view, _, cx| {
        view.apply_reconciled_workspace(reconciled_workspace(remaining), cx);
        assert!(view.environment_manager_dialog.is_none());
    });
}

#[gpui_kit::test]
fn environment_manager_cancel_with_unsaved_changes_prompts(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.update(cx, |view, window, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.open_environment_manager_dialog(window, cx);
        view.environment_manager_dialog
            .as_mut()
            .unwrap()
            .draft_mut()
            .name = "renamed-development".to_owned();
        view.request_close_environment_manager_dialog(window, cx);
        assert!(matches!(
            view.application_dialog,
            Some(ApplicationDialog::UnsavedEnvironment)
        ));
        assert!(view.environment_manager_dialog.is_some());
    });
    cx.run_until_parked();

    {
        let mut visual = workspace.visual(cx);
        let cancel = visual
            .debug_bounds("application-dialog-cancel")
            .expect("unsaved environment warning should render Cancel");
        visual.simulate_click(cancel.center(), Modifiers::default());
        visual.run_until_parked();
    }

    workspace.update(cx, |view, window, cx| {
        assert!(view.application_dialog.is_none());
        assert_eq!(
            view.environment_manager_dialog
                .as_ref()
                .map(|dialog| dialog.draft().name.as_str()),
            Some("renamed-development")
        );
        view.request_close_environment_manager_dialog(window, cx);
        view.handle_application_dialog_action(ApplicationDialogAction::Discard, window, cx);
        assert!(view.application_dialog.is_none());
        assert!(view.environment_manager_dialog.is_none());
    });
}

#[gpui_kit::test]
fn environment_manager_context_menu_deletes_an_environment(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-context-delete");
    workspace.open_manager(cx, "development");

    {
        let mut visual = workspace.visual(cx);
        let dialog = visual
            .debug_bounds("environment-manager-dialog")
            .expect("environment manager should render");
        workspace.update(cx, |view, _, cx| {
            view.open_environment_manager_context_menu(
                "development".to_owned(),
                dialog.center(),
                cx,
            );
        });
        visual.run_until_parked();
        let delete = visual
            .debug_bounds("environment-manager-delete")
            .expect("environment context menu should include Delete");
        visual.simulate_click(delete.center(), Modifiers::default());
        visual.run_until_parked();
    }

    workspace.update(cx, |view, _, _| {
        assert!(matches!(
            view.application_dialog.as_ref(),
            Some(ApplicationDialog::DeleteEnvironment { name, .. }) if name == "development"
        ));
    });
}

#[gpui_kit::test]
fn create_environment_dialog_cannot_close_while_persistence_is_running(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "create-env-cancel-busy");
    workspace.update(cx, |view, window, cx| {
        view.open_create_environment_dialog(window, cx);
        *view
            .create_environment_dialog
            .as_mut()
            .expect("create dialog should open") = "staging".to_owned();
        view.submit_create_environment_dialog(window, cx);
        assert!(view.environment_save_task.is_some());

        view.close_create_environment_dialog(window, cx);
        assert!(view.create_environment_dialog.is_some());
        assert_eq!(
            window.focused(cx),
            Some(view.create_environment_dialog_focus.clone())
        );
    });
    cx.run_until_parked();

    workspace.update(cx, |view, _, _| {
        assert!(view.environment_save_task.is_none());
        assert!(view.create_environment_dialog.is_none());
        assert_eq!(view.shell.selected_environment(), Some("staging"));
    });
}

#[gpui_kit::test]
fn creating_an_environment_from_the_switcher_persists_and_selects_it(cx: &mut TestAppContext) {
    cx.update(bind_platform_hotkeys);
    let workspace = EnvironmentWorkspace::writable(cx, "create-env");
    workspace.update(cx, |_, _, cx| cx.notify());
    cx.run_until_parked();

    {
        let mut visual = workspace.visual(cx);
        let trigger = visual
            .debug_bounds("request-environment-trigger")
            .expect("environment switcher should render");
        visual.simulate_click(trigger.center(), Modifiers::default());
        visual.run_until_parked();
        let create = visual
            .debug_bounds("request-environment-action-0")
            .expect("Create environment action should render");
        visual.simulate_click(create.center(), Modifiers::default());
        visual.run_until_parked();
    }
    cx.run_until_parked();

    workspace.update(cx, |view, _, cx| {
        *view
            .create_environment_dialog
            .as_mut()
            .expect("create dialog should open") = "staging".to_owned();
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes(workspace.window.into(), "enter");
    cx.run_until_parked();

    workspace.update(cx, |view, _, _| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        assert_eq!(view.shell.selected_environment(), Some("staging"));
    });
    assert!(saved_environment(&workspace, "staging").is_some());
}

#[gpui_kit::test]
fn filesystem_reload_keeps_the_create_environment_dialog(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "create-env-reload");
    workspace.update(cx, |view, window, cx| {
        view.open_create_environment_dialog(window, cx);
        *view
            .create_environment_dialog
            .as_mut()
            .expect("create dialog should open") = "staging".to_owned();
        let fresh = reconciled_workspace(
            probe_opencollection::load_workspace(&workspace.path).expect("fixture should reload"),
        );
        view.apply_reconciled_workspace(fresh, cx);
        assert_eq!(view.create_environment_dialog.as_deref(), Some("staging"));
    });
}

#[gpui_kit::test]
fn create_environment_dialog_rejects_an_empty_name(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "create-env-empty");
    workspace.update(cx, |view, window, cx| {
        view.open_create_environment_dialog(window, cx);
        view.submit_create_environment_dialog(window, cx);
        assert!(
            has_active_toast(view, ToastIntent::Error, "Environment name is required."),
            "{:?}",
            toast_debug(view)
        );
        assert!(view.create_environment_dialog.is_some());
    });
    cx.run_until_parked();

    let mut visual = workspace.visual(cx);
    visual.run_until_parked();
    visual
        .debug_bounds("toast-0")
        .expect("validation error should render as a toast");
}

#[gpui_kit::test]
fn environment_selection_is_shared_when_opening_another_request(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.update(cx, |view, _, cx| {
        let requests = view.loaded_workspace.as_ref().unwrap().requests();
        let (first, second) = (requests[0].key(), requests[1].key());
        view.select_request(first, cx);
        view.shell
            .select_environment(Some("development".to_owned()));
        view.select_request(second, cx);
        assert_eq!(view.shell.selected_environment(), Some("development"));
    });
}

#[gpui_kit::test]
fn environment_selection_is_restored_when_reopening_a_workspace(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    workspace.update(cx, |view, _, cx| {
        let request_key = view.loaded_workspace.as_ref().unwrap().requests()[0].key();
        view.select_request(request_key, cx);
        view.select_environment(Some("development".to_owned()), cx);
        view.close_workspace_now(cx);
    });

    let reloaded = probe_opencollection::load_workspace(&workspace.path).unwrap();
    workspace.update(cx, |view, _, _| {
        view.set_workspace(workspace.path.clone(), reloaded);
        assert_eq!(view.shell.selected_environment(), Some("development"));
    });
}

#[gpui_kit::test]
fn environment_selection_is_remembered_per_workspace(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::open(cx);
    let second = http_environment_fixture().canonicalize().unwrap();
    let load = |path: &PathBuf| probe_opencollection::load_workspace(path).unwrap();
    workspace.update(cx, |view, _, cx| {
        view.select_environment(Some("development".to_owned()), cx);
        view.capture_selected_environment();
        view.set_workspace(second.clone(), load(&second));
        view.select_environment(Some("local".to_owned()), cx);
        view.capture_selected_environment();
    });

    workspace.update(cx, |view, _, _| {
        view.set_workspace(workspace.path.clone(), load(&workspace.path));
        assert_eq!(view.shell.selected_environment(), Some("development"));
        view.capture_selected_environment();
        view.set_workspace(second.clone(), load(&second));
        assert_eq!(view.shell.selected_environment(), Some("local"));
    });
}

#[gpui_kit::test]
fn environment_manager_reads_writes_and_clears_description(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable_source(
        cx,
        "manager-description",
        concat!(
            "opencollection: 1.0.0\n",
            "info:\n  name: Environment descriptions\n",
            "bundled: true\n",
            "config:\n",
            "  environments:\n",
            "    - name: plain\n",
            "      description: Local development\n",
            "      vendor.example: retained\n",
            "      variables:\n",
            "        - name: host\n",
            "          value: dev.example.com\n",
            "          description: Variable note\n",
            "    - name: markdown\n",
            "      description:\n",
            "        content: Staging notes\n",
            "        type: text/markdown\n",
            "      variables:\n",
            "        - name: host\n",
            "          value: staging.example.com\n",
            "    - name: blank\n",
            "      description: null\n",
            "      variables:\n",
            "        - name: host\n",
            "          value: blank.example.com\n",
            "items:\n",
            "  - info:\n",
            "      name: Users\n",
            "      type: http\n",
            "    http:\n",
            "      method: GET\n",
            "      url: \"{{host}}/users\"\n",
        ),
    );
    workspace.open_manager(cx, "plain");
    workspace.update(cx, |view, _, _| {
        assert_eq!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .draft()
                .description,
            Some(probe_core::Documentation::Text(
                "Local development".to_owned()
            ))
        );
        assert!(view.environment_manager_save_disabled());
    });

    edit_environment_description(&workspace, cx, "Edited description");
    workspace.update(cx, |view, _, _| {
        assert_eq!(
            crate::app::documentation::documentation_text(
                view.environment_manager_dialog
                    .as_ref()
                    .unwrap()
                    .draft()
                    .description
                    .as_ref(),
            ),
            Some("Edited description")
        );
        assert!(!view.environment_manager_save_disabled());
    });
    assert!(
        workspace.yaml().contains("description: Local development"),
        "typing must not write the collection"
    );
    save_open_environment(&workspace, cx);
    assert_eq!(
        saved_environment(&workspace, "plain").unwrap().description,
        Some(probe_core::Documentation::Text(
            "Edited description".to_owned()
        ))
    );
    let plain_source = workspace.yaml();
    assert!(plain_source.contains("vendor.example: retained"));
    assert!(plain_source.contains("description: Variable note"));

    edit_environment_description(&workspace, cx, "");
    save_open_environment(&workspace, cx);
    assert_eq!(
        saved_environment(&workspace, "plain").unwrap().description,
        Some(probe_core::Documentation::Text(String::new()))
    );
    assert!(workspace.yaml().contains("description: Variable note"));

    workspace.open_manager(cx, "markdown");
    workspace.update(cx, |view, _, cx| {
        assert_eq!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .draft()
                .description,
            Some(probe_core::Documentation::Content {
                content: "Staging notes".to_owned(),
                media_type: "text/markdown".to_owned(),
            })
        );
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.add_variable(EnvironmentVariable::Plain(Variable {
                name: Some("region".to_owned()),
                value: Some(VariableValueSet::Single(VariableValue::String(
                    "ap-southeast-2".to_owned(),
                ))),
                disabled: false,
            }));
        });
    });
    edit_environment_description(&workspace, cx, "Edited notes");
    save_open_environment(&workspace, cx);
    let markdown = saved_environment(&workspace, "markdown").unwrap();
    assert_eq!(
        markdown.description,
        Some(probe_core::Documentation::Content {
            content: "Edited notes".to_owned(),
            media_type: "text/markdown".to_owned(),
        })
    );
    assert!(markdown.variables.iter().any(|variable| matches!(
        variable,
        EnvironmentVariable::Plain(variable) if variable.name.as_deref() == Some("region")
    )));

    edit_environment_description(&workspace, cx, "");
    save_open_environment(&workspace, cx);
    assert_eq!(
        saved_environment(&workspace, "markdown")
            .unwrap()
            .description,
        Some(probe_core::Documentation::Content {
            content: String::new(),
            media_type: "text/markdown".to_owned(),
        })
    );

    workspace.open_manager(cx, "blank");
    workspace.update(cx, |view, _, _| {
        assert_eq!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .draft()
                .description,
            Some(probe_core::Documentation::Null)
        );
        assert!(view.environment_manager_save_disabled());
    });
    {
        let mut visual = workspace.visual(cx);
        visual
            .debug_bounds("environment-manager-description")
            .expect("explicit null should still show the description field");
    }
    assert_eq!(
        saved_environment(&workspace, "blank").unwrap().description,
        Some(probe_core::Documentation::Null)
    );
}

#[gpui_kit::test]
fn environment_manager_shows_an_environment_without_a_description_key(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable_source(
        cx,
        "manager-no-description",
        concat!(
            "opencollection: 1.0.0\n",
            "info:\n  name: No description\n",
            "bundled: true\n",
            "config:\n",
            "  environments:\n",
            "    - name: local\n",
            "      variables:\n",
            "        - name: host\n",
            "          value: dev.example.com\n",
        ),
    );
    workspace.open_manager(cx, "local");
    workspace.update(cx, |view, _, _| {
        assert_eq!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .draft()
                .description,
            None
        );
        assert!(view.environment_manager_save_disabled());
    });
    {
        let mut visual = workspace.visual(cx);
        visual
            .debug_bounds("environment-manager-description")
            .expect("an omitted description should still show the description field");
    }
    assert!(
        !workspace.yaml().contains("description:"),
        "opening the manager must not create a description key"
    );
}

fn edit_environment_description(
    workspace: &EnvironmentWorkspace,
    cx: &mut TestAppContext,
    text: &str,
) {
    cx.run_until_parked();
    let mut visual = workspace.visual(cx);
    let field = visual
        .debug_bounds("environment-manager-description")
        .expect("environment description field");
    visual.simulate_click(
        field.origin + point(px(20.0), px(20.0)),
        Modifiers::default(),
    );
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    if text.is_empty() {
        visual.simulate_keystrokes("backspace");
    } else {
        visual.simulate_input(text);
    }
    visual.run_until_parked();
}

fn save_open_environment(workspace: &EnvironmentWorkspace, cx: &mut TestAppContext) {
    workspace.update(cx, |view, window, cx| {
        view.save_environment_manager_dialog(window, cx);
    });
    cx.run_until_parked();
    workspace.update(cx, |view, _, _| {
        assert!(
            view.environment_save_task.is_none(),
            "{:?}",
            toast_debug(view)
        );
        assert!(
            has_active_toast(view, ToastIntent::Success, "Environment saved."),
            "{:?}",
            toast_debug(view)
        );
        assert!(view.environment_manager_save_disabled());
    });
}

#[gpui_kit::test]
fn missing_environment_is_not_restored(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let window = cx.open_window(size(px(1180.0), px(780.0)), |window, cx| {
        ProbeApp::new(window, cx)
    });
    let fixture = environment_fixture().canonicalize().unwrap();
    let workspace = probe_opencollection::load_workspace(&fixture).unwrap();
    window
        .update(cx, |view, _, _| {
            view.session_store = None;
            view.session.remember_selected_environment(
                fixture.clone(),
                Some("missing-environment".to_owned()),
            );
            view.set_workspace(fixture, workspace);
            assert_eq!(view.shell.selected_environment(), None);
        })
        .unwrap();
}

#[gpui_kit::test]
fn environment_manager_first_open_shortcut_duplicates_without_activating(cx: &mut TestAppContext) {
    cx.update(bind_platform_hotkeys);
    let workspace = EnvironmentWorkspace::writable(cx, "manager-first-open-duplicate");
    workspace.update(cx, |view, _, cx| {
        assert_eq!(view.shell.selected_environment(), None);
        cx.notify();
    });
    cx.run_until_parked();
    {
        let mut visual = workspace.visual(cx);
        let trigger = visual.debug_bounds("request-environment-trigger").unwrap();
        visual.simulate_click(trigger.center(), Modifiers::default());
        visual.run_until_parked();
        let manage = visual.debug_bounds("request-environment-action-2").unwrap();
        visual.simulate_click(manage.center(), Modifiers::default());
        visual.run_until_parked();
        workspace.update(&mut visual, |view, _, _| {
            assert_eq!(manager_environment(view), Some("base"));
        });
        visual.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-d"
        } else {
            "ctrl-d"
        });
        visual.run_until_parked();
    }
    cx.run_until_parked();
    assert!(saved_environment(&workspace, "base Copy").is_some());
    workspace.update(cx, |view, _, _| {
        assert_eq!(manager_environment(view), Some("base Copy"));
        assert_eq!(view.shell.selected_environment(), None);
        assert_eq!(view.session.selected_environment_for(&workspace.path), None);
    });
    cx.simulate_keystrokes(workspace.window.into(), "escape");
    cx.run_until_parked();
    workspace.update(cx, |view, _, _| {
        assert!(view.environment_manager_dialog.is_none());
    });
}

#[gpui_kit::test]
fn environment_manager_duplicate_menu_copies_context_target(cx: &mut TestAppContext) {
    let workspace = EnvironmentWorkspace::writable(cx, "manager-context-duplicate");
    workspace.open_manager(cx, "development");
    let original = saved_environment(&workspace, "base").unwrap();
    {
        let mut visual = workspace.visual(cx);
        let dialog = visual.debug_bounds("environment-manager-dialog").unwrap();
        workspace.update(&mut visual, |view, _, cx| {
            view.open_environment_manager_context_menu("base".to_owned(), dialog.center(), cx);
            assert_eq!(manager_environment(view), Some("development"));
        });
        visual.run_until_parked();
        let duplicate = visual
            .debug_bounds("environment-manager-duplicate")
            .unwrap();
        visual.simulate_click(duplicate.center(), Modifiers::default());
        visual.run_until_parked();
    }
    cx.run_until_parked();
    let mut expected = original;
    expected.name = "base Copy".to_owned();
    assert_eq!(
        saved_environment(&workspace, &expected.name),
        Some(expected)
    );
    assert!(saved_environment(&workspace, "development Copy").is_none());
    workspace.update(cx, |view, _, _| {
        assert_eq!(manager_environment(view), Some("base Copy"));
        assert_eq!(view.shell.selected_environment(), Some("development"));
        assert_eq!(
            view.session.selected_environment_for(&workspace.path),
            Some("development")
        );
        assert!(view.transient.environment_manager_context_menu.is_none());
    });
}

#[gpui_kit::test]
fn environment_manager_duplicate_shortcut_preserves_dirty_draft(cx: &mut TestAppContext) {
    cx.update(bind_platform_hotkeys);
    let workspace = EnvironmentWorkspace::writable(cx, "manager-duplicate-dirty");
    workspace.open_manager(cx, "development");
    workspace.update(cx, |view, _, cx| {
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.draft_mut().name = "unsaved".to_owned();
        });
    });
    {
        let mut visual = workspace.visual(cx);
        visual.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-d"
        } else {
            "ctrl-d"
        });
        visual.run_until_parked();
    }
    workspace.update(cx, |view, _, _| {
        assert!(view.environment_save_task.is_none());
        assert_eq!(
            view.environment_manager_dialog
                .as_ref()
                .unwrap()
                .draft()
                .name,
            "unsaved"
        );
    });
    assert!(saved_environment(&workspace, "development Copy").is_none());
    workspace.update(cx, |view, _, cx| {
        view.apply_environment_manager_draft(cx, |dialog| {
            dialog.draft_mut().name = "development".to_owned();
        });
        // The shortcut follows the manager selection even if request execution uses another environment.
        view.select_environment(Some("base".to_owned()), cx);
    });
    {
        let mut visual = workspace.visual(cx);
        visual.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-d"
        } else {
            "ctrl-d"
        });
        visual.run_until_parked();
    }
    cx.run_until_parked();
    assert!(saved_environment(&workspace, "development Copy").is_some());
    workspace.update(cx, |view, _, _| {
        assert_eq!(manager_environment(view), Some("development Copy"));
        assert_eq!(view.shell.selected_environment(), Some("base"));
        assert_eq!(
            view.session.selected_environment_for(&workspace.path),
            Some("base")
        );
    });
}

#[gpui_kit::test]
fn environment_manager_duplicate_blocks_pending_and_failed_variable_saves(cx: &mut TestAppContext) {
    for failed in [false, true] {
        let workspace =
            EnvironmentWorkspace::writable(cx, &format!("manager-duplicate-pending-{failed}"));
        let saved_source = saved_environment(&workspace, "development").unwrap();
        let key = ("development".to_owned(), "token".to_owned());
        let before = workspace.update(cx, |view, _, _| {
            let loaded = view.loaded_workspace.as_mut().unwrap();
            loaded
                .set_environment_variable(&key.0, &key.1, "unsaved-token".into())
                .unwrap();
            let before = loaded.workspace().environments().to_vec();
            view.pending_environment_saves.insert(key.clone());
            if failed {
                view.failed_environment_saves.insert(key.clone());
            }
            before
        });
        // A clean manager draft must still block duplicating a different context-menu target.
        workspace.open_manager(cx, "development");
        workspace.update(cx, |view, window, cx| {
            view.duplicate_environment("base".to_owned(), window, cx);
            assert!(!view.has_active_workspace_write());
            assert_eq!(
                view.loaded_workspace
                    .as_ref()
                    .unwrap()
                    .workspace()
                    .environments(),
                before.as_slice()
            );
            assert_eq!(manager_environment(view), Some("development"));
            assert!(view.pending_environment_saves.contains(&key));
            assert_eq!(view.failed_environment_saves.contains(&key), failed);
            assert!(
                has_active_toast(
                    view,
                    ToastIntent::Error,
                    "Save or discard pending environment variable changes",
                ),
                "{:?}",
                toast_debug(view)
            );
        });
        cx.run_until_parked();
        assert_eq!(
            saved_environment(&workspace, "development"),
            Some(saved_source)
        );
        assert!(saved_environment(&workspace, "base Copy").is_none());
    }
}
