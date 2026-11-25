//! Backoffice desktop: navegação persistente e áreas de trabalho independentes.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::{IndexPath, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::business::{
    Service,
    models::{self as data, Matricula, Plano, Store, Turma, money},
};

type Items = SearchableVec<SharedString>;
type Sel = Entity<SelectState<Items>>;

// Paleta da versão web.
const INK: u32 = 0x332b3d;
const MUTED: u32 = 0x756c7d;
const PLUM_DARK: u32 = 0x69547e;
const CREAM: u32 = 0xf5f5f8;
const LINE: u32 = 0xe8e0e8;
const STAT_BG: u32 = 0xf7f2f7;
const NOTE_BG: u32 = 0xfbf4e9;
const NOTE_FG: u32 = 0x725b36;
const OK_BG: u32 = 0xedf6f0;
const OK_FG: u32 = 0x39765b;

const MSG_AULA: &str = "Olá! Passando para lembrar da sua aula na Maison Lumière. Esperamos você!";
const MSG_MENSALIDADE: &str =
    "Olá! Lembramos que a mensalidade da Maison Lumière vence todo dia 10. Obrigada!";

struct Form {
    nome: Entity<InputState>,
    nascimento: Entity<InputState>,
    cpf: Entity<InputState>,
    whatsapp: Entity<InputState>,
    email: Entity<InputState>,
    responsavel: Entity<InputState>,
    horario: Entity<InputState>,
    observacoes: Entity<TextareaState>,
    turma: Sel,
    plano: Sel,
    dias: Sel,
    pagamento: Sel,
    planos: Vec<Plano>,
    contrato: bool,
    imagem: bool,
    feedback: Option<SharedString>,
}

struct ClassForm {
    nome: Entity<InputState>,
    valor: Entity<InputState>,
    categoria: Sel,
    editing: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Enrollments,
    NewEnrollment,
    Finance,
    Classes,
    Messages,
    Backups,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Enrollments => "Matrículas",
            Self::NewEnrollment => "Nova matrícula",
            Self::Finance => "Financeiro",
            Self::Classes => "Turmas e planos",
            Self::Messages => "Mensagens",
            Self::Backups => "Dados e backups",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Enrollments => "Consulte os cadastros e acompanhe a confirmação das vagas.",
            Self::NewEnrollment => "Cadastre os dados da aluna e as condições da matrícula.",
            Self::Finance => "Gerencie cobranças e registre os pagamentos recebidos.",
            Self::Classes => "Organize as modalidades disponíveis para matrícula.",
            Self::Messages => "Prepare os lembretes enviados pela secretaria.",
            Self::Backups => "Configure cópias de segurança e restaure os dados.",
        }
    }
}

gpui_kit::actions!(
    maison,
    [NewEnrollment, OpenEnrollments, OpenFinance, OpenBackups]
);

pub fn bind_shortcuts(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewEnrollment, Some("Maison")),
        KeyBinding::new("ctrl-1", OpenEnrollments, Some("Maison")),
        KeyBinding::new("ctrl-2", OpenFinance, Some("Maison")),
        KeyBinding::new("ctrl-,", OpenBackups, Some("Maison")),
    ]);
}

pub struct MaisonApp {
    focus_handle: FocusHandle,
    service: Service,
    finance: FinanceForm,
    page: Page,
    form: Form,
    class_form: ClassForm,
    msg_aula: Entity<TextareaState>,
    msg_mensalidade: Entity<TextareaState>,
    _subscriptions: Vec<Subscription>,
}

