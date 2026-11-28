//! Casos de uso e contratos de persistência. Não depende de GUI nem de storage.
pub mod finance;
pub mod models;

use anyhow::{Result, ensure};
use chrono::NaiveDate;
use finance::Charge;
use models::{
    Class, ClassEnrollment, EnrollmentDetails, EnrollmentForm, Person, Store, StudentRegistration,
    Teacher, new_id, normalize_cpf,
};

/// Implementações devem gravar tudo ou nada e propagar erros de leitura.
pub trait Repository {
    fn load(&self) -> Result<Store>;
    fn save(&self, state: &Store) -> Result<()>;
}

#[derive(Default)]
pub struct FinancialSummary {
    pub paid: i64,
    pub pending: i64,
    pub overdue: i64,
}

/// Único ponto de mutação dos dados. Publica o estado somente após salvar.
pub struct Service {
    repository: Box<dyn Repository>,
    state: Store,
}

impl Service {
    pub fn open(repository: Box<dyn Repository>) -> Result<Self> {
        let state = repository.load()?;
        state.validate()?;
        Ok(Self { repository, state })
    }

    pub fn state(&self) -> &Store {
        &self.state
    }
    pub fn financial_summary(&self, today: NaiveDate) -> FinancialSummary {
        let mut summary = FinancialSummary::default();
        for charge in &self.state.charges {
            if charge.payment.is_some() {
                summary.paid += charge.net();
            } else if charge.due < today {
                summary.overdue += charge.net();
            } else {
                summary.pending += charge.net();
            }
        }
        summary
    }

    fn change(&mut self, operation: impl FnOnce(&mut Store) -> Result<()>) -> Result<()> {
        let mut next = self.state.clone();
        operation(&mut next)?;
        next.validate()?;
        self.repository.save(&next)?;
        self.state = next;
        Ok(())
    }

    pub fn save_person(&mut self, mut person: Person) -> Result<String> {
        ensure!(!person.name.trim().is_empty(), "Informe o nome");
        let new = person.id.is_empty();
        if new {
            person.id = new_id();
        }
        person.cpf = person.cpf.as_deref().and_then(normalize_cpf);
        let id = person.id.clone();
        self.change(move |s| {
            if new {
                s.people.push(person);
            } else {
                let current = s
                    .people
                    .iter_mut()
                    .find(|p| p.id == person.id)
                    .ok_or_else(|| anyhow::anyhow!("Pessoa indisponível"))?;
                *current = person;
            }
            Ok(())
        })?;
        Ok(id)
    }

    pub fn add_phone(&mut self, person_id: &str, number: &str, has_whatsapp: bool) -> Result<()> {
        ensure!(!number.trim().is_empty(), "Informe o telefone");
        self.change(|s| {
            ensure!(s.person(person_id).is_some(), "Pessoa indisponível");
            s.record_phone(person_id, number, has_whatsapp);
            Ok(())
        })
    }

    pub fn add_email(&mut self, person_id: &str, address: &str) -> Result<()> {
        ensure!(!address.trim().is_empty(), "Informe o e-mail");
        self.change(|s| {
            ensure!(s.person(person_id).is_some(), "Pessoa indisponível");
            s.email(person_id, address);
            Ok(())
        })
    }

    pub fn register_student(&mut self, person_id: &str) -> Result<()> {
        if self
            .state
            .registrations
            .iter()
            .any(|m| m.person_id == person_id)
        {
            return Ok(());
        }
        self.change(|s| {
            Self::ensure_student(s, person_id);
            Ok(())
        })
    }

