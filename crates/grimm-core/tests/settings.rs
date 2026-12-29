use std::fs;

use grimm_core::Error;
use grimm_core::contexts::settings::application::SettingsStore;
use grimm_core::contexts::settings::domain::{Settings, StartSection, UpdatePolicy, Whitespace};
use grimm_core::contexts::settings::infrastructure::JsonSettingsStore;
use tempfile::TempDir;

fn store(dir: &TempDir) -> JsonSettingsStore {
    JsonSettingsStore { dir: dir.path().join("grimm") }
}

#[test]
fn spec_0013_ca_01_choices_last_and_what_is_missing_is_the_default() {
    let config = TempDir::new().unwrap();
    assert_eq!(store(&config).load().unwrap(), Settings::default());
    let mut chosen = Settings {
        updates: UpdatePolicy::Download,
        start: StartSection::Summary,
        reload_on_focus: false,
        commit_limit: 500,
        ..Settings::default()
    };
    chosen.cli.whitespace = Whitespace::Trim;
    store(&config).save(&chosen).unwrap();
    assert_eq!(store(&config).load().unwrap(), chosen);

    let file = config.path().join("grimm/settings.json");
    fs::write(file, r#"{"start":"commits","cli":{"commit_limit":7}}"#).unwrap();
    let partial = store(&config).load().unwrap();
    assert_eq!((partial.start, partial.cli.commit_limit), (StartSection::Commits, 7));
    assert_eq!((partial.updates, partial.cli.whitespace), (UpdatePolicy::Notify, Whitespace::Keep));
}

#[test]
fn spec_0013_ca_02_corrupt_settings_are_reported_and_kept() {
    let config = TempDir::new().unwrap();
    store(&config).save(&Settings::default()).unwrap();
    let file = config.path().join("grimm/settings.json");
    for broken in ["{ broken", r#"{"updates":"sempre"}"#] {
        fs::write(&file, broken).unwrap();
        assert!(matches!(store(&config).load(), Err(Error::CorruptSettings { .. })));
        assert!(matches!(store(&config).save(&Settings::default()), Err(Error::CorruptSettings { .. })));
        assert_eq!(fs::read_to_string(&file).unwrap(), broken);
    }
}
