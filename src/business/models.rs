//! Modelos e regras: sem GPUI, caminhos locais ou driver de banco.

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const STATUS_CONFIRMED: &str = "Confirmada";
pub const STATUS_PENDING: &str = "Aguardando pagamento/validação";
pub const REGISTRATION_FEE_CENTS: i64 = 5000;
pub const REGISTRATION_FEE: f64 = REGISTRATION_FEE_CENTS as f64 / 100.0;
pub const TRIAL_CLASS_FEE: f64 = 30.0;
pub const PRIVATE_LESSON_FEE: f64 = 95.0;

pub const DAYS: &[&str] = &[
    "Segunda e quarta",
    "Terça e quinta",
    "Quarta e sexta",
    "Sábado",
    "A combinar com a secretaria",
];
pub const PAYMENT_METHODS: &[&str] = &["PIX", "Dinheiro", "Cartão de débito", "Cartão de crédito"];
pub const CATEGORIES: &[&str] = &["infantil", "adulto"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Class {
    pub id: String,
    pub name: String,
    pub amount: f64,
    pub category: String,
    pub teacher_id: Option<String>,
}

impl Class {
    pub fn new(name: String, amount: f64, category: String) -> Self {
        Self {
            id: new_id(),
            name,
            amount,
            category,
            teacher_id: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn is_for_children(&self) -> bool {
        self.category == "infantil"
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersonPhone {
    pub id: String,
    pub person_id: String,
    pub number: String,
    pub has_whatsapp: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersonEmail {
    pub id: String,
    pub person_id: String,
    pub address: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Teacher {
    pub person_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudentRegistration {
    pub person_id: String,
    pub guardian_id: Option<String>,
    pub payer_id: Option<String>,
    pub registered_at: String,
    pub fee_cents: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClassEnrollment {
    pub id: String,
    pub student_id: String,
    pub class_id: String,
    pub details: EnrollmentDetails,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EnrollmentDetails {
    pub plan: String,
    pub days: String,
    pub schedule: String,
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
    pub classes: Vec<Class>,
    pub people: Vec<Person>,
    pub phones: Vec<PersonPhone>,
    pub emails: Vec<PersonEmail>,
    pub teachers: Vec<Teacher>,
    pub registrations: Vec<StudentRegistration>,
    pub enrollments: Vec<ClassEnrollment>,
    pub charges: Vec<super::finance::Charge>,
}

/// Um plano disponível para a turma: rótulo exibido e valor.
#[derive(Clone, Debug)]
pub struct Plan {
    pub label: String,
    pub amount: f64,
    pub private_lesson: bool,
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
    let mut plans: Vec<Plan> = base
        .iter()
        .map(|(r, v)| Plan {
            label: format!("{r} — {}", money(*v)),
            amount: *v,
            private_lesson: false,
        })
        .collect();
    plans.push(Plan {
        label: format!("Aula particular (1h) — {}", money(PRIVATE_LESSON_FEE)),
        amount: PRIVATE_LESSON_FEE,
        private_lesson: true,
    });
    plans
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

    pub(super) fn person_by_cpf(&self, cpf: &str) -> Option<&Person> {
        let cpf = normalize_cpf(cpf)?;
        self.people.iter().find(|p| p.cpf.as_deref() == Some(&cpf))
    }

    pub(super) fn record_phone(&mut self, person_id: &str, number: &str, has_whatsapp: bool) {
        let number = number.trim();
        if number.is_empty() {
            return;
        }
        if let Some(t) = self
            .phones
            .iter_mut()
            .find(|t| t.person_id == person_id && phone_key(&t.number) == phone_key(number))
        {
            t.has_whatsapp |= has_whatsapp;
        } else {
            self.phones.push(PersonPhone {
                id: new_id(),
                person_id: person_id.into(),
                number: number.into(),
                has_whatsapp,
            });
        }
    }

    pub(super) fn email(&mut self, person_id: &str, address: &str) {
        let address = address.trim();
        if !address.is_empty()
            && !self
                .emails
                .iter()
                .any(|e| e.person_id == person_id && e.address.eq_ignore_ascii_case(address))
        {
            self.emails.push(PersonEmail {
                id: new_id(),
                person_id: person_id.into(),
                address: address.into(),
            });
        }
    }

    pub fn enrollment_forms(&self) -> Vec<EnrollmentForm> {
        let people: HashMap<_, _> = self.people.iter().map(|p| (p.id.as_str(), p)).collect();
        let classes: HashMap<_, _> = self.classes.iter().map(|t| (t.id.as_str(), t)).collect();
        let registrations: HashMap<_, _> = self
            .registrations
            .iter()
            .map(|m| (m.person_id.as_str(), m))
            .collect();
        let mut phones = HashMap::<&str, &PersonPhone>::new();
        for t in &self.phones {
            let current = phones.entry(&t.person_id).or_insert(t);
            if t.has_whatsapp && !current.has_whatsapp {
                *current = t;
            }
        }
        let mut emails = HashMap::new();
        for e in &self.emails {
            emails
                .entry(e.person_id.as_str())
                .or_insert(e.address.as_str());
        }
        self.enrollments
            .iter()
            .map(|i| {
                let p = people[i.student_id.as_str()];
                let d = &i.details;
                let guardian = registrations[i.student_id.as_str()].guardian_id.as_deref();
                EnrollmentForm {
                    id: i.id.clone(),
                    name: p.name.clone(),
                    birth_date: p.birth_date.clone(),
                    cpf: p.cpf.clone().unwrap_or_default(),
                    whatsapp: phones
                        .get(p.id.as_str())
                        .map(|t| t.number.clone())
                        .unwrap_or_default(),
                    email: emails
                        .get(p.id.as_str())
                        .copied()
                        .unwrap_or_default()
                        .into(),
                    guardian: guardian
                        .map(|id| people[id].name.clone())
                        .unwrap_or_default(),
                    class: classes[i.class_id.as_str()].name.clone(),
                    plan: d.plan.clone(),
                    days: d.days.clone(),
                    schedule: d.schedule.clone(),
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
        let people = ids(self.people.iter().map(|p| p.id.as_str()), "Pessoa")?;
        let mut cpfs = HashSet::new();
        for p in &self.people {
            if let Some(cpf) = &p.cpf {
                ensure!(
                    normalize_cpf(cpf).as_ref() == Some(cpf) && cpfs.insert(cpf),
                    "CPF inválido ou duplicado"
                );
            }
        }
        ids(self.phones.iter().map(|t| t.id.as_str()), "Telefone")?;
        ids(self.emails.iter().map(|e| e.id.as_str()), "E-mail")?;
        let mut phones = HashSet::new();
        for t in &self.phones {
            ensure!(
                people.contains(t.person_id.as_str())
                    && !t.number.trim().is_empty()
                    && phones.insert((&t.person_id, phone_key(&t.number))),
                "Telefone inválido, duplicado ou sem pessoa correspondente"
            );
        }
        let mut emails = HashSet::new();
        for e in &self.emails {
            ensure!(
                people.contains(e.person_id.as_str())
                    && !e.address.trim().is_empty()
                    && emails.insert((&e.person_id, e.address.trim().to_ascii_lowercase())),
                "E-mail inválido, duplicado ou sem pessoa correspondente"
            );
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
        let registrations = ids(
            self.registrations.iter().map(|m| m.person_id.as_str()),
            "Matrícula",
        )?;
        for m in &self.registrations {
            ensure!(
                people.contains(m.person_id.as_str())
                    && m.guardian_id
                        .as_deref()
                        .is_none_or(|id| people.contains(id))
                    && m.payer_id.as_deref().is_none_or(|id| people.contains(id)),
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
        for c in &self.charges {
            c.validate()?;
            ensure!(
                people.contains(c.student_id.as_str()) && people.contains(c.payer_id.as_str()),
                "Cobrança sem aluno ou responsável financeiro correspondente"
            );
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
        ];
        let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut out = String::from("\u{feff}");
        out.push_str(&cols.join(";"));
        for m in self.enrollment_forms() {
            let amount = m.amount.to_string();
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
            ];
            out.push('\n');
            out.push_str(&row.iter().map(|s| q(s)).collect::<Vec<_>>().join(";"));
        }
        out
    }
}

fn phone_key(number: &str) -> String {
    normalize_cpf(number).unwrap_or_else(|| number.trim().to_owned())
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
    fn plans_include_private_lessons() {
        let p = class_plans(&Class::new("Adulto".into(), 200., "adulto".into()));
        assert_eq!(p.len(), 4);
        assert!(p[3].private_lesson);
    }
}
