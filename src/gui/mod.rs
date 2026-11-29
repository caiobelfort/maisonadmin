//! Backoffice desktop: navegação persistente e áreas de trabalho independentes.

mod components;
mod dashboard;
mod payment_correction;
pub mod setup;

use self::components::{WorkspaceTable, empty_state, field, list_add_action, panel};
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarMode};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::business::{
    EnrollmentPayer, EnrollmentPerson, Service,
    models::{self as data, Class, EnrollmentForm, Plan, Store, money},
};

type Items = SearchableVec<SharedString>;
type Sel = Entity<SelectState<Items>>;

// Superfícies neutras de backoffice; roxo reservado para ações e seleção.
const INK: u32 = 0x202938;
const MUTED: u32 = 0x596579;
const PLUM_DARK: u32 = 0x624782;
const CREAM: u32 = 0xeeedf2;
const LINE: u32 = 0xdce1e8;
const STAT_BG: u32 = 0xf4f6f9;
const NAV_SELECTION: u32 = 0xe7dff0;

const CLASS_REMINDER: &str =
    "Olá! Passando para lembrar da sua aula na Maison Lumière. Esperamos você!";
const TUITION_REMINDER: &str =
    "Olá! Passando para lembrar da mensalidade da Maison Lumière. Obrigada!";

struct Form {
    person: Sel,
    payer_mode: Sel,
    payer_person: Sel,
    payer_fields: PersonFields,
    name: Entity<InputState>,
    birth_date: Entity<InputState>,
    cpf: Entity<InputState>,
    whatsapp: Entity<InputState>,
    email: Entity<InputState>,
    guardian: Sel,
    guardian_fields: PersonFields,
    schedule: Entity<InputState>,
    private_days: Entity<InputState>,
    workshop_due: Entity<InputState>,
    workshop_discount: Entity<InputState>,
    notes: Entity<TextareaState>,
    class: Sel,
    plan: Sel,
    days: Sel,
    payment_method: Sel,
    plans: Vec<Plan>,
    accepted_terms: bool,
    image_consent: bool,
}

#[derive(Clone, Copy)]
enum ClassEditor {
    Add,
    Edit(usize),
}

struct ClassForm {
    name: Entity<InputState>,
    amount: Entity<InputState>,
    category: Sel,
    teacher: Entity<SelectState<SearchableVec<TeacherOption>>>,
    kind: Sel,
    schedule: ScheduleFields,
    editor: Option<ClassEditor>,
}

const SPECIAL_KINDS: [data::SpecialKind; 2] = [
    data::SpecialKind::Workshop,
    data::SpecialKind::PrivateLesson,
];

#[derive(Default)]
struct WeekdayPicker([bool; 7]);

impl Render for WeekdayPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let labels = [
            "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado", "Domingo",
        ];
        h_flex()
            .flex_wrap()
            .gap_3()
            .children(labels.into_iter().enumerate().map(|(day, label)| {
                Checkbox::new(("schedule-weekday", day))
                    .label(label)
                    .checked(self.0[day])
                    .on_click(cx.listener(move |this, selected: &bool, _, cx| {
                        this.0[day] = *selected;
                        cx.notify();
                    }))
            }))
    }
}

struct ScheduleFields {
    days: Entity<WeekdayPicker>,
    time: Entity<InputState>,
    end_time: Entity<InputState>,
    start: Entity<InputState>,
    end: Entity<InputState>,
}

impl ScheduleFields {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            days: cx.new(|_| WeekdayPicker::default()),
            time: masked(window, cx, "99:99"),
            end_time: masked(window, cx, "99:99"),
            start: masked(window, cx, "99/99/9999"),
            end: masked(window, cx, "99/99/9999"),
        }
    }

    fn read(
        &self,
        kind: Option<data::SpecialKind>,
        cx: &App,
    ) -> anyhow::Result<data::ClassSchedule> {
        let hour = |input, label| {
            chrono::NaiveTime::parse_from_str(&value(input, cx), "%H:%M")
                .map_err(|_| anyhow::anyhow!("Informe o horário de {label} (HH:MM)"))
        };
        let time = hour(&self.time, "início")?;
        let end_time = Some(hour(&self.end_time, "término")?);
        if let Some(kind) = kind {
            let date = |field, label| {
                chrono::NaiveDate::parse_from_str(&value(field, cx), "%d/%m/%Y")
                    .map_err(|_| anyhow::anyhow!("Informe a data {label} (DD/MM/AAAA)"))
            };
            Ok(data::ClassSchedule::Special {
                kind,
                start: date(&self.start, "inicial")?,
                end: date(&self.end, "final")?,
                time,
                end_time,
            })
        } else {
            let weekdays = self
                .days
                .read(cx)
                .0
                .iter()
                .enumerate()
                .filter_map(|(day, &selected)| selected.then_some(day))
                .collect();
            Ok(data::ClassSchedule::Recurring {
                weekdays,
                time,
                end_time,
            })
        }
    }

    fn load(&self, schedule: Option<&data::ClassSchedule>, window: &mut Window, cx: &mut App) {
        use data::ClassSchedule::{Recurring, Special};
        self.days.update(cx, |picker, cx| {
            picker.0 = std::array::from_fn(|day| {
                matches!(schedule, Some(Recurring { weekdays, .. }) if weekdays.contains(&day))
            });
            cx.notify();
        });
        let (start, end) = match schedule {
            Some(Special { start, end, .. }) => (
                start.format("%d/%m/%Y").to_string(),
                end.format("%d/%m/%Y").to_string(),
            ),
            _ => Default::default(),
        };
        let time = schedule
            .map(|s| s.time().format("%H:%M").to_string())
            .unwrap_or_default();
        let end_time = schedule
            .and_then(data::ClassSchedule::end_time)
            .map(|time| time.format("%H:%M").to_string())
            .unwrap_or_default();
        for (input, text) in [
            (&self.time, time),
            (&self.end_time, end_time),
            (&self.start, start),
            (&self.end, end),
        ] {
            input.update(cx, |s, cx| s.set_value(text, window, cx));
        }
    }

    fn render(&self, special: bool) -> Div {
        v_flex()
            .when(!special, |this| {
                this.child(field("Dias da semana *", self.days.clone()))
            })
            .child(
                grid()
                    .child(field("Início da aula (HH:MM) *", Input::new(&self.time)))
                    .child(field(
                        "Término da aula (HH:MM) *",
                        Input::new(&self.end_time),
                    ))
                    .when(special, |this| {
                        this.child(field("Data inicial *", Input::new(&self.start)))
                            .child(field("Data final *", Input::new(&self.end)))
                    }),
            )
    }
}

#[derive(Clone)]
struct TeacherOption {
    label: SharedString,
    person_id: Option<String>,
}

impl SearchableListItem for TeacherOption {
    type Value = Option<String>;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.person_id
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    Enrollments,
    Students,
    NewEnrollment,
    Receivables,
    Accounts,
    Contacts,
    Teachers,
    Classes,
    Messages,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EnrollmentFilter {
    All,
    Waiting,
    Confirmed,
}

impl EnrollmentFilter {
    fn matches(self, confirmed: bool) -> bool {
        match self {
            Self::All => true,
            Self::Waiting => !confirmed,
            Self::Confirmed => confirmed,
        }
    }
}

impl Page {
    const NAVIGATION: [Self; 10] = [
        Self::Dashboard,
        Self::Enrollments,
        Self::Students,
        Self::Receivables,
        Self::Accounts,
        Self::Contacts,
        Self::Teachers,
        Self::Classes,
        Self::Messages,
        Self::Settings,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Agenda",
            Self::Enrollments => "Matrículas",
            Self::Students => "Alunos",
            Self::NewEnrollment => "Inscrever em turma",
            Self::Receivables => "Cobranças e pagamentos",
            Self::Accounts => "Contas de cobrança",
            Self::Contacts => "Pessoas",
            Self::Teachers => "Professores",
            Self::Classes => "Turmas e planos",
            Self::Messages => "Mensagens",
            Self::Settings => "Configurações",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Dashboard => "Consulte os horários das turmas e o resumo de cobranças.",
            Self::Enrollments => "Consulte os cadastros e acompanhe a confirmação das vagas.",
            Self::Students => "Consulte os alunos inscritos em pelo menos uma turma.",
            Self::NewEnrollment => "Escolha a pessoa, a turma e as condições da inscrição.",
            Self::Receivables => "Acompanhe vencimentos e registre pagamentos.",
            Self::Accounts => "Gerencie contas, responsáveis e participantes.",
            Self::Contacts => "Consulte e atualize os contatos das pessoas cadastradas.",
            Self::Teachers => "Cadastre professores novos ou vincule pessoas já cadastradas.",
            Self::Classes => "Organize as turmas e vincule seus professores.",
            Self::Messages => "Prepare os lembretes enviados pela secretaria.",
            Self::Settings => "Configure os valores usados pela secretaria.",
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
    agenda_date: Option<chrono::NaiveDate>,
    enrollment_return: Page,
    enrollment_search: Entity<InputState>,
    enrollment_filter: EnrollmentFilter,
    contact_search: Entity<InputState>,
    contact_editor_open: bool,
    form: Form,
    cycle_start_day: Entity<InputState>,
    trial_price: Entity<InputState>,
    class_form: ClassForm,
    teacher_form_open: bool,
    teacher_person: Sel,
    teacher_fields: PersonFields,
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

const PHONE_MASK: &str = "(99) 99999-9999";
const PHONE_DEFAULT: &str = "(98) ";

fn phone_input(window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .mask_pattern(PHONE_MASK)
            .default_value(PHONE_DEFAULT)
    })
}

fn phone_value(text: &str) -> String {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    // The prefilled DDD alone isn't a phone number.
    if digits == "98" {
        String::new()
    } else {
        digits
    }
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
    contact_person: Sel,
    contact_name: Entity<InputState>,
    contact_birth: Entity<InputState>,
    contact_cpf: Entity<InputState>,
    contact_email: Entity<InputState>,
    contact_phone: Entity<InputState>,
    account_id: Option<String>,
    account_name: Entity<InputState>,
    account_owner: Sel,
    account_form_open: bool,
    account_person: Sel,
    paid_date: Entity<InputState>,
    method: Sel,
    reviewing: Option<String>,
    proof: Option<crate::business::finance::PaymentProof>,
    correction: payment_correction::CorrectionForm,
}

struct PersonFields {
    name: Entity<InputState>,
    birth: Entity<InputState>,
    cpf: Entity<InputState>,
    email: Entity<InputState>,
    phone: Entity<InputState>,
}

impl PersonFields {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            name: input(window, cx, ""),
            birth: masked(window, cx, "99/99/9999"),
            cpf: masked(window, cx, "999.999.999-99"),
            email: input(window, cx, ""),
            phone: phone_input(window, cx),
        }
    }

    fn person(&self, cx: &App) -> data::Person {
        data::Person {
            name: value(&self.name, cx),
            birth_date: value(&self.birth, cx),
            cpf: Some(value(&self.cpf, cx)),
            email: Some(value(&self.email, cx)),
            phone: Some(phone_value(&value(&self.phone, cx))),
            ..Default::default()
        }
    }

    fn render(&self, required: bool) -> Div {
        grid()
            .child(field("Nome completo *", Input::new(&self.name)))
            .child(field("Data de nascimento", Input::new(&self.birth)))
            .child(field(
                if required { "CPF *" } else { "CPF" },
                Input::new(&self.cpf),
            ))
            .child(field(
                if required { "E-mail *" } else { "E-mail" },
                Input::new(&self.email),
            ))
            .child(field(
                if required { "Telefone *" } else { "Telefone" },
                Input::new(&self.phone),
            ))
    }

    fn clear(&self, window: &mut Window, cx: &mut App) {
        for field in [&self.name, &self.birth, &self.cpf, &self.email] {
            field.update(cx, |s, cx| s.set_value("", window, cx));
        }
        self.phone
            .update(cx, |s, cx| s.set_value(PHONE_DEFAULT, window, cx));
    }
}

