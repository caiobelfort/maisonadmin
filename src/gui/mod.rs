//! Backoffice desktop: navegação persistente e áreas de trabalho independentes.

pub mod setup;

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
    models::{self as data, Class, EnrollmentForm, Plan, Store, money},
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

const CLASS_REMINDER: &str =
    "Olá! Passando para lembrar da sua aula na Maison Lumière. Esperamos você!";
const TUITION_REMINDER: &str =
    "Olá! Lembramos que a mensalidade da Maison Lumière vence todo dia 10. Obrigada!";

struct Form {
    person: Sel,
    name: Entity<InputState>,
    birth_date: Entity<InputState>,
    cpf: Entity<InputState>,
    whatsapp: Entity<InputState>,
    email: Entity<InputState>,
    guardian: Entity<InputState>,
    schedule: Entity<InputState>,
    notes: Entity<TextareaState>,
    class: Sel,
    plan: Sel,
    days: Sel,
    payment_method: Sel,
    plans: Vec<Plan>,
    accepted_terms: bool,
    image_consent: bool,
    feedback: Option<SharedString>,
}

struct ClassForm {
    name: Entity<InputState>,
    amount: Entity<InputState>,
    category: Sel,
    editing: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Enrollments,
    NewEnrollment,
    Finance,
    Classes,
    Messages,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Enrollments => "Matrículas",
            Self::NewEnrollment => "Nova matrícula",
            Self::Finance => "Financeiro",
            Self::Classes => "Turmas e planos",
            Self::Messages => "Mensagens",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Enrollments => "Consulte os cadastros e acompanhe a confirmação das vagas.",
            Self::NewEnrollment => "Cadastre os dados da aluna e as condições da matrícula.",
            Self::Finance => "Gerencie contas de cobrança, mensalidades e pagamentos.",
            Self::Classes => "Organize as modalidades disponíveis para matrícula.",
            Self::Messages => "Prepare os lembretes enviados pela secretaria.",
        }
    }
}

gpui_kit::actions!(maison, [NewEnrollment, OpenEnrollments, OpenFinance]);

pub fn bind_shortcuts(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewEnrollment, Some("Maison")),
        KeyBinding::new("ctrl-1", OpenEnrollments, Some("Maison")),
        KeyBinding::new("ctrl-2", OpenFinance, Some("Maison")),
    ]);
}

