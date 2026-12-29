//! The settings of the app, its updates and the GitHub account (SPEC-0013), and the `grimm` command
//! (SPEC-0020).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{
    Align, Context, Label, Layout, OpenUrl, ScrollArea, Sense, TextWrapMode, Ui, UiBuilder, vec2,
};
use grimm_core::contexts::cli::domain::{Installation, State};
use grimm_core::contexts::github::domain::{Account, DEVICE_PAGE};
use grimm_core::contexts::settings::domain::{Settings, StartSection, UpdatePolicy, Whitespace};
use grimm_core::contexts::updates::application::current;
use grimm_core::contexts::updates::domain::Version;

use crate::backend::{self, GitHub, Reply};
use crate::sections::{Section, page};
use crate::summary::panel;
use crate::task::Task;
use crate::tokens::*;
use crate::ui::{Button, Look, Question, confirm, failure, line, select, text};

const GH_PAGE: &str = "https://cli.github.com";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// Wide enough to read, narrow enough to keep each control next to its text.
const WIDTH: f32 = 760.0;
const CHOICE: f32 = 220.0;

#[derive(Clone)]
enum Update {
    Unknown,
    Latest,
    New(Version, Option<PathBuf>),
}

enum Connection {
    Code(String),
    Done(Reply<GitHub>),
}

/// What only happens once it is confirmed.
enum Risk {
    Disconnect(String),
    ReplaceCommand,
    RemoveCommand,
}

pub struct SettingsPage {
    pub settings: Settings,
    /// Why the settings could not be read or saved.
    failure: Option<String>,

    update: Update,
    /// Why the last search or download failed.
    update_failure: Option<String>,
    updating: Task<Reply<Update>>,
    searched: Option<Instant>,

    /// The connected account, as far as this computer knows.
    pub login: Option<String>,
    asking: Task<Option<String>>,
    github: Option<Reply<GitHub>>,
    connecting: Task<Connection>,
    code: Option<String>,
    cancelled: Arc<AtomicBool>,

    command: Option<Reply<Installation>>,
    commanding: Task<Reply<Installation>>,

    question: Option<Question<Risk>>,
}

impl SettingsPage {
    pub fn new() -> Self {
        let mut page = Self {
            settings: Settings::default(),
            failure: None,
            update: Update::Unknown,
            update_failure: None,
            updating: Task::default(),
            searched: None,
            login: None,
            asking: Task::default(),
            github: None,
            connecting: Task::default(),
            code: None,
            cancelled: Arc::default(),
            command: None,
            commanding: Task::default(),
            question: None,
        };
        page.read();
        page
    }

    pub fn read(&mut self) {
        match backend::settings() {
            Ok(settings) => (self.settings, self.failure) = (settings, None),
            Err(message) => self.failure = Some(message),
        }
    }

    /// Finds out whether there is an account, which `gh` may have changed.
    pub fn ask_login(&mut self, ctx: &Context) {
        self.asking.start(ctx, |answer| answer(backend::github_login()));
    }

    /// The section a project opens in.
    pub fn start(&self) -> Section {
        match self.settings.start {
            StartSection::Changes => Section::Changes,
            StartSection::Summary => Section::Summary,
            StartSection::Commits => Section::Commits,
        }
    }

    /// What the side says about a new version.
    pub fn news(&self) -> String {
        match self.update {
            Update::New(version, _) => format!("versão {version}"),
            _ => String::new(),
        }
    }

    /// The page is about to be shown.
    pub fn open(&mut self, ctx: &Context) {
        self.read();
        if !self.connecting.is_running() {
            self.github = None;
            self.connecting.start(ctx, |answer| answer(Connection::Done(backend::github())));
        }
        self.run_command(ctx, backend::command);
    }

    /// Asks about the `grimm` command or changes it, one at a time.
    fn run_command(&mut self, ctx: &Context, run: impl FnOnce() -> Reply<Installation> + Send + 'static) {
        if !self.commanding.is_running() {
            self.command = None;
            self.commanding.start(ctx, |answer| answer(run()));
        }
    }

    /// Runs on every frame, whatever is on screen.
    pub fn tick(&mut self, ctx: &Context) {
        while let Some(answer) = self.updating.poll() {
            match answer {
                Ok(update) => (self.update, self.update_failure) = (update, None),
                Err(message) => self.update_failure = Some(message),
            }
        }
        while let Some(command) = self.commanding.poll() {
            self.command = Some(command);
        }
        while let Some(login) = self.asking.poll() {
            self.login = login;
        }
        while let Some(answer) = self.connecting.poll() {
            match answer {
                Connection::Code(code) => self.code = Some(code),
                Connection::Done(github) => {
                    match &github {
                        Ok(GitHub::Connected(account)) => self.login = Some(account.login.clone()),
                        Ok(GitHub::Disconnected | GitHub::Missing) => self.login = None,
                        Err(_) => {}
                    }
                    (self.github, self.code) = (Some(github), None);
                }
            }
        }
        // Without knowing what the person chose, nothing goes out on its own.
        let automatic = self.settings.updates != UpdatePolicy::Manual && self.failure.is_none();
        if automatic && self.searched.is_none_or(|at| at.elapsed() >= DAY) && !self.updating.is_running() {
            self.search(ctx, self.settings.updates == UpdatePolicy::Download);
        }
    }

