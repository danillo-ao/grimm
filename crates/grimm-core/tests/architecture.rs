//! CLAUDE.md, section 2: dependencies point inwards and contexts do not know each other.

use std::fs;
use std::path::Path;

#[test]
fn layers_only_depend_inwards() {
    let contexts = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/contexts");
    let names = ["workspace", "repository", "merge", "settings", "updates", "github", "cli"];
    for context in names {
        let read = |layer: &str| fs::read_to_string(contexts.join(context).join(layer)).unwrap();
        let (mut domain, application) = (read("domain.rs"), read("application.rs"));
        // A domain may be split into modules.
        for part in fs::read_dir(contexts.join(context).join("domain")).into_iter().flatten() {
            domain += &fs::read_to_string(part.unwrap().path()).unwrap();
        }
        let io = ["crate::git", "crate::config", "crate::program", "std::fs", "std::process"];
        for forbidden in ["application", "infrastructure"].iter().chain(&io) {
            assert!(!domain.contains(forbidden), "{context}/domain uses {forbidden}");
        }
        for forbidden in ["infrastructure"].iter().chain(&io) {
            assert!(!application.contains(forbidden), "{context}/application uses {forbidden}");
        }
        for other in names.iter().filter(|n| **n != context) {
            let import = format!("contexts::{other}");
            for source in [&domain, &application, &read("infrastructure.rs")] {
                assert!(!source.contains(&import), "{context} imports {other}");
            }
        }
    }
}
