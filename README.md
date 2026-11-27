# rig-editor-plugin

Use an external editor from Rig’s terminal UI to edit your unsent draft or start a draft from the last conversation message.

## Installation

If you registered the plugin under its old name, run `rig plugin remove prompt_editor::RigEditorPlugin` first. Keep your `[prompt_editor]` settings as-is.

Install directly from GitHub and start Rig:

```sh
rig plugin add rig_editor_plugin::RigEditorPlugin --crate rig-editor-plugin --git https://github.com/liborw/rig-editor-plugin.git
rig
```

For a local checkout, run the same `rig plugin add` command from the repository directory with `--path .` instead of `--git <url>`.

If Rig is already running, use `/reload` instead of starting a new session. `rig plugin list` shows whether the plugin is enabled.

## Features

| Feature | Shortcut or command | What it does |
| --- | --- | --- |
| **Edit Prompt** | **Ctrl+G** by default | Opens your unsent draft. Save and exit to put the edited text back into the input without sending it. Saving an empty file clears the draft. |
| **Edit Last** | **`/edit-last`** | Opens a copy of the last conversation message’s text. Save a change and exit to replace the draft without sending it. Conversation history stays unchanged. |

`/edit-last` requires the current turn to be finished and the last message to contain editable text. Blank or unchanged edits leave the draft alone.

Both actions open a temporary Markdown file. Quit without saving to keep the original. If the editor fails or Rig can’t read the file afterward, the original is kept.

## Configuration

Add a `[prompt_editor]` section to `$RIG_HOME/settings.toml` (`~/.rig/settings.toml` by default). Both options are optional:

```toml
[prompt_editor]
key = "f5"
editor = "nvim"
```

| Option | Default | Description |
| --- | --- | --- |
| `key` | `"ctrl+g"` | Rig key binding for editing the unsent draft. It does not change `/edit-last`. |
| `editor` | `$EDITOR`, then `vi` | Editor command for both actions. If omitted, the plugin uses `$EDITOR` when it is nonblank, or `vi` otherwise. |

The editor command can include arguments, such as `"code --wait"`. Quoting groups arguments, but the command runs directly without a shell, so shell expansions, pipes, and redirections do not apply. The plugin appends the temporary file path as the final argument. If your editor normally returns immediately, use its wait option so Rig reads the file after you finish editing.