    fn search(&mut self, ctx: &Context, download: bool) {
        self.searched = Some(Instant::now());
        self.updating.start(ctx, move |answer| match backend::newer_version() {
            Ok(None) => answer(Ok(Update::Latest)),
            Ok(Some(version)) => {
                answer(Ok(Update::New(version, None)));
                if download {
                    answer(backend::download_update(version).map(|file| Update::New(version, Some(file))));
                }
            }
            Err(message) => answer(Err(message)),
        });
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let mut edited = self.settings.clone();
        page(ui, |ui| {
            ScrollArea::vertical().id_salt("settings").auto_shrink([false, false]).show(ui, |ui| {
                let side = ((ui.available_width() - WIDTH) / 2.0).max(0.0);
                let middle = ui.available_rect_before_wrap().shrink2(vec2(side, 0.0));
                ui.scope_builder(UiBuilder::new().max_rect(middle), |ui| {
                    ui.spacing_mut().item_spacing = vec2(SPACE_2, SPACE_4);
                    ui.add_space(SPACE_4);
                    line(ui, text(Section::Settings.title(), TEXT_XL, Weight::Semibold, TEXT));
                    if let Some(message) = &self.failure
                        && failure(ui, message)
                    {
                        self.read();
                    }
                    panel(ui, "Aplicativo", 0.0, |ui| application(ui, &mut edited));
                    panel(ui, "Atualizações", 0.0, |ui| self.updates(ui, &mut edited));
                    panel(ui, "Linha de comando", 0.0, |ui| {
                        self.command(ui);
                        rule(ui);
                        command_line(ui, &mut edited);
                    });
                    panel(ui, "GitHub", 0.0, |ui| self.account(ui));
                    ui.add_space(SPACE_4);
                });
            });
        });
        if edited != self.settings {
            match backend::save_settings(&edited) {
                Ok(()) => (self.settings, self.failure) = (edited, None),
                Err(message) => self.failure = Some(message),
            }
        }
        match confirm(ui.ctx(), &mut self.question) {
            Some(Risk::Disconnect(login)) => {
                self.github = None;
                self.connecting.start(ui.ctx(), move |answer| {
                    answer(Connection::Done(backend::disconnect_github(&login)));
                });
            }
            Some(Risk::ReplaceCommand) => self.run_command(ui.ctx(), || backend::install_command(true)),
            Some(Risk::RemoveCommand) => self.run_command(ui.ctx(), backend::uninstall_command),
            None => {}
        }
    }

    fn command(&mut self, ui: &mut Ui) {
        const NAME: &str = "Comando grimm no terminal";
        let Installation { path, state } = match self.command.clone() {
            None => return row(ui, NAME, "Aguarde.", |_| {}),
            Some(Err(message)) => {
                return row(ui, NAME, &format!("Não deu certo: {message}."), |ui| {
                    if ui.add(Button::text("Verificar de novo")).clicked() {
                        self.run_command(ui.ctx(), backend::command);
                    }
                });
            }
            Some(Ok(installation)) => installation,
        };
        let path = path.display();
        let detail = match state {
            State::Unavailable => "Esta cópia do Grimm veio sem o comando.".into(),
            State::Packaged => format!("Veio com o pacote do sistema, em {path}."),
            State::Missing if cfg!(target_os = "macos") => {
                format!("Não instalado. Vai ficar em {path}, e o macOS pode pedir a sua senha.")
            }
            State::Missing => format!("Não instalado. Vai ficar em {path}."),
            State::Installed { on_path: true } => format!("Instalado em {path}."),
            State::Installed { on_path: false } => format!(
                "Instalado em {path}, mas a pasta não está no PATH. Entre de novo na sua conta do \
                 computador ou adicione a pasta ao PATH."
            ),
            State::Taken => format!("Já existe outro grimm em {path}, de outra versão ou de outro programa."),
        };
        row(ui, NAME, &detail, |ui| match state {
            State::Unavailable | State::Packaged => {}
            State::Missing => {
                if ui.add(Button::text("Instalar")).clicked() {
                    self.run_command(ui.ctx(), || backend::install_command(false));
                }
            }
            State::Installed { .. } => {
                if ui.add(Button::text("Remover")).clicked() {
                    self.question = Some(Question {
                        title: "Remover o comando grimm?".into(),
                        body: "O terminal deixa de encontrar o grimm. Os projetos e as configurações \
                               continuam, e dá para instalar de novo aqui."
                            .into(),
                        confirm: "Remover comando",
                        danger: true,
                        action: Risk::RemoveCommand,
                    });
                }
            }
            State::Taken => {
                if ui.add(Button::text("Substituir")).clicked() {
                    self.question = Some(Question {
                        title: "Substituir o grimm que já existe?".into(),
                        body: format!("O que está em {path} se perde, e o comando deste app entra no lugar."),
                        confirm: "Substituir comando",
                        danger: true,
                        action: Risk::ReplaceCommand,
                    });
                }
            }
        });
    }