impl MaisonApp {
    pub fn new(service: Service, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = service.state();
        let people: Vec<_> = store.people.iter().map(person_label).collect();
        let finance = FinanceForm {
            contact_person: select(window, cx, person_labels(store)),
            contact_name: input(window, cx, ""),
            contact_birth: masked(window, cx, "99/99/9999"),
            contact_cpf: input(window, cx, "000.000.000-00"),
            contact_email: input(window, cx, ""),
            contact_phone: phone_input(window, cx),
            account_id: None,
            account_name: input(window, cx, "Ex.: Família Silva"),
            account_owner: select(window, cx, people.clone()),
            account_form_open: false,
            account_person: select(window, cx, people.clone()),
            paid_date: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(chrono::Local::now().format("%d/%m/%Y").to_string())
            }),
            method: select(window, cx, strs(data::PAYMENT_METHODS)),
            reviewing: None,
            proof: None,
            correction: payment_correction::CorrectionForm::new(window, cx),
        };
        let classes: Vec<SharedString> = store
            .classes
            .iter()
            .map(|c| c.name().to_string().into())
            .collect();

        let form = Form {
            person: select(window, cx, person_labels(store)),
            payer_mode: select(
                window,
                cx,
                strs(&[
                    "O próprio aluno",
                    "Outra pessoa já cadastrada",
                    "Cadastrar novo responsável",
                    "O mesmo responsável pelo aluno",
                ]),
            ),
            payer_person: select(window, cx, people),
            payer_fields: PersonFields::new(window, cx),
            name: input(window, cx, ""),
            birth_date: masked(window, cx, "99/99/9999"),
            cpf: masked(window, cx, "999.999.999-99"),
            whatsapp: phone_input(window, cx),
            email: input(window, cx, ""),
            guardian: select(window, cx, guardian_labels(store)),
            guardian_fields: PersonFields::new(window, cx),
            schedule: input(window, cx, "Ex.: turma das 17h"),
            private_days: input(window, cx, "Ex.: 3"),
            workshop_due: masked(window, cx, "99/99/9999"),
            workshop_discount: input(window, cx, "0,00"),
            notes: textarea(window, cx, "", 3),
            class: select(window, cx, classes),
            plan: select(window, cx, vec![]),
            days: select(window, cx, strs(data::DAYS)),
            payment_method: select(window, cx, strs(data::PAYMENT_METHODS)),
            plans: vec![],
            accepted_terms: false,
            image_consent: false,
        };
        let class_form = ClassForm {
            name: input(window, cx, "Ex.: Ballet Adulto"),
            amount: input(window, cx, "150"),
            category: select(window, cx, strs(&["Infantil", "Adulto"])),
            teacher: cx.new(|cx| SelectState::new(teacher_options(store), None, window, cx)),
            kind: select(
                window,
                cx,
                std::iter::once("Recorrente")
                    .chain(SPECIAL_KINDS.map(data::SpecialKind::label))
                    .map(SharedString::from)
                    .collect(),
            ),
            schedule: ScheduleFields::new(window, cx),
            editor: None,
        };

        let enrollment_search = input(window, cx, "Buscar por nome, turma ou contato");
        let contact_search = input(window, cx, "Buscar por nome, e-mail ou telefone");
        let cycle_start_day = cx.new(|cx| {
            InputState::new(window, cx).default_value(store.academic_cycle.start_day().to_string())
        });
        let trial_price = cx.new(|cx| {
            InputState::new(window, cx).default_value(
                store
                    .trial_price_cents
                    .map(crate::business::finance::brl)
                    .unwrap_or_default(),
            )
        });
        let teacher_person = select(window, cx, person_labels(store));
        let subs = vec![
            cx.observe(&enrollment_search, |_, _, cx| cx.notify()),
            cx.observe(&contact_search, |_, _, cx| cx.notify()),
            cx.observe(&form.cpf, |_, _, cx| cx.notify()),
            cx.observe(&form.private_days, |_, _, cx| cx.notify()),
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
            [
                &finance.account_person,
                &form.payer_mode,
                &form.guardian,
                &teacher_person,
                &class_form.kind,
            ]
            .map(|picker| {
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
            page: Page::Dashboard,
            agenda_date: None,
            enrollment_return: Page::Enrollments,
            enrollment_search,
            enrollment_filter: EnrollmentFilter::All,
            contact_search,
            contact_editor_open: false,
            form,
            cycle_start_day,
            trial_price,
            class_form,
            teacher_form_open: false,
            teacher_person,
            teacher_fields: PersonFields::new(window, cx),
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
            (&self.finance.account_owner, people.clone()),
            (&self.form.payer_person, people.clone()),
            (&self.form.guardian, guardian_labels(self.service.state())),
            (&self.teacher_person, person_labels(self.service.state())),
            (&self.finance.account_person, people),
        ] {
            let selection = selected(picker, cx).map(IndexPath::new);
            picker.update(cx, |s, cx| {
                s.set_items(SearchableVec::new(items), window, cx);
                s.set_selected_index(selection, window, cx);
            });
        }
        let teachers = teacher_options(self.service.state());
        self.class_form
            .teacher
            .update(cx, |s, cx| s.set_items(teachers, window, cx));
        cx.notify();
        true
    }

    fn refresh_plans(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form
            .private_days
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.form.plans = selected(&self.form.class, cx)
            .and_then(|i| self.service.state().classes.get(i))
            .filter(|class| class.schedule.is_none())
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
        let whatsapp = phone_value(&value(&f.whatsapp, cx));
        let (Some(class), Some(payment_method)) = (class, payment_method) else {
            window.push_notification(
                Notification::warning("Selecione a turma e a forma de pagamento."),
                cx,
            );
            return;
        };
        let private_days = if class
            .schedule
            .as_ref()
            .and_then(data::ClassSchedule::private_days_limit)
            .is_some()
        {
            let Ok(days) = value(&f.private_days, cx).parse::<u32>() else {
                window.push_notification(
                    Notification::warning("Informe a quantidade de dias da aula particular."),
                    cx,
                );
                return;
            };
            Some(days)
        } else {
            None
        };

        let workshop = class
            .schedule
            .as_ref()
            .and_then(data::ClassSchedule::workshop_period)
            .is_some();
        let workshop_due = if workshop {
            let Ok(date) =
                chrono::NaiveDate::parse_from_str(&value(&f.workshop_due, cx), "%d/%m/%Y")
            else {
                window.push_notification(
                    Notification::warning("Informe o vencimento do workshop (DD/MM/AAAA)."),
                    cx,
                );
                return;
            };
            Some(date)
        } else {
            None
        };
        let workshop_discount = if workshop {
            let text = value(&f.workshop_discount, cx);
            if text.is_empty() {
                None
            } else {
                match crate::business::finance::cents(&text) {
                    Ok(amount) => Some(amount),
                    Err(error) => {
                        window.push_notification(
                            Notification::warning(format!(
                                "Confira o desconto do workshop: {error}"
                            )),
                            cx,
                        );
                        return;
                    }
                }
            }
        } else {
            None
        };
        let mut item = EnrollmentForm {
            id: String::new(),
            name,
            birth_date,
            cpf: value(&f.cpf, cx),
            whatsapp,
            email: value(&f.email, cx),
            guardian: String::new(),
            class: class.name().to_string(),
            plan: plan.map(|p| p.label).unwrap_or_default(),
            days: days.unwrap_or_default(),
            schedule: value(&f.schedule, cx),
            private_days,
            workshop_due,
            workshop_discount,
            payment_method,
            amount: 0.,
            notes: f.notes.read(cx).value().trim().to_string(),
            status: String::new(),
            created_at: String::new(),
            accepted_terms: f.accepted_terms,
            image_consent: f.image_consent,
        };
        if person.is_some() {
            item.whatsapp.clear();
            item.email.clear();
        }
        let guardian = match selected(&f.guardian, cx) {
            None | Some(0) => None,
            Some(1) => Some(EnrollmentPerson::New(f.guardian_fields.person(cx))),
            Some(i) => self
                .service
                .state()
                .people
                .get(i - 2)
                .map(|p| EnrollmentPerson::Existing(p.id.clone())),
        };
        let payer = match selected(&f.payer_mode, cx) {
            Some(0) => Some(EnrollmentPayer::Student),
            Some(1) => selected(&f.payer_person, cx)
                .and_then(|i| self.service.state().people.get(i))
                .map(|p| EnrollmentPayer::Other(EnrollmentPerson::Existing(p.id.clone()))),
            Some(2) => Some(EnrollmentPayer::Other(EnrollmentPerson::New(
                f.payer_fields.person(cx),
            ))),
            Some(3) => Some(EnrollmentPayer::Guardian),
            _ => None,
        };
        let Some(payer) = payer else {
            window.push_notification(
                Notification::warning("Selecione o responsável financeiro."),
                cx,
            );
            return;
        };
        let result =
            self.service
                .enroll_with_billing(item, &class.id, person.as_deref(), guardian, payer);
        if !self.completed(result, window, cx) {
            return;
        }
        self.close_enrollment(window, cx);
        window.push_notification(
            Notification::success(if workshop {
                "Inscrição registrada. A cobrança do workshop está em Cobranças e pagamentos."
            } else {
                "Inscrição registrada."
            }),
            cx,
        );
    }

    fn close_enrollment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_form(window, cx);
        self.page = self.enrollment_return;
        cx.notify();
    }

    fn reset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = &self.form;
        for i in [
            &f.name,
            &f.birth_date,
            &f.cpf,
            &f.email,
            &f.schedule,
            &f.private_days,
            &f.workshop_due,
            &f.workshop_discount,
        ] {
            i.update(cx, |s, cx| s.set_value("", window, cx));
        }
        f.whatsapp
            .update(cx, |s, cx| s.set_value(PHONE_DEFAULT, window, cx));
        f.notes.update(cx, |s, cx| s.set_value("", window, cx));
        f.payer_fields.clear(window, cx);
        f.guardian_fields.clear(window, cx);
        for s in [
            &f.person,
            &f.guardian,
            &f.payer_mode,
            &f.payer_person,
            &f.class,
            &f.days,
            &f.payment_method,
        ] {
            s.update(cx, |s, cx| s.set_selected_index(None, window, cx));
        }
        self.form.accepted_terms = false;
        self.form.image_consent = false;
        self.refresh_plans(window, cx);
    }

    fn set_enrollment_confirmed(
        &mut self,
        ix: usize,
        confirmed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = self.service.set_enrollment_confirmed(ix, confirmed);
        self.completed(result, window, cx);
    }

    fn confirm(
        &self,
        message: &str,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_yes: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let answer = window.prompt(PromptLevel::Warning, message, None, &[action, "Voltar"], cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                this.update_in(cx, |this, window, cx| on_yes(this, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn remove_entry(
        &mut self,
        id: String,
        regular: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (message, action) = if regular {
            (
                "Cancelar esta inscrição? A matrícula será mantida e as cobranças em aberto continuam devidas.",
                "Cancelar inscrição",
            )
        } else {
            (
                "Excluir esta inscrição? A matrícula e as cobranças serão mantidas.",
                "Excluir inscrição",
            )
        };
        self.confirm(message, action, window, cx, move |this, window, cx| {
            let index = this
                .service
                .state()
                .enrollments
                .iter()
                .position(|e| e.id == id);
            let result = index
                .ok_or_else(|| anyhow::anyhow!("Inscrição indisponível"))
                .and_then(|ix| this.service.remove_inscription(ix));
            this.completed(result, window, cx);
        });
    }

    fn save_class(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cf = &self.class_form;
        let index = match cf.editor {
            Some(ClassEditor::Add) => None,
            Some(ClassEditor::Edit(index)) => Some(index),
            None => return,
        };
        let name = value(&cf.name, cx);
        let amount = data::parse_money(&value(&cf.amount, cx));
        let (Some(amount), false) = (amount, name.is_empty()) else {
            window.push_notification(Notification::warning("Informe nome e valor."), cx);
            return;
        };
        let category = data::CATEGORIES[selected(&cf.category, cx).unwrap_or(1)].to_string();
        let mut class = Class::new(name, amount, category);
        class.teacher_id = cf.teacher.read(cx).selected_value().cloned().flatten();
        let kind = selected(&cf.kind, cx)
            .and_then(|i| i.checked_sub(1))
            .map(|i| SPECIAL_KINDS[i]);
        match cf.schedule.read(kind, cx) {
            Ok(schedule) => class.schedule = Some(schedule),
            Err(error) => {
                self.completed(Err(error), window, cx);
                return;
            }
        }
        let result = self.service.save_class(index, class);
        if !self.completed(result, window, cx) {
            return;
        }
        self.close_class_form(window, cx);
        self.refresh_classes(window, cx);
    }

    fn edit_class(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.service.state().classes.get(ix).cloned() else {
            return;
        };
        let cf = &mut self.class_form;
        cf.editor = Some(ClassEditor::Edit(ix));
        cf.name
            .update(cx, |s, cx| s.set_value(t.name.clone(), window, cx));
        cf.amount.update(cx, |s, cx| {
            s.set_value(format!("{:.2}", t.amount).replace('.', ","), window, cx)
        });
        let cat = if t.is_for_children() { 0 } else { 1 };
        cf.category.update(cx, |s, cx| {
            s.set_selected_index(Some(IndexPath::new(cat)), window, cx)
        });
        cf.teacher
            .update(cx, |s, cx| s.set_selected_value(&t.teacher_id, window, cx));
        let kind = match &t.schedule {
            Some(data::ClassSchedule::Special { kind, .. }) => {
                SPECIAL_KINDS.iter().position(|k| k == kind).unwrap() + 1
            }
            _ => 0,
        };
        cf.kind.update(cx, |s, cx| {
            s.set_selected_index(Some(IndexPath::new(kind)), window, cx)
        });
        cf.schedule.load(t.schedule.as_ref(), window, cx);
        cx.notify();
    }

    fn close_class_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cf = &mut self.class_form;
        cf.editor = None;
        cf.name.update(cx, |s, cx| s.set_value("", window, cx));
        cf.amount.update(cx, |s, cx| s.set_value("", window, cx));
        cf.category
            .update(cx, |s, cx| s.set_selected_index(None, window, cx));
        cf.teacher
            .update(cx, |s, cx| s.set_selected_value(&None, window, cx));
        cf.kind
            .update(cx, |s, cx| s.set_selected_index(None, window, cx));
        cf.schedule.load(None, window, cx);
        cx.notify();
    }

    fn delete_class(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm(
            "Excluir turma?",
            "Excluir turma",
            window,
            cx,
            move |this, window, cx| {
                let result = this.service.delete_class(ix);
                if this.completed(result, window, cx) {
                    match this.class_form.editor {
                        Some(ClassEditor::Edit(index)) if index == ix => {
                            this.close_class_form(window, cx);
                        }
                        Some(ClassEditor::Edit(index)) if index > ix => {
                            this.class_form.editor = Some(ClassEditor::Edit(index - 1));
                        }
                        _ => {}
                    }
                    this.refresh_classes(window, cx);
                }
            },
        );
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
                &self.finance.contact_birth,
                person.map(|p| p.birth_date.as_str()),
            ),
            (
                &self.finance.contact_cpf,
                person.and_then(|p| p.cpf.as_deref()),
            ),
            (
                &self.finance.contact_email,
                person.and_then(|p| p.email.as_deref()),
            ),
        ] {
            field.update(cx, |s, cx| {
                s.set_value(value.unwrap_or_default(), window, cx)
            });
        }
        let phone = person
            .and_then(|p| p.phone.as_deref())
            .unwrap_or(PHONE_DEFAULT);
        self.finance.contact_phone.update(cx, |s, cx| {
            // Preserve legacy numbers that do not fit the mobile mask.
            let mask = if phone.len() > 11 { "" } else { PHONE_MASK };
            s.set_mask_pattern(mask, window, cx);
            s.set_value(phone, window, cx);
        });
    }

    fn save_billing_contact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut person) = self.contact_person(cx).cloned() else {
            window.push_notification(Notification::error("Pessoa indisponível."), cx);
            return;
        };
        person.name = value(&self.finance.contact_name, cx);
        person.birth_date = value(&self.finance.contact_birth, cx);
        let cpf = value(&self.finance.contact_cpf, cx);
        person.cpf = (!cpf.is_empty()).then_some(cpf);
        person.email = Some(value(&self.finance.contact_email, cx));
        person.phone = Some(phone_value(&value(&self.finance.contact_phone, cx)));
        match self.service.save_person(person) {
            Ok(id) => {
                self.completed(Ok(()), window, cx);
                let index = self.service.state().people.iter().position(|p| p.id == id);
                self.finance.contact_person.update(cx, |s, cx| {
                    s.set_selected_index(index.map(|i| IndexPath::new(i + 1)), window, cx)
                });
                self.load_contact_fields(window, cx);
                self.contact_editor_open = false;
                window.push_notification(Notification::success("Pessoa salva."), cx);
            }
            Err(error) => {
                self.completed(Err(error), window, cx);
            }
        }
    }

    fn render_billing_contacts(&self, cx: &Context<Self>) -> impl IntoElement {
        if self.contact_editor_open {
            return self.render_contact_editor(cx).into_any_element();
        }
        let people = &self.service.state().people;
        let query = value(&self.contact_search, cx).to_lowercase();
        let visible: Vec<_> = people
            .iter()
            .filter(|person| {
                matches_search(
                    &query,
                    &[
                        &person.name,
                        person.email.as_deref().unwrap_or_default(),
                        person.phone.as_deref().unwrap_or_default(),
                    ],
                )
            })
            .collect();
        let table = WorkspaceTable([
            ("Nome", 240.),
            ("E-mail", 260.),
            ("Telefone", 180.),
            ("Ações", 120.),
        ]);
        panel("Pessoas cadastradas")
            .child(muted(
                "Consulte ou edite os dados existentes. Novos cadastros começam em Inscrever em turma ou Professores.",
            ))
            .child(
                div()
                    .my_3()
                    .w(px(360.))
                    .child(Input::new(&self.contact_search)),
            )
            .child(small(format!(
                "{} de {} pessoas",
                visible.len(),
                people.len()
            )))
            .when(!visible.is_empty(), |this| {
                this.child(table.render(
                    "contacts-table",
                    "Pessoas cadastradas",
                    visible.iter().map(|person| {
                        let id = person.id.clone();
                        table.row(SharedString::from(id.clone()), [
                            div().child(person.name.clone()),
                            div().child(person.email.clone().unwrap_or_else(|| "—".into())),
                            div().child(person.phone.clone().unwrap_or_else(|| "—".into())),
                            div().child(Button::new("edit-contact").small().label("Editar")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_contact_editor(&id, window, cx);
                                }))),
                        ])
                    }),
                ))
            })
            .when(visible.is_empty(), |this| {
                this.child(empty_state(if people.is_empty() {
                    "Nenhuma pessoa cadastrada. Comece em Inscrever em turma ou Professores."
                } else {
                    "Nenhuma pessoa encontrada. Altere ou limpe a busca."
                }))
            })
            .into_any_element()
    }

    fn open_contact_editor(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.service.state().people.iter().position(|p| p.id == id) else {
            return;
        };
        self.finance.contact_person.update(cx, |s, cx| {
            s.set_selected_index(Some(IndexPath::new(index + 1)), window, cx);
        });
        self.load_contact_fields(window, cx);
        self.contact_editor_open = true;
        cx.notify();
    }

    fn render_contact_editor(&self, cx: &Context<Self>) -> impl IntoElement {
        panel("Editar pessoa")
            .child(muted(
                "O responsável por uma conta de cobrança precisa ter CPF, e-mail e telefone.",
            ))
            .child(
                grid()
                    .child(field("Nome", Input::new(&self.finance.contact_name)))
                    .child(field(
                        "Data de nascimento",
                        Input::new(&self.finance.contact_birth),
                    ))
                    .child(field("CPF", Input::new(&self.finance.contact_cpf)))
                    .child(field("E-mail", Input::new(&self.finance.contact_email)))
                    .child(field("Telefone", Input::new(&self.finance.contact_phone))),
            )
            .child(
                h_flex()
                    .gap_2()
                    .mt_3()
                    .child(
                        Button::new("save-billing-contact")
                            .primary()
                            .label("Salvar pessoa")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_billing_contact(window, cx)
                            })),
                    )
                    .child(
                        Button::new("cancel-contact")
                            .label("Cancelar e voltar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.contact_editor_open = false;
                                cx.notify();
                            })),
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
                self.finance.account_id = Some(id);
                self.close_account_form(window, cx);
                window.push_notification(Notification::success("Conta de cobrança criada."), cx);
            }
            Err(error) => {
                self.completed(Err(error), window, cx);
            }
        }
    }

    fn close_account_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finance.account_form_open = false;
        self.finance
            .account_name
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.finance
            .account_owner
            .update(cx, |s, cx| s.set_selected_index(None, window, cx));
        cx.notify();
    }

    fn update_billing_account(
        &mut self,
        change_responsible: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = (|| {
            let state = self.service.state();
            let account = self
                .finance
                .account_id
                .as_deref()
                .and_then(|id| state.billing_account(id))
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
        if self.finance.account_form_open {
            return panel("Adicionar conta de cobrança")
                .child(
                    grid()
                        .child(field(
                            "Nome da conta",
                            Input::new(&self.finance.account_name),
                        ))
                        .child(field(
                            "Responsável pela conta",
                            Select::new(&self.finance.account_owner).placeholder("Selecione"),
                        )),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("create-billing-account")
                                .primary()
                                .label("Criar conta")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.create_billing_account(window, cx)
                                })),
                        )
                        .child(
                            Button::new("cancel-new-account")
                                .label("Cancelar")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.close_account_form(window, cx)
                                })),
                        ),
                )
                .into_any_element();
        }
        let state = self.service.state();
        let account = self
            .finance
            .account_id
            .as_deref()
            .and_then(|id| state.billing_account(id));
        let person_account = selected(&self.finance.account_person, cx)
            .and_then(|i| state.people.get(i))
            .and_then(|p| state.billing_account_for(&p.id));
        let table = WorkspaceTable([("Conta", 235.), ("Responsável", 230.), ("Ações", 120.)]);
        let rows = state.billing_accounts.iter().map(|account| {
            let id = account.id.clone();
            let owner = state.person(&account.responsible_id);
            table.row(
                SharedString::from(id.clone()),
                [
                    div().child(account.name.clone()),
                    div().child(
                        owner
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| "Indisponível".into()),
                    ),
                    div().child(
                        Button::new("manage-account")
                            .small()
                            .label("Gerenciar")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.finance.account_id = Some(id.clone());
                                this.finance
                                    .account_person
                                    .update(cx, |s, cx| s.set_selected_index(None, window, cx));
                                cx.notify();
                            })),
                    ),
                ],
            )
        });
        let accounts = panel("Contas de cobrança")
            .child(muted("Uma conta tem um responsável e pode reunir várias pessoas. Mudanças valem apenas para novas cobranças."))
            .when_else(state.billing_accounts.is_empty(),
                |this| this.child(empty_state("Nenhuma conta de cobrança cadastrada.")),
                |this| this.child(table.render("billing-accounts-table", "Contas de cobrança", rows)));
        v_flex()
            .gap_3()
            .child(accounts)
            .child(list_add_action(
                "add-billing-account",
                "Adicionar conta",
                cx.listener(|this, _, _, cx| {
                    this.finance.account_form_open = true;
                    cx.notify();
                }),
            ))
            .when_some(account, |this, account| {
                let owner = state.person(&account.responsible_id);
                let owner_name = owner.map(|p| p.name.as_str()).unwrap_or("Indisponível");
                let members: Vec<_> = state
                    .billing_account_members
                    .iter()
                    .filter(|m| m.account_id == account.id)
                    .filter_map(|m| state.person(&m.person_id))
                    .map(|p| p.name.as_str())
                    .collect();
                this.child(
                    panel("Gerenciar conta")
                        .child(h3(&account.name))
                        .child(small(format!("Responsável: {owner_name}")))
                        .when_some(owner, |this, person| {
                            this.child(small(if person.cpf.is_some() {
                        "CPF cadastrado"
                    } else {
                        "CPF obrigatório para novas cobranças. Edite o responsável em Pessoas."
                    }.into()))
                        })
                        .child(small(if members.is_empty() {
                            "Nenhum participante".into()
                        } else {
                            format!("Participantes: {}", members.join(", "))
                        }))
                        .child(field(
                            "Pessoa",
                            Select::new(&self.finance.account_person).placeholder("Selecione"),
                        ))
                        .when_some(person_account, |this, current| {
                            this.child(small(format!("Conta atual da pessoa: {}", current.name)))
                        })
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .child(
                                    Button::new("assign-billing-account")
                                        .label("Vincular ou mover participante")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.update_billing_account(false, window, cx)
                                        })),
                                )
                                .child(
                                    Button::new("change-billing-account-owner")
                                        .label("Definir como responsável")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.update_billing_account(true, window, cx)
                                        })),
                                ),
                        ),
                )
            })
            .into_any_element()
    }

    fn review_payment(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.finance.reviewing = Some(id.into());
        self.finance.proof = None;
        self.finance.paid_date.update(cx, |s, cx| {
            s.set_value(
                chrono::Local::now().format("%d/%m/%Y").to_string(),
                window,
                cx,
            )
        });
        self.finance
            .method
            .update(cx, |s, cx| s.set_selected_index(None, window, cx));
        cx.notify();
    }

    fn attach_payment_proof(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::business::finance::PaymentProof;
        use std::io::Read;
        let id = self.finance.reviewing.clone();
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Escolha o comprovante de pagamento".into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let result = picked.await;
            let _ = view.update_in(cx, |this, window, cx| {
                if this.finance.reviewing != id {
                    return;
                }
                let result = (|| -> anyhow::Result<Option<PaymentProof>> {
                    let Ok(result) = result else { return Ok(None) };
                    let Some(path) = result?.and_then(|paths| paths.into_iter().next()) else {
                        return Ok(None);
                    };
                    let mut bytes = Vec::new();
                    std::fs::File::open(&path)?
                        .take((PaymentProof::MAX_BYTES + 1) as u64)
                        .read_to_end(&mut bytes)?;
                    anyhow::ensure!(
                        !bytes.is_empty() && bytes.len() <= PaymentProof::MAX_BYTES,
                        "O comprovante deve conter entre 1 byte e 5 MiB."
                    );
                    Ok(Some(PaymentProof {
                        filename: path
                            .file_name()
                            .ok_or_else(|| anyhow::anyhow!("Arquivo inválido"))?
                            .to_string_lossy()
                            .into_owned(),
                        bytes,
                    }))
                })();
                match result {
                    Ok(Some(proof)) => this.finance.proof = Some(proof),
                    Ok(None) => {}
                    Err(e) => window.push_notification(
                        Notification::warning(format!("Não foi possível anexar: {e}")),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn settle_charge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| -> anyhow::Result<()> {
            let date =
                chrono::NaiveDate::parse_from_str(&value(&self.finance.paid_date, cx), "%d/%m/%Y")?;
            let method = selected(&self.finance.method, cx)
                .map(|i| data::PAYMENT_METHODS[i])
                .ok_or_else(|| anyhow::anyhow!("Selecione a forma de pagamento"))?;
            let id = self
                .finance
                .reviewing
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("Selecione a cobrança"))?;
            let proof = self
                .finance
                .proof
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Anexe o comprovante"))?;
            self.service.confirm_payment(id, date, method, proof)
        })();
        match result {
            Ok(()) => {
                self.finance.reviewing = None;
                self.finance.proof = None;
                self.completed(Ok(()), window, cx);
            }
            Err(e) => window.push_notification(Notification::warning(e.to_string()), cx),
        }
    }

    fn save_payment_proof(&self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(proof) = self
            .service
            .state()
            .charges
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.payment.as_ref())
            .and_then(|p| p.proof.clone())
        else {
            return;
        };
        let directory = dirs::download_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
        let picked = cx.prompt_for_new_path(&directory, Some(&proof.filename));
        cx.spawn_in(window, async move |view, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let result = std::fs::write(path, proof.bytes);
            let _ = view.update_in(cx, |_, window, cx| match result {
                Ok(()) => window.push_notification(Notification::success("Comprovante salvo."), cx),
                Err(e) => window.push_notification(
                    Notification::warning(format!("Não foi possível salvar: {e}")),
                    cx,
                ),
            });
        })
        .detach();
    }

    fn render_payment_review(
        &self,
        charge: &crate::business::finance::Charge,
        cx: &Context<Self>,
    ) -> AnyElement {
        use crate::business::finance::brl;
        let student = self
            .service
            .state()
            .person(&charge.student_id)
            .map(|p| p.name.as_str())
            .unwrap_or("Aluno indisponível");
        panel("Conferir pagamento")
            .child(h3(student))
            .child(small(format!(
                "{} — {}",
                charge.description,
                brl(charge.net())
            )))
            .child(small(match &charge.origin {
                Some(origin) => format!("Período do serviço: {}", origin.period_label()),
                None => "Período do serviço não registrado separadamente.".into(),
            }))
            .child(muted(
                "Confira a cobrança e o arquivo antes de confirmar a baixa integral.",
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
            )
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("attach-payment-proof")
                            .label("Anexar comprovante")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.attach_payment_proof(window, cx)
                            })),
                    )
                    .when_some(self.finance.proof.as_ref(), |this, proof| {
                        this.child(small(proof.filename.clone()))
                    }),
            )
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("confirm-payment")
                            .primary()
                            .label("Confirmar baixa")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.settle_charge(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("cancel-payment")
                            .label("Cancelar revisão")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.finance.reviewing = None;
                                this.finance.proof = None;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_receivables(&self, cx: &Context<Self>) -> impl IntoElement {
        use crate::business::finance::brl;
        let today = chrono::Local::now().date_naive();
        let summary = self.service.financial_summary(today);
        let state = self.service.state();
        if let Some(editor) = self.render_payment_correction(cx) {
            return editor;
        }
        if let Some(id) = self.finance.reviewing.as_deref()
            && let Some(charge) = state
                .charges
                .iter()
                .find(|c| c.id == id && c.payment.is_none())
        {
            return self.render_payment_review(charge, cx);
        }
        let table = WorkspaceTable([
            ("Aluno / competência", 250.),
            ("Vencimento", 105.),
            ("Valor líquido", 150.),
            ("Situação", 100.),
            ("Pagamento", 190.),
        ]);
        let rows = state.charges.iter().rev().map(|c| {
            let name = state
                .person(&c.student_id)
                .map(|e| e.name.as_str())
                .unwrap_or("Aluno indisponível");
            let payer = state.person(&c.payer_id);
            let account = state.billing_account(&c.billing_account_id);
            let id = c.id.clone();
            table.row(
                SharedString::from(id.clone()),
                [
                    v_flex()
                        .w_full()
                        .child(name.to_owned())
                        .child(small(c.description.clone()))
                        .when_some(c.origin.as_ref(), |this, o| {
                            this.child(small(o.period_label()))
                        })
                        .when_some(account, |this, a| {
                            this.child(small(format!("Conta: {}", a.name)))
                        })
                        .when_some(payer, |this, p| {
                            this.child(small(format!("Responsável na emissão: {}", p.name)))
                        }),
                    div().child(c.due.format("%d/%m/%Y").to_string()),
                    v_flex()
                        .child(brl(c.net()))
                        .child(small(format!("Desconto: {}", brl(c.discount)))),
                    div().child(match c.status(today) {
                        status @ "Paga" => Tag::success().child(status),
                        status @ "Vencida" => Tag::danger().child(status),
                        status => Tag::warning().child(status),
                    }),
                    v_flex()
                        .when_some(c.payment.as_ref(), |this, p| {
                            this.child(small(format!(
                                "{} · {}",
                                p.date.format("%d/%m/%Y"),
                                p.method
                            )))
                            .child({
                                let id = id.clone();
                                Button::new("correct-payment")
                                    .small()
                                    .label("Corrigir baixa")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.review_correction(&id, window, cx)
                                    }))
                            })
                            .when_some(
                                p.proof.as_ref(),
                                |this, _| {
                                    let id = id.clone();
                                    this.child(
                                        Button::new("save-payment-proof")
                                            .small()
                                            .label("Salvar comprovante")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.save_payment_proof(&id, window, cx)
                                            })),
                                    )
                                },
                            )
                        })
                        .when(c.payment.is_none(), |this| {
                            this.child(
                                Button::new("settle-charge")
                                    .small()
                                    .label("Revisar pagamento")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.review_payment(&id, window, cx)
                                    })),
                            )
                        }),
                ],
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
                panel("Cobranças")
                    .child(muted(
                        "Baixa manual integral. Nenhuma cobrança é enviada ao banco.",
                    ))
                    .when_else(
                        state.charges.is_empty(),
                        |this| this.child(empty_state("Nenhuma cobrança registrada.")),
                        |this| this.child(table.render("charges-table", "Cobranças", rows)),
                    ),
            )
            .children(self.render_correction_history())
            .into_any_element()
    }

    fn render_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let f = &self.form;
        let store = self.service.state();
        if store.classes.is_empty() {
            return panel("Inscrever em turma")
                .child(
                    empty_state("Cadastre uma turma antes de fazer a primeira inscrição.").child(
                        Button::new("enrollment-open-classes")
                            .primary()
                            .label("Abrir Turmas e planos")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.page = Page::Classes;
                                cx.notify();
                            })),
                    ),
                )
                .into_any_element();
        }
        let person_id = selected(&f.person, cx)
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| store.people.get(i))
            .map(|p| p.id.as_str());
        let registration = self
            .service
            .enrollment_registration(person_id, &value(&f.cpf, cx));
        let current_guardian = registration
            .and_then(|r| r.guardian_id.as_deref())
            .and_then(|id| store.person(id));
        let class = selected(&f.class, cx).and_then(|i| store.classes.get(i));
        let scheduled = class.and_then(|c| c.schedule.as_ref().map(|s| (c, s)));
        let private_limit = scheduled.and_then(|(_, s)| s.private_days_limit());
        let workshop = scheduled.and_then(|(_, s)| s.workshop_period()).is_some();
        let amount = match scheduled {
            Some((c, s)) if private_limit.is_some() => {
                let rate = format!("{} / {}", money(c.amount), s.unit());
                match value(&f.private_days, cx)
                    .parse()
                    .ok()
                    .and_then(|days| c.private_total(days))
                {
                    Some(total) => format!("{rate} · Total: {}", money(total)),
                    None => rate,
                }
            }
            Some((c, s)) => format!("{} / {}", money(c.amount), s.unit()),
            None => self
                .current_plan(cx)
                .map(|p| format!("{} / mês", money(p.amount)))
                .unwrap_or_default(),
        };

        panel("Dados da inscrição")
            .child(muted("Campos com * são obrigatórios. O cadastro será salvo neste computador."))
            .child(field("Pessoa", Select::new(&f.person).placeholder("Novo cadastro")))
            .when(selected(&f.person, cx).unwrap_or(0) == 0, |this| this.child(grid()
                .child(field("Nome completo *", Input::new(&f.name)))
                .child(field("Data de nascimento *", Input::new(&f.birth_date)))
                .child(field("CPF", Input::new(&f.cpf)))
                .child(field("Telefone", Input::new(&f.whatsapp)))
                .child(field("E-mail", Input::new(&f.email)))))
            .child(muted(if registration.is_some() {
                "A inscrição vai usar a matrícula existente."
            } else {
                "Ao salvar a primeira inscrição, o sistema cria a matrícula da pessoa."
            }))
            .child(div().mt_4().child(h3("Responsável pelo aluno")))
            .when_some(current_guardian, |this, guardian| {
                this.child(small(format!("Responsável atual: {}", guardian.name)))
            })
            .child(field("Pessoa responsável (se menor)", Select::new(&f.guardian).placeholder("Selecione uma pessoa ou cadastre")))
            .when(selected(&f.guardian, cx) == Some(1), |this| {
                this.child(f.guardian_fields.render(selected(&f.payer_mode, cx) == Some(3)))
            })
            .child(div().mt_4().child(h3("Responsável financeiro")))
            .child(muted("O responsável financeiro precisa ter CPF, e-mail e telefone. Se também for o responsável pelo aluno, escolha o mesmo responsável."))
            .child(field("Quem responde pela cobrança? *", Select::new(&f.payer_mode).placeholder("Selecione")))
            .when(selected(&f.payer_mode, cx) == Some(1), |this| this.child(
                field("Pessoa responsável *", Select::new(&f.payer_person).placeholder("Selecione uma pessoa"))
            ))
            .when(selected(&f.payer_mode, cx) == Some(2), |this| this.child(f.payer_fields.render(true)))
            .child(field("Modalidade / turma *", Select::new(&f.class).placeholder("Selecione")))
            .child(grid()
                .when(class.is_some() && scheduled.is_none(), |this| this
                    .child(field("Plano / frequência *", Select::new(&f.plan).placeholder("Selecione")))
                    .child(field("Dia(s) escolhido(s) *", Select::new(&f.days).placeholder("Selecione")))
                    .child(field("Horário / observação", Input::new(&f.schedule))))
                .when_some(scheduled, |this, (_, schedule)| this
                    .child(field(schedule.label(), readonly(format!("{} · {}", schedule.days(), schedule.hours())))))
                .when_some(private_limit, |this, limit| this
                    .child(field(&format!("Dias contratados (1 a {limit}) *"), Input::new(&f.private_days))))
                .when(workshop, |this| this
                    .child(field("Vencimento do workshop *", Input::new(&f.workshop_due)))
                    .child(field("Desconto no evento (R$)", Input::new(&f.workshop_discount))))
                .child(field("Forma de pagamento *", Select::new(&f.payment_method).placeholder("Selecione"))))
            .child(grid()
                .child(field("Valor", readonly(amount)))
                .when(class.is_some() && scheduled.is_none_or(|(_, s)| matches!(s, data::ClassSchedule::Recurring { .. })), |this| this
                    .child(field("Virada do ciclo letivo", readonly(format!("Dia {}", store.academic_cycle.start_day()))))))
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
            .when(workshop, |this| this.child(Alert::info("workshop-fee-note",
                "O sistema gera a cobrança do evento. Se esta for a primeira inscrição, a taxa de matrícula fica dispensada.")))
            .child(h_flex().gap_2().mt_4()
                .child(Button::new("enviar").primary().label("Salvar inscrição")
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))))
                .child(Button::new("limpar").label("Limpar formulário")
                    .on_click(cx.listener(|this, _, window, cx| this.reset_form(window, cx)))))
            .into_any_element()
    }

    fn render_students(&self, cx: &Context<Self>) -> impl IntoElement {
        let rows = students_with_classes(self.service.state());
        let table = WorkspaceTable([("Nome", 220.), ("Turmas", 260.), ("Telefone", 160.)]);
        let list = panel("Alunos por turma")
            .child(small(format!("{} alunos", rows.len())))
            .when_else(
                rows.is_empty(),
                |this| {
                    this.child(empty_state(
                        "Nenhum aluno inscrito em uma turma. Use Inscrever em turma para começar.",
                    ))
                },
                |this| {
                    this.child(table.render(
                        "students-table",
                        "Alunos por turma",
                        rows.iter().map(|(person, classes)| {
                            table.row(
                                SharedString::from(person.id.clone()),
                                [
                                    div().child(person.name.clone()),
                                    div().child(classes.join(", ")),
                                    div().child(person.phone.clone().unwrap_or_else(|| "—".into())),
                                ],
                            )
                        }),
                    ))
                },
            );
        v_flex()
            .gap_3()
            .child(list)
            .child(self.enrollment_list_action(cx))
    }

    fn render_admin(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.service.state();
        let entries = store.enrollment_forms();
        let indices: std::collections::HashMap<_, _> = store
            .enrollments
            .iter()
            .enumerate()
            .map(|(ix, e)| (e.id.as_str(), ix))
            .collect();
        let confirmed = entries.iter().filter(|m| m.is_confirmed()).count();
        let query = value(&self.enrollment_search, cx).to_lowercase();
        let visible: Vec<_> =
            visible_enrollments(&entries, self.enrollment_filter, &query).collect();
        let visible_count = visible.len();

        let table = WorkspaceTable([
            ("Aluno", 175.),
            ("Turma / dias", 195.),
            ("Contato", 135.),
            ("Valor", 95.),
            ("Forma prevista", 125.),
            ("Situação", 235.),
            ("Ações", 205.),
        ]);
        let rows = visible.into_iter().map(|(_, m)| {
            let ix = indices[m.id.as_str()];
            let enrollment = &store.enrollments[ix];
            let regular = store
                .classes
                .iter()
                .any(|class| class.id == enrollment.class_id && class.is_regular());
            let id = enrollment.id.clone();
            let has_charge = store
                .charges
                .iter()
                .any(|c| c.origin.as_ref().is_some_and(|o| o.enrollment_id == id));
            let confirm = !m.is_confirmed();
            let mut class_details = format!("{} · {} {}", m.plan, m.days, m.schedule);
            if let Some(days) = m.private_days {
                class_details.push_str(&format!(" · {days} dia(s) contratado(s)"));
            }
            table.row(
                SharedString::from(m.id.clone()),
                [
                    v_flex()
                        .w_full()
                        .child(m.name.clone())
                        .child(small(m.created_at.clone())),
                    v_flex()
                        .w_full()
                        .child(m.class.clone())
                        .child(small(class_details)),
                    div().child(m.whatsapp.clone()),
                    v_flex().child(money(m.amount)).when_some(
                        m.workshop_discount.filter(|d| *d > 0),
                        |this, discount| {
                            this.child(small(format!(
                                "Desconto: {}",
                                crate::business::finance::brl(discount)
                            )))
                        },
                    ),
                    div().child(m.payment_method.clone()),
                    div().child(
                        if m.is_confirmed() {
                            Tag::success()
                        } else {
                            Tag::warning()
                        }
                        .child(m.status.clone()),
                    ),
                    h_flex()
                        .gap_1()
                        .flex_wrap()
                        .child(
                            Button::new("status")
                                .small()
                                .label(if confirm {
                                    "Aprovar inscrição"
                                } else {
                                    "Voltar para análise"
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_enrollment_confirmed(ix, confirm, window, cx)
                                })),
                        )
                        .when(!has_charge, |this| {
                            this.child(
                                Button::new("excluir")
                                    .small()
                                    .danger()
                                    .label(if regular {
                                        "Cancelar inscrição"
                                    } else {
                                        "Excluir inscrição"
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.remove_entry(id.clone(), regular, window, cx)
                                    })),
                            )
                        }),
                ],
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
                panel("Inscrições em turmas")
                    .child(
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .mb_3()
                            .child(div().w(px(320.)).child(Input::new(&self.enrollment_search)))
                            .children(
                                [
                                    (EnrollmentFilter::All, "Todas"),
                                    (EnrollmentFilter::Waiting, "Aguardando"),
                                    (EnrollmentFilter::Confirmed, "Confirmadas"),
                                ]
                                .into_iter()
                                .map(|(filter, label)| {
                                    Button::new(SharedString::from(format!(
                                        "filter-{}",
                                        filter as usize
                                    )))
                                    .label(label)
                                    .toggled(self.enrollment_filter == filter)
                                    .when(self.enrollment_filter == filter, |button| {
                                        button.primary()
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.enrollment_filter = filter;
                                        cx.notify();
                                    }))
                                }),
                            ),
                    )
                    .child(small(format!(
                        "{visible_count} de {} inscrições · exportação CSV inclui todas",
                        entries.len()
                    )))
                    .when(visible_count > 0, |this| {
                        this.child(table.render("enrollments-table", "Inscrições em turmas", rows))
                    })
                    .when(!entries.is_empty() && visible_count == 0, |this| {
                        this.child(empty_state(
                            "Nenhuma inscrição encontrada. Altere a busca ou selecione Todas.",
                        ))
                    })
                    .when(entries.is_empty(), |this| {
                        this.child(empty_state("Nenhuma inscrição em turma cadastrada."))
                    }),
            )
            .child(self.enrollment_list_action(cx))
    }

    fn render_messages(&self, cx: &Context<Self>) -> impl IntoElement {
        panel("Lembretes para WhatsApp")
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

    fn save_teacher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let existing = selected(&self.teacher_person, cx)
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| self.service.state().people.get(i))
            .map(|p| p.id.clone());
        let result = self
            .service
            .register_teacher(existing.as_deref(), self.teacher_fields.person(cx));
        if self.completed(result, window, cx) {
            self.close_teacher_form(window, cx);
            window.push_notification(Notification::success("Professor cadastrado."), cx);
        }
    }

    fn close_teacher_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.teacher_form_open = false;
        self.teacher_fields.clear(window, cx);
        self.teacher_person
            .update(cx, |s, cx| s.set_selected_index(None, window, cx));
        cx.notify();
    }

    fn render_teachers(&self, cx: &Context<Self>) -> impl IntoElement {
        if self.teacher_form_open {
            return panel("Cadastrar professor")
                .child(field(
                    "Pessoa",
                    Select::new(&self.teacher_person).placeholder("Novo cadastro"),
                ))
                .when(
                    selected(&self.teacher_person, cx).unwrap_or(0) == 0,
                    |this| this.child(self.teacher_fields.render(false)),
                )
                .child(
                    h_flex()
                        .mt_3()
                        .gap_2()
                        .child(
                            Button::new("save-teacher")
                                .primary()
                                .label("Cadastrar professor")
                                .on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.save_teacher(window, cx)
                                    }),
                                ),
                        )
                        .child(Button::new("cancel-teacher").label("Cancelar").on_click(
                            cx.listener(|this, _, window, cx| this.close_teacher_form(window, cx)),
                        )),
                )
                .into_any_element();
        }
        let store = self.service.state();
        v_flex()
            .gap_3()
            .child(
                panel("Professores cadastrados")
                    .when(store.teachers.is_empty(), |this| {
                        this.child(empty_state("Nenhum professor cadastrado."))
                    })
                    .children(
                        store
                            .teachers
                            .iter()
                            .filter_map(|teacher| store.person(&teacher.person_id))
                            .map(|person| {
                                v_flex()
                                    .py_2()
                                    .border_b_1()
                                    .border_color(rgb(LINE))
                                    .child(person.name.clone())
                                    .when_some(person.email.clone(), |this, email| {
                                        this.child(small(email))
                                    })
                            }),
                    ),
            )
            .child(list_add_action(
                "add-teacher",
                "Adicionar Professor",
                cx.listener(|this, _, _, cx| {
                    this.teacher_form_open = true;
                    cx.notify();
                }),
            ))
            .into_any_element()
    }

    fn render_class_editor(&self, editor: ClassEditor, cx: &Context<Self>) -> impl IntoElement {
        let cf = &self.class_form;
        let editing = matches!(editor, ClassEditor::Edit(_));
        let kind = selected(&cf.kind, cx).unwrap_or(0);
        panel(if editing { "Editar turma" } else { "Adicionar turma" })
            .child(muted("Turmas recorrentes têm dias fixos toda semana. Turmas especiais têm horário fixo diário entre as datas inicial e final, inclusive."))
            .child(grid()
                .child(field("Nome da turma/modalidade", Input::new(&cf.name)))
                .child(field(match kind {
                    0 => "Mensalidade (R$)",
                    2 => "Valor por dia (R$)",
                    _ => "Valor do evento (R$)",
                }, Input::new(&cf.amount)))
                .child(field("Categoria", Select::new(&cf.category).placeholder("Adulto")))
                .child(field("Tipo de turma", Select::new(&cf.kind).placeholder("Recorrente")))
                .child(field("Professor (opcional)", Select::new(&cf.teacher).placeholder("Sem professor"))))
            .child(cf.schedule.render(kind != 0))
            .child(small("Cadastre o professor na seção Professores antes de vinculá-lo à turma.".into()))
            .child(h_flex().gap_2().mt_3()
                .child(Button::new("save-class").primary()
                    .label(if editing { "Salvar alterações" } else { "Cadastrar turma" })
                    .on_click(cx.listener(|this, _, window, cx| this.save_class(window, cx))))
                .child(Button::new("cancel-class").label("Cancelar")
                    .on_click(cx.listener(|this, _, window, cx| this.close_class_form(window, cx)))))
    }

    fn render_classes(&self, cx: &Context<Self>) -> impl IntoElement {
        if let Some(editor) = self.class_form.editor {
            return self.render_class_editor(editor, cx).into_any_element();
        }
        let state = self.service.state();
        let table = WorkspaceTable([("Turma", 275.), ("Valor", 220.), ("Ações", 155.)]);
        let rows = state.classes.iter().enumerate().map(|(ix, t)| {
            let cat = if t.is_for_children() {
                "Infantil"
            } else {
                "Adulto"
            };
            let teacher = t
                .teacher_id
                .as_deref()
                .and_then(|id| state.person(id))
                .map_or("Sem professor", |p| p.name.as_str());
            let schedule = t.schedule.as_ref().map_or_else(
                || "Recorrente · horário não cadastrado".to_owned(),
                |s| format!("{} · {} · {}", s.label(), s.days(), s.hours()),
            );
            let unit = t
                .schedule
                .as_ref()
                .map_or("mês (referência)", data::ClassSchedule::unit);
            table.row(
                SharedString::from(t.id.clone()),
                [
                    v_flex()
                        .w_full()
                        .child(t.name().to_string())
                        .child(small(teacher.to_string()))
                        .child(small(schedule)),
                    div().child(format!("{cat} · {} / {unit}", money(t.amount))),
                    h_flex()
                        .gap_1()
                        .child(Button::new("edit-class").small().label("Editar").on_click(
                            cx.listener(move |this, _, window, cx| this.edit_class(ix, window, cx)),
                        ))
                        .child(
                            Button::new("delete-class")
                                .small()
                                .danger()
                                .label("Excluir")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.delete_class(ix, window, cx)
                                })),
                        ),
                ],
            )
        });

        let list = panel("Turmas e valores")
            .when_else(state.classes.is_empty(), |this| {
                this.child(empty_state("Nenhuma turma cadastrada. Use Adicionar turma para começar."))
            }, |this| {
                this.child(table.render("classes-table", "Turmas e valores", rows).mt_3())
            })
            .child(Alert::info(
                "class-values-note",
                "Valores iniciais são referências editáveis, não uma tabela definitiva. Confirme os preços e horários oficiais antes de divulgar.",
            ).mt_2());
        v_flex()
            .gap_3()
            .child(self.render_academic_cycle(cx))
            .child(list)
            .child(list_add_action(
                "add-class",
                "Adicionar turma",
                cx.listener(|this, _, _, cx| {
                    this.class_form.editor = Some(ClassEditor::Add);
                    cx.notify();
                }),
            ))
            .into_any_element()
    }
}

