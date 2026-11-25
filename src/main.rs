#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gui;

use gpui_kit::*;
use maison_admin::{business, storage};

fn main() {
    // Composition root: nenhuma outra camada escolhe SQLite ou caminhos locais.
    let directory = storage::default_directory().expect("Diretório de dados indisponível");
    let service = business::Service::open(
        Box::new(storage::sqlite::SqliteRepository::new(directory.clone())),
        Box::new(storage::local::LocalFiles::new(directory)),
    )
    .expect("Não foi possível abrir os dados locais. Os arquivos não foram substituídos.");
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
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| gui::MaisonApp::new(service, window, cx))
            })
            .expect("falha ao abrir a janela");
            cx.activate(true);
        });
}
