//! Assistente mostrado apenas quando a instalação ainda não foi configurada.

use super::{
    Class, INK, MaisonApp, ScheduleFields, data, empty_state, field, grid, h2, input,
    list_add_action, muted, panel, select, selected, strs, value,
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
    editing: Option<usize>,
    name: Entity<InputState>,
    amount: Entity<InputState>,
    category: super::Sel,
    schedule: ScheduleFields,
}

pub struct Setup {
    installation: Installation,
    directory: Entity<InputState>,
    classes: Vec<Class>,
    class_form: Option<InitialClassForm>,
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
            class_form: None,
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

    fn open_class(&mut self, editing: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let existing = editing.and_then(|index| self.classes.get(index));
        let category = select(window, cx, strs(&["Infantil", "Adulto"]));
        category.update(cx, |s, cx| {
            let index = if existing.is_some_and(Class::is_for_children) {
                0
            } else {
                1
            };
            s.set_selected_index(Some(IndexPath::new(index)), window, cx)
        });
        let form = InitialClassForm {
            editing,
            name: input(window, cx, "Ex.: Ballet Adulto"),
            amount: input(window, cx, "150,00"),
            category,
            schedule: ScheduleFields::new(window, cx),
        };
        if let Some(class) = existing {
            form.name
                .update(cx, |s, cx| s.set_value(class.name.clone(), window, cx));
            form.amount.update(cx, |s, cx| {
                s.set_value(super::money(class.amount), window, cx)
            });
            form.schedule.load(class.schedule.as_ref(), window, cx);
        }
        self.class_form = Some(form);
        self.error = None;
        cx.notify();
    }

    fn save_class(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &self.class_form else { return };
        let result = (|| {
            let name = value(&form.name, cx);
            anyhow::ensure!(!name.is_empty(), "Informe o nome da turma");
            let amount = data::parse_money(&value(&form.amount, cx))
                .ok_or_else(|| anyhow::anyhow!("Informe um valor válido para a turma"))?;
            let category = data::CATEGORIES[selected(&form.category, cx).unwrap_or(1)];
            let mut class = Class::new(name, amount, category.into());
            class.schedule = Some(form.schedule.read(None, cx)?);
            Ok::<_, anyhow::Error>(class)
        })();
        match result {
            Ok(class) => {
                if let Some(index) = form.editing {
                    self.classes[index] = class;
                } else {
                    self.classes.push(class);
                }
                self.class_form = None;
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        cx.notify();
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = self
            .installation
            .configure(value(&self.directory, cx).into(), self.classes.clone());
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

        let classes = if let Some(form) = &self.class_form {
            panel(if form.editing.is_some() {
                "Editar turma inicial"
            } else {
                "Adicionar turma inicial"
            })
            .child(
                grid()
                    .child(field("Nome", Input::new(&form.name)))
                    .child(field("Mensalidade (R$)", Input::new(&form.amount)))
                    .child(field("Categoria", Select::new(&form.category))),
            )
            .child(form.schedule.render(false))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("save-initial-class")
                            .primary()
                            .label("Salvar turma")
                            .on_click(cx.listener(|this, _, _, cx| this.save_class(cx))),
                    )
                    .child(
                        Button::new("cancel-initial-class")
                            .label("Cancelar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.class_form = None;
                                this.error = None;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
        } else {
            let rows = self.classes.iter().enumerate().map(|(index, class)| {
                h_flex()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(div().child(format!(
                        "{} — {}",
                        class.name(),
                        super::money(class.amount)
                    )))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new(("edit-initial-class", index))
                                    .label("Editar")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_class(Some(index), window, cx)
                                    })),
                            )
                            .child(
                                Button::new(("remove-initial-class", index))
                                    .label("Remover")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.classes.remove(index);
                                        this.error = None;
                                        cx.notify();
                                    })),
                            ),
                    )
            });
            v_flex()
                .gap_3()
                .child(
                    panel("2. Turmas recorrentes iniciais (opcional)")
                        .when(self.classes.is_empty(), |this| {
                            this.child(empty_state(
                                "Nenhuma turma adicionada. Você pode cadastrar turmas depois.",
                            ))
                        })
                        .children(rows),
                )
                .child(list_add_action(
                    "add-initial-class",
                    "Adicionar turma",
                    cx.listener(|this, _, window, cx| this.open_class(None, window, cx)),
                ))
                .into_any_element()
        };
        div()
            .size_full()
            .bg(rgb(super::CREAM))
            .p_5()
            .overflow_y_scrollbar()
            .id("initial-setup")
            .child(
                v_flex()
                    .mx_auto()
                    .max_w(px(1000.))
                    .gap_4()
                    .text_color(rgb(INK))
                    .child(h2("Configuração inicial"))
                    .child(
                        panel("1. Pasta do banco de dados")
                            .child(muted(
                                format!(
                                    "O aplicativo usa o arquivo {} na pasta escolhida.",
                                    maison_admin::storage::sqlite::DATABASE_FILENAME
                                )
                                .as_str(),
                            ))
                            .child(field("Pasta", Input::new(&self.directory)))
                            .child(
                                h_flex().child(
                                    Button::new("browse-database-directory")
                                        .label("Escolher pasta")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.browse(window, cx)
                                        })),
                                ),
                            ),
                    )
                    .child(classes)
                    .when_some(self.error.as_ref(), |this, error| {
                        this.child(
                            Alert::error("setup-error", error.clone())
                                .title("Não foi possível concluir"),
                        )
                    })
                    .when(self.class_form.is_none(), |this| {
                        this.child(
                            h_flex().justify_end().child(
                                Button::new("finish-initial-setup")
                                    .primary()
                                    .label("Concluir configuração")
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.finish(window, cx)),
                                    ),
                            ),
                        )
                    }),
            )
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