impl MaisonApp {
    fn save_academic_cycle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start_day = value(&self.cycle_start_day, cx).parse().unwrap_or_default();
        let result = data::AcademicCycle::new(start_day)
            .and_then(|cycle| self.service.set_academic_cycle(cycle));
        match result {
            Ok(()) => window.push_notification(Notification::success("Ciclo letivo salvo."), cx),
            Err(error) => window.push_notification(Notification::error(error.to_string()), cx),
        };
        cx.notify();
    }

    fn render_academic_cycle(&self, cx: &Context<Self>) -> impl IntoElement {
        let cycle = self.service.state().academic_cycle;
        let period = cycle.period(chrono::Local::now().date_naive());
        panel("Ciclo letivo das turmas recorrentes")
            .child(muted("O dia da virada inicia um novo ciclo. Alterar o ciclo não muda cobranças existentes."))
            .when_some(period, |this, (start, next)| {
                this.child(small(format!(
                    "Início do ciclo atual: {} · Próxima virada: {}",
                    start.format("%d/%m/%Y"),
                    next.format("%d/%m/%Y")
                )))
            })
            .child(h_flex().items_end().gap_2().flex_wrap()
                .child(field("Dia de início (1 a 28)", Input::new(&self.cycle_start_day)))
                .child(Button::new("save-academic-cycle")
                    .label("Salvar ciclo letivo")
                    .on_click(cx.listener(|this, _, window, cx| this.save_academic_cycle(window, cx)))))
    }
}

