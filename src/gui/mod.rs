//! Backoffice desktop: navegação persistente e áreas de trabalho independentes.

pub mod setup;

use gpui_kit::component::button::{
    Button, ButtonCustomVariant, ButtonRounded, ButtonVariants as _,
};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::{IndexPath, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::business::{
    EnrollmentPayer, Service,
    models::{self as data, Class, EnrollmentForm, Plan, Store, money},
};

type Items = SearchableVec<SharedString>;
type Sel = Entity<SelectState<Items>>;

// Superfícies neutras de backoffice; roxo reservado para ações e seleção.
const INK: u32 = 0x202938;
const MUTED: u32 = 0x596579;
const PLUM_DARK: u32 = 0x624782;
const CREAM: u32 = 0xf2f4f7;
const LINE: u32 = 0xdce1e8;
const STAT_BG: u32 = 0xf4f6f9;
const NAV_BG: u32 = 0x202637;
const NAV_TEXT: u32 = 0xd7deeb;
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
    payer_mode: Sel,
    payer_person: Sel,
    payer_fields: PersonFields,
    name: Entity<InputState>,
    birth_date: Entity<InputState>,
    cpf: Entity<InputState>,
    whatsapp: Entity<InputState>,
    email: Entity<InputState>,
    guardian: Entity<InputState>,
    schedule: Entity<InputState>,
    private_days: Entity<InputState>,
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
    teacher: Entity<SelectState<SearchableVec<TeacherOption>>>,
    kind: Sel,
    schedule: ScheduleFields,
    editing: Option<usize>,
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
    Enrollments,
    Students,
    NewEnrollment,
    Receivables,
    NewCharge,
    Accounts,
    Contacts,
    Teachers,
    Classes,
    Messages,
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
    const NAVIGATION: [Self; 9] = [
        Self::Enrollments,
        Self::Students,
        Self::Receivables,
        Self::NewCharge,
        Self::Accounts,
        Self::Contacts,
        Self::Teachers,
        Self::Classes,
        Self::Messages,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Enrollments => "Matrículas",
            Self::Students => "Alunos",
            Self::NewEnrollment => "Nova matrícula",
            Self::Receivables => "Cobranças e pagamentos",
            Self::NewCharge => "Nova cobrança",
            Self::Accounts => "Contas de cobrança",
            Self::Contacts => "Pessoas",
            Self::Teachers => "Professores",
            Self::Classes => "Turmas e planos",
            Self::Messages => "Mensagens",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Enrollments => "Consulte os cadastros e acompanhe a confirmação das vagas.",
            Self::Students => "Consulte os alunos inscritos em pelo menos uma turma.",
            Self::NewEnrollment => "Cadastre os dados da aluna e as condições da matrícula.",
            Self::Receivables => "Acompanhe vencimentos e registre pagamentos.",
            Self::NewCharge => "Cadastre mensalidades e outras cobranças.",
            Self::Accounts => "Gerencie contas, responsáveis e participantes.",
            Self::Contacts => "Consulte e atualize os contatos das pessoas cadastradas.",
            Self::Teachers => "Cadastre professores novos ou vincule pessoas já cadastradas.",
            Self::Classes => "Organize as turmas e vincule seus professores.",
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
    enrollment_return: Page,
    enrollment_search: Entity<InputState>,
    enrollment_filter: EnrollmentFilter,
    contact_search: Entity<InputState>,
    contact_editor_open: bool,
    form: Form,
    class_form: ClassForm,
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
    student: Sel,
    contact_person: Sel,
    contact_name: Entity<InputState>,
    contact_cpf: Entity<InputState>,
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

struct PersonFields {
    name: Entity<InputState>,
    cpf: Entity<InputState>,
    email: Entity<InputState>,
    phone: Entity<InputState>,
}

impl PersonFields {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            name: input(window, cx, ""),
            cpf: masked(window, cx, "999.999.999-99"),
            email: input(window, cx, ""),
            phone: phone_input(window, cx),
        }
    }

    fn person(&self, cx: &App) -> data::Person {
        data::Person {
            name: value(&self.name, cx),
            cpf: Some(value(&self.cpf, cx)),
            email: Some(value(&self.email, cx)),
            phone: Some(phone_value(&value(&self.phone, cx))),
            ..Default::default()
        }
    }

    fn render(&self, required: bool) -> Div {
        grid()
            .child(field("Nome completo *", Input::new(&self.name)))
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
        for field in [&self.name, &self.cpf, &self.email] {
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
            student: select(window, cx, student_labels(store)),
            contact_person: select(window, cx, person_labels(store)),
            contact_name: input(window, cx, ""),
            contact_cpf: input(window, cx, "000.000.000-00"),
            contact_email: input(window, cx, ""),
            contact_phone: phone_input(window, cx),
            account: select(window, cx, account_labels(store)),
            account_name: input(window, cx, "Ex.: Família Silva"),
            account_owner: select(window, cx, people.clone()),
            account_person: select(window, cx, people.clone()),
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
            payer_mode: select(
                window,
                cx,
                strs(&[
                    "O próprio aluno",
                    "Outra pessoa já cadastrada",
                    "Cadastrar novo responsável",
                ]),
            ),
            payer_person: select(window, cx, people),
            payer_fields: PersonFields::new(window, cx),
            name: input(window, cx, ""),
            birth_date: masked(window, cx, "99/99/9999"),
            cpf: masked(window, cx, "999.999.999-99"),
            whatsapp: phone_input(window, cx),
            email: input(window, cx, ""),
            guardian: input(window, cx, ""),
            schedule: input(window, cx, "Ex.: turma das 17h"),
            private_days: input(window, cx, "Ex.: 3"),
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
            editing: None,
        };

        let enrollment_search = input(window, cx, "Buscar por nome, turma ou contato");
        let contact_search = input(window, cx, "Buscar por nome, e-mail ou telefone");
        let teacher_person = select(window, cx, person_labels(store));
        let subs = vec![
            cx.observe(&enrollment_search, |_, _, cx| cx.notify()),
            cx.observe(&contact_search, |_, _, cx| cx.notify()),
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
                &finance.account,
                &finance.account_person,
                &finance.student,
                &form.payer_mode,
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
            page: Page::Enrollments,
            enrollment_return: Page::Enrollments,
            enrollment_search,
            enrollment_filter: EnrollmentFilter::All,
            contact_search,
            contact_editor_open: false,
            form,
            class_form,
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
            (&self.form.payer_person, people.clone()),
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

        let mut item = EnrollmentForm {
            id: String::new(),
            name,
            birth_date,
            cpf: value(&f.cpf, cx),
            whatsapp,
            email: value(&f.email, cx),
            guardian: value(&f.guardian, cx),
            class: class.name().to_string(),
            plan: plan.map(|p| p.label).unwrap_or_default(),
            days: days.unwrap_or_default(),
            schedule: value(&f.schedule, cx),
            private_days,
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
            item.guardian.clear();
        }
        let payer = match selected(&f.payer_mode, cx) {
            Some(0) => Some(EnrollmentPayer::Student),
            Some(1) => selected(&f.payer_person, cx)
                .and_then(|i| self.service.state().people.get(i))
                .map(|p| EnrollmentPayer::Existing(p.id.clone())),
            Some(2) => Some(EnrollmentPayer::New(f.payer_fields.person(cx))),
            _ => None,
        };
        let Some(payer) = payer else {
            window.push_notification(
                Notification::warning("Selecione o responsável financeiro."),
                cx,
            );
            return;
        };
        let result = self
            .service
            .enroll_with_billing(item, &class.id, person.as_deref(), payer);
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
            &f.email,
            &f.guardian,
            &f.schedule,
        ] {
            i.update(cx, |s, cx| s.set_value("", window, cx));
        }
        f.whatsapp
            .update(cx, |s, cx| s.set_value(PHONE_DEFAULT, window, cx));
        f.notes.update(cx, |s, cx| s.set_value("", window, cx));
        f.payer_fields.clear(window, cx);
        for s in [
            &f.person,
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

    fn cancel_class_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cf = &mut self.class_form;
        cf.editing = None;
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
        self.confirm("Excluir turma?", window, cx, move |this, window, cx| {
            let result = this.service.delete_class(ix);
            if this.completed(result, window, cx) {
                match this.class_form.editing {
                    Some(i) if i == ix => this.cancel_class_edit(window, cx),
                    Some(i) if i > ix => this.class_form.editing = Some(i - 1),
                    _ => {}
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
        panel()
            .child(h3("Pessoas cadastradas"))
            .child(muted(
                "Consulte ou edite os dados existentes. Novos cadastros começam em Nova matrícula ou Professores.",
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
            .child(
                div().id("contacts-table").overflow_x_scroll().child(
                    v_flex()
                        .min_w(px(850.))
                        .child(
                            h_flex()
                                .py_2()
                                .gap_3()
                                .bg(rgb(STAT_BG))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(div().w(px(240.)).flex_shrink_0().child("Nome"))
                                .child(div().w(px(260.)).flex_shrink_0().child("E-mail"))
                                .child(div().w(px(180.)).flex_shrink_0().child("Telefone"))
                                .child(div().flex_1().child("Ações")),
                        )
                        .children(visible.iter().enumerate().map(|(index, person)| {
                            let id = person.id.clone();
                            h_flex()
                                .py_2()
                                .gap_3()
                                .border_b_1()
                                .border_color(rgb(LINE))
                                .when(index % 2 == 1, |row| row.bg(rgb(0xfafbfd)))
                                .child(div().w(px(240.)).flex_shrink_0().child(person.name.clone()))
                                .child(
                                    div()
                                        .w(px(260.))
                                        .flex_shrink_0()
                                        .child(person.email.clone().unwrap_or_else(|| "—".into())),
                                )
                                .child(
                                    div()
                                        .w(px(180.))
                                        .flex_shrink_0()
                                        .child(person.phone.clone().unwrap_or_else(|| "—".into())),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("edit-contact-{id}")))
                                        .label("Editar")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_contact_editor(&id, window, cx);
                                        })),
                                )
                        })),
                ),
            )
            .when(visible.is_empty(), |this| {
                this.child(div().py_6().child(muted(if people.is_empty() {
                    "Nenhuma pessoa cadastrada. Comece em Nova matrícula ou Professores."
                } else {
                    "Nenhuma pessoa encontrada. Altere ou limpe a busca."
                })))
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
        panel()
            .child(h3("Editar pessoa"))
            .child(muted(
                "O responsável por uma conta de cobrança precisa ter CPF, e-mail e telefone.",
            ))
            .child(
                grid()
                    .child(field("Nome", Input::new(&self.finance.contact_name)))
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
                let owner = state.person(&account.responsible_id);
                let owner_name = owner.map(|p| p.name.as_str()).unwrap_or("Indisponível");
                let members: Vec<_> = state.billing_account_members.iter()
                    .filter(|m| m.account_id == account.id)
                    .filter_map(|m| state.person(&m.person_id))
                    .map(|p| p.name.as_str())
                    .collect();
                this.child(small(format!("Responsável: {owner_name}")))
                    .when_some(owner, |this, person| this.child(small(if person.cpf.is_some() {
                        "CPF cadastrado"
                    } else {
                        "CPF obrigatório para novas cobranças. Edite o responsável em Pessoas."
                    }.into())))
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

    fn render_receivables(&self, cx: &Context<Self>) -> impl IntoElement {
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
                .child(div().w(px(80.)).flex_shrink_0().child(status_badge(
                    c.status(today),
                    match c.status(today) {
                        "Paga" => (OK_BG, OK_FG),
                        "Vencida" => (0xfcebed, 0x9c3044),
                        _ => (NOTE_BG, NOTE_FG),
                    },
                )))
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
            .when(self.page == Page::NewCharge, |this| {
                this.child(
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
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.add_charge(window, cx)
                                    })),
                            ),
                        ),
                )
            })
            .when(self.page == Page::Receivables, |this| {
                this.child(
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
                                        .bg(rgb(STAT_BG))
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
            })
    }

    fn render_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let f = &self.form;
        let class = selected(&f.class, cx).and_then(|i| self.service.state().classes.get(i));
        let scheduled = class.and_then(|c| c.schedule.as_ref().map(|s| (c, s)));
        let private_limit = scheduled.and_then(|(_, s)| s.private_days_limit());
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
            .child(div().mt_4().child(h3("Responsável financeiro")))
            .child(muted("O responsável precisa ter CPF, e-mail e telefone. Se for o próprio aluno, serão usados os dados da ficha ou do cadastro selecionado."))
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
                .child(field("Forma de pagamento *", Select::new(&f.payment_method).placeholder("Selecione"))))
            .child(grid()
                .child(field("Valor", readonly(amount)))
                .child(field("Taxa única para novos alunos", readonly(money(data::REGISTRATION_FEE))))
                .when(class.is_some() && scheduled.is_none_or(|(_, s)| matches!(s, data::ClassSchedule::Recurring { .. })), |this| this
                    .child(field("Aula experimental", readonly(money(data::TRIAL_CLASS_FEE))))
                    .child(field("Vencimento mensal", readonly("Todo dia 10".into())))))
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
                "A taxa de matrícula de {} é devida uma única vez, ao se tornar aluno. A inscrição na turma exige o aceite do contrato.",
                money(data::REGISTRATION_FEE)
            )))
            .when(class.is_some() && scheduled.is_none_or(|(_, s)| matches!(s, data::ClassSchedule::Recurring { .. })), |this| this.child(note(format!(
                "Aula experimental: {}, com crédito integral na primeira mensalidade se a matrícula for efetivada em até 5 dias corridos.",
                money(data::TRIAL_CLASS_FEE)
            ))))
            .child(h_flex().gap_2().mt_4()
                .child(Button::new("enviar").primary().label("Salvar inscrição")
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))))
                .child(Button::new("limpar").label("Limpar formulário")
                    .on_click(cx.listener(|this, _, window, cx| this.reset_form(window, cx)))))
            .when_some(f.feedback.clone(), |this, msg| {
                this.child(div().mt_3().p_3().rounded_lg().bg(rgb(OK_BG)).text_color(rgb(OK_FG)).child(msg))
            })
    }

    fn render_students(&self) -> impl IntoElement {
        let rows = students_with_classes(self.service.state());
        panel()
            .child(h3("Alunos por turma"))
            .child(small(format!("{} alunos", rows.len())))
            .child(
                div().id("students-table").overflow_x_scroll().child(
                    v_flex()
                        .min_w(px(690.))
                        .child(
                            student_row("Nome", "Turmas", "Telefone")
                                .bg(rgb(STAT_BG))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .children(rows.iter().enumerate().map(|(index, (person, classes))| {
                            student_row(
                                &person.name,
                                classes.join(", "),
                                person.phone.as_deref().unwrap_or("—"),
                            )
                            .when(index % 2 == 1, |row| row.bg(rgb(0xfafbfd)))
                        })),
                ),
            )
            .when(rows.is_empty(), |this| {
                this.child(div().py_6().child(muted(
                    "Nenhum aluno inscrito em uma turma. Use Cadastrar novo aluno para começar.",
                )))
            })
    }

    fn render_admin(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = self.service.state().enrollment_forms();
        let confirmed = entries.iter().filter(|m| m.is_confirmed()).count();
        let query = value(&self.enrollment_search, cx).to_lowercase();
        // Keep original indices: actions address the service's unfiltered list.
        let visible: Vec<_> = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                self.enrollment_filter.matches(entry.is_confirmed())
                    && matches_search(&query, &[&entry.name, &entry.class, &entry.whatsapp])
            })
            .collect();
        let visible_count = visible.len();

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
        let rows = visible.into_iter().map(|(ix, m)| {
            let mut class_details = format!("{} · {} {}", m.plan, m.days, m.schedule);
            if let Some(days) = m.private_days {
                class_details.push_str(&format!(" · {days} dia(s) contratado(s)"));
            }
            table_row(false)
                .when(ix % 2 == 1, |row| row.bg(rgb(0xfafbfd)))
                .child(
                    cell(0)
                        .child(m.name.clone())
                        .child(small(m.created_at.clone())),
                )
                .child(cell(1).child(m.class.clone()).child(small(class_details)))
                .child(cell(2).child(m.whatsapp.clone()))
                .child(cell(3).child(money(m.amount)))
                .child(cell(4).child(m.payment_method.clone()))
                .child(cell(5).child(status_badge(
                    &m.status,
                    if m.is_confirmed() {
                        (OK_BG, OK_FG)
                    } else {
                        (NOTE_BG, NOTE_FG)
                    },
                )))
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
                    .child(
                        div()
                            .id("enrollments-table")
                            .overflow_x_scroll()
                            .child(v_flex().min_w(px(1120.)).child(header).children(rows)),
                    )
                    .when(!entries.is_empty() && visible_count == 0, |this| {
                        this.child(div().py_6().child(muted(
                            "Nenhuma inscrição encontrada. Altere a busca ou selecione Todas.",
                        )))
                    })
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
                                            this.open_enrollment(cx);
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

    fn save_teacher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let existing = selected(&self.teacher_person, cx)
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| self.service.state().people.get(i))
            .map(|p| p.id.clone());
        let result = self
            .service
            .register_teacher(existing.as_deref(), self.teacher_fields.person(cx));
        if self.completed(result, window, cx) {
            self.teacher_fields.clear(window, cx);
            self.teacher_person
                .update(cx, |s, cx| s.set_selected_index(None, window, cx));
            window.push_notification(Notification::success("Professor cadastrado."), cx);
        }
    }

    fn render_teachers(&self, cx: &Context<Self>) -> impl IntoElement {
        let store = self.service.state();
        v_flex()
            .gap_3()
            .child(
                panel()
                    .child(h3("Cadastrar professor"))
                    .child(field(
                        "Pessoa",
                        Select::new(&self.teacher_person).placeholder("Novo cadastro"),
                    ))
                    .when(
                        selected(&self.teacher_person, cx).unwrap_or(0) == 0,
                        |this| this.child(self.teacher_fields.render(false)),
                    )
                    .child(
                        h_flex().mt_3().child(
                            Button::new("save-teacher")
                                .primary()
                                .label("Cadastrar professor")
                                .on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.save_teacher(window, cx)
                                    }),
                                ),
                        ),
                    ),
            )
            .child(
                panel()
                    .child(h3("Professores cadastrados"))
                    .when(store.teachers.is_empty(), |this| {
                        this.child(muted("Nenhum professor cadastrado."))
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
    }

    fn render_classes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cf = &self.class_form;
        let editing = cf.editing.is_some();
        let kind = selected(&cf.kind, cx).unwrap_or(0);
        let state = self.service.state();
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
            h_flex()
                .py_2()
                .gap_2()
                .border_b_1()
                .border_color(rgb(LINE))
                .child(
                    v_flex()
                        .flex_1()
                        .child(t.name().to_string())
                        .child(small(teacher.to_string()))
                        .child(small(schedule)),
                )
                .child(
                    div()
                        .w(px(260.))
                        .child(format!("{cat} · {} / {unit}", money(t.amount))),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .w(px(180.))
                        .child(Button::new(("edit", ix)).label("Editar").on_click(
                            cx.listener(move |this, _, window, cx| this.edit_class(ix, window, cx)),
                        ))
                        .child(Button::new(("del", ix)).danger().label("Excluir").on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.delete_class(ix, window, cx)
                            }),
                        )),
                )
        });

        panel()
            .child(h2("Turmas e valores"))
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
                .child(Button::new("addclass").primary()
                    .label(if editing { "Salvar alterações" } else { "Adicionar turma" })
                    .on_click(cx.listener(|this, _, window, cx| this.save_class(window, cx))))
                .when(editing, |this| this.child(Button::new("cancel-edit").label("Cancelar edição")
                    .on_click(cx.listener(|this, _, window, cx| this.cancel_class_edit(window, cx))))))
            .child(v_flex().mt_4()
                .child(h_flex().py_2().gap_2().border_b_1().border_color(rgb(LINE)).text_color(rgb(PLUM_DARK)).font_weight(FontWeight::BOLD)
                    .child(div().flex_1().child("Turma"))
                    .child(div().w(px(260.)).child("Valor"))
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
            Page::Students => self.render_students().into_any_element(),
            Page::Classes => self.render_classes(cx).into_any_element(),
            Page::Receivables | Page::NewCharge => self.render_receivables(cx).into_any_element(),
            Page::Accounts => self.render_billing_accounts(cx).into_any_element(),
            Page::Contacts => self.render_billing_contacts(cx).into_any_element(),
            Page::Teachers => self.render_teachers(cx).into_any_element(),
            Page::Messages => self.render_messages(cx).into_any_element(),
        };
        let sidebar = v_flex()
            .w(px(224.))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(NAV_BG))
            .text_color(rgb(NAV_TEXT))
            .border_r_1()
            .border_color(rgb(NAV_BG))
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
                            .text_color(rgb(0xffffff))
                            .child("Maison Lumière"),
                    )
                    .child(div().text_xs().child("GESTÃO ADMINISTRATIVA")),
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
                    .child(div().text_xs().child("BASE LOCAL"))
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
            .bg(rgb(0xffffff))
            .border_b_1()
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
                    .when(self.page == Page::Enrollments, |this| {
                        this.child(
                            Button::new("new-enrollment")
                                .primary()
                                .label("+ Nova matrícula")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_enrollment(cx);
                                })),
                        )
                    })
                    .when(self.page == Page::NewEnrollment, |this| {
                        this.child(
                            Button::new("back-enrollments")
                                .label(if self.enrollment_return == Page::Students {
                                    "Voltar para alunos"
                                } else {
                                    "Voltar para matrículas"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.page = this.enrollment_return;
                                    cx.notify();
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
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(toolbar)
                            .child(
                                div()
                                    .id(("workspace", self.page as usize))
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .child(v_flex().w_full().p_5().child(content)),
                            )
                            .when(self.page == Page::Students, |this| {
                                this.child(
                                    h_flex()
                                        .flex_shrink_0()
                                        .justify_end()
                                        .px_5()
                                        .py_3()
                                        .border_t_1()
                                        .border_color(rgb(LINE))
                                        .bg(rgb(0xffffff))
                                        .child(
                                            Button::new("new-student")
                                                .primary()
                                                .label("Cadastrar novo aluno")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.open_enrollment(cx)
                                                })),
                                        ),
                                )
                            }),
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

fn student_row(name: &str, classes: impl Into<SharedString>, phone: &str) -> Div {
    h_flex()
        .gap_3()
        .px_2()
        .py_2()
        .border_b_1()
        .border_color(rgb(LINE))
        .child(div().w(px(230.)).flex_shrink_0().child(name.to_owned()))
        .child(div().flex_1().min_w_0().child(classes.into()))
        .child(div().w(px(150.)).flex_shrink_0().child(phone.to_owned()))
}

fn sidebar_row(id: SharedString, title: &'static str, selected: bool, cx: &App) -> Button {
    // Configure the variant; Button already registers the GPUI hover style.
    let style = ButtonCustomVariant::new(cx)
        .foreground(rgb(if selected { 0xffffff } else { NAV_TEXT }).into())
        .hover(rgb(0x30394d).into())
        .active(rgb(0x394155).into());
    Button::new(id)
        .custom(style)
        .rounded(ButtonRounded::None)
        .cursor_pointer()
        .w_full()
        .accessibility_label(title)
        .child(div().w_full().text_left().child(title))
        .when(selected, |button| {
            button
                .bg(rgb(0x30394d))
                .border_l_2()
                .border_color(rgb(0xb59bd9))
        })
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

fn status_badge(label: &str, (background, foreground): (u32, u32)) -> Div {
    div()
        .px_2()
        .py_1()
        .rounded_md()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .bg(rgb(background))
        .text_color(rgb(foreground))
        .child(label.to_owned())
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
        .when(header, |d| d.mt_1().bg(rgb(STAT_BG)))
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
        let plum: Hsla = rgb(PLUM_DARK).into();
        let plum_dark: Hsla = rgb(0x50366e).into();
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