    fn updates(&mut self, ui: &mut Ui, edited: &mut Settings) {
        row(ui, "Atualizações automáticas", "O Grimm busca ao abrir e uma vez por dia.", |ui| {
            let options = [
                (UpdatePolicy::Download, "Baixar e avisar"),
                (UpdatePolicy::Notify, "Só avisar"),
                (UpdatePolicy::Manual, "Só quando eu buscar"),
            ];
            select(ui, "Atualizações automáticas", CHOICE, &mut edited.updates, &options);
        });
        rule(ui);
        let running = self.updating.is_running();
        let status = match (&self.update, &self.update_failure) {
            (Update::New(version, None), _) if running => format!("Baixando a versão {version}."),
            (_, _) if running => "Buscando.".into(),
            (_, Some(message)) => format!("Não deu certo: {message}."),
            (Update::Unknown, _) => "O Grimm ainda não buscou desde que abriu.".into(),
            (Update::Latest, _) => "É a mais recente.".into(),
            (Update::New(version, None), _) => format!("A versão {version} está disponível."),
            (Update::New(version, Some(_)), _) => {
                format!("A versão {version} foi baixada. Abra o instalador e feche o Grimm.")
            }
        };
        let update = self.update.clone();
        row(ui, &format!("Versão instalada: {}", current()), &status, |ui| {
            ui.add_enabled_ui(!running, |ui| match &update {
                Update::New(_, Some(installer)) => {
                    if ui.add(Button::text("Abrir instalador").look(Look::Primary)).clicked() {
                        self.update_failure = backend::open_installer(installer).err();
                    }
                }
                Update::New(version, None) => {
                    let version = *version;
                    if ui.add(Button::text("Baixar").look(Look::Primary)).clicked() {
                        self.updating.start(ui.ctx(), move |answer| {
                            let file = backend::download_update(version);
                            answer(file.map(|file| Update::New(version, Some(file))));
                        });
                    }
                }
                _ => {
                    if ui.add(Button::text("Buscar atualizações")).clicked() {
                        self.search(ui.ctx(), false);
                    }
                }
            });
            if let Update::New(version, _) = update
                && ui.add(Button::text("Ver no GitHub")).clicked()
            {
                match backend::release_page(version) {
                    Ok(page) => ui.ctx().open_url(OpenUrl::new_tab(page)),
                    Err(message) => self.update_failure = Some(message),
                }
            }
        });
    }

    fn account(&mut self, ui: &mut Ui) {
        const ABOUT: &str =
            "O acesso fica guardado pelo GitHub CLI (gh). O Grimm não vê a senha nem o token.";
        if let Some(code) = self.code.clone() {
            let detail = "Digite este código na página do GitHub. Ele vale por 15 minutos.";
            row(ui, &format!("Código {code}"), detail, |ui| {
                if ui.add(Button::text("Copiar e abrir o GitHub").look(Look::Primary)).clicked() {
                    ui.ctx().copy_text(code);
                    ui.ctx().open_url(OpenUrl::new_tab(DEVICE_PAGE));
                }
                if ui.add(Button::text("Cancelar")).clicked() {
                    self.cancelled.store(true, Ordering::Relaxed);
                }
            });
            return;
        }
        match self.github.clone() {
            None => row(ui, "Conta", "Consultando o GitHub.", |_| {}),
            Some(Ok(GitHub::Missing)) => {
                let detail = "Instale o GitHub CLI (gh) para conectar a conta.";
                row(ui, "GitHub CLI não encontrado", detail, |ui| {
                    if ui.add(Button::text("Abrir cli.github.com")).clicked() {
                        ui.ctx().open_url(OpenUrl::new_tab(GH_PAGE));
                    }
                    if ui.add(Button::text("Tentar de novo")).clicked() {
                        self.open(ui.ctx());
                    }
                });
            }
            Some(Ok(GitHub::Disconnected)) => row(ui, "Nenhuma conta conectada", ABOUT, |ui| {
                self.connect_button(ui, "Conectar");
            }),
            Some(Ok(GitHub::Connected(Account { login, confirmed }))) => {
                let detail = if confirmed {
                    ABOUT
                } else {
                    "O GitHub não confirmou esta conexão. Verifique a internet ou conecte de novo."
                };
                row(ui, &format!("Conectado como {login}"), detail, |ui| {
                    if ui.add(Button::text("Desconectar")).clicked() {
                        self.question = Some(Question {
                            title: "Desconectar do GitHub?".into(),
                            body: format!(
                                "A conexão é a do GitHub CLI: o comando gh deste computador também sai da \
                                 conta {login}."
                            ),
                            confirm: "Desconectar conta",
                            danger: true,
                            action: Risk::Disconnect(login),
                        });
                    }
                    if !confirmed {
                        self.connect_button(ui, "Conectar de novo");
                    }
                });
            }
            Some(Err(message)) => row(ui, "Conta", &format!("Não deu certo: {message}."), |ui| {
                if ui.add(Button::text("Tentar de novo")).clicked() {
                    self.open(ui.ctx());
                }
            }),
        }
    }

