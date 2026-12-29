//! The settings as the person uses them (SPEC-0013 and SPEC-0020).

use std::path::Path;
use std::time::Duration;

use eframe::egui::Event;
use egui_kittest::kittest::Queryable;

use super::releases::Releases;
use super::{Fixture, Window, click, git, has, stashed, wait, window};
use crate::backend;

const PAGE: &str = "Ao abrir um projeto";

fn save(change: impl FnOnce(&mut grimm_core::contexts::settings::domain::Settings)) {
    let mut settings = backend::settings().unwrap();
    change(&mut settings);
    backend::save_settings(&settings).unwrap();
}

fn serve(tag: &'static str) -> Releases {
    let releases = Releases::serve(Some(tag), Some("instalador"));
    // SAFETY: the fixture holds the turn, and the variable is only read through the standard library.
    unsafe { std::env::set_var("GRIMM_RELEASES_URL", &releases.url) };
    releases
}

/// Lets threads that should do nothing have their chance.
fn settle(window: &mut Window) {
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(10));
        window.step();
    }
}

fn choose(window: &mut Window, name: &str, from: &str, to: &str) {
    click(window, &format!("{name}: {from}"));
    click(window, to);
    assert!(has(window, &format!("{name}: {to}")));
}

#[test]
fn spec_0013_ca_11_settings_open_without_a_project_and_last() {
    let _fixture = Fixture::new();
    let mut first = window();
    wait(&mut first, |w| has(w, "Abra um projeto Git"));
    click(&mut first, "Configurações");
    choose(&mut first, PAGE, "Mostrar Alterações", "Mostrar Resumo");
    choose(&mut first, "Commits em grimm commits", "50", "100");

    let mut again = window();
    click(&mut again, "Configurações");
    assert!(has(&again, &format!("{PAGE}: Mostrar Resumo")));
    assert_eq!(backend::settings().unwrap().cli.commit_limit, 100);
}

#[test]
fn spec_0013_ca_06_a_project_opens_where_the_person_chose() {
    use grimm_core::contexts::settings::domain::StartSection;
    let fixture = Fixture::new();
    save(|s| s.start = StartSection::Summary);
    stashed(&fixture, &[]);
    let mut summary = window();
    wait(&mut summary, |w| has(w, "Commits por semana"));
    drop(summary);

    std::fs::remove_dir_all(fixture.dir.path().join("loja")).unwrap();
    fixture.conflicted();
    let mut conflicts = window();
    wait(&mut conflicts, |w| has(w, "Resolver"));
}

fn commit(root: &Path, message: &str) {
    git(root, &["commit", "--allow-empty", "-qm", message]);
}

#[test]
fn spec_0013_ca_07_the_window_reloads_only_if_asked_and_the_list_has_a_limit() {
    let fixture = Fixture::new();
    let root = stashed(&fixture, &[]);
    commit(&root, "Dois");
    save(|s| (s.reload_on_focus, s.commit_limit) = (false, 1));
    let mut window = window();
    wait(&mut window, |w| has(w, "Commits 1+"));
    let back = |window: &mut Window| {
        window.event(Event::WindowFocused(true));
        settle(window);
    };
    std::fs::write(root.join("novo.txt"), "").unwrap();
    back(&mut window);
    assert!(has(&window, "Alterações 0"));
    // Changed elsewhere, as the CLI could.
    save(|s| s.reload_on_focus = true);
    back(&mut window);
    wait(&mut window, |w| has(w, "Alterações 1"));

    click(&mut window, "Configurações");
    choose(&mut window, "Commits na lista", "1", "100");
    wait(&mut window, |w| has(w, "Commits 2"));
}

#[test]
fn spec_0013_ca_04_each_policy_goes_as_far_as_it_says() {
    use grimm_core::contexts::settings::domain::UpdatePolicy;
    let _fixture = Fixture::new();
    let releases = serve("v99.0.0");
    save(|s| s.updates = UpdatePolicy::Manual);
    let mut manual = window();
    settle(&mut manual);
    assert_eq!(releases.requests(), 0);
    click(&mut manual, "Configurações");
    click(&mut manual, "Buscar atualizações");
    wait(&mut manual, |w| has(w, "A versão 99.0.0 está disponível."));
    drop(manual);

    let folder = _fixture.dir.path().join("config/updates");
    save(|s| s.updates = UpdatePolicy::Notify);
    let mut notify = window();
    wait(&mut notify, |w| has(w, "Configurações versão 99.0.0"));
    settle(&mut notify);
    assert!(!folder.exists());
    drop(notify);

    save(|s| s.updates = UpdatePolicy::Download);
    let mut download = window();
    wait(&mut download, |w| has(w, "Configurações versão 99.0.0"));
    click(&mut download, "Configurações versão 99.0.0");
    wait(&mut download, |w| has(w, "Abrir instalador"));
    assert_eq!(folder.read_dir().unwrap().count(), 1);
}

#[test]
fn spec_0013_ca_05_a_failed_search_only_shows_in_the_settings() {
    let _fixture = Fixture::new();
    let mut window = window();
    settle(&mut window);
    assert!(!has(&window, "Fechar aviso") && !has(&window, "sem resposta do GitHub"));
    click(&mut window, "Configurações");
    wait(&mut window, |w| has(w, "Não deu certo: sem resposta do GitHub"));
}

