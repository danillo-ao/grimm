#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Desktop app of Grimm (ADR 0004): presentation only, the rules live in `grimm-core`.

mod app;
mod backend;
mod insights;
mod inspector;
mod merge;
mod profile;
mod projects;
mod sections;
mod settings;
mod summary;
mod task;
#[cfg(test)]
mod tests;
mod tokens;
mod tree;
mod ui;

use eframe::egui::{Theme, ViewportBuilder, vec2};

// This icon replaces the bundle's in the Dock, and macOS expects the margin of its icon grid.
#[cfg(target_os = "macos")]
const ICON: &[u8] = include_bytes!("../../../assets/icon-macos.png");
#[cfg(not(target_os = "macos"))]
const ICON: &[u8] = include_bytes!("../bundle/128x128@2x.png");

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(ICON);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_app_id("br.com.grimm.desktop")
            .with_title("Grimm")
            .with_icon(icon.expect("the icon is a valid PNG"))
            .with_inner_size(vec2(1360.0, 860.0))
            .with_min_inner_size(vec2(960.0, 600.0)),
        persist_window: false,
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            // Its Quit ends the process without asking the window, losing an open merge.
            builder.with_default_menu(false);
        })),
        ..Default::default()
    };
    eframe::run_native(
        "Grimm",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(Theme::Dark);
            #[cfg(target_os = "macos")]
            menu::install(&cc.egui_ctx);
            Ok(Box::new(app::App::new(cc)))
        }),
    )
}

#[cfg(target_os = "macos")]
mod menu {
    use eframe::egui::{Context, ViewportCommand};
    use muda::accelerator::{Accelerator, CMD_OR_CTRL, Code};
    use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem as Item, Submenu};

    const QUIT: &str = "quit";

    /// Quit closes the window, so the interface can ask first (SPEC-0008).
    pub fn install(ctx: &Context) {
        let quit =
            MenuItem::with_id(QUIT, "Encerrar Grimm", true, Some(Accelerator::new(CMD_OR_CTRL, Code::KeyQ)));
        let app = Submenu::with_items(
            "Grimm",
            true,
            &[
                &Item::about(Some("Sobre o Grimm"), None),
                &Item::separator(),
                &Item::hide(Some("Ocultar Grimm")),
                &Item::hide_others(Some("Ocultar outros")),
                &Item::show_all(Some("Mostrar tudo")),
                &Item::separator(),
                &quit,
            ],
        );
        let window = Submenu::with_items(
            "Janela",
            true,
            &[&Item::minimize(Some("Minimizar")), &Item::fullscreen(Some("Tela cheia"))],
        );
        let menu = Menu::new();
        let (app, window) = (app.expect("valid menu"), window.expect("valid menu"));
        menu.append_items(&[&app, &window]).expect("valid menu");
        menu.init_for_nsapp();
        // AppKit keeps using it for as long as the app runs.
        std::mem::forget(menu);
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            if event.id() == QUIT {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                ctx.request_repaint();
            }
        })));
    }
}
