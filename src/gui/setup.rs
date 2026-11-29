//! Assistente mostrado apenas quando a instalação ainda não foi configurada.

use super::{
    Class, INK, MaisonApp, ScheduleFields, data, field, grid, h2, input, muted, panel, select,
    selected, strs, value,
};
use crate::startup::Installation;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::Select;
use gpui_kit::component::{IndexPath, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

struct InitialClassForm {
    id: usize,
    name: Entity<InputState>,
    amount: Entity<InputState>,
    category: super::Sel,
    schedule: ScheduleFields,
}

pub struct Setup {
    installation: Installation,
    directory: Entity<InputState>,
    classes: Vec<InitialClassForm>,
    next_class_id: usize,
    error: Option<String>,
    app: Option<Entity<MaisonApp>>,
}

impl Setup {
    pub fn new(installation: Installation, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let default = installation
            .default_database_directory()
            .display()
            .to_string();
        let directory = cx.new(|cx| InputState::new(window, cx).default_value(default));
        Self {
            installation,
            directory,
            classes: Vec::new(),
            next_class_id: 0,
            error: None,
            app: None,
        }
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Escolha a pasta do banco de dados".into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let result = picked.await;
            let _ = view.update_in(cx, |this, window, cx| {
                if this.app.is_some() {
                    return;
                }
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            this.directory.update(cx, |s, cx| {
                                s.set_value(path.display().to_string(), window, cx);
                            });
                            this.error = None;
                        }
                    }
                    Ok(Ok(None)) | Err(_) => {}
                    Ok(Err(error)) => this.error = Some(error.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn add_class(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let category = select(window, cx, strs(&["Infantil", "Adulto"]));
        category.update(cx, |s, cx| {
            s.set_selected_index(Some(IndexPath::new(1)), window, cx)
        });
        self.classes.push(InitialClassForm {
            id: self.next_class_id,
            name: input(window, cx, "Ex.: Ballet Adulto"),
            amount: input(window, cx, "150,00"),
            category,
            schedule: ScheduleFields::new(window, cx),
        });
        self.next_class_id += 1;
        cx.notify();
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| {
            let mut classes = Vec::with_capacity(self.classes.len());
            for (index, form) in self.classes.iter().enumerate() {
                let name = value(&form.name, cx);
                anyhow::ensure!(!name.is_empty(), "Informe o nome da turma {}", index + 1);
                let amount = data::parse_money(&value(&form.amount, cx)).ok_or_else(|| {
                    anyhow::anyhow!("Informe um valor válido para a turma {}", index + 1)
                })?;
                let category = data::CATEGORIES[selected(&form.category, cx).unwrap_or(1)];
                let mut class = Class::new(name, amount, category.into());
                class.schedule = Some(form.schedule.read(None, cx)?);
                classes.push(class);
            }
            self.installation
                .configure(value(&self.directory, cx).into(), classes)
        })();
        match result {
            Ok(service) => self.app = Some(cx.new(|cx| MaisonApp::new(service, window, cx))),
            Err(error) => self.error = Some(format!("{error:#}")),
        }
        cx.notify();
    }
}

impl Render for Setup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(app) = &self.app {
            return app.clone().into_any_element();
        }

        let rows = self.classes.iter().map(|form| {
            let id = form.id;
            v_flex()
                .id(("initial-class", id))
                .py_2()
                .child(
                    grid()
                        .child(field("Nome", Input::new(&form.name)))
                        .child(field("Mensalidade (R$)", Input::new(&form.amount)))
                        .child(field("Categoria", Select::new(&form.category))),
                )
                .child(form.schedule.render(false))
                .child(
                    Button::new(("remove-initial-class", id))
                        .label("Remover")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.classes.retain(|form| form.id != id);
                            cx.notify();
                        })),
                )
        });
        div().size_full().bg(rgb(super::CREAM)).p_5().overflow_y_scrollbar().id("initial-setup")
            .child(v_flex().mx_auto().max_w(px(1000.)).gap_4().text_color(rgb(INK))
                .child(h2("Configuração inicial"))
                .child(panel("1. Pasta do banco de dados")
                    .child(muted(format!(
                        "O aplicativo usa o arquivo {} na pasta escolhida.",
                        maison_admin::storage::sqlite::DATABASE_FILENAME
                    ).as_str()))
                    .child(field("Pasta", Input::new(&self.directory)))
                    .child(h_flex().child(Button::new("browse-database-directory").label("Escolher pasta")
                        .on_click(cx.listener(|this, _, window, cx| this.browse(window, cx))))))
                .child(panel("2. Turmas recorrentes iniciais (opcional)")
                    .child(muted("Adicione apenas as turmas que deseja cadastrar agora. Deixe a lista vazia para cadastrar depois ou usar as turmas de um banco existente."))
                    .children(rows)
                    .child(h_flex().child(Button::new("add-initial-class").label("Adicionar turma")
                        .on_click(cx.listener(|this, _, window, cx| this.add_class(window, cx))))))
                .when_some(self.error.as_ref(), |this, error| {
                    this.child(Alert::error("setup-error", error.clone()).title("Não foi possível concluir"))
                })
                .child(h_flex().justify_end().child(Button::new("finish-initial-setup")
                    .primary().label("Concluir configuração")
                    .on_click(cx.listener(|this, _, window, cx| this.finish(window, cx))))))
            .into_any_element()
    }
}

pub struct StartupError(pub String);

impl Render for StartupError {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex().size_full().bg(rgb(super::CREAM)).p_5().child(
            Alert::error("startup-error", self.0.clone())
                .title("Não foi possível abrir o aplicativo"),
        )
    }
}