impl MaisonApp {
    fn render_settings(&self, cx: &Context<Self>) -> impl IntoElement {
        let current = self.service.state().trial_price_cents;
        panel("Preço da aula experimental")
            .child(muted("Defina o preço fixo da experimental. O cadastro de aulas experimentais ainda não está disponível."))
            .child(small(current.map_or_else(
                || "Preço ainda não configurado".into(),
                |price| format!("Preço salvo: {}", crate::business::finance::brl(price)),
            )))
            .child(field("Preço (R$) *", Input::new(&self.trial_price)))
            .child(h_flex().justify_end().child(
                Button::new("save-trial-price").primary().label("Salvar preço")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let result = crate::business::finance::cents(&value(&this.trial_price, cx))
                            .and_then(|price| this.service.set_trial_price(price));
                        match result {
                            Ok(()) => window.push_notification(Notification::success("Preço da experimental salvo."), cx),
                            Err(error) => window.push_notification(Notification::warning(error.to_string()), cx),
                        };
                        cx.notify();
                    })),
            ))
    }
}

impl Render for MaisonApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.page {
            Page::Dashboard => self.render_dashboard(window, cx).into_any_element(),
            Page::NewEnrollment => self.render_form(cx).into_any_element(),
            Page::Enrollments => self.render_admin(cx).into_any_element(),
            Page::Students => self.render_students(cx).into_any_element(),
            Page::Classes => self.render_classes(cx).into_any_element(),
            Page::Receivables => self.render_receivables(cx).into_any_element(),
            Page::Accounts => self.render_billing_accounts(cx).into_any_element(),
            Page::Contacts => self.render_billing_contacts(cx).into_any_element(),
            Page::Teachers => self.render_teachers(cx).into_any_element(),
            Page::Messages => self.render_messages(cx).into_any_element(),
            Page::Settings => self.render_settings(cx).into_any_element(),
        };
        let sidebar = v_flex()
            .w(px(224.))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(CREAM))
            .text_color(rgb(MUTED))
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
                            .text_color(rgb(INK))
                            .child("Maison Lumière"),
                    )
                    .child(div().text_xs().child("Gestão administrativa")),
            )
            .child(
                v_flex()
                    .id("sidebar-navigation")
                    .p_3()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(Page::NAVIGATION.map(|page| self.nav_button(page, cx))),
            )
            .child(
                v_flex()
                    .p_4()
                    .gap_1()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .child(div().text_xs().child("Base local"))
                    .child(div().text_xs().child("Dados neste computador"))
                    .child(
                        div()
                            .text_xs()
                            .child(format!("Versão {}", env!("CARGO_PKG_VERSION"))),
                    ),
            );
        let toolbar = h_flex()
            .justify_between()
            .flex_wrap()
            .gap_3()
            .px_5()
            .py_4()
            .bg(rgb(if self.page == Page::Dashboard {
                CREAM
            } else {
                0xffffff
            }))
            .when(self.page != Page::Dashboard, |this| this.border_b_1())
            .border_color(rgb(LINE))
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(24.))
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
                    .when(self.page == Page::NewEnrollment, |this| {
                        this.child(
                            Button::new("back-enrollments")
                                .label(if self.enrollment_return == Page::Students {
                                    "Voltar para alunos"
                                } else {
                                    "Voltar para matrículas"
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.close_enrollment(window, cx);
                                })),
                        )
                    }),
            );
        v_flex()
            .track_focus(&self.focus_handle)
            .key_context("Maison")
            .on_action(cx.listener(|this, _: &NewEnrollment, _, cx| {
                this.open_enrollment(cx);
            }))
            .on_action(cx.listener(|this, _: &OpenEnrollments, _, cx| {
                this.page = Page::Enrollments;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenFinance, _, cx| {
                this.page = Page::Receivables;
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
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scrollbar()
                                .id(("workspace", self.page as usize))
                                .child(v_flex().w_full().p_5().child(content)),
                        ),
                    ),
            )
            .child(
                StatusBar::new()
                    .px_4()
                    .py_2()
                    .left(format!(
                        "{} matrículas · {} turmas",
                        self.service.state().registrations.len(),
                        self.service.state().classes.len()
                    ))
                    .right("Ctrl+N: inscrever em turma"),
            )
    }
}

