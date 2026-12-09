mod app;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("mcp") => {
            match args.iter().position(|a| a == "--http") {
                Some(i) => {
                    let port = args.get(i + 1).and_then(|p| p.parse().ok()).unwrap_or(8765);
                    if let Err(e) = scaena::mcp::run_http(port) { eprintln!("{e}"); }
                }
                None => scaena::mcp::run(),
            }
            Ok(())
        }
        Some("install") => {
            // CLI form of the in-app buttons.
            for r in [scaena::install::install_claude_desktop(), scaena::install::install_claude_code()] {
                match r { Ok(m) => println!("{m}"), Err(e) => eprintln!("{e}") }
            }
            Ok(())
        }
        Some("--help") | Some("-h") => {
            println!("scaena            open the app\nscaena mcp        run the MCP server (stdio)\nscaena mcp --http [port]   MCP over HTTP on localhost (for tunnels / ChatGPT)\nscaena install    register the MCP server with Claude");
            Ok(())
        }
        _ => app::run(),
    }
}