    fn ensure_student<'a>(s: &'a mut Store, person_id: &str) -> &'a mut StudentRegistration {
        if let Some(i) = s
            .registrations
            .iter()
            .position(|m| m.person_id == person_id)
        {
            return &mut s.registrations[i];
        }
        s.registrations.push(StudentRegistration {
            person_id: person_id.into(),
            guardian_id: None,
            payer_id: None,
            registered_at: Self::timestamp(),
            fee_cents: Some(models::REGISTRATION_FEE_CENTS),
        });
        s.registrations.last_mut().unwrap()
    }

    pub fn set_financial_responsible(
        &mut self,
        student_id: &str,
        guardian_id: Option<&str>,
    ) -> Result<()> {
        self.change(|s| {
            let m = s
                .registrations
                .iter_mut()
                .find(|m| m.person_id == student_id)
                .ok_or_else(|| anyhow::anyhow!("Matrícula indisponível"))?;
            m.payer_id = guardian_id.map(str::to_owned);
            Ok(())
        })
    }

    pub fn set_class_teacher(&mut self, class_id: &str, person_id: Option<&str>) -> Result<()> {
        self.change(|s| {
            let class = s
                .classes
                .iter_mut()
                .find(|t| t.id == class_id)
                .ok_or_else(|| anyhow::anyhow!("Turma indisponível"))?;
            if let Some(id) = person_id {
                if !s.teachers.iter().any(|p| p.person_id == id) {
                    s.teachers.push(Teacher {
                        person_id: id.into(),
                    });
                }
            }
            class.teacher_id = person_id.map(str::to_owned);
            Ok(())
        })
    }

    /// A tela atual combina o cadastro inicial e a inscrição em uma única gravação.
    pub fn enroll(
        &mut self,
        entry: EnrollmentForm,
        class_id: &str,
        person_id: Option<&str>,
    ) -> Result<()> {
        if person_id.is_none() {
            ensure!(!entry.name.trim().is_empty(), "Informe o nome");
            ensure!(entry.birth_date.len() >= 10, "Informe a data de nascimento");
            ensure!(entry.whatsapp.len() >= 14, "Informe o WhatsApp");
        }
        let details = EnrollmentDetails {
            plan: entry.plan,
            days: entry.days,
            schedule: entry.schedule,
            payment_method: entry.payment_method,
            notes: entry.notes,
            accepted_terms: entry.accepted_terms,
            image_consent: entry.image_consent,
            ..Default::default()
        };
        self.change(move |s| {
            let person_id = if let Some(id) = person_id {
                ensure!(s.person(id).is_some(), "Pessoa indisponível");
                id.to_owned()
            } else if let Some(p) = s.person_by_cpf(&entry.cpf) {
                ensure!(
                    p.birth_date.is_empty() || p.birth_date == entry.birth_date,
                    "O CPF já está cadastrado com outra data de nascimento"
                );
                p.id.clone()
            } else {
                let id = new_id();
                s.people.push(Person {
                    id: id.clone(),
                    name: entry.name,
                    birth_date: entry.birth_date,
                    cpf: normalize_cpf(&entry.cpf),
                });
                id
            };
            s.record_phone(&person_id, &entry.whatsapp, true);
            s.email(&person_id, &entry.email);
            let m = Self::ensure_student(s, &person_id);
            if m.guardian_id.is_none() && !entry.guardian.trim().is_empty() {
                let id = new_id();
                m.guardian_id = Some(id.clone());
                s.people.push(Person {
                    id,
                    name: entry.guardian,
                    ..Default::default()
                });
            }
            Self::add_inscription(s, &person_id, class_id, details)
        })
    }

    pub fn subscribe(
        &mut self,
        student_id: &str,
        class_id: &str,
        details: EnrollmentDetails,
    ) -> Result<()> {
        self.change(move |s| Self::add_inscription(s, student_id, class_id, details))
    }

    fn timestamp() -> String {
        chrono::Local::now()
            .format("%d/%m/%Y, %H:%M:%S")
            .to_string()
    }

    fn add_inscription(
        s: &mut Store,
        student_id: &str,
        class_id: &str,
        mut details: EnrollmentDetails,
    ) -> Result<()> {
        ensure!(
            s.registrations.iter().any(|m| m.person_id == student_id),
            "Pessoa ainda não é aluna"
        );
        ensure!(details.accepted_terms, "É necessário aceitar o contrato");
        ensure!(
            models::DAYS.contains(&details.days.as_str()),
            "Selecione os dias"
        );
        ensure!(
            models::PAYMENT_METHODS.contains(&details.payment_method.as_str()),
            "Selecione a forma de pagamento"
        );
        let class = s
            .classes
            .iter()
            .find(|c| c.id == class_id)
            .ok_or_else(|| anyhow::anyhow!("Turma indisponível"))?;
        let plan = models::class_plans(class)
            .into_iter()
            .find(|p| p.label == details.plan)
            .ok_or_else(|| anyhow::anyhow!("Plano indisponível"))?;
        details.amount = plan.amount;
        details.status = models::STATUS_PENDING.into();
        details.created_at = Self::timestamp();
        s.enrollments.insert(
            0,
            ClassEnrollment {
                id: new_id(),
                student_id: student_id.into(),
                class_id: class_id.into(),
                details,
            },
        );
        Ok(())
    }

    pub fn toggle_status(&mut self, index: usize) -> Result<()> {
        self.change(|s| {
            let e = s
                .enrollments
                .get_mut(index)
                .ok_or_else(|| anyhow::anyhow!("Inscrição indisponível"))?;
            e.details.status = if e.details.status == models::STATUS_CONFIRMED {
                models::STATUS_PENDING
            } else {
                models::STATUS_CONFIRMED
            }
            .into();
            Ok(())
        })
    }

    pub fn remove_inscription(&mut self, index: usize) -> Result<()> {
        self.change(|s| {
            ensure!(index < s.enrollments.len(), "Inscrição indisponível");
            s.enrollments.remove(index);
            Ok(())
        })
    }

    pub fn save_class(&mut self, index: Option<usize>, mut class: Class) -> Result<()> {
        ensure!(
            models::CATEGORIES.contains(&class.category.as_str()),
            "Categoria inválida"
        );
        self.change(move |s| {
            match index {
                Some(i) => {
                    let current = s
                        .classes
                        .get_mut(i)
                        .ok_or_else(|| anyhow::anyhow!("Turma indisponível"))?;
                    class.id.clone_from(&current.id);
                    class.teacher_id.clone_from(&current.teacher_id);
                    *current = class;
                }
                None => s.classes.push(class),
            }
            Ok(())
        })
    }

    pub fn delete_class(&mut self, index: usize) -> Result<()> {
        self.change(|s| {
            let class = s
                .classes
                .get(index)
                .ok_or_else(|| anyhow::anyhow!("Turma indisponível"))?;
            ensure!(
                !s.enrollments.iter().any(|i| i.class_id == class.id),
                "A turma possui inscrições"
            );
            s.classes.remove(index);
            Ok(())
        })
    }

    pub fn add_charge(&mut self, mut charge: Charge) -> Result<()> {
        charge.id = new_id();
        ensure!(
            charge.payment.is_none(),
            "Cadastre o pagamento em uma operação separada"
        );
        self.change(move |s| {
            if charge.payer_id.is_empty() {
                charge.payer_id = s
                    .registrations
                    .iter()
                    .find(|m| m.person_id == charge.student_id)
                    .and_then(|m| m.payer_id.clone())
                    .unwrap_or_else(|| charge.student_id.clone());
            }
            s.charges.push(charge);
            Ok(())
        })
    }

    pub fn settle_charge(&mut self, id: &str, date: NaiveDate, method: &str) -> Result<()> {
        self.change(|s| {
            let c = s
                .charges
                .iter_mut()
                .find(|c| c.id == id)
                .ok_or_else(|| anyhow::anyhow!("Cobrança indisponível"))?;
            c.settle(date, method, chrono::Local::now().date_naive())
        })
    }
}

#[cfg(test)]
mod tests;