impl MaisonApp {
    fn enrollment_list_action(&self, cx: &Context<Self>) -> Div {
        list_add_action(
            "new-enrollment",
            "Inscrever em turma",
            cx.listener(|this, _, _, cx| this.open_enrollment(cx)),
        )
    }

    fn open_enrollment(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::NewEnrollment {
            self.enrollment_return = if self.page == Page::Students {
                Page::Students
            } else {
                Page::Enrollments
            };
            self.page = Page::NewEnrollment;
            cx.notify();
        }
    }

    fn nav_button(&self, page: Page, cx: &Context<Self>) -> impl IntoElement {
        sidebar_row(
            SharedString::from(format!("nav-{}", page as usize)),
            page.title(),
            self.page == page
                || (self.page == Page::NewEnrollment && page == self.enrollment_return),
            cx,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.page = page;
            cx.notify();
        }))
    }
}

// ---------- blocos visuais ----------

fn students_with_classes(store: &Store) -> Vec<(&data::Person, Vec<&str>)> {
    use std::collections::HashMap;

    let classes: HashMap<_, _> = store
        .classes
        .iter()
        .map(|class| (class.id.as_str(), class.name()))
        .collect();
    let mut by_student: HashMap<&str, Vec<&str>> = HashMap::new();
    for enrollment in &store.enrollments {
        if !enrollment.is_active() {
            continue;
        }
        if let Some(&class) = classes.get(enrollment.class_id.as_str()) {
            by_student
                .entry(&enrollment.student_id)
                .or_default()
                .push(class);
        }
    }
    let mut rows: Vec<_> = store
        .people
        .iter()
        .filter_map(|person| {
            let mut classes = by_student.remove(person.id.as_str())?;
            classes.sort_unstable();
            classes.dedup();
            Some((person, classes))
        })
        .collect();
    rows.sort_by_cached_key(|(person, _)| person.name.to_lowercase());
    rows
}