    fn connect_button(&mut self, ui: &mut Ui, label: &str) {
        if !ui.add(Button::text(label).look(Look::Primary)).clicked() {
            return;
        }
        self.github = None;
        let cancelled = Arc::new(AtomicBool::new(false));
        self.cancelled = cancelled.clone();
        self.connecting.start(ui.ctx(), move |answer| {
            let show = |code: &str| answer(Connection::Code(code.into()));
            answer(Connection::Done(backend::connect_github(&show, &cancelled)));
        });
    }
}

fn application(ui: &mut Ui, edited: &mut Settings) {
    let name = "Ao abrir um projeto";
    row(ui, name, "Com conflitos, ele sempre abre em Conflitos.", |ui| {
        let options = [
            (StartSection::Changes, "Mostrar Alterações"),
            (StartSection::Summary, "Mostrar Resumo"),
            (StartSection::Commits, "Mostrar Commits"),
        ];
        select(ui, name, CHOICE, &mut edited.start, &options);
    });
    rule(ui);
    let name = "Ao voltar para a janela";
    row(ui, name, "Recarregar mostra o que outros programas mudaram no projeto.", |ui| {
        let options = [(true, "Recarregar"), (false, "Não recarregar")];
        select(ui, name, CHOICE, &mut edited.reload_on_focus, &options);
    });
    rule(ui);
    let name = "Commits na lista";
    row(ui, name, "Mais commits levam mais tempo para carregar.", |ui| {
        limit(ui, name, &mut edited.commit_limit, &[100, 200, 500, 1000]);
    });
}

fn command_line(ui: &mut Ui, edited: &mut Settings) {
    let name = "Commits em grimm commits";
    row(ui, name, "A opção -n do comando vale sobre esta.", |ui| {
        limit(ui, name, &mut edited.cli.commit_limit, &[20, 50, 100, 200]);
    });
    rule(ui);
    let name = "Espaços em grimm resolve";
    row(ui, name, "O que conta como diferença ao resolver trecho a trecho.", |ui| {
        let options = [
            (Whitespace::Keep, "Considerar espaços"),
            (Whitespace::Trim, "Ignorar espaços nas pontas"),
            (Whitespace::Ignore, "Ignorar todos os espaços"),
        ];
        select(ui, name, CHOICE, &mut edited.cli.whitespace, &options);
    });
}

/// The value in use is always one of the options, even when the CLI chose another.
fn limit(ui: &mut Ui, name: &str, value: &mut u32, usual: &[u32]) {
    let mut options = usual.to_vec();
    options.push(*value);
    options.sort_unstable();
    options.dedup();
    let names: Vec<_> = options.iter().map(u32::to_string).collect();
    let options: Vec<_> = options.into_iter().zip(names.iter().map(String::as_str)).collect();
    select(ui, name, CHOICE, value, &options);
}

fn rule(ui: &mut Ui) {
    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rule, 0, LINE);
}

/// What it is and what it does on the left, and the controls from the right.
fn row(ui: &mut Ui, title: &str, detail: &str, controls: impl FnOnce(&mut Ui)) {
    let words = (ui.available_width() - 320.0).max(200.0);
    let font = ui_font(TEXT_MD, Weight::Regular);
    let height = |value: &str| ui.painter().layout(value.into(), font.clone(), TEXT, words).size().y;
    let height = height(title) + height(detail) + 2.0;
    let size = vec2(ui.available_width(), height.max(CONTROL));
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        controls(ui);
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.set_max_width(words);
            ui.spacing_mut().item_spacing.y = 2.0;
            for (value, color) in [(title, TEXT), (detail, TEXT_SOFT)] {
                ui.add(
                    Label::new(text(value, TEXT_MD, Weight::Regular, color)).wrap_mode(TextWrapMode::Wrap),
                );
            }
        });
    });
}
