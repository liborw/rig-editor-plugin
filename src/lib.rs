//! Edit the current draft with Ctrl+G, or use /edit-last to turn the last message into a draft.

use std::{io::Write, process::Command};

use rig_harness::{
    prelude::*,
    rig_core::{conversation::is_attachment_text, message::Message},
};
use rig_tui::{
    AppKeyBindingsExt, Editor, KeyBinding, KeyPress, KeyPressed, Keys, MainEditor, MainInput,
    RunInTerminal, TerminalExit,
};
use serde::{Deserialize, Deserializer, de};
use tempfile::NamedTempFile;

#[derive(Default)]
pub struct EditorPlugin;

#[derive(Resource, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct EditorSettings {
    #[serde(deserialize_with = "parse_keys")]
    edit_prompt_shortcut: Keys,
    #[serde(deserialize_with = "parse_editor")]
    editor: Option<Vec<String>>,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            edit_prompt_shortcut: KeyPress::ctrl('g').into(),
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
struct Draft {
    file: NamedTempFile,
    target: Target,
}

enum Target {
    Input,
    LastMessage { original_text: String },
}

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_setting::<EditorSettings>("rig_editor_plugin");
        let shortcut = app
            .world()
            .resource::<EditorSettings>()
            .edit_prompt_shortcut
            .clone();
        app.add_key_binding(
            KeyBinding::new(shortcut, "Edit prompt in an external editor"),
            edit,
        );
        app.add_command(
            "edit-last",
            "Edit a copy of the last conversation message as a new prompt",
            edit_last,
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
    open_editor(
        &settings,
        input.text(),
        Target::Input,
        &mut commands,
        &mut notices,
    );
}

fn user_text(part: &UserContent) -> Option<&str> {
    part.as_text().filter(|text| !is_attachment_text(text))
}

fn message_text(message: &Message) -> String {
    match message {
        Message::System { content } => content.clone(),
        Message::User { content } => content
            .iter()
            .filter_map(user_text)
            .collect::<Vec<_>>()
            .join("\n\n"),
        Message::Assistant(reply) => reply.text(),
    }
}

fn edit_last(
    In(args): In<NoArgs>,
    input: Query<(), With<MainEditor>>,
    settings: Res<EditorSettings>,
    conversations: Query<(&Conversation, Has<ActiveTurn>)>,
    drafts: Query<(), With<Draft>>,
    mut commands: Commands,
    mut notices: MessageWriter<Notice>,
) {
    let agent = args.agent;
    if input.single().is_err() {
        notices.write(Notice::error(agent, "/edit-last needs the terminal view."));
        return;
    }
    if !drafts.is_empty() {
        return;
    }
    let Ok((conversation, busy)) = conversations.get(agent) else {
        notices.write(Notice::info(
            agent,
            "There is no conversation message to edit.",
        ));
        return;
    };
    if busy {
        notices.write(Notice::info(
            agent,
            "Wait for the current turn to finish before editing.",
        ));
        return;
    }
    let Some(entry) = conversation.entries().next_back() else {
        notices.write(Notice::info(
            agent,
            "There is no conversation message to edit.",
        ));
        return;
    };
    let text = message_text(entry.message);
    if text.trim().is_empty() {
        notices.write(Notice::info(
            agent,
            "The last message has no editable text.",
        ));
        return;
    }
    let target = Target::LastMessage {
        original_text: text.clone(),
    };
    open_editor(&settings, &text, target, &mut commands, &mut notices);
}

fn open_editor(
    settings: &EditorSettings,
    text: &str,
    target: Target,
    commands: &mut Commands,
    notices: &mut MessageWriter<Notice>,
) {
    let prepare = || -> Result<_, String> {
        let mut command = settings.command()?;
        let mut file = tempfile::Builder::new()
            .prefix("rig-prompt-")
            .suffix(".md")
            .tempfile()
            .map_err(|error| error.to_string())?;
        file.write_all(text.as_bytes())
            .map_err(|error| error.to_string())?;
        command.arg(file.path());
        Ok((RunInTerminal(command), Draft { file, target }))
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
    for (run, exit, Draft { file, target }) in &done {
        if let Some(why) = exit.failure() {
            notices.write(Notice::error(
                None,
                format!("Prompt editor failed: {why}. Original prompt kept."),
            ));
        } else {
            match std::fs::read_to_string(file.path()) {
                Ok(text) => match target {
                    Target::Input if text != input.text() => input.set(text),
                    Target::LastMessage { original_text }
                        if text != *original_text && !text.trim().is_empty() =>
                    {
                        input.set(text);
                    }
                    _ => (),
                },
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
