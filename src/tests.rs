use super::*;

#[test]
fn default_and_custom_settings() {
    let settings = EditorSettings::default();
    assert_eq!(settings.edit_prompt_shortcut.presses(), &[KeyPress::ctrl('g')]);
    assert!(settings.editor.is_none());

    let settings = Settings::from_toml(
        r#"[rig_editor_plugin]
edit_prompt_shortcut = "f5"
editor = '"/path with spaces/editor" --wait'
"#,
    )
    .get::<EditorSettings>("rig_editor_plugin")
    .unwrap();
    assert_eq!(settings.edit_prompt_shortcut.to_string(), "f5");
    let command = settings.command().unwrap();
    assert_eq!(command.get_program(), "/path with spaces/editor");
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["--wait"]);
}

#[test]
fn rejects_invalid_settings() {
    for entry in [
        r#"edit_prompt_shortcut = "ctrl+unknown""#,
        r#"key = "f5""#,
        r#"editor = "  ""#,
        r#"editor = '"vim'"#,
    ] {
        let settings = Settings::from_toml(&format!("[rig_editor_plugin]\n{entry}"));
        assert!(settings.get::<EditorSettings>("rig_editor_plugin").is_err());
    }
}

#[cfg(unix)]
#[test]
fn updates_only_after_successful_editor_exit() {
    let mut app = App::new();
    app.insert_resource(Settings::from_toml(
        "[rig_editor_plugin]\nedit_prompt_shortcut = 'f5'\neditor = 'true'",
    ))
    .add_message::<Notice>()
    .add_plugins(EditorPlugin);
    let world = app.world_mut();
    let mut input = Editor::default();
    input.set("initial\ndraft");
    let input_id = world.spawn((MainEditor, input)).id();
    let (binding, key) = world
        .query::<(Entity, &KeyBinding)>()
        .single(world)
        .unwrap();
    assert_eq!(key.keys.to_string(), "f5");

    for (i, (program, expected)) in [
        ("false", "initial\ndraft"),
        ("true", "edited\n雪\n"),
        ("true", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let world = app.world_mut();
        world.trigger(KeyPressed {
            entity: binding,
            agent: None,
            released: false,
        });
        world.flush();
        let (run, draft) = world.query::<(Entity, &Draft)>().single(world).unwrap();
        let path = draft.file.path().to_owned();
        let before = world.get::<Editor>(input_id).unwrap().text();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        std::fs::write(&path, if i == 2 { "" } else { "edited\n雪\n" }).unwrap();
        assert_eq!(world.get::<Editor>(input_id).unwrap().text(), before);
        let status = Command::new(program).status().unwrap();
        world.entity_mut(run).insert(TerminalExit(Ok(status)));
        app.update();
        assert_eq!(
            app.world().get::<Editor>(input_id).unwrap().text(),
            expected
        );
        assert!(!path.exists());
    }
}

#[cfg(unix)]
#[test]
fn edit_last_puts_the_edited_reply_in_the_draft_without_changing_history() {
    use rig_harness::rig_ecs::AgentPlugin;

    let mut app = App::new();
    app.add_plugins(AgentPlugin)
        .insert_resource(Settings::from_toml("[rig_editor_plugin]\neditor = 'true'"))
        .add_plugins(EditorPlugin);
    let world = app.world_mut();
    let mut input = Editor::default();
    input.set("unsent draft");
    let input_id = world.spawn((MainEditor, input)).id();
    let mut conversation = Conversation::default();
    conversation.push(Message::user("last question"));
    let reply = conversation.push(Message::assistant("last reply"));
    let source = world.spawn(conversation).id();

    for (program, saved, expected) in [
        ("false", "discarded", "unsent draft"),
        ("true", "last reply", "unsent draft"),
        ("true", "", "unsent draft"),
        ("true", "revised\n雪", "revised\n雪"),
    ] {
        let world = app.world_mut();
        world.trigger(RunCommand::new(source, "edit-last"));
        world.flush();
        let (run, draft) = world.query::<(Entity, &Draft)>().single(world).unwrap();
        let path = draft.file.path().to_owned();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "last reply");
        std::fs::write(&path, saved).unwrap();
        let status = Command::new(program).status().unwrap();
        world.entity_mut(run).insert(TerminalExit(Ok(status)));
        app.update();

        let world = app.world();
        let conversation = world.get::<Conversation>(source).unwrap();
        assert_eq!(conversation.messages().len(), 2);
        assert_eq!(*conversation.messages()[0], Message::user("last question"));
        let entry = conversation.entries().next_back().unwrap();
        assert_eq!(entry.id, reply);
        assert_eq!(*entry.message, Message::assistant("last reply"));
        assert_eq!(world.get::<Editor>(input_id).unwrap().text(), expected);
        assert!(!path.exists());
    }
}
