//! Edit the current prompt in an external editor, by default with Ctrl+G.

use std::{io::Write, process::Command};

use rig_harness::prelude::*;
use rig_tui::{
    AppKeyBindingsExt, Editor, KeyBinding, KeyPress, KeyPressed, Keys, MainEditor, MainInput,
    RunInTerminal, TerminalExit,
};
use serde::{Deserialize, Deserializer, de};
use tempfile::NamedTempFile;

#[derive(Default)]
pub struct RigEditorPlugin;

#[derive(Resource, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct EditorSettings {
    #[serde(deserialize_with = "parse_keys")]
    key: Keys,
    #[serde(deserialize_with = "parse_editor")]
    editor: Option<Vec<String>>,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            key: KeyPress::ctrl('g').into(),
            editor: None,
        }
    }
}

fn parse_keys<'de, D: Deserializer<'de>>(de: D) -> Result<Keys, D::Error> {
    String::deserialize(de)?.parse().map_err(de::Error::custom)
}

fn parse_editor<'de, D: Deserializer<'de>>(de: D) -> Result<Option<Vec<String>>, D::Error> {
    editor_words(&String::deserialize(de)?)
        .map(Some)
        .map_err(de::Error::custom)
}

fn editor_words(text: &str) -> Result<Vec<String>, &'static str> {
    let words = shlex::split(text).ok_or("Invalid quoting in editor command")?;
    if words
        .first()
        .is_none_or(|program| program.trim().is_empty())
    {
        return Err("Empty editor command");
    }
    Ok(words)
}

impl EditorSettings {
    fn command(&self) -> Result<Command, &'static str> {
        let from_env;
        let words = match &self.editor {
            Some(words) => words,
            None => {
                let editor = std::env::var("EDITOR")
                    .ok()
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or_else(|| "vi".to_owned());
                from_env = editor_words(&editor)?;
                &from_env
            }
        };
        let mut command = Command::new(&words[0]);
        command.args(&words[1..]);
        Ok(command)
    }
}

#[derive(Component)]
struct Draft(NamedTempFile);

impl Plugin for RigEditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_setting::<EditorSettings>("prompt_editor");
        let key = app.world().resource::<EditorSettings>().key.clone();
        app.add_key_binding(
            KeyBinding::new(key, "Edit prompt in an external editor"),
            edit,
        );
        // The TUI runs the editor in PostUpdate. Apply its result before the
        // next frame can process any more input.
        app.add_systems(Last, take_draft);
    }
}

fn edit(
    _: On<KeyPressed>,
    input: Single<&Editor, With<MainEditor>>,
    settings: Res<EditorSettings>,
    drafts: Query<(), With<Draft>>,
    mut commands: Commands,
    mut notices: MessageWriter<Notice>,
) {
    if !drafts.is_empty() {
        return;
    }
    let prepare = || -> Result<_, String> {
        let mut command = settings.command()?;
        let mut file = tempfile::Builder::new()
            .prefix("rig-prompt-")
            .suffix(".md")
            .tempfile()
            .map_err(|error| error.to_string())?;
        file.write_all(input.text().as_bytes())
            .map_err(|error| error.to_string())?;
        command.arg(file.path());
        Ok((RunInTerminal(command), Draft(file)))
    };
    match prepare() {
        Ok(draft) => {
            commands.spawn(draft);
        }
        Err(error) => {
            notices.write(Notice::error(
                None,
                format!("Cannot open prompt editor: {error}"),
            ));
        }
    }
}

fn take_draft(
    done: Query<(Entity, &TerminalExit, &Draft), Added<TerminalExit>>,
    mut input: MainInput,
    mut commands: Commands,
    mut notices: MessageWriter<Notice>,
) {
    for (run, exit, Draft(file)) in &done {
        if let Some(why) = exit.failure() {
            notices.write(Notice::error(
                None,
                format!("Prompt editor failed: {why}. Original prompt kept."),
            ));
        } else {
            match std::fs::read_to_string(file.path()) {
                Ok(text) if text != input.text() => input.set(text),
                Ok(_) => (),
                Err(error) => {
                    notices.write(Notice::error(
                        None,
                        format!("Cannot read edited prompt: {error}"),
                    ));
                }
            }
        }
        // Dropping the temporary file removes it, including on editor failure.
        commands.entity(run).despawn();
    }
}

#[cfg(test)]
mod tests;