fn input(window: &mut Window, cx: &mut App, placeholder: &str) -> Entity<InputState> {
    let placeholder = placeholder.to_string();
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

fn masked(window: &mut Window, cx: &mut App, mask: &'static str) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).mask_pattern(mask))
}

fn textarea(window: &mut Window, cx: &mut App, value: &str, rows: usize) -> Entity<TextareaState> {
    let value = value.to_string();
    cx.new(|cx| {
        TextareaState::new(window, cx)
            .rows(rows)
            .default_value(value)
    })
}

fn select(window: &mut Window, cx: &mut App, items: Vec<SharedString>) -> Sel {
    cx.new(|cx| SelectState::new(SearchableVec::new(items), None, window, cx))
}

fn strs(items: &[&str]) -> Vec<SharedString> {
    items
        .iter()
        .map(|s| SharedString::from(s.to_string()))
        .collect()
}

fn selected(sel: &Sel, cx: &App) -> Option<usize> {
    sel.read(cx).selected_index(cx).map(|ix| ix.row)
}

fn value(input: &Entity<InputState>, cx: &App) -> String {
    input.read(cx).value().trim().to_string()
}

struct FinanceForm {
    student: Sel,
    description: Entity<InputState>,
    due: Entity<InputState>,
    amount: Entity<InputState>,
    discount: Entity<InputState>,
    paid_date: Entity<InputState>,
    method: Sel,
}

impl MaisonApp {
    pub fn new(service: Service, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = service.state();
        let finance = FinanceForm {
            student: select(window, cx, student_labels(&store)),
            description: input(window, cx, "Mensalidade — 01/2026"),
            due: masked(window, cx, "99/99/9999"),
            amount: input(window, cx, "200,00"),
            discount: input(window, cx, "0,00"),
            paid_date: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(chrono::Local::now().format("%d/%m/%Y").to_string())
            }),
            method: select(window, cx, strs(data::PAGAMENTOS)),
        };
        let turmas: Vec<SharedString> = store
            .classes
            .iter()
            .map(|c| c.nome().to_string().into())
            .collect();

        let form = Form {
            nome: input(window, cx, ""),
            nascimento: masked(window, cx, "99/99/9999"),
            cpf: masked(window, cx, "999.999.999-99"),
            whatsapp: masked(window, cx, "(99) 99999-9999"),
            email: input(window, cx, ""),
            responsavel: input(window, cx, ""),
            horario: input(window, cx, "Ex.: turma das 17h"),
            observacoes: textarea(window, cx, "", 3),
            turma: select(window, cx, turmas),
            plano: select(window, cx, vec![]),
            dias: select(window, cx, strs(data::DIAS)),
            pagamento: select(window, cx, strs(data::PAGAMENTOS)),
            planos: vec![],
            contrato: false,
            imagem: false,
            feedback: None,
        };
        let class_form = ClassForm {
            nome: input(window, cx, "Ex.: Ballet Adulto"),
            valor: input(window, cx, "150"),
            categoria: select(window, cx, strs(&["Infantil", "Adulto"])),
            editing: None,
        };

        let subs = vec![
            cx.subscribe_in(
                &form.turma,
                window,
                |this, _, _: &SelectEvent<Items>, window, cx| this.refresh_planos(window, cx),
            ),
            cx.subscribe_in(
                &form.plano,
                window,
                |_, _, _: &SelectEvent<Items>, _, cx| cx.notify(),
            ),
        ];

        let this = Self {
            focus_handle: cx.focus_handle(),
            finance,
            service,
            page: Page::Enrollments,
            form,
            class_form,
            msg_aula: textarea(window, cx, MSG_AULA, 2),
            msg_mensalidade: textarea(window, cx, MSG_MENSALIDADE, 2),
            _subscriptions: subs,
        };
        this.focus_handle.focus(window, cx);
        this
    }

    // ---------- estado / ações ----------

    /// Só apresenta o resultado do caso de uso; não grava nem altera o dataset.
    fn completed(
        &mut self,
        result: anyhow::Result<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Err(e) = result {
            window.push_notification(Notification::error(format!("{e:#}")), cx);
            cx.notify();
            return false;
        }
        let items = student_labels(self.service.state());
        self.finance.student.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(items), window, cx);
            s.set_selected_index(None, window, cx);
        });
        self.announce_backup(false, window, cx);
        cx.notify();
        true
    }

    fn backup_now(&mut self, announce: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.service.backup_now();
        self.announce_backup(announce, window, cx);
        cx.notify();
    }

    fn announce_backup(&self, announce: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(status) = self.service.backup_status() {
            if !status.ok {
                window.push_notification(Notification::error(status.message.clone()), cx);
            } else if announce {
                window.push_notification(Notification::success(status.message.clone()), cx);
            }
        }
    }

    fn choose_backup_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Usar esta pasta para backup".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                let result = this.service.configure_backup(Some(dir));
                if this.completed(result, window, cx) {
                    this.announce_backup(true, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn disable_backup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.service.configure_backup(None);
        self.completed(result, window, cx);
    }

    fn refresh_planos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form.planos = selected(&self.form.turma, cx)
            .and_then(|i| self.service.state().classes.get(i))
            .map(data::planos_da_turma)
            .unwrap_or_default();
        let items: Vec<SharedString> = self
            .form
            .planos
            .iter()
            .map(|p| SharedString::from(p.rotulo.clone()))
            .collect();
        self.form.plano.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(items), window, cx);
            s.set_selected_index(None, window, cx);
        });
        cx.notify();
    }

    fn refresh_turmas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names: Vec<SharedString> = self
            .service
            .state()
            .classes
            .iter()
            .map(|c| SharedString::from(c.nome().to_string()))
            .collect();
        self.form.turma.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(names), window, cx);
            s.set_selected_index(None, window, cx);
        });
        self.refresh_planos(window, cx);
    }

    fn plano_atual(&self, cx: &App) -> Option<&Plano> {
        selected(&self.form.plano, cx).and_then(|i| self.form.planos.get(i))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = &self.form;
        let turma = selected(&f.turma, cx)
            .and_then(|i| self.service.state().classes.get(i))
            .cloned();
        let plano = self.plano_atual(cx).cloned();
        let dias = selected(&f.dias, cx).map(|i| data::DIAS[i].to_string());
        let pagamento = selected(&f.pagamento, cx).map(|i| data::PAGAMENTOS[i].to_string());

        let nome = value(&f.nome, cx);
        let nascimento = value(&f.nascimento, cx);
        let whatsapp = value(&f.whatsapp, cx);
        let (Some(turma), Some(plano), Some(dias), Some(pagamento)) =
            (turma, plano, dias, pagamento)
        else {
            window.push_notification(
                Notification::warning("Selecione turma, plano, dias e forma de pagamento."),
                cx,
            );
            return;
        };

        let item = Matricula {
            id: String::new(),
            nome,
            nascimento,
            cpf: value(&f.cpf, cx),
            whatsapp,
            email: value(&f.email, cx),
            responsavel: value(&f.responsavel, cx),
            turma: turma.nome().to_string(),
            plano: plano.rotulo.clone(),
            dias,
            horario: value(&f.horario, cx),
            pagamento,
            valor: plano.valor,
            observacoes: f.observacoes.read(cx).value().trim().to_string(),
            status: String::new(),
            criado: String::new(),
            contrato: f.contrato,
            imagem: f.imagem,
        };
        let result = self.service.enroll(item);
        if !self.completed(result, window, cx) {
            return;
        }
        self.reset_form(window, cx);
        self.form.feedback = Some(
            "Solicitação registrada neste dispositivo. A secretaria deverá conferir os dados, receber a taxa e confirmar a vaga.".into(),
        );
    }

    fn reset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = &self.form;
        for i in [
            &f.nome,
            &f.nascimento,
            &f.cpf,
            &f.whatsapp,
            &f.email,
            &f.responsavel,
            &f.horario,
        ] {
            i.update(cx, |s, cx| s.set_value("", window, cx));
        }
        f.observacoes
            .update(cx, |s, cx| s.set_value("", window, cx));
        for s in [&f.turma, &f.dias, &f.pagamento] {
            s.update(cx, |s, cx| s.set_selected_index(None, window, cx));
        }
        self.form.contrato = false;
        self.form.imagem = false;
        self.form.feedback = None;
        self.refresh_planos(window, cx);
    }

    fn toggle_status(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.service.toggle_status(ix);
        self.completed(result, window, cx);
    }

    fn confirm(
        &self,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_yes: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let answer = window.prompt(
            PromptLevel::Warning,
            message,
            None,
            &["Excluir", "Cancelar"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                this.update_in(cx, |this, window, cx| on_yes(this, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn remove_entry(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm(
            "Excluir este cadastro?",
            window,
            cx,
            move |this, window, cx| {
                let result = this.service.remove_enrollment(ix);
                this.completed(result, window, cx);
            },
        );
    }

    fn save_class(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cf = &self.class_form;
        let nome = value(&cf.nome, cx);
        let valor = data::parse_money(&value(&cf.valor, cx));
        let (Some(valor), false) = (valor, nome.is_empty()) else {
            window.push_notification(Notification::warning("Informe nome e valor."), cx);
            return;
        };
        let categoria = data::CATEGORIAS[selected(&cf.categoria, cx).unwrap_or(1)].to_string();
        let turma = Turma(nome, valor, categoria);
        let result = self.service.save_class(cf.editing, turma);
        if !self.completed(result, window, cx) {
            return;
        }
        self.cancel_class_edit(window, cx);
        self.refresh_turmas(window, cx);
    }

    fn edit_class(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.service.state().classes.get(ix).cloned() else {
            return;
        };
        let cf = &mut self.class_form;
        cf.editing = Some(ix);
        cf.nome
            .update(cx, |s, cx| s.set_value(t.0.clone(), window, cx));
        cf.valor.update(cx, |s, cx| {
            s.set_value(format!("{:.2}", t.1).replace('.', ","), window, cx)
        });
        let cat = if t.is_infantil() { 0 } else { 1 };
        cf.categoria.update(cx, |s, cx| {
            s.set_selected_index(Some(IndexPath::new(cat)), window, cx)
        });
        cx.notify();
    }

    fn cancel_class_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cf = &mut self.class_form;
        cf.editing = None;
        cf.nome.update(cx, |s, cx| s.set_value("", window, cx));
        cf.valor.update(cx, |s, cx| s.set_value("", window, cx));
        cf.categoria
            .update(cx, |s, cx| s.set_selected_index(None, window, cx));
        cx.notify();
    }

    fn delete_class(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm("Excluir turma?", window, cx, move |this, window, cx| {
            let result = this.service.delete_class(ix);
            if this.completed(result, window, cx) {
                if this.class_form.editing == Some(ix) {
                    this.cancel_class_edit(window, cx);
                }
                this.refresh_turmas(window, cx);
            }
        });
    }

    fn export(
        &mut self,
        name: &'static str,
        content: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dir = dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let rx = cx.prompt_for_new_path(&dir, Some(name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = rx.await else { return };
            this.update_in(cx, |this, window, cx| {
                let msg = match this.service.export(&path, &content) {
                    Ok(()) => Notification::success(format!("Arquivo salvo em {}", path.display())),
                    Err(e) => Notification::error(format!("Falha ao salvar: {e}")),
                };
                window.push_notification(msg, cx);
            })
            .ok();
        })
        .detach();
    }

    fn import_backup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Importar backup".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                match this.service.read_backup(&path) {
                    Ok(store) => this.confirm_restore(store, window, cx),
                    Err(_) => window
                        .push_notification(Notification::error("Arquivo de backup inválido."), cx),
                }
            })
            .ok();
        })
        .detach();
    }

    fn copy(&mut self, which: &Entity<TextareaState>, window: &mut Window, cx: &mut Context<Self>) {
        let text = which.read(cx).value().to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        window.push_notification(Notification::success("Mensagem copiada."), cx);
    }

    // ---------- views ----------

    fn confirm_restore(&mut self, store: Store, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(PromptLevel::Warning,
            "Substituir todos os dados pelo backup?",
            Some("Isso substitui matrículas, turmas e cobranças. Backups antigos não contêm financeiro. Uma cópia do estado atual será preservada."),
            &["Restaurar", "Cancelar"], cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                let result = this.service.restore(store);
                if !this.completed(result, window, cx) {
                    return;
                }
                this.refresh_turmas(window, cx);
                this.cancel_class_edit(window, cx);
                window.push_notification(Notification::success("Backup restaurado."), cx);
            })
            .ok();
        })
        .detach();
    }

    fn add_charge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| -> anyhow::Result<crate::business::finance::Charge> {
            let student = selected(&self.finance.student, cx)
                .and_then(|i| self.service.state().entries.get(i))
                .ok_or_else(|| anyhow::anyhow!("Selecione a matrícula"))?;
            let due = chrono::NaiveDate::parse_from_str(&value(&self.finance.due, cx), "%d/%m/%Y")?;
            let discount = value(&self.finance.discount, cx);
            let charge = crate::business::finance::Charge {
                id: String::new(),
                enrollment_id: student.id.clone(),
                description: value(&self.finance.description, cx),
                due,
                cents: crate::business::finance::cents(&value(&self.finance.amount, cx))?,
                discount: crate::business::finance::cents(if discount.is_empty() {
                    "0"
                } else {
                    &discount
                })?,
                payment: None,
            };
            Ok(charge)
        })();
        match result {
            Ok(charge) => {
                let result = self.service.add_charge(charge);
                if self.completed(result, window, cx) {
                    for field in [
                        &self.finance.description,
                        &self.finance.amount,
                        &self.finance.discount,
                        &self.finance.due,
                    ] {
                        field.update(cx, |s, cx| s.set_value("", window, cx));
                    }
                    window.push_notification(Notification::success("Cobrança cadastrada."), cx);
                }
            }
            Err(e) => window.push_notification(
                Notification::warning(format!("Confira a cobrança: {e}")),
                cx,
            ),
        }
    }

    fn settle_charge(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| -> anyhow::Result<()> {
            let date =
                chrono::NaiveDate::parse_from_str(&value(&self.finance.paid_date, cx), "%d/%m/%Y")?;
            let method = selected(&self.finance.method, cx)
                .map(|i| data::PAGAMENTOS[i])
                .ok_or_else(|| anyhow::anyhow!("Selecione a forma de pagamento"))?;
            self.service.settle_charge(id, date, method)
        })();
        match result {
            Ok(()) => {
                self.completed(Ok(()), window, cx);
            }
            Err(e) => window.push_notification(Notification::warning(e.to_string()), cx),
        }
    }

    fn render_finance(&self, cx: &Context<Self>) -> impl IntoElement {
        use crate::business::finance::brl;
        let today = chrono::Local::now().date_naive();
        let summary = self.service.financial_summary(today);
        let rows = self.service.state().charges.iter().rev().map(|c| {
            let name = self
                .service
                .state()
                .entries
                .iter()
                .find(|e| e.id == c.enrollment_id)
                .map(|e| e.nome.as_str())
                .unwrap_or("Matrícula indisponível");
            let id = c.id.clone();
            h_flex()
                .items_start()
                .gap_3()
                .py_3()
                .border_b_1()
                .border_color(rgb(LINE))
                .child(
                    v_flex()
                        .w(px(240.))
                        .flex_shrink_0()
                        .child(name.to_owned())
                        .child(small(c.description.clone())),
                )
                .child(
                    div()
                        .w(px(100.))
                        .flex_shrink_0()
                        .child(c.due.format("%d/%m/%Y").to_string()),
                )
                .child(
                    v_flex()
                        .w(px(150.))
                        .flex_shrink_0()
                        .child(brl(c.net()))
                        .child(small(format!("Desconto: {}", brl(c.discount)))),
                )
                .child(
                    div()
                        .w(px(80.))
                        .flex_shrink_0()
                        .text_color(rgb(match c.status(today) {
                            "Paga" => OK_FG,
                            "Vencida" => 0xa34d5b,
                            _ => MUTED,
                        }))
                        .child(c.status(today)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .when_some(c.payment.as_ref(), |this, p| {
                            this.child(small(format!(
                                "{} · {}",
                                p.date.format("%d/%m/%Y"),
                                p.method
                            )))
                        })
                        .when(c.payment.is_none(), |this| {
                            this.child(
                                Button::new(SharedString::from(format!("settle-{}", c.id)))
                                    .label("Registrar pagamento")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.settle_charge(&id, window, cx)
                                    })),
                            )
                        }),
                )
        });
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_3()
                    .flex_wrap()
                    .child(metric(brl(summary.paid), "Recebido"))
                    .child(metric(brl(summary.pending), "A vencer"))
                    .child(metric(brl(summary.overdue), "Vencido")),
            )
            .child(
                panel()
                    .child(h3("Nova cobrança / mensalidade"))
                    .child(field(
                        "Matrícula",
                        Select::new(&self.finance.student).placeholder("Selecione"),
                    ))
                    .child(field(
                        "Descrição / competência",
                        Input::new(&self.finance.description),
                    ))
                    .child(
                        grid()
                            .child(field(
                                "Vencimento (dd/mm/aaaa)",
                                Input::new(&self.finance.due),
                            ))
                            .child(field("Valor (R$)", Input::new(&self.finance.amount)))
                            .child(field("Desconto (R$)", Input::new(&self.finance.discount))),
                    )
                    .child(
                        h_flex().mt_3().child(
                            Button::new("add-charge")
                                .primary()
                                .label("Cadastrar cobrança")
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.add_charge(window, cx)),
                                ),
                        ),
                    ),
            )
            .child(
                panel()
                    .child(h3("Dados para baixa manual"))
                    .child(muted(
                        "Preencha a data e a forma abaixo, depois clique na cobrança que foi paga.",
                    ))
                    .child(
                        grid()
                            .child(field(
                                "Data do pagamento (dd/mm/aaaa)",
                                Input::new(&self.finance.paid_date),
                            ))
                            .child(field(
                                "Forma recebida",
                                Select::new(&self.finance.method).placeholder("Selecione"),
                            )),
                    ),
            )
            .child(
                panel()
                    .child(h3("Cobranças"))
                    .child(muted(
                        "Baixa manual integral. Nenhuma cobrança é enviada ao banco.",
                    ))
                    .child(
                        div().id("charges-table").overflow_x_scroll().child(
                            v_flex()
                                .min_w(px(900.))
                                .child(
                                    h_flex()
                                        .gap_3()
                                        .py_2()
                                        .border_b_1()
                                        .border_color(rgb(LINE))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(div().w(px(240.)).child("Aluna / competência"))
                                        .child(div().w(px(100.)).child("Vencimento"))
                                        .child(div().w(px(150.)).child("Valor líquido"))
                                        .child(div().w(px(80.)).child("Situação"))
                                        .child(div().flex_1().child("Pagamento")),
                                )
                                .children(rows),
                        ),
                    )
                    .when(self.service.state().charges.is_empty(), |this| {
                        this.child(div().py_4().child(muted("Nenhuma cobrança cadastrada.")))
                    }),
            )
    }

    fn render_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let f = &self.form;
        let valor = self
            .plano_atual(cx)
            .map(|p| {
                format!(
                    "{} / {}",
                    money(p.valor),
                    if p.particular { "aula" } else { "mês" }
                )
            })
            .unwrap_or_default();
        let plano_placeholder = if f.planos.is_empty() {
            "Selecione a modalidade primeiro"
        } else {
            "Selecione"
        };

        panel()
            .child(h3("Dados da matrícula"))
            .child(muted("Campos com * são obrigatórios. O cadastro será salvo neste computador."))
            .child(grid()
                .child(field("Nome completo *", Input::new(&f.nome)))
                .child(field("Data de nascimento *", Input::new(&f.nascimento)))
                .child(field("CPF", Input::new(&f.cpf)))
                .child(field("WhatsApp *", Input::new(&f.whatsapp)))
                .child(field("E-mail", Input::new(&f.email)))
                .child(field("Responsável (se menor)", Input::new(&f.responsavel))))
            .child(field("Modalidade / turma *", Select::new(&f.turma).placeholder("Selecione")))
            .child(grid()
                .child(field("Plano / frequência *", Select::new(&f.plano).placeholder(plano_placeholder)))
                .child(field("Dia(s) escolhido(s) *", Select::new(&f.dias).placeholder("Selecione")))
                .child(field("Horário / observação", Input::new(&f.horario)))
                .child(field("Forma de pagamento *", Select::new(&f.pagamento).placeholder("Selecione"))))
            .child(grid()
                .child(field("Valor mensal / aula", readonly(valor)))
                .child(field("Taxa de matrícula", readonly(money(data::TAXA_MATRICULA))))
                .child(field("Aula experimental", readonly(money(data::AULA_EXPERIMENTAL))))
                .child(field("Vencimento mensal", readonly("Todo dia 10".into()))))
            .child(field("Informações importantes / necessidades", Textarea::new(&f.observacoes)))
            .child(v_flex().gap_2().my_3()
                .child(Checkbox::new("contrato")
                    .label("Declaro que li e aceito as regras e o contrato da Maison Lumière. *")
                    .checked(f.contrato)
                    .on_click(cx.listener(|this, v: &bool, _, cx| { this.form.contrato = *v; cx.notify() })))
                .child(Checkbox::new("imagem")
                    .label("Autorizo o uso de imagem (opcional).")
                    .checked(f.imagem)
                    .on_click(cx.listener(|this, v: &bool, _, cx| { this.form.imagem = *v; cx.notify() }))))
            .child(note(format!(
                "A vaga só será confirmada após o pagamento da taxa de matrícula de {} e o aceite do contrato. \
                 A mensalidade vence todo dia 10. Aula experimental: {}, com crédito integral na primeira \
                 mensalidade se a matrícula for efetivada em até 5 dias corridos. Aula particular: {} por 1 hora.",
                money(data::TAXA_MATRICULA), money(data::AULA_EXPERIMENTAL), money(data::AULA_PARTICULAR)
            )))
            .child(h_flex().gap_2().mt_4()
                .child(Button::new("enviar").primary().label("Salvar matrícula")
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))))
                .child(Button::new("limpar").label("Limpar formulário")
                    .on_click(cx.listener(|this, _, window, cx| this.reset_form(window, cx)))))
            .when_some(f.feedback.clone(), |this, msg| {
                this.child(div().mt_3().p_3().rounded_lg().bg(rgb(OK_BG)).text_color(rgb(OK_FG)).child(msg))
            })
    }

    fn render_backup_panel(&self, cx: &Context<Self>) -> impl IntoElement {
        let dir = self
            .service
            .config()
            .backup_dir
            .as_ref()
            .map(|d| d.display().to_string());
        let ativo = dir.is_some();
        panel()
            .child(h3("Backup automático"))
            .child(muted(
                "A cada alteração (e ao abrir o app) uma cópia é gravada na pasta escolhida, mantendo as últimas \
                 30 cópias diárias. Escolha uma pasta sincronizada pelo Google Drive para desktop. \
                 O app confirma a gravação local; confira o envio à nuvem no Google Drive.",
            ))
            .child(div().mt_2().child(match &dir {
                Some(d) => format!("Pasta: {d}"),
                None => "Backup automático desativado.".into(),
            }))
            .when_some(self.service.backup_status(), |this, status| {
                this.child(div().text_sm().text_color(rgb(if status.ok { OK_FG } else { 0xa34d5b })).child(status.message.clone()))
            })
            .child(h_flex().gap_2().flex_wrap().mt_3()
                .child(Button::new("backup-dir").primary()
                    .label(if ativo { "Trocar pasta" } else { "Escolher pasta de backup" })
                    .on_click(cx.listener(|this, _, window, cx| this.choose_backup_dir(window, cx))))
                .when(ativo, |this| this
                    .child(Button::new("backup-now").label("Fazer backup agora")
                        .on_click(cx.listener(|this, _, window, cx| this.backup_now(true, window, cx))))
                    .child(Button::new("backup-off").label("Desativar")
                        .on_click(cx.listener(|this, _, window, cx| this.disable_backup(window, cx))))))
    }

    fn render_admin(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = &self.service.state().entries;
        let confirmadas = entries.iter().filter(|m| m.confirmada()).count();

        let header = table_row(true).children(
            [
                "Aluna",
                "Turma / dias",
                "Contato",
                "Valor",
                "Pagamento",
                "Status",
                "Ações",
            ]
            .iter()
            .enumerate()
            .map(|(i, h)| {
                cell(i)
                    .text_color(rgb(PLUM_DARK))
                    .font_weight(FontWeight::BOLD)
                    .child(*h)
            }),
        );
        let rows = entries.iter().enumerate().map(|(ix, m)| {
            table_row(false)
                .child(cell(0).child(m.nome.clone()).child(small(m.criado.clone())))
                .child(
                    cell(1)
                        .child(m.turma.clone())
                        .child(small(format!("{} · {} {}", m.plano, m.dias, m.horario))),
                )
                .child(cell(2).child(m.whatsapp.clone()))
                .child(cell(3).child(money(m.valor)))
                .child(cell(4).child(m.pagamento.clone()))
                .child(cell(5).child(m.status.clone()))
                .child(
                    cell(6).child(
                        h_flex()
                            .gap_1()
                            .flex_wrap()
                            .child(
                                Button::new(("status", ix))
                                    .label("Alterar status")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.toggle_status(ix, window, cx)
                                    })),
                            )
                            .child(
                                Button::new(("excluir", ix))
                                    .danger()
                                    .label("Excluir")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.remove_entry(ix, window, cx)
                                    })),
                            ),
                    ),
                )
        });

        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_3()
                    .flex_wrap()
                    .child(stat(entries.len(), "Solicitações"))
                    .child(stat(confirmadas, "Confirmadas"))
                    .child(stat(entries.len() - confirmadas, "Aguardando")),
            )
            .child(
                panel()
                    .child(h3("Matrículas recebidas"))
                    .child(
                        div()
                            .id("enrollments-table")
                            .overflow_x_scroll()
                            .child(v_flex().min_w(px(1120.)).child(header).children(rows)),
                    )
                    .when(entries.is_empty(), |this| {
                        this.child(
                            v_flex()
                                .items_center()
                                .py_6()
                                .gap_3()
                                .child(muted("Nenhuma matrícula cadastrada."))
                                .child(
                                    Button::new("first-enrollment")
                                        .primary()
                                        .label("Cadastrar primeira matrícula")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.page = Page::NewEnrollment;
                                            cx.notify();
                                        })),
                                ),
                        )
                    }),
            )
    }

    fn render_messages(&self, cx: &Context<Self>) -> impl IntoElement {
        panel()
            .child(h3("Lembretes para WhatsApp"))
            .child(muted(
                "Copie e envie manualmente. O sistema não dispara mensagens sozinho.",
            ))
            .child(field(
                "Mensagem de lembrete de aula",
                Textarea::new(&self.msg_aula),
            ))
            .child(
                div()
                    .mt_2()
                    .child(Button::new("copy-aula").label("Copiar mensagem").on_click(
                        cx.listener(|this, _, window, cx| {
                            let e = this.msg_aula.clone();
                            this.copy(&e, window, cx)
                        }),
                    )),
            )
            .child(field(
                "Mensagem de mensalidade",
                Textarea::new(&self.msg_mensalidade),
            ))
            .child(
                div()
                    .mt_2()
                    .child(Button::new("copy-mens").label("Copiar mensagem").on_click(
                        cx.listener(|this, _, window, cx| {
                            let e = this.msg_mensalidade.clone();
                            this.copy(&e, window, cx)
                        }),
                    )),
            )
    }

    fn render_backups(&self, cx: &Context<Self>) -> impl IntoElement {
        v_flex().gap_3()
            .child(self.render_backup_panel(cx))
            .child(panel().child(h3("Exportar e restaurar"))
                .child(muted("O backup JSON inclui matrículas, turmas e financeiro. Restaurar substitui os dados atuais."))
                .child(h_flex().gap_2().mt_3().flex_wrap()
                    .child(Button::new("backup").label("Exportar backup JSON")
                        .on_click(cx.listener(|this, _, window, cx| match this.service.state().to_backup() {
                            Ok(json) => this.export("backup-maison.json", json, window, cx),
                            Err(e) => window.push_notification(Notification::error(e.to_string()), cx),
                        })))
                    .child(Button::new("restore").label("Restaurar backup…")
                        .on_click(cx.listener(|this, _, window, cx| this.import_backup(window, cx))))))
    }

    fn render_classes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cf = &self.class_form;
        let editing = cf.editing.is_some();
        let rows = self
            .service
            .state()
            .classes
            .iter()
            .enumerate()
            .map(|(ix, t)| {
                let cat = if t.is_infantil() {
                    "Infantil"
                } else {
                    "Adulto"
                };
                h_flex()
                    .py_2()
                    .gap_2()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(div().flex_1().child(t.nome().to_string()))
                    .child(
                        div()
                            .w(px(260.))
                            .child(format!("{cat} · referência {}", money(t.1))),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .w(px(180.))
                            .child(
                                Button::new(("edit", ix))
                                    .label("Editar")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.edit_class(ix, window, cx)
                                    })),
                            )
                            .child(Button::new(("del", ix)).danger().label("Excluir").on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.delete_class(ix, window, cx)
                                }),
                            )),
                    )
            });

        panel()
            .child(h2("Turmas e valores"))
            .child(muted("Edite os valores e nomes abaixo. Eles alimentam o formulário de matrícula."))
            .child(grid()
                .child(field("Nome da turma/modalidade", Input::new(&cf.nome)))
                .child(field("Mensalidade (R$)", Input::new(&cf.valor)))
                .child(field("Categoria", Select::new(&cf.categoria).placeholder("Adulto"))))
            .child(h_flex().gap_2().mt_3()
                .child(Button::new("addclass").primary()
                    .label(if editing { "Salvar alterações" } else { "Adicionar turma" })
                    .on_click(cx.listener(|this, _, window, cx| this.save_class(window, cx))))
                .when(editing, |this| this.child(Button::new("cancel-edit").label("Cancelar edição")
                    .on_click(cx.listener(|this, _, window, cx| this.cancel_class_edit(window, cx))))))
            .child(v_flex().mt_4()
                .child(h_flex().py_2().gap_2().border_b_1().border_color(rgb(LINE)).text_color(rgb(PLUM_DARK)).font_weight(FontWeight::BOLD)
                    .child(div().flex_1().child("Turma"))
                    .child(div().w(px(260.)).child("Mensalidade"))
                    .child(div().w(px(180.)).child("Ação")))
                .children(rows))
            .child(div().mt_4().child(note(
                "Valores iniciais são referências editáveis, não uma tabela definitiva. Confirme os preços e horários oficiais antes de divulgar.".into(),
            )))
    }
}