fn sidebar_row(id: SharedString, title: &'static str, selected: bool, cx: &App) -> Button {
    // Configure the variant; Button already registers the GPUI hover style.
    let style = ButtonCustomVariant::new(cx)
        .foreground(rgb(if selected { PLUM_DARK } else { INK }).into())
        .hover(rgb(0xeae5f0).into())
        .active(rgb(NAV_SELECTION).into());
    Button::new(id)
        .custom(style)
        .cursor_pointer()
        .w_full()
        .accessibility_label(title)
        .child(
            div()
                .w_full()
                .text_left()
                .when(selected, |text| text.font_weight(FontWeight::SEMIBOLD))
                .child(title),
        )
        .when(selected, |button| button.bg(rgb(NAV_SELECTION)))
}

fn person_labels(store: &Store) -> Vec<SharedString> {
    std::iter::once(SharedString::from("Novo cadastro"))
        .chain(store.people.iter().map(person_label))
        .collect()
}

fn guardian_labels(store: &Store) -> Vec<SharedString> {
    strs(&["Manter atual ou não informar", "Cadastrar novo responsável"])
        .into_iter()
        .chain(store.people.iter().map(person_label))
        .collect()
}

fn teacher_options(store: &Store) -> SearchableVec<TeacherOption> {
    SearchableVec::new(
        std::iter::once(TeacherOption {
            label: "Sem professor".into(),
            person_id: None,
        })
        .chain(
            store
                .teachers
                .iter()
                .filter_map(|teacher| store.person(&teacher.person_id))
                .map(|p| TeacherOption {
                    label: person_label(p),
                    person_id: Some(p.id.clone()),
                }),
        )
        .collect::<Vec<_>>(),
    )
}

