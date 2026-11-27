# rig-editor-plugin

Use an external editor from Rig’s terminal UI to edit your unsent draft or start a draft from the last conversation message.

## Features

- **Edit Prompt** (**Ctrl+G** by default): Open your unsent draft in an external editor. Save and exit to put the edited text back into the input without sending it. Saving an empty file clears the draft.
- **Edit Last** (`/edit-last`): Open a copy of the last conversation message’s text. Save a change and exit to replace the draft without sending it or changing conversation history. The current turn must be finished, and the message must contain editable text. Blank or unchanged edits leave the draft alone.

Both actions open a temporary Markdown file. Quit without saving to keep the original. If the editor fails or Rig can’t read the file afterward, the original is kept.

## Installation

If you registered an earlier version, remove its registration first: run `rig plugin remove rig_editor_plugin::RigEditorPlugin` (or `rig plugin remove prompt_editor::RigEditorPlugin` for the original name).

Install directly from GitHub and start Rig:

```sh
rig plugin add rig_editor::EditorPlugin --git https://github.com/liborw/rig-editor-plugin.git
rig
```

To install from a local checkout:

```sh
git clone https://github.com/liborw/rig-editor-plugin.git
cd rig-editor-plugin
rig plugin add rig_editor::EditorPlugin --path .
rig
```

If you already have a local checkout, skip `git clone` and run the remaining commands from its parent directory.

If Rig is already running, use `/reload` instead of starting a new session. `rig plugin list` shows whether the plugin is enabled.

## Configuration

Add a `[rig_editor_plugin]` section to `$RIG_HOME/settings.toml` (`~/.rig/settings.toml` by default). If you already have a `[prompt_editor]` section, rename it to `[rig_editor_plugin]`. If you set `key`, rename it to `edit_prompt_shortcut` and keep its value. Both options are optional:

```toml
[rig_editor_plugin]
edit_prompt_shortcut = "f5"
editor = "nvim"
```

| Option | Default | Description |
| --- | --- | --- |
| `edit_prompt_shortcut` | `"ctrl+g"` | Rig key binding for editing the unsent draft. It does not change `/edit-last`. |
| `editor` | `$EDITOR`, then `vi` | Editor command for both actions. If omitted, the plugin uses `$EDITOR` when it is nonblank, or `vi` otherwise. |

The editor command can include arguments, such as `"code --wait"`. Quoting groups arguments, but the command runs directly without a shell, so shell expansions, pipes, and redirections do not apply. The plugin appends the temporary file path as the final argument. If your editor normally returns immediately, use its wait option so Rig reads the file after you finish editing.
