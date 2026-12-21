use serde_json::Value;
use std::io::{self, BufRead};

fn main() {
    let root = lmbrain_lite_mcp::resolve_root(
        std::env::args().skip(1),
        std::env::var("LMBRAIN_ROOT").ok(),
        std::env::current_dir().ok(),
    );
    // The app reads this file to show the connection (#32). It is deleted
    // when the host closes stdin and the loop below ends.
    let mut presence = lmbrain_lite_mcp::presence::Presence::start(&root);
    let mut alerts = lmbrain_lite_mcp::AlertCursor::default();

    for line in io::stdin().lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }

        let request: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(error) => {
                lmbrain_lite_mcp::reply(Value::Null, Err(format!("invalid JSON: {error}")));
                continue;
            }
        };

        presence.observe(&request);

        if let Some(id) = request.get("id").cloned() {
            lmbrain_lite_mcp::reply(
                id,
                lmbrain_lite_mcp::handle_with_alerts(&root, &request, &mut alerts),
            );
        } else {
            let _ = lmbrain_lite_mcp::handle(&root, &request);
        }
    }
}