impl Render for MaisonApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.page {
            Page::NewEnrollment => self.render_form(cx).into_any_element(),
            Page::Enrollments => self.render_admin(cx).into_any_element(),
            Page::Classes => self.render_classes(cx).into_any_element(),
            Page::Finance => self.render_finance(cx).into_any_element(),
            Page::Messages => self.render_messages(cx).into_any_element(),
            Page::Backups => self.render_backups(cx).into_any_element(),
        };
        let sidebar = v_flex()
            .w(px(216.))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(0xffffff))
            .border_r_1()
            .border_color(rgb(LINE))
            .child(
                v_flex()
                    .p_4()
                    .gap_1()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(PLUM_DARK))
                            .child("Maison Lumière"),
                    )
                    .child(small("ADMINISTRAÇÃO".into())),
            )
            .child(
                v_flex()
                    .p_3()
                    .gap_2()
                    .flex_1()
                    .child(sidebar_label("SECRETARIA"))
                    .children(
                        [
                            Page::Enrollments,
                            Page::Finance,
                            Page::Classes,
                            Page::Messages,
                        ]
                        .into_iter()
                        .map(|page| self.nav_button(page, cx)),
                    )
                    .child(div().mt_5().child(sidebar_label("SISTEMA")))
                    .child(self.nav_button(Page::Backups, cx)),
            )
            .child(
                v_flex()
                    .p_4()
                    .gap_1()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .child(small("Dados neste computador".into()))
                    .child(small(format!("Versão {}", env!("CARGO_PKG_VERSION")))),
            );
        let toolbar = h_flex()
            .justify_between()
            .gap_3()
            .px_5()
            .py_4()
            .bg(rgb(0xffffff))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.page.title()),
                    )
                    .child(small(self.page.description().into())),
            )
            .child(
                h_flex()
                    .gap_2()
                    .when(self.page == Page::Enrollments, |this| {
                        this.child(Button::new("export-csv").label("Exportar CSV").on_click(
                            cx.listener(|this, _, window, cx| {
                                this.export(
                                    "matriculas-maison.csv",
                                    this.service.state().to_csv(),
                                    window,
                                    cx,
                                )
                            }),
                        ))
                    })
                    .when(self.page != Page::NewEnrollment, |this| {
                        this.child(
                            Button::new("new-enrollment")
                                .primary()
                                .label("+ Nova matrícula")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.page = Page::NewEnrollment;
                                    cx.notify();
                                })),
                        )
                    }),
            );
        let (status_ok, status) = match self.service.backup_status() {
            Some(status) => (status.ok, status.message.clone()),
            None => (false, "Backup automático não configurado".into()),
        };

        v_flex()
            .track_focus(&self.focus_handle)
            .key_context("Maison")
            .on_action(cx.listener(|this, _: &NewEnrollment, _, cx| {
                this.page = Page::NewEnrollment;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenEnrollments, _, cx| {
                this.page = Page::Enrollments;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenFinance, _, cx| {
                this.page = Page::Finance;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenBackups, _, cx| {
                this.page = Page::Backups;
                cx.notify();
            }))
            .size_full()
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .font_family("Segoe UI")
            .text_size(px(13.))
            .child(
                h_flex()
                    .items_start()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(sidebar)
                    .child(
                        v_flex().flex_1().min_w_0().h_full().child(toolbar).child(
                            div()
                                .id(("workspace", self.page as usize))
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .child(v_flex().w_full().p_5().child(content)),
                        ),
                    ),
            )
            .child(
                h_flex()
                    .justify_between()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .bg(rgb(0xffffff))
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .text_xs()
                    .child(div().child(format!(
                        "{} matrículas · {} turmas · Ctrl+N: nova matrícula",
                        self.service.state().entries.len(),
                        self.service.state().classes.len()
                    )))
                    .child(
                        div()
                            .text_color(rgb(if status_ok { OK_FG } else { MUTED }))
                            .child(status),
                    ),
            )
    }
}

impl MaisonApp {
    fn nav_button(&self, page: Page, cx: &Context<Self>) -> impl IntoElement {
        Button::new(SharedString::from(format!("nav-{}", page as usize)))
            .ghost()
            .w_full()
            .justify_start()
            .label(page.title())
            .when(self.page == page, |this| {
                this.bg(rgb(0xeee9f3)).text_color(rgb(PLUM_DARK))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.page = page;
                cx.notify();
            }))
    }
}

