//! The JSON contract does not change unseen.

use schemars::{JsonSchema, schema_for};
use usbpeek_types::{Detail, Diff, Message, SCHEMA};

/// What usbpeek writes, by the command that writes it.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "only its schema is used")]
struct Output {
    /// `usbpeek --json` writes the first kind without its `type`; `watch` and `top` write one on each line.
    message: Message,
    /// `usbpeek show DEVICE --json`.
    detail: Detail,
    /// `usbpeek diff A B --json`.
    diff: Diff,
}

/// After a change that is meant: `BLESS=1 cargo nextest run -p usbpeek_types`, and read the difference in git.
#[test]
fn the_schema_is_the_one_in_git() {
    let path = format!("{}/schema/v{SCHEMA}.json", env!("CARGO_MANIFEST_DIR"));
    let now = serde_json::to_string_pretty(&schema_for!(Output)).expect("a schema") + "\n";
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, &now).expect("the schema file");
    }
    let before = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(before == now, "the JSON contract changed: when that is meant, run this test with BLESS=1");
}
