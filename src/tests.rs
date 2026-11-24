use super::*;

#[test]
fn default_and_custom_settings() {
    let settings = EditorSettings::default();
    assert_eq!(settings.key.presses(), &[KeyPress::ctrl('g')]);
    assert!(settings.editor.is_none());

    let settings = Settings::from_toml(
        r#"[prompt_editor]
key = "f5"
editor = '"/path with spaces/editor" --wait'
"#,
    )
    .get::<EditorSettings>("prompt_editor")
    .unwrap();
    assert_eq!(settings.key.to_string(), "f5");
    let command = settings.command().unwrap();
    assert_eq!(command.get_program(), "/path with spaces/editor");
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["--wait"]);
}

#[test]
fn rejects_invalid_settings() {
    for entry in [
        r#"key = "ctrl+unknown""#,
        r#"editor = "  ""#,
        r#"editor = '"vim'"#,
    ] {
        let settings = Settings::from_toml(&format!("[prompt_editor]\n{entry}"));
        assert!(settings.get::<EditorSettings>("prompt_editor").is_err());
    }
}

#[cfg(unix)]
#[test]
fn updates_only_after_successful_editor_exit() {
    let mut app = App::new();
    app.insert_resource(Settings::from_toml(
        "[prompt_editor]\nkey = 'f5'\neditor = 'true'",
    ))
    .add_message::<Notice>()
    .add_plugins(RigEditorPlugin);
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
        let path = draft.0.path().to_owned();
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
