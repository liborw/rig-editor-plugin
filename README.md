# Prompt Editor for Rig

Edit your unsent draft or the last message in the current conversation using an external editor from Rig’s terminal UI.

## Installation

From this repository, register the plugin and start Rig:

```sh
rig plugin add prompt_editor::RigEditorPlugin --path .
rig
```

If Rig is already running, use `/reload` instead of starting a new session. `rig plugin list` shows whether the plugin is enabled.

## Usage

| Action | What it edits |
| --- | --- |
| **Ctrl+G** | Opens your unsent draft. Save and exit to put the edited text back into the input without sending it. Saving an empty file clears the draft. |
| **`/edit-last`** | Opens the last message in the current conversation, not the draft. Save and exit to update that message in place. Attachments, tool calls, and tool results are preserved. |

`/edit-last` requires the current turn to be finished and the last message to contain editable text. It ignores blank edits and won’t overwrite the message if the conversation changed while the editor was open.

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
