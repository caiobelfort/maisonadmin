//! Modelos e regras: sem GPUI, caminhos locais ou driver de banco.

use anyhow::{Result, ensure};
use chrono::{Datelike, Months, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const STATUS_CONFIRMED: &str = "Confirmada";
pub const STATUS_PENDING: &str = "Aguardando pagamento/validação";
pub const REGISTRATION_FEE_CENTS: i64 = 5000;
pub const REGISTRATION_FEE: f64 = REGISTRATION_FEE_CENTS as f64 / 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcademicCycle(u32);

impl Default for AcademicCycle {
    fn default() -> Self {
        Self(10)
    }
}

impl AcademicCycle {
    pub fn new(start_day: u32) -> Result<Self> {
        ensure!(
            (1..=28).contains(&start_day),
            "Informe um dia de início entre 1 e 28"
        );
        Ok(Self(start_day))
    }

    pub fn start_day(self) -> u32 {
        self.0
    }

    /// O dia de virada inicia o novo ciclo e não pertence ao anterior.
    pub fn period(self, date: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
        let boundary = date.with_day(self.0)?;
        let start = if date < boundary {
            boundary.checked_sub_months(Months::new(1))?
        } else {
            boundary
        };
        Some((start, start.checked_add_months(Months::new(1))?))
    }
}

pub const DAYS: &[&str] = &[
    "Segunda e quarta",
    "Terça e quinta",
    "Quarta e sexta",
    "Sábado",
    "A combinar com a secretaria",
];
pub const PAYMENT_METHODS: &[&str] = &["PIX", "Cartão de débito", "Cartão de crédito"];
pub const CATEGORIES: &[&str] = &["infantil", "adulto"];
pub const WEEKDAYS: &[&str] = &["seg", "ter", "qua", "qui", "sex", "sáb", "dom"];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum SpecialKind {
    // Existing mutirões use the same schedule and price rules as workshops.
    #[serde(alias = "Mutirao")]
    Workshop,
    PrivateLesson,
}

impl SpecialKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Workshop => "Workshop",
            Self::PrivateLesson => "Aula particular",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ClassSchedule {
    Recurring {
        weekdays: Vec<usize>,
        time: NaiveTime,
        #[serde(default)]
        end_time: Option<NaiveTime>,
    },
    Special {
        kind: SpecialKind,
        start: NaiveDate,
        end: NaiveDate,
        time: NaiveTime,
        #[serde(default)]
        end_time: Option<NaiveTime>,
    },
}

impl ClassSchedule {
    pub fn workshop_period(&self) -> Option<(NaiveDate, NaiveDate)> {
        match self {
            Self::Special {
                kind: SpecialKind::Workshop,
                start,
                end,
                ..
            } => Some((*start, *end)),
            _ => None,
        }
    }

    fn validate(&self) -> Result<()> {
        match self {
            Self::Recurring { weekdays, .. } => ensure!(
                !weekdays.is_empty()
                    && weekdays.iter().all(|&d| d < WEEKDAYS.len())
                    && weekdays.windows(2).all(|pair| pair[0] < pair[1]),
                "Selecione os dias da semana da turma"
            ),
            Self::Special { start, end, .. } => ensure!(
                start <= end,
                "A data final deve ser igual ou posterior à inicial"
            ),
        }
        ensure!(
            self.end_time().is_none_or(|end| end > self.time()),
            "O horário de término deve ser posterior ao de início"
        );
        Ok(())
    }

    pub(super) fn require_end_time(&self) -> Result<()> {
        ensure!(self.end_time().is_some(), "Informe o horário de término");
        Ok(())
    }

    /// Private lesson windows are availability, not occupied slots.
    /// Incomplete legacy schedules cannot establish a room interval.
    pub(super) fn conflicts_with(&self, other: &Self) -> bool {
        let (Some(end), Some(other_end)) = (self.end_time(), other.end_time()) else {
            return false;
        };
        if self.private_days_limit().is_some()
            || other.private_days_limit().is_some()
            || self.time() >= other_end
            || other.time() >= end
        {
            return false;
        }
        match (self, other) {
            (Self::Recurring { weekdays: a, .. }, Self::Recurring { weekdays: b, .. }) => {
                a.iter().any(|day| b.contains(day))
            }
            (
                Self::Special {
                    start: a, end: b, ..
                },
                Self::Special {
                    start: c, end: d, ..
                },
            ) => a <= d && c <= b,
            (Self::Recurring { weekdays, .. }, Self::Special { start, end, .. })
            | (Self::Special { start, end, .. }, Self::Recurring { weekdays, .. }) => {
                let first = start.weekday().num_days_from_monday() as usize;
                let span = (*end - *start).num_days();
                weekdays
                    .iter()
                    .any(|day| ((day + 7 - first) % 7) as i64 <= span)
            }
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Recurring { .. } => "Recorrente",
            Self::Special { kind, .. } => kind.label(),
        }
    }

    pub fn unit(&self) -> &'static str {
        match self {
            Self::Recurring { .. } => "mês",
            Self::Special {
                kind: SpecialKind::PrivateLesson,
                ..
            } => "dia",
            Self::Special { .. } => "evento",
        }
    }

    pub fn time(&self) -> NaiveTime {
        match self {
            Self::Recurring { time, .. } | Self::Special { time, .. } => *time,
        }
    }

    pub fn end_time(&self) -> Option<NaiveTime> {
        match self {
            Self::Recurring { end_time, .. } | Self::Special { end_time, .. } => *end_time,
        }
    }

    pub fn hours(&self) -> String {
        let start = self.time().format("%H:%M");
        match self.end_time() {
            Some(end) => format!("{start}–{}", end.format("%H:%M")),
            None => start.to_string(),
        }
    }

    pub fn days(&self) -> String {
        match self {
            Self::Recurring { weekdays, .. } => weekdays
                .iter()
                .map(|&d| WEEKDAYS[d])
                .collect::<Vec<_>>()
                .join(", "),
            Self::Special { start, end, .. } => {
                format!("{} a {}", start.format("%d/%m/%Y"), end.format("%d/%m/%Y"))
            }
        }
    }

    pub fn private_days_limit(&self) -> Option<u32> {
        match self {
            Self::Special {
                kind: SpecialKind::PrivateLesson,
                start,
                end,
                ..
            } => u32::try_from((*end - *start).num_days() + 1).ok(),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Class {
    pub id: String,
    pub name: String,
    pub amount: f64,
    pub category: String,
    pub teacher_id: Option<String>,
    /// `None` identifica turmas antigas, ainda sem grade fixa cadastrada.
    #[serde(default)]
    pub schedule: Option<ClassSchedule>,
}

impl Class {
    pub fn new(name: String, amount: f64, category: String) -> Self {
        Self {
            id: new_id(),
            name,
            amount,
            category,
            teacher_id: None,
            schedule: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn is_for_children(&self) -> bool {
        self.category == "infantil"
    }

    pub fn is_regular(&self) -> bool {
        !matches!(self.schedule, Some(ClassSchedule::Special { .. }))
    }

    pub fn private_total(&self, days: u32) -> Option<f64> {
        let limit = self.schedule.as_ref()?.private_days_limit()?;
        (1..=limit)
            .contains(&days)
            .then(|| self.amount * f64::from(days))
    }
}

pub(super) fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub(super) fn normalize_cpf(cpf: &str) -> Option<String> {
    let digits: String = cpf.chars().filter(char::is_ascii_digit).collect();
    (!digits.is_empty()).then_some(digits)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub birth_date: String,
    pub cpf: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
}

impl Person {
    pub fn can_manage_billing(&self) -> bool {
        self.email.is_some() && self.phone.is_some()
    }

    pub(super) fn set_contacts(&mut self, email: &str, phone: &str) -> Result<()> {
        self.email = normalize_email(email);
        self.phone = normalize_phone(phone);
        ensure!(
            phone.trim().is_empty() || self.phone.is_some(),
            "Telefone inválido"
        );
        Ok(())
    }
}

fn normalize_email(email: &str) -> Option<String> {
    let email = email.trim().to_ascii_lowercase();
    (!email.is_empty()).then_some(email)
}

fn normalize_phone(phone: &str) -> Option<String> {
    let digits: String = phone.chars().filter(char::is_ascii_digit).collect();
    (!digits.is_empty()).then_some(digits)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Teacher {
    pub person_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudentRegistration {
    pub person_id: String,
    pub guardian_id: Option<String>,
    pub registered_at: String,
    pub fee_cents: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct BillingAccount {
    pub id: String,
    pub name: String,
    pub responsible_id: String,
}

#[derive(Clone, Debug)]
pub struct BillingAccountMember {
    pub person_id: String,
    pub account_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClassEnrollment {
    pub id: String,
    pub student_id: String,
    pub class_id: String,
    pub details: EnrollmentDetails,
}

impl ClassEnrollment {
    pub fn is_active(&self) -> bool {
        self.details.cancelled_at.is_none()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EnrollmentDetails {
    pub plan: String,
    pub days: String,
    pub schedule: String,
    #[serde(default)]
    pub private_days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workshop_due: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workshop_discount: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancelled_at: Option<String>,
    pub payment_method: String,
    pub amount: f64,
    pub notes: String,
    pub status: String,
    pub created_at: String,
    pub accepted_terms: bool,
    pub image_consent: bool,
}

/// Formulário e projeção para exportação.
#[derive(Clone, Debug, Default)]
pub struct EnrollmentForm {
    pub id: String,
    pub name: String,
    pub birth_date: String,
    pub cpf: String,
    pub whatsapp: String,
    pub email: String,
    pub guardian: String,
    pub class: String,
    pub plan: String,
    pub days: String,
    pub schedule: String,
    pub private_days: Option<u32>,
    pub workshop_due: Option<NaiveDate>,
    pub workshop_discount: Option<i64>,
    pub payment_method: String,
    pub amount: f64,
    pub notes: String,
    pub status: String,
    pub created_at: String,
    pub accepted_terms: bool,
    pub image_consent: bool,
}

impl EnrollmentForm {
    pub fn is_confirmed(&self) -> bool {
        self.status == STATUS_CONFIRMED
    }
}

#[derive(Clone, Debug, Default)]
pub struct Store {
    pub academic_cycle: AcademicCycle,
    pub trial_price_cents: Option<i64>,
    pub classes: Vec<Class>,
    pub people: Vec<Person>,
    pub teachers: Vec<Teacher>,
    pub registrations: Vec<StudentRegistration>,
    pub enrollments: Vec<ClassEnrollment>,
    pub billing_accounts: Vec<BillingAccount>,
    pub billing_account_members: Vec<BillingAccountMember>,
    pub charges: Vec<super::finance::Charge>,
}

/// Um plano disponível para a turma: rótulo exibido e valor.
#[derive(Clone, Debug)]
pub struct Plan {
    pub label: String,
    pub amount: f64,
}

pub fn class_plans(class: &Class) -> Vec<Plan> {
    let base: &[(&str, f64)] = if class.name() == "Baby" {
        &[
            ("2x na semana", 220.),
            ("1x na semana", 150.),
            ("Sábado (1h)", 170.),
        ]
    } else if class.is_for_children() {
        &[
            ("2x na semana", 220.),
            ("1x na semana", 150.),
            ("Sábado (Baby, 1h)", 170.),
        ]
    } else {
        &[
            ("2x na semana", 200.),
            ("1x na semana", 150.),
            ("Sábado (1h30)", 190.),
        ]
    };
    base.iter()
        .map(|(r, v)| Plan {
            label: format!("{r} — {}", money(*v)),
            amount: *v,
        })
        .collect()
}

/// Formata em BRL: `R$ 1.234,50`.
pub fn money(v: f64) -> String {
    let neg = v < 0.0;
    let cents = (v.abs() * 100.0).round() as u64;
    let (int, frac) = (cents / 100, cents % 100);
    let digits = int.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    format!("{}R$ {grouped},{frac:02}", if neg { "-" } else { "" })
}

/// Aceita "150", "150,50", "1.234,50" ou "150.5".
pub fn parse_money(s: &str) -> Option<f64> {
    let s = s.trim().trim_start_matches("R$").trim();
    if s.is_empty() {
        return None;
    }
    let normalized = if s.contains(',') {
        s.replace('.', "").replace(',', ".")
    } else {
        s.to_string()
    };
    normalized
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
}

impl Store {
    pub fn person(&self, id: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }

    pub fn billing_account(&self, id: &str) -> Option<&BillingAccount> {
        self.billing_accounts.iter().find(|a| a.id == id)
    }

    pub fn billing_account_for(&self, person_id: &str) -> Option<&BillingAccount> {
        let member = self
            .billing_account_members
            .iter()
            .find(|m| m.person_id == person_id)?;
        self.billing_account(&member.account_id)
    }

    pub(super) fn person_by_cpf(&self, cpf: &str) -> Option<&Person> {
        let cpf = normalize_cpf(cpf)?;
        self.people.iter().find(|p| p.cpf.as_deref() == Some(&cpf))
    }

    pub fn enrollment_forms(&self) -> Vec<EnrollmentForm> {
        let people: HashMap<_, _> = self.people.iter().map(|p| (p.id.as_str(), p)).collect();
        let classes: HashMap<_, _> = self.classes.iter().map(|t| (t.id.as_str(), t)).collect();
        let registrations: HashMap<_, _> = self
            .registrations
            .iter()
            .map(|m| (m.person_id.as_str(), m))
            .collect();
        self.enrollments
            .iter()
            .filter(|i| i.is_active())
            .map(|i| {
                let p = people[i.student_id.as_str()];
                let d = &i.details;
                let guardian = registrations[i.student_id.as_str()].guardian_id.as_deref();
                EnrollmentForm {
                    id: i.id.clone(),
                    name: p.name.clone(),
                    birth_date: p.birth_date.clone(),
                    cpf: p.cpf.clone().unwrap_or_default(),
                    whatsapp: p.phone.clone().unwrap_or_default(),
                    email: p.email.clone().unwrap_or_default(),
                    guardian: guardian
                        .map(|id| people[id].name.clone())
                        .unwrap_or_default(),
                    class: classes[i.class_id.as_str()].name.clone(),
                    plan: d.plan.clone(),
                    days: d.days.clone(),
                    schedule: d.schedule.clone(),
                    private_days: d.private_days,
                    workshop_due: d.workshop_due,
                    workshop_discount: d.workshop_discount,
                    payment_method: d.payment_method.clone(),
                    amount: d.amount,
                    notes: d.notes.clone(),
                    status: d.status.clone(),
                    created_at: d.created_at.clone(),
                    accepted_terms: d.accepted_terms,
                    image_consent: d.image_consent,
                }
            })
            .collect()
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.trial_price_cents.is_none_or(|price| price > 0),
            "O preço da aula experimental deve ser maior que zero."
        );
        let people = ids(self.people.iter().map(|p| p.id.as_str()), "Pessoa")?;
        let mut cpfs = HashSet::new();
        let mut phones = HashSet::new();
        let mut emails = HashSet::new();
        for p in &self.people {
            if let Some(cpf) = &p.cpf {
                ensure!(
                    normalize_cpf(cpf).as_ref() == Some(cpf) && cpfs.insert(cpf),
                    "CPF inválido ou duplicado"
                );
            }
            if let Some(phone) = &p.phone {
                ensure!(
                    normalize_phone(phone).as_ref() == Some(phone) && phones.insert(phone),
                    "Telefone inválido ou já cadastrado para outra pessoa"
                );
            }
            if let Some(email) = &p.email {
                ensure!(
                    normalize_email(email).as_ref() == Some(email) && emails.insert(email),
                    "E-mail inválido ou já cadastrado para outra pessoa"
                );
            }
        }
        let teachers = ids(
            self.teachers.iter().map(|p| p.person_id.as_str()),
            "Professor",
        )?;
        ensure!(
            teachers.is_subset(&people),
            "Professor sem pessoa correspondente"
        );
        let classes = ids(self.classes.iter().map(|t| t.id.as_str()), "Turma")?;
        for t in &self.classes {
            if let Some(schedule) = &t.schedule {
                schedule.validate()?;
            }
            ensure!(
                CATEGORIES.contains(&t.category.as_str()),
                "Categoria inválida"
            );
            ensure!(
                !t.name.trim().is_empty() && t.amount.is_finite() && t.amount >= 0.,
                "Turma inválida"
            );
            ensure!(
                t.teacher_id
                    .as_deref()
                    .is_none_or(|id| teachers.contains(id)),
                "Turma sem professor correspondente"
            );
        }
        let accounts = ids(self.billing_accounts.iter().map(|a| a.id.as_str()), "Conta")?;
        for a in &self.billing_accounts {
            ensure!(
                !a.name.trim().is_empty(),
                "Informe o nome da conta de cobrança"
            );
            ensure!(
                self.person(&a.responsible_id)
                    .is_some_and(Person::can_manage_billing),
                "O responsável pela conta de cobrança precisa ter e-mail e telefone"
            );
        }
        ids(
            self.billing_account_members
                .iter()
                .map(|m| m.person_id.as_str()),
            "Participante de conta",
        )?;
        for m in &self.billing_account_members {
            ensure!(
                people.contains(m.person_id.as_str()) && accounts.contains(m.account_id.as_str()),
                "Vínculo sem pessoa ou conta correspondente"
            );
        }
        let registrations = ids(
            self.registrations.iter().map(|m| m.person_id.as_str()),
            "Matrícula",
        )?;
        for m in &self.registrations {
            ensure!(
                people.contains(m.person_id.as_str())
                    && m.guardian_id
                        .as_deref()
                        .is_none_or(|id| people.contains(id)),
                "Matrícula com pessoa ou responsável indisponível"
            );
            ensure!(
                m.fee_cents.is_none_or(|v| v >= 0),
                "Taxa de matrícula inválida"
            );
        }
        ids(self.enrollments.iter().map(|i| i.id.as_str()), "Inscrição")?;
        for i in &self.enrollments {
            ensure!(
                registrations.contains(i.student_id.as_str())
                    && classes.contains(i.class_id.as_str()),
                "Inscrição sem matrícula ou turma correspondente"
            );
            ensure!(
                i.details.amount.is_finite() && i.details.amount >= 0.,
                "Valor de inscrição inválido"
            );
        }
        ids(self.charges.iter().map(|c| c.id.as_str()), "Cobrança")?;
        let mut generated = HashSet::new();
        for c in &self.charges {
            c.validate()?;
            ensure!(
                people.contains(c.student_id.as_str())
                    && people.contains(c.payer_id.as_str())
                    && accounts.contains(c.billing_account_id.as_str()),
                "Cobrança sem aluno, conta ou responsável correspondente"
            );
            if let Some(origin) = &c.origin {
                ensure!(
                    self.enrollments
                        .iter()
                        .any(|i| i.id == origin.enrollment_id && i.student_id == c.student_id),
                    "Cobrança sem inscrição de origem correspondente"
                );
                ensure!(
                    generated.insert(origin.enrollment_id.as_str()),
                    "Cobrança de evento duplicada"
                );
            }
        }
        Ok(())
    }

    pub fn to_csv(&self) -> String {
        let cols = [
            "nome",
            "nascimento",
            "cpf",
            "whatsapp",
            "email",
            "responsavel",
            "turma",
            "dias",
            "horario",
            "valor",
            "pagamento",
            "status",
            "criado",
            "dias_contratados",
        ];
        let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut out = String::from("\u{feff}");
        out.push_str(&cols.join(";"));
        for m in self.enrollment_forms() {
            let amount = m.amount.to_string();
            let private_days = m.private_days.map(|n| n.to_string()).unwrap_or_default();
            let row = [
                &m.name,
                &m.birth_date,
                &m.cpf,
                &m.whatsapp,
                &m.email,
                &m.guardian,
                &m.class,
                &m.days,
                &m.schedule,
                &amount,
                &m.payment_method,
                &m.status,
                &m.created_at,
                &private_days,
            ];
            out.push('\n');
            out.push_str(&row.iter().map(|s| q(s)).collect::<Vec<_>>().join(";"));
        }
        out
    }
}

fn ids<'a>(values: impl Iterator<Item = &'a str>, label: &str) -> Result<HashSet<&'a str>> {
    let mut all = HashSet::new();
    for id in values {
        ensure!(
            !id.is_empty() && all.insert(id),
            "{label}: identificador ausente ou duplicado"
        );
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn academic_cycle_changes_on_the_configured_day() {
        let date = |month, day| NaiveDate::from_ymd_opt(2028, month, day).unwrap();
        let default = AcademicCycle::default();
        assert_eq!(default.period(date(3, 9)), Some((date(2, 10), date(3, 10))));
        assert_eq!(
            default.period(date(3, 10)),
            Some((date(3, 10), date(4, 10)))
        );

        let custom = AcademicCycle::new(28).unwrap();
        assert_eq!(custom.period(date(2, 29)), Some((date(2, 28), date(3, 28))));
        assert!(AcademicCycle::new(0).is_err());
        assert!(AcademicCycle::new(29).is_err());
    }

    #[test]
    fn formats_currency() {
        assert_eq!(money(95.0), "R$ 95,00");
        assert_eq!(money(1234.5), "R$ 1.234,50");
    }

    #[test]
    fn parses_currency() {
        assert_eq!(parse_money("150"), Some(150.0));
        assert_eq!(parse_money("1.234,50"), Some(1234.5));
        assert_eq!(parse_money("abc"), None);
    }

    #[test]
    fn legacy_plans_no_longer_include_private_lessons() {
        let p = class_plans(&Class::new("Adulto".into(), 200., "adulto".into()));
        assert_eq!(p.len(), 3);
    }

    #[test]
    fn old_mutirao_loads_as_a_workshop_without_inventing_an_end_time() {
        let schedule: ClassSchedule = serde_json::from_str(
            r#"{"Special":{"kind":"Mutirao","start":"2027-01-01","end":"2027-01-03","time":"14:00:00"}}"#,
        )
        .unwrap();
        schedule.validate().unwrap();
        assert_eq!(schedule.label(), "Workshop");
        assert_eq!(schedule.days(), "01/01/2027 a 03/01/2027");
        assert_eq!(schedule.hours(), "14:00");
        assert!(schedule.require_end_time().is_err());
    }
}
