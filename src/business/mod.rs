//! Casos de uso e contratos de persistência. Não depende de GUI nem de storage.
pub mod finance;
pub mod models;

use anyhow::{Result, ensure};
use chrono::NaiveDate;
use finance::{Charge, ChargeKind, ChargeOrigin, PaymentProof};
use models::{
    AcademicCycle, BillingAccount, BillingAccountMember, Class, ClassEnrollment, EnrollmentDetails,
    EnrollmentForm, Person, Store, StudentRegistration, Teacher, new_id, normalize_cpf,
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

pub enum EnrollmentPerson {
    Existing(String),
    New(Person),
}

pub enum EnrollmentPayer {
    Student,
    Guardian,
    Other(EnrollmentPerson),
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

    pub fn set_academic_cycle(&mut self, cycle: AcademicCycle) -> Result<()> {
        if self.state.academic_cycle == cycle {
            return Ok(());
        }
        self.change(|s| {
            s.academic_cycle = cycle;
            Ok(())
        })
    }

    pub fn set_trial_price(&mut self, cents: i64) -> Result<()> {
        if self.state.trial_price_cents == Some(cents) {
            return Ok(());
        }
        self.change(|s| {
            s.trial_price_cents = Some(cents);
            Ok(())
        })
    }

    pub fn enrollment_registration(
        &self,
        person_id: Option<&str>,
        cpf: &str,
    ) -> Option<&StudentRegistration> {
        let person_id =
            person_id.or_else(|| self.state.person_by_cpf(cpf).map(|p| p.id.as_str()))?;
        self.state
            .registrations
            .iter()
            .find(|r| r.person_id == person_id)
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
        // Allow legacy accounts to be opened and repaired without blocking
        // unrelated writes, but never introduce a responsible person without CPF.
        for account in &next.billing_accounts {
            let id = &account.responsible_id;
            if !self
                .state
                .billing_account(&account.id)
                .is_some_and(|old| old.responsible_id == *id)
            {
                ensure!(
                    !next
                        .billing_accounts
                        .iter()
                        .any(|other| other.id != account.id && other.responsible_id == *id),
                    "O responsável já tem uma conta. Reutilize a conta existente."
                );
            }
            if next.person(id).is_some_and(|p| p.cpf.is_none()) {
                ensure!(
                    self.state.billing_account(&account.id).is_some_and(|old| {
                        old.responsible_id == *id
                            && self.state.person(id).is_some_and(|p| p.cpf.is_none())
                    }),
                    "O responsável pela conta de cobrança precisa ter CPF. Atualize o cadastro em Pessoas."
                );
            }
        }
        self.repository.save(&next)?;
        self.state = next;
        Ok(())
    }

    fn prepare_person(person: &mut Person) -> Result<()> {
        ensure!(!person.name.trim().is_empty(), "Informe o nome");
        person.cpf = person.cpf.as_deref().and_then(normalize_cpf);
        let email = person.email.take().unwrap_or_default();
        let phone = person.phone.take().unwrap_or_default();
        person.set_contacts(&email, &phone)
    }

    pub fn save_person(&mut self, mut person: Person) -> Result<String> {
        Self::prepare_person(&mut person)?;
        let new = person.id.is_empty();
        if new {
            person.id = new_id();
        }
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
            Self::ensure_student(s, person_id, true)?;
            Ok(())
        })
    }

    fn ensure_student<'a>(
        s: &'a mut Store,
        person_id: &str,
        automatic_account: bool,
    ) -> Result<&'a mut StudentRegistration> {
        if let Some(i) = s
            .registrations
            .iter()
            .position(|m| m.person_id == person_id)
        {
            return Ok(&mut s.registrations[i]);
        }
        let person = s
            .person(person_id)
            .ok_or_else(|| anyhow::anyhow!("Pessoa indisponível"))?;
        if automatic_account
            && person.can_manage_billing()
            && person.cpf.is_some()
            && s.billing_account_for(person_id).is_none()
        {
            Self::link_enrollment_payer(s, person_id, person_id)?;
        }
        s.registrations.push(StudentRegistration {
            person_id: person_id.into(),
            guardian_id: None,
            registered_at: Self::timestamp(),
            fee_cents: Some(models::REGISTRATION_FEE_CENTS),
        });
        Ok(s.registrations.last_mut().unwrap())
    }

    pub fn create_billing_account(&mut self, name: &str, responsible_id: &str) -> Result<String> {
        let id = new_id();
        self.change(|s| {
            s.billing_accounts.push(BillingAccount {
                id: id.clone(),
                name: name.trim().into(),
                responsible_id: responsible_id.into(),
            });
            Ok(())
        })?;
        Ok(id)
    }

    pub fn set_billing_account_responsible(
        &mut self,
        account_id: &str,
        person_id: &str,
    ) -> Result<()> {
        self.change(|s| {
            let account = s
                .billing_accounts
                .iter_mut()
                .find(|a| a.id == account_id)
                .ok_or_else(|| anyhow::anyhow!("Conta de cobrança indisponível"))?;
            account.responsible_id = person_id.into();
            Ok(())
        })
    }

    pub fn assign_billing_account(&mut self, person_id: &str, account_id: &str) -> Result<()> {
        self.change(|s| {
            if let Some(member) = s
                .billing_account_members
                .iter_mut()
                .find(|m| m.person_id == person_id)
            {
                member.account_id = account_id.into();
            } else {
                s.billing_account_members.push(BillingAccountMember {
                    person_id: person_id.into(),
                    account_id: account_id.into(),
                });
            }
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
            class.teacher_id = person_id.map(str::to_owned);
            Ok(())
        })
    }

    pub fn register_teacher(
        &mut self,
        existing_id: Option<&str>,
        mut person: Person,
    ) -> Result<()> {
        let id = if let Some(id) = existing_id {
            ensure!(self.state.person(id).is_some(), "Pessoa indisponível");
            id.to_owned()
        } else {
            Self::prepare_person(&mut person)?;
            person.id = new_id();
            person.id.clone()
        };
        self.change(move |s| {
            if existing_id.is_none() {
                s.people.push(person);
            }
            ensure!(
                !s.teachers.iter().any(|t| t.person_id == id),
                "Esta pessoa já está cadastrada como professora"
            );
            s.teachers.push(Teacher { person_id: id });
            Ok(())
        })
    }

    #[cfg(test)]
    pub fn enroll(
        &mut self,
        entry: EnrollmentForm,
        class_id: &str,
        person_id: Option<&str>,
    ) -> Result<()> {
        self.enroll_inner(entry, class_id, person_id, None, None)
    }

    pub fn enroll_with_billing(
        &mut self,
        entry: EnrollmentForm,
        class_id: &str,
        person_id: Option<&str>,
        guardian: Option<EnrollmentPerson>,
        payer: EnrollmentPayer,
    ) -> Result<()> {
        self.enroll_inner(entry, class_id, person_id, guardian, Some(payer))
    }

    fn enroll_inner(
        &mut self,
        entry: EnrollmentForm,
        class_id: &str,
        person_id: Option<&str>,
        guardian: Option<EnrollmentPerson>,
        payer: Option<EnrollmentPayer>,
    ) -> Result<()> {
        if person_id.is_none() {
            ensure!(!entry.name.trim().is_empty(), "Informe o nome");
            ensure!(entry.birth_date.len() >= 10, "Informe a data de nascimento");
        }
        let details = EnrollmentDetails {
            plan: entry.plan,
            days: entry.days,
            schedule: entry.schedule,
            private_days: entry.private_days,
            workshop_due: entry.workshop_due,
            workshop_discount: entry.workshop_discount,
            payment_method: entry.payment_method,
            notes: entry.notes,
            accepted_terms: entry.accepted_terms,
            image_consent: entry.image_consent,
            ..Default::default()
        };
        self.change(move |s| {
            let updating_contacts = person_id.is_none();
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
                    birth_date: entry.birth_date.clone(),
                    cpf: normalize_cpf(&entry.cpf),
                    ..Default::default()
                });
                id
            };
            if updating_contacts {
                let person = s.people.iter_mut().find(|p| p.id == person_id).unwrap();
                if person.birth_date.is_empty() {
                    person.birth_date.clone_from(&entry.birth_date);
                }
                let email = if entry.email.trim().is_empty() {
                    person.email.clone().unwrap_or_default()
                } else {
                    entry.email
                };
                let phone = if entry.whatsapp.trim().is_empty() {
                    person.phone.clone().unwrap_or_default()
                } else {
                    entry.whatsapp
                };
                person.set_contacts(&email, &phone)?;
            }
            let guardian = guardian
                .map(|person| Self::resolve_enrollment_person(s, person))
                .transpose()?;
            let first = !s.registrations.iter().any(|r| r.person_id == person_id);
            let registration = Self::ensure_student(s, &person_id, payer.is_none())?;
            if let Some(id) = guardian {
                ensure!(
                    id != person_id,
                    "O responsável pelo aluno deve ser outra pessoa"
                );
                registration.guardian_id = Some(id);
            }
            let guardian_id = registration.guardian_id.clone();
            if let Some(payer) = payer {
                let owner_id = match payer {
                    EnrollmentPayer::Student => person_id.clone(),
                    EnrollmentPayer::Guardian => guardian_id.ok_or_else(|| {
                        anyhow::anyhow!("Selecione ou cadastre o responsável pelo aluno primeiro")
                    })?,
                    EnrollmentPayer::Other(person) => Self::resolve_enrollment_person(s, person)?,
                };
                Self::link_enrollment_payer(s, &person_id, &owner_id)?;
            }
            Self::add_inscription(s, &person_id, class_id, details, first)
        })
    }

    fn resolve_enrollment_person(s: &mut Store, person: EnrollmentPerson) -> Result<String> {
        match person {
            EnrollmentPerson::Existing(id) => {
                ensure!(s.person(&id).is_some(), "Responsável indisponível");
                Ok(id)
            }
            EnrollmentPerson::New(mut person) => {
                Self::prepare_person(&mut person)?;
                person.id = new_id();
                let id = person.id.clone();
                s.people.push(person);
                Ok(id)
            }
        }
    }

    fn link_enrollment_payer(s: &mut Store, student: &str, owner_id: &str) -> Result<()> {
        let owner = s
            .person(owner_id)
            .ok_or_else(|| anyhow::anyhow!("Responsável indisponível"))?;
        ensure!(
            owner.cpf.is_some() && owner.can_manage_billing(),
            "O responsável financeiro precisa ter CPF, e-mail e telefone"
        );
        if s.billing_account_for(student)
            .is_some_and(|a| a.responsible_id == owner_id)
        {
            return Ok(());
        }
        let mut accounts = s
            .billing_accounts
            .iter()
            .filter(|a| a.responsible_id == owner_id);
        let account_id = if let Some(account) = accounts.next() {
            ensure!(
                accounts.next().is_none(),
                "O responsável tem contas legadas duplicadas. Resolva em Contas de cobrança antes de fazer um novo vínculo."
            );
            account.id.clone()
        } else {
            let id = new_id();
            s.billing_accounts.push(BillingAccount {
                id: id.clone(),
                name: owner.name.clone(),
                responsible_id: owner_id.into(),
            });
            id
        };
        if let Some(member) = s
            .billing_account_members
            .iter_mut()
            .find(|m| m.person_id == student)
        {
            member.account_id = account_id;
        } else {
            s.billing_account_members.push(BillingAccountMember {
                person_id: student.into(),
                account_id,
            });
        }
        Ok(())
    }

    pub fn subscribe(
        &mut self,
        student_id: &str,
        class_id: &str,
        details: EnrollmentDetails,
    ) -> Result<()> {
        self.change(move |s| Self::add_inscription(s, student_id, class_id, details, false))
    }

    fn timestamp() -> String {
        chrono::Local::now()
            .format("%d/%m/%Y, %H:%M:%S")
            .to_string()
    }

    fn validate_guardian(s: &Store, student_id: &str, today: NaiveDate) -> Result<()> {
        let age = |person: &Person| {
            NaiveDate::parse_from_str(person.birth_date.trim(), "%d/%m/%Y")
                .ok()
                .and_then(|birth| today.years_since(birth))
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "Informe uma data de nascimento válida para {} em Pessoas.",
                        person.name
                    )
                })
        };
        let student = s
            .person(student_id)
            .ok_or_else(|| anyhow::anyhow!("Aluno indisponível"))?;
        let guardian = s
            .registrations
            .iter()
            .find(|r| r.person_id == student_id)
            .and_then(|r| r.guardian_id.as_deref())
            .and_then(|id| s.person(id));
        if age(student)? < 18 {
            let guardian = guardian.ok_or_else(|| {
                anyhow::anyhow!(
                    "Selecione ou cadastre um responsável adulto pelo aluno menor de idade."
                )
            })?;
            ensure!(
                age(guardian)? >= 18,
                "O responsável pelo aluno precisa ter 18 anos ou mais."
            );
        }
        Ok(())
    }

    fn add_inscription(
        s: &mut Store,
        student_id: &str,
        class_id: &str,
        mut details: EnrollmentDetails,
        first: bool,
    ) -> Result<()> {
        ensure!(
            s.registrations.iter().any(|m| m.person_id == student_id),
            "Pessoa ainda não é aluna"
        );
        ensure!(details.accepted_terms, "É necessário aceitar o contrato");
        ensure!(
            models::PAYMENT_METHODS.contains(&details.payment_method.as_str()),
            "Selecione a forma de pagamento"
        );
        Self::validate_guardian(s, student_id, chrono::Local::now().date_naive())?;
        let class = s
            .classes
            .iter()
            .find(|c| c.id == class_id)
            .ok_or_else(|| anyhow::anyhow!("Turma indisponível"))?;
        ensure!(
            !s.enrollments
                .iter()
                .any(|e| e.is_active() && e.student_id == student_id && e.class_id == class_id),
            "O aluno já tem uma inscrição nesta turma"
        );
        let private_limit = class
            .schedule
            .as_ref()
            .and_then(models::ClassSchedule::private_days_limit);
        ensure!(
            private_limit.is_some() || details.private_days.is_none(),
            "Somente aulas particulares são contratadas por dia"
        );
        if let Some(schedule) = &class.schedule {
            details.amount = match private_limit {
                Some(limit) => details
                    .private_days
                    .and_then(|days| class.private_total(days))
                    .ok_or_else(|| {
                        anyhow::anyhow!("Informe de 1 a {limit} dias para a aula particular")
                    })?,
                None => class.amount,
            };
            details.plan = schedule.label().into();
            details.days = schedule.days();
            details.schedule = schedule.hours();
        } else {
            ensure!(
                models::DAYS.contains(&details.days.as_str()),
                "Selecione os dias"
            );
            let plan = models::class_plans(class)
                .into_iter()
                .find(|p| p.label == details.plan)
                .ok_or_else(|| anyhow::anyhow!("Plano indisponível"))?;
            details.amount = plan.amount;
        }
        details.status = models::STATUS_PENDING.into();
        details.created_at = Self::timestamp();
        details.cancelled_at = None;
        let id = new_id();
        let workshop = match class
            .schedule
            .as_ref()
            .and_then(models::ClassSchedule::workshop_period)
        {
            Some((start, end)) => {
                let due = details
                    .workshop_due
                    .ok_or_else(|| anyhow::anyhow!("Informe o vencimento do workshop."))?;
                let cents = finance::cents(&format!("{:.2}", details.amount))?;
                Some(Charge {
                    id: new_id(),
                    student_id: student_id.into(),
                    billing_account_id: String::new(),
                    payer_id: String::new(),
                    description: format!("Workshop — {}", class.name),
                    due,
                    cents,
                    discount: details.workshop_discount.unwrap_or(0),
                    payment: None,
                    origin: Some(ChargeOrigin {
                        enrollment_id: id.clone(),
                        kind: ChargeKind::Workshop,
                        service_start: start,
                        service_end: end,
                    }),
                })
            }
            _ => {
                ensure!(
                    details.workshop_due.is_none() && details.workshop_discount.is_none(),
                    "Vencimento e desconto de workshop só se aplicam a workshops."
                );
                None
            }
        };
        if let Some(charge) = workshop {
            Self::issue_charge(s, charge)?;
            if first {
                // Zero is an explicit waiver; no debt or fictitious payment.
                s.registrations
                    .iter_mut()
                    .find(|r| r.person_id == student_id)
                    .unwrap()
                    .fee_cents = Some(0);
            }
        }
        s.enrollments.insert(
            0,
            ClassEnrollment {
                id,
                student_id: student_id.into(),
                class_id: class_id.into(),
                details,
            },
        );
        Ok(())
    }

    pub fn set_enrollment_confirmed(&mut self, index: usize, confirmed: bool) -> Result<()> {
        self.change(|s| {
            let e = s
                .enrollments
                .get_mut(index)
                .filter(|e| e.is_active())
                .ok_or_else(|| anyhow::anyhow!("Inscrição indisponível"))?;
            e.details.status = if confirmed {
                models::STATUS_CONFIRMED
            } else {
                models::STATUS_PENDING
            }
            .into();
            Ok(())
        })
    }

    pub fn remove_inscription(&mut self, index: usize) -> Result<()> {
        self.change(|s| {
            let enrollment = s
                .enrollments
                .get(index)
                .filter(|e| e.is_active())
                .ok_or_else(|| anyhow::anyhow!("Inscrição indisponível"))?;
            if s.classes
                .iter()
                .any(|class| class.id == enrollment.class_id && class.is_regular())
            {
                s.enrollments[index].details.cancelled_at = Some(Self::timestamp());
                return Ok(());
            }
            ensure!(
                !s.charges.iter().any(|c| c
                    .origin
                    .as_ref()
                    .is_some_and(|o| o.enrollment_id == enrollment.id)),
                "Não é possível excluir uma inscrição de workshop com cobrança emitida."
            );
            s.enrollments.remove(index);
            Ok(())
        })
    }

    /// Instala as turmas escolhidas no assistente sem duplicar nem substituir dados existentes.
    pub fn setup_classes(&mut self, classes: Vec<Class>) -> Result<()> {
        if classes.is_empty() {
            return Ok(());
        }
        for class in &classes {
            if let Some(schedule) = &class.schedule {
                schedule.require_end_time()?;
            }
        }
        if !self.state.classes.is_empty() {
            // Uma tentativa anterior pode ter gravado as turmas antes de salvar a configuração.
            let existing = &self.state.classes;
            ensure!(
                existing.len() == classes.len()
                    && existing.iter().zip(&classes).all(|(a, b)| {
                        a.name == b.name
                            && a.amount == b.amount
                            && a.category == b.category
                            && a.schedule == b.schedule
                    }),
                "Esse banco já tem turmas. Remova as turmas da configuração para usar as existentes ou escolha outra pasta"
            );
            return Ok(());
        }
        self.change(move |s| {
            for (index, class) in classes.iter().enumerate() {
                Self::check_room(class, &classes[..index])?;
            }
            s.classes = classes;
            Ok(())
        })
    }

    fn check_room(class: &Class, others: &[Class]) -> Result<()> {
        if let Some(schedule) = &class.schedule {
            for other in others.iter().filter(|other| other.id != class.id) {
                if other
                    .schedule
                    .as_ref()
                    .is_some_and(|existing| schedule.conflicts_with(existing))
                {
                    anyhow::bail!("A sala já está ocupada por {} neste horário.", other.name);
                }
            }
        }
        Ok(())
    }

    /// Grava os dados da turma e seu vínculo opcional com uma pessoa na mesma operação.
    pub fn save_class(&mut self, index: Option<usize>, mut class: Class) -> Result<()> {
        if let Some(schedule) = &class.schedule {
            schedule.require_end_time()?;
        }
        self.change(move |s| {
            match index {
                Some(i) => {
                    let current = s
                        .classes
                        .get(i)
                        .ok_or_else(|| anyhow::anyhow!("Turma indisponível"))?;
                    class.id.clone_from(&current.id);
                    if class.schedule != current.schedule {
                        Self::check_room(&class, &s.classes)?;
                    }
                    s.classes[i] = class;
                }
                None => {
                    Self::check_room(&class, &s.classes)?;
                    s.classes.push(class);
                }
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
        ensure!(
            charge.origin.is_none(),
            "Cobranças vinculadas são emitidas pela inscrição."
        );
        self.change(move |s| Self::issue_charge(s, charge))
    }

    fn issue_charge(s: &mut Store, mut charge: Charge) -> Result<()> {
        ensure!(
            s.registrations
                .iter()
                .any(|m| m.person_id == charge.student_id),
            "Pessoa ainda não é aluna"
        );
        let account = s
            .billing_account_for(&charge.student_id)
            .ok_or_else(|| anyhow::anyhow!("Vincule o aluno a uma conta antes de cobrar"))?;
        ensure!(
            s.person(&account.responsible_id)
                .is_some_and(|p| p.cpf.is_some()),
            "Cadastre o CPF do responsável em Pessoas antes de emitir uma cobrança."
        );
        charge.billing_account_id.clone_from(&account.id);
        charge.payer_id.clone_from(&account.responsible_id);
        s.charges.push(charge);
        Ok(())
    }

    /// Commits the reviewed payment and its evidence together.
    pub fn confirm_payment(
        &mut self,
        id: &str,
        date: NaiveDate,
        method: &str,
        proof: PaymentProof,
    ) -> Result<()> {
        self.change(|s| {
            let c = s
                .charges
                .iter_mut()
                .find(|c| c.id == id)
                .ok_or_else(|| anyhow::anyhow!("Cobrança indisponível"))?;
            c.settle(date, method, chrono::Local::now().date_naive(), proof)
        })
    }

    #[cfg(test)]
    pub(crate) fn settle_charge(&mut self, id: &str, date: NaiveDate, method: &str) -> Result<()> {
        self.confirm_payment(id, date, method, finance::test_proof())
    }

    pub fn correct_payment(
        &mut self,
        from: &str,
        to: &str,
        operator: &str,
        reason: &str,
    ) -> Result<()> {
        let (operator, reason) = (operator.trim(), reason.trim());
        ensure!(
            !operator.is_empty() && !reason.is_empty(),
            "Informe quem corrigiu a baixa e o motivo."
        );
        self.change(|s| {
            let position = |id| {
                s.charges
                    .iter()
                    .position(|charge| charge.id == id)
                    .ok_or_else(|| anyhow::anyhow!("Cobrança indisponível"))
            };
            let (source, target) = (position(from)?, position(to)?);
            ensure!(
                s.charges[target].can_receive_payment_from(&s.charges[source]),
                "Selecione outra cobrança em aberto, do mesmo pagador e valor líquido."
            );
            let mut payment = s.charges[source].payment.take().unwrap();
            payment.corrections.push(finance::PaymentCorrection {
                from_charge_id: from.into(),
                to_charge_id: to.into(),
                operator: operator.into(),
                reason: reason.into(),
                corrected_at: chrono::Utc::now(),
            });
            s.charges[target].payment = Some(payment);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
