use std::path::Path;

use eframe::egui::{
    Align, Context, Grid, Id, Layout, Popup, PopupCloseBehavior, Pos2, RichText, Ui, ViewportCommand, vec2,
};
use grimm_core::contexts::merge::domain::{Side, SideCommit};

use super::{SIDES, modifier};
use crate::backend::{self, Reply};
use crate::sections;
use crate::task::Task;
use crate::tokens::*;
use crate::ui::{menu_item, modal, modal_head, text};

/// The commits that changed the file on one side.
pub struct Details {
    title: String,
    read: Task<Reply<Vec<SideCommit>>>,
    commits: Option<Reply<Vec<SideCommit>>>,
}

/// The width of a dialog that takes most of the window.
pub fn wide(ctx: &Context) -> f32 {
    (ctx.content_rect().width() - 64.0 - 2.0 * SPACE_6).min(1352.0)
}

impl Details {
    pub fn new(ctx: &Context, root: &Path, path: &str, side: Side, label: &str) -> Self {
        let mut read = Task::default();
        let (root, path) = (root.to_owned(), path.to_owned());
        read.start(ctx, move |answer| {
            let commits = backend::side_commits(&root, &path);
            answer(commits.map(|found| if side == Side::Ours { found.ours } else { found.theirs }));
        });
        Self { title: format!("Mudanças de {label}"), read, commits: None }
    }

    /// Returns whether it was closed.
    pub fn show(&mut self, ctx: &Context, path: &str) -> bool {
        if let Some(commits) = self.read.poll() {
            self.commits = Some(commits);
        }
        let mut closed = false;
        let note = |ui: &mut Ui, message: &str| {
            ui.label(text(message, TEXT_MD, Weight::Regular, TEXT_SOFT));
        };
        let dismissed = modal(ctx, "details", wide(ctx), |ui, opened| {
            closed = modal_head(ui, &self.title, opened);
            ui.label(RichText::new(path).font(code_font()).color(TEXT_SOFT));
            match &self.commits {
                None => note(ui, "Lendo os commits…"),
                Some(Err(message)) => note(ui, message),
                Some(Ok(commits)) if commits.is_empty() => {
                    note(ui, "Nenhum commit deste lado mudou o arquivo neste caminho.");
                }
                Some(Ok(commits)) => {
                    let height = ctx.content_rect().height() * 0.6;
                    let layout = Layout::top_down(Align::Min);
                    ui.allocate_ui_with_layout(vec2(ui.available_width(), height), layout, |ui| {
                        sections::commits(ui, commits);
                    });
                }
            }
        });
        closed || dismissed
    }
}

pub fn help(ctx: &Context) -> bool {
    let command = modifier(ctx);
    let keys = [
        ("F7".into(), "Próxima pendência"),
        ("Shift+F7".into(), "Pendência anterior"),
        (format!("{command}+Z"), "Desfazer, inclusive aceitar e ignorar"),
        (format!("{command}+Shift+Z"), "Refazer"),
        (format!("{command}+Enter"), "Aplicar o resultado"),
        (format!("{command}+clique em aceitar"), "No conflito, ficar só com aquele lado"),
        (format!("{command}+clique em ignorar"), "No conflito, ignorar os dois lados"),
        ("Botão direito".into(), "Ações da mudança, ou de todas as da seleção"),
    ];
    let mut closed = false;
    let dismissed = modal(ctx, "help", 512.0, |ui, opened| {
        closed = modal_head(ui, "Atalhos do merge", opened);
        ui.add_space(SPACE_2);
        Grid::new("keys").num_columns(2).spacing(vec2(SPACE_4, SPACE_1)).min_col_width(200.0).show(
            ui,
            |ui| {
                for (keys, what) in keys {
                    ui.label(text(keys, TEXT_MD, Weight::Regular, TEXT));
                    ui.label(text(what, TEXT_MD, Weight::Regular, TEXT_SOFT));
                    ui.end_row();
                }
            },
        );
    });
    closed || dismissed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Accept,
    /// Accept this side and dismiss the other.
    Only,
    Ignore,
}

/// What to do with some chunks.
#[derive(Debug, Clone, Copy)]
pub enum Pick {
    Decide(&'static [Side], Action),
    Combine,
    Reopen,
}

/// The chunks under a right click, and what can be done with them.
pub struct Target {
    pub pos: Pos2,
    pub pane: Id,
    pub editable: bool,
    /// Empty away from any change, where the menu is about the text.
    pub chunks: Vec<usize>,
    /// By side, some chunk still waits for it.
    pub can: [bool; 2],
    pub combine: bool,
    pub reopen: bool,
    /// The first item takes the keyboard.
    pub opening: bool,
}

impl Target {
    /// Returns whether it is still open, and what was chosen.
    pub fn show(&mut self, ui: &Ui, [ours, theirs]: &[String; 2]) -> (bool, Option<Pick>) {
        let mut open = true;
        let mut pick = None;
        let popup = Popup::new(Id::unique("chunk menu"), ui.ctx().clone(), self.pos, ui.layer_id())
            .open_bool(&mut open)
            .close_behavior(PopupCloseBehavior::CloseOnClick)
            .accessible_name("Ações da mudança");
        popup.show(|ui| {
            ui.set_min_width(220.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            if self.chunks.is_empty() {
                self.clipboard(ui);
                return;
            }
            let [our, their] = self.can;
            let one = |side: usize| &SIDES[side..=side];
            let groups: [&[(String, bool, Pick)]; 4] = [
                &[
                    (format!("Aceitar de {ours}"), our, Pick::Decide(one(0), Action::Accept)),
                    (format!("Aceitar de {theirs}"), their, Pick::Decide(one(1), Action::Accept)),
                ],
                &[
                    (format!("Ficar só com {ours}"), our, Pick::Decide(one(0), Action::Only)),
                    (format!("Ficar só com {theirs}"), their, Pick::Decide(one(1), Action::Only)),
                    ("Combinar os dois lados".into(), self.combine, Pick::Combine),
                ],
                &[
                    (format!("Ignorar de {ours}"), our, Pick::Decide(one(0), Action::Ignore)),
                    (format!("Ignorar de {theirs}"), their, Pick::Decide(one(1), Action::Ignore)),
                    ("Ignorar os dois lados".into(), our || their, Pick::Decide(&SIDES, Action::Ignore)),
                ],
                &[("Reabrir".into(), self.reopen, Pick::Reopen)],
            ];
            for (index, group) in groups.into_iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                for (name, enabled, choice) in group {
                    let item = menu_item(ui, *enabled, name);
                    if item.clicked() {
                        pick = Some(*choice);
                    }
                    if *enabled && std::mem::take(&mut self.opening) {
                        item.request_focus();
                    }
                }
            }
        });
        (open, pick)
    }

    fn clipboard(&self, ui: &mut Ui) {
        for (name, needs_edit, command) in [
            ("Recortar", true, ViewportCommand::RequestCut),
            ("Copiar", false, ViewportCommand::RequestCopy),
            ("Colar", true, ViewportCommand::RequestPaste),
        ] {
            if (self.editable || !needs_edit) && menu_item(ui, true, name).clicked() {
                ui.memory_mut(|m| m.request_focus(self.pane));
                ui.ctx().send_viewport_cmd(command);
            }
        }
    }
}