// ---------- blocos visuais ----------

fn sidebar_label(text: &str) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(MUTED))
        .mb_2()
        .child(text.to_owned())
}

fn student_labels(store: &Store) -> Vec<SharedString> {
    store
        .entries
        .iter()
        .map(|e| {
            SharedString::from(format!(
                "{} · {} · {}",
                e.nome,
                e.turma,
                e.id.chars().take(8).collect::<String>()
            ))
        })
        .collect()
}

fn panel() -> Div {
    v_flex()
        .bg(rgb(0xffffff))
        .border_1()
        .border_color(rgb(LINE))
        .rounded_md()
        .p_4()
        .gap_1()
}

fn h2(text: &str) -> Div {
    div()
        .text_size(px(17.))
        .font_weight(FontWeight::SEMIBOLD)
        .mb_2()
        .child(text.to_string())
}

fn h3(text: &str) -> Div {
    div()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .mb_2()
        .child(text.to_string())
}

fn muted(text: &str) -> Div {
    div().text_color(rgb(MUTED)).child(text.to_string())
}

fn small(text: String) -> Div {
    div().text_xs().text_color(rgb(MUTED)).child(text)
}

fn grid() -> Div {
    h_flex().flex_wrap().gap_3().items_start()
}

fn field(label: &str, el: impl IntoElement) -> Div {
    v_flex()
        .flex_1()
        .min_w(px(210.))
        .gap_1()
        .mt_3()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .child(label.to_string()),
        )
        .child(el)
}

