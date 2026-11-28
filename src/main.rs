#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gui;
mod startup;

use gpui_kit::*;
use maison_admin::{business, storage};
use startup::Installation;

fn main() {
    let startup = storage::default_directory().and_then(|directory| {
        let installation = Installation::new(directory);
        Ok((installation.open()?, installation))
    });
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            gui::apply_brand_theme(cx);
            gui::bind_shortcuts(cx);
            let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(960.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Maison Lumière — Administração".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            match startup {
                Ok((Some(service), _)) => gpui_kit::open_window(options, cx, |window, cx| {
                    cx.new(|cx| gui::MaisonApp::new(service, window, cx))
                })
                .map(|_| ()),
                Ok((None, installation)) => gpui_kit::open_window(options, cx, |window, cx| {
                    cx.new(|cx| gui::setup::Setup::new(installation, window, cx))
                })
                .map(|_| ()),
                Err(error) => gpui_kit::open_window(options, cx, |_, cx| {
                    cx.new(|_| gui::setup::StartupError(format!("{error:#}")))
                })
                .map(|_| ()),
            }
            .expect("falha ao abrir a janela");
            cx.activate(true);
        });
}