pub struct MaisonApp {
    focus_handle: FocusHandle,
    service: Service,
    finance: FinanceForm,
    page: Page,
    form: Form,
    class_form: ClassForm,
    class_reminder: Entity<TextareaState>,
    tuition_reminder: Entity<TextareaState>,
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
    contact_person: Sel,
    contact_name: Entity<InputState>,
    contact_email: Entity<InputState>,
    contact_phone: Entity<InputState>,
    account: Sel,
    account_name: Entity<InputState>,
    account_owner: Sel,
    account_person: Sel,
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
        let people: Vec<_> = store.people.iter().map(person_label).collect();
        let finance = FinanceForm {
            student: select(window, cx, student_labels(store)),
            contact_person: select(window, cx, person_labels(store)),
            contact_name: input(window, cx, ""),
            contact_email: input(window, cx, ""),
            contact_phone: input(window, cx, ""),
            account: select(window, cx, account_labels(store)),
            account_name: input(window, cx, "Ex.: Família Silva"),
            account_owner: select(window, cx, people.clone()),
            account_person: select(window, cx, people),
            description: input(window, cx, "Mensalidade — 01/2026"),
            due: masked(window, cx, "99/99/9999"),
            amount: input(window, cx, "200,00"),
            discount: input(window, cx, "0,00"),
            paid_date: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(chrono::Local::now().format("%d/%m/%Y").to_string())
            }),
            method: select(window, cx, strs(data::PAYMENT_METHODS)),
        };
        let classes: Vec<SharedString> = store
            .classes
            .iter()
            .map(|c| c.name().to_string().into())
            .collect();

        let form = Form {
            person: select(window, cx, person_labels(store)),
            name: input(window, cx, ""),
            birth_date: masked(window, cx, "99/99/9999"),
            cpf: masked(window, cx, "999.999.999-99"),
            whatsapp: input(window, cx, "(99) 99999-9999"),
            email: input(window, cx, ""),
            guardian: input(window, cx, ""),
            schedule: input(window, cx, "Ex.: turma das 17h"),
            notes: textarea(window, cx, "", 3),
            class: select(window, cx, classes),
            plan: select(window, cx, vec![]),
            days: select(window, cx, strs(data::DAYS)),
            payment_method: select(window, cx, strs(data::PAYMENT_METHODS)),
            plans: vec![],
            accepted_terms: false,
            image_consent: false,
            feedback: None,
        };
        let class_form = ClassForm {
            name: input(window, cx, "Ex.: Ballet Adulto"),
            amount: input(window, cx, "150"),
            category: select(window, cx, strs(&["Infantil", "Adulto"])),
            editing: None,
        };

        let subs = vec![
            cx.subscribe_in(
                &form.person,
                window,
                |_, _, _: &SelectEvent<Items>, _, cx| cx.notify(),
            ),
            cx.subscribe_in(
                &form.class,
                window,
                |this, _, _: &SelectEvent<Items>, window, cx| this.refresh_plans(window, cx),
            ),
            cx.subscribe_in(&form.plan, window, |_, _, _: &SelectEvent<Items>, _, cx| {
                cx.notify()
            }),
            cx.subscribe_in(
                &finance.contact_person,
                window,
                |this, _, _: &SelectEvent<Items>, window, cx| this.load_contact_fields(window, cx),
            ),
        ]
        .into_iter()
        .chain(
            [&finance.account, &finance.account_person, &finance.student].map(|picker| {
                cx.subscribe_in(picker, window, |_, _, _: &SelectEvent<Items>, _, cx| {
                    cx.notify()
                })
            }),
        )
        .collect();

        let this = Self {
            focus_handle: cx.focus_handle(),
            finance,
            service,
            page: Page::Enrollments,
            form,
            class_form,
            class_reminder: textarea(window, cx, CLASS_REMINDER, 2),
            tuition_reminder: textarea(window, cx, TUITION_REMINDER, 2),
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
        let items = person_labels(self.service.state());
        self.form.person.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(items), window, cx);
            s.set_selected_index(None, window, cx);
        });
        let people: Vec<_> = self
            .service
            .state()
            .people
            .iter()
            .map(person_label)
            .collect();
        for (picker, items) in [
            (
                &self.finance.contact_person,
                person_labels(self.service.state()),
            ),
            (&self.finance.account, account_labels(self.service.state())),
            (&self.finance.account_owner, people.clone()),
            (&self.finance.account_person, people),
        ] {
            let selection = selected(picker, cx).map(IndexPath::new);
            picker.update(cx, |s, cx| {
                s.set_items(SearchableVec::new(items), window, cx);
                s.set_selected_index(selection, window, cx);
            });
        }
        cx.notify();
        true
    }

    fn refresh_plans(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form.plans = selected(&self.form.class, cx)
            .and_then(|i| self.service.state().classes.get(i))
            .map(data::class_plans)
            .unwrap_or_default();
        let items: Vec<SharedString> = self
            .form
            .plans
            .iter()
            .map(|p| SharedString::from(p.label.clone()))
            .collect();
        self.form.plan.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(items), window, cx);
            s.set_selected_index(None, window, cx);
        });
        cx.notify();
    }

    fn refresh_classes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names: Vec<SharedString> = self
            .service
            .state()
            .classes
            .iter()
            .map(|c| SharedString::from(c.name().to_string()))
            .collect();
        self.form.class.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(names), window, cx);
            s.set_selected_index(None, window, cx);
        });
        self.refresh_plans(window, cx);
    }

    fn current_plan(&self, cx: &App) -> Option<&Plan> {
        selected(&self.form.plan, cx).and_then(|i| self.form.plans.get(i))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = &self.form;
        let person = selected(&f.person, cx)
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| self.service.state().people.get(i))
            .map(|p| p.id.clone());
        let class = selected(&f.class, cx)
            .and_then(|i| self.service.state().classes.get(i))
            .cloned();
        let plan = self.current_plan(cx).cloned();
        let days = selected(&f.days, cx).map(|i| data::DAYS[i].to_string());
        let payment_method =
            selected(&f.payment_method, cx).map(|i| data::PAYMENT_METHODS[i].to_string());

        let name = value(&f.name, cx);
        let birth_date = value(&f.birth_date, cx);
        let whatsapp = value(&f.whatsapp, cx);
        let (Some(class), Some(plan), Some(days), Some(payment_method)) =
            (class, plan, days, payment_method)
        else {
            window.push_notification(
                Notification::warning("Selecione turma, plano, dias e forma de pagamento."),
                cx,
            );
            return;
        };

        let mut item = EnrollmentForm {
            id: String::new(),
            name,
            birth_date,
            cpf: value(&f.cpf, cx),
            whatsapp,
            email: value(&f.email, cx),
            guardian: value(&f.guardian, cx),
            class: class.name().to_string(),
            plan: plan.label.clone(),
            days,
            schedule: value(&f.schedule, cx),
            payment_method,
            amount: plan.amount,
            notes: f.notes.read(cx).value().trim().to_string(),
            status: String::new(),
            created_at: String::new(),
            accepted_terms: f.accepted_terms,
            image_consent: f.image_consent,
        };
        if person.is_some() {
            item.whatsapp.clear();
            item.email.clear();
            item.guardian.clear();
        }
        let result = self.service.enroll(item, &class.id, person.as_deref());
        if !self.completed(result, window, cx) {
            return;
        }
        self.reset_form(window, cx);
        self.form.feedback = Some(
            "Inscrição registrada. A taxa de matrícula se aplica somente a quem se tornou aluno pela primeira vez.".into(),
        );
    }

    fn reset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = &self.form;
        for i in [
            &f.name,
            &f.birth_date,
            &f.cpf,
            &f.whatsapp,
            &f.email,
            &f.guardian,
            &f.schedule,
        ] {
            i.update(cx, |s, cx| s.set_value("", window, cx));
        }
        f.notes.update(cx, |s, cx| s.set_value("", window, cx));
        for s in [&f.person, &f.class, &f.days, &f.payment_method] {
            s.update(cx, |s, cx| s.set_selected_index(None, window, cx));
        }
        self.form.accepted_terms = false;
        self.form.image_consent = false;
        self.form.feedback = None;
        self.refresh_plans(window, cx);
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
            "Excluir esta inscrição? A matrícula e as cobranças serão mantidas.",
            window,
            cx,
            move |this, window, cx| {
                let result = this.service.remove_inscription(ix);
                this.completed(result, window, cx);
            },
        );
    }

    fn save_class(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cf = &self.class_form;
        let name = value(&cf.name, cx);
        let amount = data::parse_money(&value(&cf.amount, cx));
        let (Some(amount), false) = (amount, name.is_empty()) else {
            window.push_notification(Notification::warning("Informe nome e valor."), cx);
            return;
        };
        let category = data::CATEGORIES[selected(&cf.category, cx).unwrap_or(1)].to_string();
        let class = Class::new(name, amount, category);
        let result = self.service.save_class(cf.editing, class);
        if !self.completed(result, window, cx) {
            return;
        }
        self.cancel_class_edit(window, cx);
        self.refresh_classes(window, cx);
    }

    fn edit_class(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.service.state().classes.get(ix).cloned() else {
            return;
        };
        let cf = &mut self.class_form;
        cf.editing = Some(ix);
        cf.name
            .update(cx, |s, cx| s.set_value(t.name.clone(), window, cx));
        cf.amount.update(cx, |s, cx| {
            s.set_value(format!("{:.2}", t.amount).replace('.', ","), window, cx)
        });
        let cat = if t.is_for_children() { 0 } else { 1 };
        cf.category.update(cx, |s, cx| {
            s.set_selected_index(Some(IndexPath::new(cat)), window, cx)
        });
        cx.notify();
    }

    fn cancel_class_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cf = &mut self.class_form;
        cf.editing = None;
        cf.name.update(cx, |s, cx| s.set_value("", window, cx));
        cf.amount.update(cx, |s, cx| s.set_value("", window, cx));
        cf.category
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
                this.refresh_classes(window, cx);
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
            this.update_in(cx, |_, window, cx| {
                let msg = match std::fs::write(&path, content) {
                    Ok(()) => Notification::success(format!("Arquivo salvo em {}", path.display())),
                    Err(e) => Notification::error(format!("Falha ao salvar: {e}")),
                };
                window.push_notification(msg, cx);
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

    fn contact_person(&self, cx: &App) -> Option<&data::Person> {
        let label = self.finance.contact_person.read(cx).selected_value()?;
        self.service
            .state()
            .people
            .iter()
            .find(|p| person_label(p) == *label)
    }

    fn load_contact_fields(&self, window: &mut Window, cx: &mut Context<Self>) {
        let person = self.contact_person(cx);
        for (field, value) in [
            (&self.finance.contact_name, person.map(|p| p.name.as_str())),
            (
                &self.finance.contact_email,
                person.and_then(|p| p.email.as_deref()),
            ),
            (
                &self.finance.contact_phone,
                person.and_then(|p| p.phone.as_deref()),
            ),
        ] {
            field.update(cx, |s, cx| {
                s.set_value(value.unwrap_or_default(), window, cx)
            });
        }
    }

    fn save_billing_contact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut person = self.contact_person(cx).cloned().unwrap_or_default();
        person.name = value(&self.finance.contact_name, cx);
        person.email = Some(value(&self.finance.contact_email, cx));
        person.phone = Some(value(&self.finance.contact_phone, cx));
        match self.service.save_person(person) {
            Ok(id) => {
                self.completed(Ok(()), window, cx);
                let index = self.service.state().people.iter().position(|p| p.id == id);
                self.finance.contact_person.update(cx, |s, cx| {
                    s.set_selected_index(index.map(|i| IndexPath::new(i + 1)), window, cx)
                });
                self.load_contact_fields(window, cx);
                window.push_notification(Notification::success("Pessoa salva."), cx);
            }
            Err(error) => {
                self.completed(Err(error), window, cx);
            }
        }
    }

    fn render_billing_contacts(&self, cx: &Context<Self>) -> impl IntoElement {
        panel()
            .child(h3("Cadastro e contatos"))
            .child(muted(
                "O responsável por uma conta de cobrança precisa ter e-mail e telefone.",
            ))
            .child(field(
                "Pessoa",
                Select::new(&self.finance.contact_person).placeholder("Novo cadastro"),
            ))
            .child(
                grid()
                    .child(field("Nome", Input::new(&self.finance.contact_name)))
                    .child(field("E-mail", Input::new(&self.finance.contact_email)))
                    .child(field("Telefone", Input::new(&self.finance.contact_phone))),
            )
            .child(
                h_flex().child(
                    Button::new("save-billing-contact")
                        .label("Salvar pessoa")
                        .on_click(
                            cx.listener(|this, _, window, cx| {
                                this.save_billing_contact(window, cx)
                            }),
                        ),
                ),
            )
    }

    fn create_billing_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| {
            let owner = selected(&self.finance.account_owner, cx)
                .and_then(|i| self.service.state().people.get(i))
                .ok_or_else(|| anyhow::anyhow!("Selecione o responsável pela nova conta"))?
                .id
                .clone();
            self.service
                .create_billing_account(&value(&self.finance.account_name, cx), &owner)
        })();
        match result {
            Ok(id) => {
                self.completed(Ok(()), window, cx);
                let index = self
                    .service
                    .state()
                    .billing_accounts
                    .iter()
                    .position(|a| a.id == id);
                self.finance.account.update(cx, |s, cx| {
                    s.set_selected_index(index.map(IndexPath::new), window, cx)
                });
                self.finance
                    .account_name
                    .update(cx, |s, cx| s.set_value("", window, cx));
                self.finance
                    .account_owner
                    .update(cx, |s, cx| s.set_selected_index(None, window, cx));
                window.push_notification(Notification::success("Conta de cobrança criada."), cx);
            }
            Err(error) => {
                self.completed(Err(error), window, cx);
            }
        }
    }

    fn update_billing_account(
        &mut self,
        change_responsible: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = (|| {
            let state = self.service.state();
            let account = selected(&self.finance.account, cx)
                .and_then(|i| state.billing_accounts.get(i))
                .ok_or_else(|| anyhow::anyhow!("Selecione a conta de cobrança"))?
                .id
                .clone();
            let person = selected(&self.finance.account_person, cx)
                .and_then(|i| state.people.get(i))
                .ok_or_else(|| anyhow::anyhow!("Selecione a pessoa"))?
                .id
                .clone();
            if change_responsible {
                self.service
                    .set_billing_account_responsible(&account, &person)
            } else {
                self.service.assign_billing_account(&person, &account)
            }
        })();
        if self.completed(result, window, cx) {
            self.finance
                .account_person
                .update(cx, |s, cx| s.set_selected_index(None, window, cx));
            window.push_notification(Notification::success("Conta de cobrança atualizada."), cx);
        }
    }

    fn render_billing_accounts(&self, cx: &Context<Self>) -> impl IntoElement {
        let state = self.service.state();
        let account =
            selected(&self.finance.account, cx).and_then(|i| state.billing_accounts.get(i));
        let person_account = selected(&self.finance.account_person, cx)
            .and_then(|i| state.people.get(i))
            .and_then(|p| state.billing_account_for(&p.id));
        panel()
            .child(h3("Contas de cobrança"))
            .child(muted("Uma conta tem um responsável e pode reunir várias pessoas. Mudanças valem apenas para novas cobranças."))
            .child(
                grid()
                    .child(field("Nome da nova conta", Input::new(&self.finance.account_name)))
                    .child(field("Responsável pela nova conta", Select::new(&self.finance.account_owner).placeholder("Selecione"))),
            )
            .child(h_flex().child(
                Button::new("create-billing-account")
                    .label("Criar conta")
                    .on_click(cx.listener(|this, _, window, cx| this.create_billing_account(window, cx))),
            ))
            .child(field("Conta para gerenciar", Select::new(&self.finance.account).placeholder("Selecione")))
            .when_some(account, |this, account| {
                let owner = state.person(&account.responsible_id).map(|p| p.name.as_str()).unwrap_or("Indisponível");
                let members: Vec<_> = state.billing_account_members.iter()
                    .filter(|m| m.account_id == account.id)
                    .filter_map(|m| state.person(&m.person_id))
                    .map(|p| p.name.as_str())
                    .collect();
                this.child(small(format!("Responsável: {owner}")))
                    .child(small(if members.is_empty() {
                        "Nenhum participante".into()
                    } else {
                        format!("Participantes: {}", members.join(", "))
                    }))
                    .child(field("Pessoa", Select::new(&self.finance.account_person).placeholder("Selecione")))
                    .when_some(person_account, |this, current| this.child(small(format!("Conta atual da pessoa: {}", current.name))))
                    .child(h_flex().gap_2().flex_wrap()
                        .child(Button::new("assign-billing-account")
                            .label("Vincular ou mover participante")
                            .on_click(cx.listener(|this, _, window, cx| this.update_billing_account(false, window, cx))))
                        .child(Button::new("change-billing-account-owner")
                            .label("Definir como responsável")
                            .on_click(cx.listener(|this, _, window, cx| this.update_billing_account(true, window, cx)))))
            })
    }

    fn add_charge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| -> anyhow::Result<crate::business::finance::Charge> {
            let student = selected(&self.finance.student, cx)
                .and_then(|i| self.service.state().registrations.get(i))
                .ok_or_else(|| anyhow::anyhow!("Selecione o aluno"))?;
            let due = chrono::NaiveDate::parse_from_str(&value(&self.finance.due, cx), "%d/%m/%Y")?;
            let discount = value(&self.finance.discount, cx);
            let charge = crate::business::finance::Charge {
                id: String::new(),
                student_id: student.person_id.clone(),
                billing_account_id: String::new(),
                payer_id: String::new(),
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
                .map(|i| data::PAYMENT_METHODS[i])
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
        let state = self.service.state();
        let student_account = selected(&self.finance.student, cx)
            .and_then(|i| state.registrations.get(i))
            .map(|m| state.billing_account_for(&m.person_id));
        let rows = state.charges.iter().rev().map(|c| {
            let name = state
                .person(&c.student_id)
                .map(|e| e.name.as_str())
                .unwrap_or("Aluno indisponível");
            let payer = state.person(&c.payer_id);
            let account = state.billing_account(&c.billing_account_id);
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
                        .child(small(c.description.clone()))
                        .when_some(account, |this, a| {
                            this.child(small(format!("Conta: {}", a.name)))
                        })
                        .when_some(payer, |this, p| {
                            this.child(small(format!("Responsável na emissão: {}", p.name)))
                        }),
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
            .child(self.render_billing_contacts(cx))
            .child(self.render_billing_accounts(cx))
            .child(
                panel()
                    .child(h3("Nova cobrança / mensalidade"))
                    .child(field(
                        "Aluno",
                        Select::new(&self.finance.student).placeholder("Selecione"),
                    ))
                    .when_some(student_account, |this, account| {
                        this.child(small(match account {
                            Some(account) => format!("Conta da cobrança: {}", account.name),
                            None => "Vincule o aluno a uma conta antes de cobrar.".into(),
                        }))
                    })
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
        let amount = self
            .current_plan(cx)
            .map(|p| {
                format!(
                    "{} / {}",
                    money(p.amount),
                    if p.private_lesson { "aula" } else { "mês" }
                )
            })
            .unwrap_or_default();
        let plan_placeholder = if f.plans.is_empty() {
            "Selecione a modalidade primeiro"
        } else {
            "Selecione"
        };

        panel()
            .child(h3("Dados da matrícula"))
            .child(muted("Campos com * são obrigatórios. O cadastro será salvo neste computador."))
            .child(field("Pessoa", Select::new(&f.person).placeholder("Novo cadastro")))
            .when(selected(&f.person, cx).unwrap_or(0) == 0, |this| this.child(grid()
                .child(field("Nome completo *", Input::new(&f.name)))
                .child(field("Data de nascimento *", Input::new(&f.birth_date)))
                .child(field("CPF", Input::new(&f.cpf)))
                .child(field("Telefone", Input::new(&f.whatsapp)))
                .child(field("E-mail", Input::new(&f.email)))
                .child(field("Responsável (se menor)", Input::new(&f.guardian)))))
            .child(field("Modalidade / turma *", Select::new(&f.class).placeholder("Selecione")))
            .child(grid()
                .child(field("Plano / frequência *", Select::new(&f.plan).placeholder(plan_placeholder)))
                .child(field("Dia(s) escolhido(s) *", Select::new(&f.days).placeholder("Selecione")))
                .child(field("Horário / observação", Input::new(&f.schedule)))
                .child(field("Forma de pagamento *", Select::new(&f.payment_method).placeholder("Selecione"))))
            .child(grid()
                .child(field("Valor mensal / aula", readonly(amount)))
                .child(field("Taxa única para novos alunos", readonly(money(data::REGISTRATION_FEE))))
                .child(field("Aula experimental", readonly(money(data::TRIAL_CLASS_FEE))))
                .child(field("Vencimento mensal", readonly("Todo dia 10".into()))))
            .child(field("Informações importantes / necessidades", Textarea::new(&f.notes)))
            .child(v_flex().gap_2().my_3()
                .child(Checkbox::new("contrato")
                    .label("Declaro que li e aceito as regras e o contrato da Maison Lumière. *")
                    .checked(f.accepted_terms)
                    .on_click(cx.listener(|this, v: &bool, _, cx| { this.form.accepted_terms = *v; cx.notify() })))
                .child(Checkbox::new("imagem")
                    .label("Autorizo o uso de imagem (opcional).")
                    .checked(f.image_consent)
                    .on_click(cx.listener(|this, v: &bool, _, cx| { this.form.image_consent = *v; cx.notify() }))))
            .child(note(format!(
                "A taxa de matrícula de {} é devida uma única vez, ao se tornar aluno. A inscrição na turma exige o aceite do contrato. \
                 A mensalidade vence todo dia 10. Aula experimental: {}, com crédito integral na primeira \
                 mensalidade se a matrícula for efetivada em até 5 dias corridos. Aula particular: {} por 1 hora.",
                money(data::REGISTRATION_FEE), money(data::TRIAL_CLASS_FEE), money(data::PRIVATE_LESSON_FEE)
            )))
            .child(h_flex().gap_2().mt_4()
                .child(Button::new("enviar").primary().label("Salvar inscrição")
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))))
                .child(Button::new("limpar").label("Limpar formulário")
                    .on_click(cx.listener(|this, _, window, cx| this.reset_form(window, cx)))))
            .when_some(f.feedback.clone(), |this, msg| {
                this.child(div().mt_3().p_3().rounded_lg().bg(rgb(OK_BG)).text_color(rgb(OK_FG)).child(msg))
            })
    }

    fn render_admin(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = self.service.state().enrollment_forms();
        let confirmed = entries.iter().filter(|m| m.is_confirmed()).count();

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
                .child(
                    cell(0)
                        .child(m.name.clone())
                        .child(small(m.created_at.clone())),
                )
                .child(
                    cell(1)
                        .child(m.class.clone())
                        .child(small(format!("{} · {} {}", m.plan, m.days, m.schedule))),
                )
                .child(cell(2).child(m.whatsapp.clone()))
                .child(cell(3).child(money(m.amount)))
                .child(cell(4).child(m.payment_method.clone()))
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
                    .child(stat(confirmed, "Confirmadas"))
                    .child(stat(entries.len() - confirmed, "Aguardando")),
            )
            .child(
                panel()
                    .child(h3("Inscrições em turmas"))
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
                                .child(muted("Nenhuma inscrição em turma cadastrada."))
                                .child(
                                    Button::new("first-enrollment")
                                        .primary()
                                        .label("Cadastrar primeira inscrição")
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
                Textarea::new(&self.class_reminder),
            ))
            .child(
                div()
                    .mt_2()
                    .child(Button::new("copy-aula").label("Copiar mensagem").on_click(
                        cx.listener(|this, _, window, cx| {
                            let e = this.class_reminder.clone();
                            this.copy(&e, window, cx)
                        }),
                    )),
            )
            .child(field(
                "Mensagem de mensalidade",
                Textarea::new(&self.tuition_reminder),
            ))
            .child(
                div()
                    .mt_2()
                    .child(Button::new("copy-mens").label("Copiar mensagem").on_click(
                        cx.listener(|this, _, window, cx| {
                            let e = this.tuition_reminder.clone();
                            this.copy(&e, window, cx)
                        }),
                    )),
            )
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
                let cat = if t.is_for_children() {
                    "Infantil"
                } else {
                    "Adulto"
                };
                h_flex()
                    .py_2()
                    .gap_2()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(div().flex_1().child(t.name().to_string()))
                    .child(
                        div()
                            .w(px(260.))
                            .child(format!("{cat} · referência {}", money(t.amount))),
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
                .child(field("Nome da turma/modalidade", Input::new(&cf.name)))
                .child(field("Mensalidade (R$)", Input::new(&cf.amount)))
                .child(field("Categoria", Select::new(&cf.category).placeholder("Adulto"))))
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
                    ),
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
                        self.service.state().registrations.len(),
                        self.service.state().classes.len()
                    ))),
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
        .registrations
        .iter()
        .filter_map(|m| store.person(&m.person_id))
        .map(person_label)
        .collect()
}

fn person_labels(store: &Store) -> Vec<SharedString> {
    std::iter::once(SharedString::from("Novo cadastro"))
        .chain(store.people.iter().map(person_label))
        .collect()
}

fn account_labels(store: &Store) -> Vec<SharedString> {
    store
        .billing_accounts
        .iter()
        .map(|a| format!("{} · {}", a.name, a.id.chars().take(8).collect::<String>()).into())
        .collect()
}

fn person_label(p: &data::Person) -> SharedString {
    format!("{} · {}", p.name, p.id.chars().take(8).collect::<String>()).into()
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
