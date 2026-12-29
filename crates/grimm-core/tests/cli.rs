use std::fs;
use std::path::Path;

use grimm_core::Error;
use grimm_core::contexts::cli::application::{CommandFolder, install, uninstall};
use grimm_core::contexts::cli::domain::State;
use grimm_core::contexts::cli::infrastructure::SystemFolder;
use tempfile::TempDir;

const INSTALLED: State = State::Installed { on_path: false };

/// How it is on macOS and on the other systems. Windows only links for administrators.
const LINKS: &[bool] = if cfg!(windows) { &[false] } else { &[true, false] };

fn folder(dir: &Path, link: bool) -> SystemFolder {
    let app = dir.join("Meu 'app'");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("grimm"), "deste app").unwrap();
    SystemFolder { bundled: app.join("grimm"), target: dir.join("nova/bin/grimm"), link }
}

fn state(folder: &SystemFolder) -> State {
    folder.find().unwrap().state
}

#[test]
fn spec_0020_ca_01_the_command_comes_and_goes() {
    for link in LINKS {
        let dir = TempDir::new().unwrap();
        let folder = folder(dir.path(), *link);
        assert_eq!(state(&folder), State::Missing);
        assert_eq!(install(&folder, false).unwrap().state, INSTALLED);
        assert_eq!(fs::read_to_string(&folder.target).unwrap(), "deste app");
        // Again changes nothing.
        assert_eq!(install(&folder, false).unwrap().state, INSTALLED);
        assert_eq!(folder.target.parent().unwrap().read_dir().unwrap().count(), 1);

        // The app was updated: a link follows it, and a copy is of another version.
        fs::write(&folder.bundled, "versão nova").unwrap();
        assert_eq!(state(&folder), if *link { INSTALLED } else { State::Taken });
        assert_eq!(install(&folder, true).unwrap().state, INSTALLED);
        assert_eq!(fs::read_to_string(&folder.target).unwrap(), "versão nova");

        assert_eq!(uninstall(&folder).unwrap().state, State::Missing);
        assert!(folder.bundled.exists());
    }
}

#[test]
#[cfg(unix)]
fn spec_0020_ca_01_a_copy_can_be_executed() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    let folder = folder(dir.path(), false);
    fs::set_permissions(&folder.bundled, fs::Permissions::from_mode(0o755)).unwrap();
    install(&folder, false).unwrap();
    assert_eq!(fs::metadata(&folder.target).unwrap().permissions().mode() & 0o777, 0o755);
}

#[test]
fn spec_0020_ca_02_another_command_is_only_replaced_with_consent() {
    for link in LINKS {
        let dir = TempDir::new().unwrap();
        let folder = folder(dir.path(), *link);
        fs::create_dir_all(folder.target.parent().unwrap()).unwrap();
        fs::write(&folder.target, "de outro").unwrap();
        let kept = || fs::read_to_string(&folder.target).unwrap() == "de outro";

        assert!(matches!(install(&folder, false), Err(Error::CommandTaken(_))) && kept());
        // It may appear after the folder was read.
        assert!(folder.place(false).is_err() && kept());
        assert_eq!(uninstall(&folder).unwrap().state, State::Taken);
        assert!(kept());

        assert_eq!(install(&folder, true).unwrap().state, INSTALLED);
        assert_eq!(fs::read_to_string(&folder.target).unwrap(), "deste app");
    }
}

#[test]
fn spec_0020_ca_03_without_a_lasting_command_nothing_is_installed() {
    let dir = TempDir::new().unwrap();
    let mut folder = folder(dir.path(), LINKS[0]);
    fs::remove_file(&folder.bundled).unwrap();
    assert_eq!(state(&folder), State::Unavailable);
    assert!(matches!(install(&folder, false), Err(Error::CommandMissing)));

    let temporary = dir.path().join("AppTranslocation");
    fs::create_dir(&temporary).unwrap();
    folder.bundled = temporary.join("grimm");
    fs::write(&folder.bundled, "").unwrap();
    assert!(matches!(install(&folder, false), Err(Error::TemporaryApp)));
    assert!(!folder.target.exists());
}

#[test]
fn spec_0020_ca_04_the_command_of_the_package_stays() {
    let dir = TempDir::new().unwrap();
    let mut folder = folder(dir.path(), false);
    folder.target = folder.bundled.clone();
    assert_eq!(uninstall(&folder).unwrap().state, State::Packaged);
    assert_eq!(install(&folder, true).unwrap().state, State::Packaged);
    assert_eq!(fs::read_to_string(&folder.bundled).unwrap(), "deste app");
}