#[test]
fn spec_0013_ca_02_corrupt_settings_are_shown_and_nothing_goes_out() {
    let fixture = Fixture::new();
    let releases = serve("v99.0.0");
    let file = fixture.dir.path().join("config/settings.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{ broken").unwrap();
    let mut window = window();
    settle(&mut window);
    assert_eq!(releases.requests(), 0);
    click(&mut window, "Configurações");
    assert!(has(&window, "estão corrompidas"));
    click(&mut window, &format!("{PAGE}: Mostrar Alterações"));
    click(&mut window, "Mostrar Resumo");
    assert!(has(&window, "estão corrompidas"));
    assert_eq!(std::fs::read_to_string(file).unwrap(), "{ broken");
}

/// A `gh` that keeps its account in a file, found before the real one. The profile it answers is in
/// `account-profile.json`, and `account-asked` exists once it was asked for.
#[cfg(unix)]
pub fn fake_gh(fixture: &Fixture) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = fixture.dir.path();
    let account = dir.join("account");
    let script = format!(
        r#"#!/bin/sh
F='{}'
case "$2" in
status)
  if [ -f "$F" ]; then echo '{{"hosts":{{"github.com":[{{"state":"success","active":true,"login":"ana"}}]}}}}'
  else echo '{{"hosts":{{}}}}'; fi ;;
login)
  echo '! One-time code (1A2B-C3D4) copied' >&2
  while [ ! -f "$F" ]; do sleep 0.05; done ;;
logout) rm "$F" ;;
get) [ -f "$F" ] && echo ana ;;
graphql) touch "$F-asked"; cat "$F-profile.json" || exit 1 ;;
esac
"#,
        account.display()
    );
    let gh = dir.join("gh");
    std::fs::write(&gh, script).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var("PATH").unwrap();
    // SAFETY: as in `serve`.
    unsafe { std::env::set_var("PATH", format!("{}:{path}", dir.display())) };
    account
}

#[test]
#[cfg(unix)]
fn spec_0013_ca_09_and_ca_10_an_account_connects_with_a_code_and_leaves_once_confirmed() {
    let fixture = Fixture::new();
    let account = fake_gh(&fixture);
    let mut window = window();
    click(&mut window, "Configurações");
    wait(&mut window, |w| has(w, "Nenhuma conta conectada"));
    click(&mut window, "Conectar");
    wait(&mut window, |w| has(w, "Código 1A2B-C3D4"));
    click(&mut window, "Cancelar");
    wait(&mut window, |w| has(w, "Nenhuma conta conectada"));

    click(&mut window, "Conectar");
    wait(&mut window, |w| has(w, "Código 1A2B-C3D4"));
    std::fs::write(&account, "").unwrap();
    wait(&mut window, |w| has(w, "Conectado como ana"));

    click(&mut window, "Desconectar");
    assert!(has(&window, "também sai da conta ana"));
    click(&mut window, "Voltar");
    assert!(account.exists());
    click(&mut window, "Desconectar");
    click(&mut window, "Desconectar conta");
    wait(&mut window, |w| has(w, "Nenhuma conta conectada"));
    assert!(!account.exists());
}

#[test]
fn spec_0020_ca_05_the_command_is_installed_replaced_and_removed_here() {
    /// The CLI next to the app, which here is this test.
    struct Bundled(std::path::PathBuf);
    impl Drop for Bundled {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let fixture = Fixture::new();
    let name = format!("grimm{}", std::env::consts::EXE_SUFFIX);
    let bundled = Bundled(std::env::current_exe().unwrap().with_file_name(&name));
    let _ = std::fs::remove_file(&bundled.0);
    let command = fixture.dir.path().join("config/bin").join(name);
    let read = || std::fs::read_to_string(&command).unwrap();

    let mut without = window();
    click(&mut without, "Configurações");
    wait(&mut without, |w| has(w, "Esta cópia do Grimm veio sem o comando."));
    assert!(!has(&without, "Instalar"));
    drop(without);

    std::fs::write(&bundled.0, "deste app").unwrap();
    let mut window = window();
    click(&mut window, "Configurações");
    wait(&mut window, |w| has(w, "Não instalado."));
    click(&mut window, "Instalar");
    wait(&mut window, |w| has(w, "Instalado em"));
    assert!(has(&window, "não está no PATH"));
    assert_eq!(read(), "deste app");

    click(&mut window, "Remover");
    click(&mut window, "Voltar");
    assert!(command.exists());
    click(&mut window, "Remover");
    click(&mut window, "Remover comando");
    wait(&mut window, |w| has(w, "Não instalado."));
    assert!(!command.exists());

    // It shows up after the page was read.
    std::fs::write(&command, "de outro").unwrap();
    click(&mut window, "Instalar");
    wait(&mut window, |w| has(w, "Não deu certo: já existe outro grimm"));
    click(&mut window, "Verificar de novo");
    wait(&mut window, |w| has(w, "Já existe outro grimm em"));
    click(&mut window, "Substituir");
    assert!(has(&window, "se perde"));
    assert_eq!(read(), "de outro");
    click(&mut window, "Substituir comando");
    wait(&mut window, |w| has(w, "Instalado em"));
    assert_eq!(read(), "deste app");
}

#[test]
fn spec_0014_ca_05_the_settings_are_in_the_middle_of_the_page() {
    let _fixture = Fixture::new();
    let mut window = window();
    click(&mut window, "Configurações");
    let left = window.get_by_label(PAGE).rect().left();
    let right = window.get_by_label(&format!("{PAGE}: Mostrar Alterações")).rect().right();
    // The page starts where the side ends.
    let (before, after) = (left - 264.0, 1360.0 - right);
    assert!((before - after).abs() < 2.0, "{before} and {after}");
}