fn readonly(text: String) -> Div {
    div()
        .px_3()
        .py_2()
        .min_h(px(36.))
        .rounded_md()
        .border_1()
        .border_color(rgb(0xdcd3df))
        .bg(rgb(STAT_BG))
        .child(text)
}

fn note(text: String) -> Div {
    div()
        .p_3()
        .rounded_lg()
        .bg(rgb(NOTE_BG))
        .text_color(rgb(NOTE_FG))
        .text_sm()
        .child(text)
}

fn stat(n: usize, label: &str) -> Div {
    metric(n.to_string(), label)
}

fn metric(value: String, label: &str) -> Div {
    v_flex()
        .flex_1()
        .min_w(px(140.))
        .p_3()
        .rounded_md()
        .bg(rgb(0xffffff))
        .border_1()
        .border_color(rgb(LINE))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(22.))
                .text_color(rgb(PLUM_DARK))
                .child(value),
        )
        .child(label.to_string())
}

const COL_W: [f32; 7] = [170., 190., 130., 90., 110., 130., 0.];

fn table_row(header: bool) -> Div {
    h_flex()
        .items_start()
        .gap_2()
        .py_2()
        .border_b_1()
        .border_color(rgb(LINE))
        .text_sm()
        .when(header, |d| d.mt_1())
}

fn cell(col: usize) -> Div {
    let d = v_flex();
    if COL_W[col] > 0. {
        d.w(px(COL_W[col])).flex_shrink_0()
    } else {
        d.flex_1().min_w(px(150.))
    }
}

/// Aplica o roxo da marca aos componentes (botões primários, foco, seleção).
pub fn apply_brand_theme(cx: &mut App) {
    use gpui_kit::component::Theme;
    Theme::update(cx, |t| {
        let plum: Hsla = rgb(0x806b98).into();
        let plum_dark: Hsla = rgb(0x69547e).into();
        let white: Hsla = rgb(0xffffff).into();
        t.primary = plum;
        t.primary_hover = plum_dark;
        t.primary_active = plum_dark;
        t.primary_foreground = white;
        t.button_primary = plum;
        t.button_primary_hover = plum_dark;
        t.button_primary_active = plum_dark;
        t.button_primary_foreground = white;
        t.ring = plum;
    });
}