fn person_label(p: &data::Person) -> SharedString {
    format!("{} · {}", p.name, p.id.chars().take(8).collect::<String>()).into()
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
        .child(small(label.to_string()))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(22.))
                .text_color(rgb(PLUM_DARK))
                .child(value),
        )
}

fn matches_search(query: &str, fields: &[&str]) -> bool {
    query.split_whitespace().all(|word| {
        fields
            .iter()
            .any(|field| field.to_lowercase().contains(word))
    })
}

fn visible_enrollments<'a>(
    entries: &'a [EnrollmentForm],
    filter: EnrollmentFilter,
    query: &'a str,
) -> impl Iterator<Item = (usize, &'a EnrollmentForm)> {
    // Enumerate before filtering: row actions use the index in the service.
    entries.iter().enumerate().filter(move |(_, entry)| {
        filter.matches(entry.is_confirmed())
            && matches_search(query, &[&entry.name, &entry.class, &entry.whatsapp])
    })
}

#[cfg(test)]
mod workspace_tests {
    #[test]
    fn student_list_only_includes_people_with_class_enrollments_once() {
        use super::{data, students_with_classes};

        let ballet = data::Class::new("Ballet".into(), 100., "adulto".into());
        let jazz = data::Class::new("Jazz".into(), 100., "adulto".into());
        let store = data::Store {
            people: [("student", "Ana"), ("withdrawn", "Bia"), ("other", "Caio")]
                .map(|(id, name)| data::Person {
                    id: id.into(),
                    name: name.into(),
                    ..Default::default()
                })
                .into(),
            registrations: ["student", "withdrawn"]
                .map(|id| data::StudentRegistration {
                    person_id: id.into(),
                    guardian_id: None,
                    registered_at: String::new(),
                    fee_cents: None,
                })
                .into(),
            enrollments: [&jazz, &ballet]
                .map(|class| data::ClassEnrollment {
                    id: class.id.clone(),
                    student_id: "student".into(),
                    class_id: class.id.clone(),
                    details: Default::default(),
                })
                .into(),
            classes: vec![ballet, jazz],
            ..Default::default()
        };
        let rows = students_with_classes(&store);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0.name, "Ana");
        assert_eq!(rows[0].1, ["Ballet", "Jazz"]);
    }

    use super::{EnrollmentFilter, PHONE_DEFAULT, PHONE_MASK, matches_search, phone_value};
    use gpui_kit::component::input::MaskPattern;

    #[test]
    fn phone_input_formats_mobile_numbers_and_ignores_an_untouched_ddd() {
        let mask = MaskPattern::new(PHONE_MASK);
        assert_eq!(mask.mask("98912345678").as_str(), "(98) 91234-5678");
        assert_eq!(mask.mask("11912345678").as_str(), "(11) 91234-5678");
        assert_eq!(phone_value(PHONE_DEFAULT), "");
        assert_eq!(phone_value("(98) 91234-5678"), "98912345678");
    }

    #[test]
    fn search_matches_words_across_fields() {
        let fields = ["Ana Silva", "Ballet Adulto", "(11) 99999-1234"];
        assert!(matches_search("", &fields));
        assert!(matches_search("  ana   ballet  ", &fields));
        assert!(matches_search("silva 1234", &fields));
        assert!(!matches_search("ana infantil", &fields));
    }

    #[test]
    fn status_filters_partition_enrollments() {
        for confirmed in [true, false] {
            assert!(EnrollmentFilter::All.matches(confirmed));
            assert_eq!(EnrollmentFilter::Confirmed.matches(confirmed), confirmed);
            assert_eq!(EnrollmentFilter::Waiting.matches(confirmed), !confirmed);
        }
    }

    #[test]
    fn filtered_enrollment_rows_keep_their_service_index() {
        use super::{EnrollmentForm, data, visible_enrollments};

        let entries = [
            ("Ana", "Ballet", data::STATUS_CONFIRMED),
            ("Bia", "Jazz", data::STATUS_PENDING),
            ("Caio", "Ballet", data::STATUS_PENDING),
        ]
        .map(|(name, class, status)| EnrollmentForm {
            name: name.into(),
            class: class.into(),
            status: status.into(),
            ..Default::default()
        });

        let rows: Vec<_> = visible_enrollments(&entries, EnrollmentFilter::Waiting, "ballet")
            .map(|(index, entry)| (index, entry.name.as_str()))
            .collect();
        assert_eq!(rows, [(2, "Caio")]);
    }

    #[test]
    fn contact_search_supports_email_and_missing_contacts() {
        assert!(matches_search(
            "ana example",
            &["Ana", "ANA@example.com", ""]
        ));
        assert!(matches_search("1234", &["Ana", "", "99999-1234"]));
        assert!(matches_search("", &["Ana", "", ""]));
        assert!(!matches_search("example", &["Ana", "", ""]));
    }
}

/// Aplica a paleta Maison aos componentes do Kit.
pub fn apply_brand_theme(cx: &mut App) {
    use gpui_kit::component::Theme;
    Theme::update(cx, |t| {
        let plum: Hsla = rgb(PLUM_DARK).into();
        let plum_dark: Hsla = rgb(0x50366e).into();
        let white: Hsla = rgb(0xffffff).into();
        t.font_family = "Segoe UI".into();
        t.foreground = rgb(INK).into();
        t.muted_foreground = rgb(MUTED).into();
        t.border = rgb(LINE).into();
        t.group_box_foreground = t.foreground;
        t.table = white;
        t.table_head = rgb(STAT_BG).into();
        t.table_head_foreground = t.foreground;
        t.table_row_border = t.border;
        t.status_bar = white;
        t.status_bar_border = t.border;
        t.scrollbar_mode = ScrollbarMode::Always;
        t.warning_foreground = rgb(0x332300).into();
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
