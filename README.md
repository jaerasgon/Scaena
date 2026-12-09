# Scaena

Shot list and storyboard tracker for films. Native Rust app (egui) with a built-in MCP server.

![Storyboard](docs/storyboard.png)

![Kanban](docs/kanban.png)

![Table](docs/table.png)

- Views: Storyboard, Kanban, Table. Drag to reorder or change stage.
- Per scene: title, characters, action, camera angle, movement, duration, VO, music, SFX, style, stage, generation prompt, frame image.
- One portable `.scaena.json` project file. Old HTML-app exports open unchanged.
- Export a shot list to CSV.

## Run

```bash
cargo run --release
```

## Connect an AI

Click **Connect AI** in the app: one click adds Scaena to Claude Desktop and Claude Code. Or from a terminal:

```bash
scaena install                  # Claude Desktop + Claude Code
scaena mcp                      # stdio MCP server (what clients launch)
scaena mcp --http 8765          # HTTP MCP on localhost, for ChatGPT via a tunnel
```

The app and the MCP server share the project file, so edits from the AI appear live in the window. Set `SCAENA_PROJECT=/path/to/file.scaena.json` to use a specific project.

ChatGPT cannot launch local servers: run the `--http` command, expose the port with a tunnel, and add `https://<tunnel>/mcp` as a connector in developer mode. The HTTP server binds to localhost only and has no authentication, so only tunnel it if you accept that.

## Tools

`project_summary`, `list_stages`, `list_scenes`, `get_scene`, `add_scene`, `update_scene`, `delete_scene`, `move_scene`, `set_stage`, `add_stage`, `set_scene_image`, `open_project`.

## License

MIT
