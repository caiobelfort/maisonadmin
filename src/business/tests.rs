//! Casos de uso sem banco, arquivos ou janela: prova da fronteira de storage.
use super::*;
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct Memory {
    data: Store,
    fail_save: bool,
    writes: usize,
}

#[derive(Clone)]
struct MemoryAdapter(Rc<RefCell<Memory>>);

impl Repository for MemoryAdapter {
    fn load(&self) -> Result<Store> {
        Ok(self.0.borrow().data.clone())
    }
    fn save(&self, data: &Store) -> Result<()> {
        let mut memory = self.0.borrow_mut();
        ensure!(!memory.fail_save, "Falha simulada de storage");
        memory.data = data.clone();
        memory.writes += 1;
        Ok(())
    }
}
fn fixture() -> (Service, Rc<RefCell<Memory>>) {
    let memory = Rc::new(RefCell::new(Memory {
        data: Store {
            classes: vec![test_class()],
            ..Store::default()
        },
        ..Memory::default()
    }));
    let adapter = MemoryAdapter(memory.clone());
    let service = Service::open(Box::new(adapter)).unwrap();
    (service, memory)
}

fn test_class() -> Class {
    Class::new("Baby".into(), 220., "infantil".into())
}

fn enrollment() -> EnrollmentForm {
    let class = &test_class();
    EnrollmentForm {
        name: "Ana".into(),
        birth_date: "01/01/2000".into(),
        cpf: "123.456.789-00".into(),
        whatsapp: "(98) 99999-9999".into(),
        email: "ana@example.test".into(),
        class: class.name().into(),
        plan: models::class_plans(class)[0].label.clone(),
        days: models::DAYS[0].into(),
        payment_method: "PIX".into(),
        accepted_terms: true,
        ..Default::default()
    }
}

fn enroll(service: &mut Service, ficha: EnrollmentForm) -> Result<()> {
    let class = service.state().classes[0].id.clone();
    service.enroll(ficha, &class, None)
}

#[test]
fn enrollment_uses_student_data_for_own_billing_account() {
    let (mut service, memory) = fixture();
    let class = service.state().classes[0].id.clone();
    let mut incomplete = enrollment();
    incomplete.cpf.clear();
    assert!(
        service
            .enroll_with_billing(incomplete, &class, None, None, EnrollmentPayer::Student)
            .is_err()
    );
    assert!(service.state().people.is_empty());
    service
        .enroll_with_billing(enrollment(), &class, None, None, EnrollmentPayer::Student)
        .unwrap();
    let store = service.state();
    let student = &store.registrations[0].person_id;
    assert_eq!(store.people.len(), 1);
    assert_eq!(
        &store.billing_account_for(student).unwrap().responsible_id,
        student
    );
    assert_eq!(memory.borrow().writes, 1);
}

#[test]
fn enrollment_saves_new_payer_atomically_and_reuses_existing_account() {
    let (mut service, memory) = fixture();
    let class = service.state().classes[0].id.clone();
    let payer = Person {
        name: "Responsável".into(),
        cpf: Some("98765432100".into()),
        email: Some("payer@example.test".into()),
        phone: Some("98988888888".into()),
        ..Default::default()
    };
    let mut first = enrollment();
    first.cpf.clear();
    first.email.clear();
    first.whatsapp.clear();
    memory.borrow_mut().fail_save = true;
    assert!(
        service
            .enroll_with_billing(
                first.clone(),
                &class,
                None,
                None,
                EnrollmentPayer::Other(EnrollmentPerson::New(payer.clone()))
            )
            .is_err()
    );
    assert!(service.state().people.is_empty());
    assert!(service.state().billing_accounts.is_empty());
    memory.borrow_mut().fail_save = false;
    service
        .enroll_with_billing(
            first.clone(),
            &class,
            None,
            None,
            EnrollmentPayer::Other(EnrollmentPerson::New(payer)),
        )
        .unwrap();
    let payer_id = service.state().billing_accounts[0].responsible_id.clone();
    first.name = "Outro aluno".into();
    service
        .enroll_with_billing(
            first,
            &class,
            None,
            None,
            EnrollmentPayer::Other(EnrollmentPerson::Existing(payer_id)),
        )
        .unwrap();
    assert_eq!(service.state().billing_accounts.len(), 1);
    assert_eq!(service.state().billing_account_members.len(), 2);
    assert_eq!(memory.borrow().writes, 2);
}

#[test]
fn guardian_can_pay_for_multiple_students_without_duplicate_person_records() {
    let (mut service, memory) = fixture();
    let class = service.state().classes[0].id.clone();
    let other_class = Class::new("Outra turma".into(), 220., "infantil".into());
    let other_class_id = other_class.id.clone();
    service.save_class(None, other_class).unwrap();
    let mut student = enrollment();
    student.birth_date = chrono::Local::now().format("%d/%m/%Y").to_string();
    student.cpf.clear();
    student.email.clear();
    student.whatsapp.clear();
    let guardian = Person {
        name: "Responsável".into(),
        birth_date: "01/01/1980".into(),
        cpf: Some("98765432100".into()),
        email: Some("guardian@example.test".into()),
        phone: Some("98988888888".into()),
        ..Default::default()
    };
    service
        .enroll_with_billing(
            student.clone(),
            &class,
            None,
            Some(EnrollmentPerson::New(guardian)),
            EnrollmentPayer::Guardian,
        )
        .unwrap();
    let registration = &service.state().registrations[0];
    let guardian_id = registration.guardian_id.clone().unwrap();
    let student_id = registration.person_id.clone();

    student.name = "Outro aluno".into();
    service
        .enroll_with_billing(
            student.clone(),
            &class,
            None,
            Some(EnrollmentPerson::Existing(guardian_id.clone())),
            EnrollmentPayer::Guardian,
        )
        .unwrap();
    service
        .enroll_with_billing(
            student,
            &other_class_id,
            Some(&student_id),
            None,
            EnrollmentPayer::Guardian,
        )
        .unwrap();

    let store = service.state();
    assert_eq!(store.people.len(), 3);
    assert_eq!(store.registrations.len(), 2);
    assert_eq!(store.billing_accounts.len(), 1);
    assert_eq!(store.billing_accounts[0].responsible_id, guardian_id);
    for registration in &store.registrations {
        assert_eq!(
            registration.guardian_id.as_deref(),
            Some(guardian_id.as_str())
        );
        assert_eq!(
            store
                .billing_account_for(&registration.person_id)
                .unwrap()
                .id,
            store.billing_accounts[0].id
        );
    }
    assert_eq!(memory.borrow().writes, 4);
}

#[test]
fn guardian_payer_requires_a_guardian_with_billing_details_without_partial_writes() {
    let (mut service, memory) = fixture();
    let class = service.state().classes[0].id.clone();
    let incomplete_guardian = Person {
        name: "Responsável".into(),
        ..Default::default()
    };
    for guardian in [None, Some(EnrollmentPerson::New(incomplete_guardian))] {
        assert!(
            service
                .enroll_with_billing(
                    enrollment(),
                    &class,
                    None,
                    guardian,
                    EnrollmentPayer::Guardian
                )
                .is_err()
        );
    }
    assert!(service.state().people.is_empty());
    assert!(service.state().registrations.is_empty());
    assert!(service.state().billing_accounts.is_empty());
    assert_eq!(memory.borrow().writes, 0);
}

#[test]
fn teacher_registration_can_create_or_reuse_a_person_without_enrolling_them() {
    let (mut service, memory) = fixture();
    service
        .register_teacher(
            None,
            Person {
                name: "Professora".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let another = service
        .save_person(Person {
            name: "Segunda professora".into(),
            ..Default::default()
        })
        .unwrap();
    service
        .register_teacher(Some(&another), Person::default())
        .unwrap();
    assert!(
        service
            .register_teacher(Some(&another), Person::default())
            .is_err()
    );
    assert_eq!(service.state().people.len(), 2);
    assert_eq!(memory.borrow().data.teachers.len(), 2);
    assert!(service.state().registrations.is_empty());
    assert!(service.state().billing_accounts.is_empty());
}

fn charge(service: &Service) -> Charge {
    Charge {
        id: String::new(),
        student_id: service.state().registrations[0].person_id.clone(),
        billing_account_id: String::new(),
        payer_id: String::new(),
        description: "Mensalidade".into(),
        due: chrono::Local::now().date_naive(),
        cents: 22000,
        discount: 2000,
        payment: None,
        origin: None,
    }
}

#[test]
fn full_workflow_without_sqlite_or_gui() {
    let (mut service, memory) = fixture();
    enroll(&mut service, enrollment()).unwrap();
    assert!(!service.state().enrollments[0].id.is_empty());
    service.set_enrollment_confirmed(0, true).unwrap();
    assert!(service.state().enrollment_forms()[0].is_confirmed());
    service.add_charge(charge(&service)).unwrap();
    let id = service.state().charges[0].id.clone();
    service.remove_inscription(0).unwrap();
    assert_eq!(service.state().registrations.len(), 1);
    assert_eq!(service.state().charges.len(), 1);
    service
        .settle_charge(&id, chrono::Local::now().date_naive(), "PIX")
        .unwrap();
    assert!(
        service
            .settle_charge(&id, chrono::Local::now().date_naive(), "PIX")
            .is_err()
    );
    assert_eq!(
        service.state().charges[0].payment.as_ref().unwrap().cents,
        20000
    );
    assert_eq!(
        memory.borrow().data.charges[0]
            .payment
            .as_ref()
            .unwrap()
            .cents,
        20000
    );
}

#[test]
fn failures_do_not_publish_unpersisted_state() {
    let (mut service, memory) = fixture();
    memory.borrow_mut().fail_save = true;
    assert!(enroll(&mut service, enrollment()).is_err());
    assert!(service.state().people.is_empty());
    assert!(service.state().registrations.is_empty());
    assert!(service.state().enrollments.is_empty());
    memory.borrow_mut().fail_save = false;
    enroll(&mut service, enrollment()).unwrap();
    memory.borrow_mut().fail_save = true;
    assert!(service.set_enrollment_confirmed(0, true).is_err());
    assert!(!service.state().enrollment_forms()[0].is_confirmed());
    assert!(service.add_charge(charge(&service)).is_err());
    assert!(service.state().charges.is_empty());
    assert!(service.remove_inscription(0).is_err());
    assert_eq!(service.state().enrollments.len(), 1);
    let original = service.state().classes.len();
    assert!(
        service
            .save_class(None, Class::new("Nova".into(), 100., "adulto".into()))
            .is_err()
    );
    assert!(service.delete_class(0).is_err());
    assert_eq!(service.state().classes.len(), original);
}

#[test]
fn validation_cannot_be_bypassed_by_a_different_gui() {
    let (mut service, memory) = fixture();
    let mut invalid = enrollment();
    invalid.accepted_terms = false;
    assert!(enroll(&mut service, invalid).is_err());
    let mut valid = enrollment();
    valid.amount = 1.;
    enroll(&mut service, valid).unwrap();
    assert_eq!(service.state().enrollments[0].details.amount, 220.);
    let mut orphan = charge(&service);
    orphan.student_id = "missing".into();
    assert!(service.add_charge(orphan).is_err());
    let mut invalid = charge(&service);
    invalid.discount = invalid.cents;
    assert!(service.add_charge(invalid).is_err());
    service.add_charge(charge(&service)).unwrap();
    let id = service.state().charges[0].id.clone();
    assert!(
        service
            .settle_charge(
                &id,
                chrono::Local::now().date_naive().succ_opt().unwrap(),
                "PIX"
            )
            .is_err()
    );
    assert!(
        service
            .settle_charge(&id, chrono::Local::now().date_naive(), "invalid")
            .is_err()
    );
    assert!(memory.borrow().data.charges[0].payment.is_none());
}

#[test]
fn class_crud_is_storage_independent() {
    let (mut service, _) = fixture();
    service
        .save_class(None, Class::new("Pilates".into(), 120., "adulto".into()))
        .unwrap();
    let i = service.state().classes.len() - 1;
    service
        .save_class(
            Some(i),
            Class::new("Pilates 2".into(), 150., "adulto".into()),
        )
        .unwrap();
    assert_eq!(service.state().classes[i].name(), "Pilates 2");
    service.delete_class(i).unwrap();
    assert_eq!(service.state().classes.len(), 1);
    assert!(service.delete_class(999).is_err());
}

#[test]
fn financial_summary_respects_due_date_and_payment() {
    let (mut service, _) = fixture();
    enroll(&mut service, enrollment()).unwrap();
    let today = chrono::Local::now().date_naive();
    let mut overdue = charge(&service);
    overdue.due = today.pred_opt().unwrap();
    service.add_charge(overdue).unwrap();
    service.add_charge(charge(&service)).unwrap();
    service.add_charge(charge(&service)).unwrap();
    let id = service.state().charges[2].id.clone();
    service.settle_charge(&id, today, "PIX").unwrap();
    let summary = service.financial_summary(today);
    assert_eq!(
        (summary.overdue, summary.pending, summary.paid),
        (20000, 20000, 20000)
    );
}

#[test]
fn correcting_payment_is_atomic_and_does_not_change_total_received() {
    let (mut service, memory) = fixture();
    enroll(&mut service, enrollment()).unwrap();
    let today = chrono::Local::now().date_naive();
    let mut may = charge(&service);
    may.description = "Maio".into();
    may.due = today.pred_opt().unwrap();
    service.add_charge(may).unwrap();
    let mut june = charge(&service);
    june.description = "Junho".into();
    service.add_charge(june).unwrap();
    let mut different = charge(&service);
    different.cents += 1;
    service.add_charge(different).unwrap();
    let [from, to, other] = std::array::from_fn(|i| service.state().charges[i].id.clone());
    service.settle_charge(&from, today, "PIX").unwrap();
    assert!(
        service
            .correct_payment(&from, &to, "", "Mês errado")
            .is_err()
    );
    assert!(
        service
            .correct_payment(&from, &from, "Ana", "Mês errado")
            .is_err()
    );
    assert!(
        service
            .correct_payment(&from, &other, "Ana", "Mês errado")
            .is_err()
    );
    service.settle_charge(&other, today, "PIX").unwrap();
    assert!(
        service
            .correct_payment(&other, &from, "Ana", "Mês errado")
            .is_err()
    );
    memory.borrow_mut().fail_save = true;
    assert!(
        service
            .correct_payment(&from, &to, "Ana", "Mês errado")
            .is_err()
    );
    assert!(service.state().charges[0].payment.is_some());
    assert!(service.state().charges[1].payment.is_none());
    memory.borrow_mut().fail_save = false;
    let paid = service.financial_summary(today).paid;
    service
        .correct_payment(&from, &to, " Ana ", " Mês errado ")
        .unwrap();
    assert_eq!(service.financial_summary(today).paid, paid);
    assert_eq!(service.state().charges[0].status(today), "Vencida");
    let payment = service.state().charges[1].payment.as_ref().unwrap();
    assert_eq!(payment.date, today);
    assert_eq!(payment.proof.as_ref().unwrap().bytes, b"%PDF");
    let audit = &payment.corrections[0];
    assert_eq!((&audit.from_charge_id, &audit.to_charge_id), (&from, &to));
    assert_eq!(
        (audit.operator.as_str(), audit.reason.as_str()),
        ("Ana", "Mês errado")
    );
    service
        .correct_payment(&to, &from, "Bia", "Revisão")
        .unwrap();
    assert_eq!(
        service.state().charges[0]
            .payment
            .as_ref()
            .unwrap()
            .corrections
            .len(),
        2
    );
}

#[test]
fn unreadable_repository_aborts_startup_without_saving() {
    struct Unreadable;
    impl Repository for Unreadable {
        fn load(&self) -> Result<Store> {
            anyhow::bail!("Banco indisponível")
        }
        fn save(&self, _: &Store) -> Result<()> {
            panic!("Não pode substituir um banco ilegível")
        }
    }
    assert!(Service::open(Box::new(Unreadable)).is_err());
}

#[test]
fn failed_payment_save_is_not_shown_as_paid() {
    let (mut service, memory) = fixture();
    enroll(&mut service, enrollment()).unwrap();
    service.add_charge(charge(&service)).unwrap();
    let id = service.state().charges[0].id.clone();
    memory.borrow_mut().fail_save = true;
    assert!(
        service
            .settle_charge(&id, chrono::Local::now().date_naive(), "PIX")
            .is_err()
    );
    assert!(service.state().charges[0].payment.is_none());
    assert!(memory.borrow().data.charges[0].payment.is_none());
}

#[test]
fn shared_account_tracks_members_and_preserves_issued_charges() {
    let (mut service, _) = fixture();
    enroll(&mut service, enrollment()).unwrap();
    let student = service.state().registrations[0].person_id.clone();
    let personal = service
        .state()
        .billing_account_for(&student)
        .unwrap()
        .id
        .clone();
    let guardian = service
        .save_person(Person {
            name: "Bia".into(),
            cpf: Some("98765432100".into()),
            email: Some("bia@example.test".into()),
            phone: Some("98988888888".into()),
            birth_date: "01/01/2000".into(),
            ..Default::default()
        })
        .unwrap();
    let shared = service
        .create_billing_account("Família", &guardian)
        .unwrap();
    assert!(service.assign_billing_account(&student, "missing").is_err());
    assert!(
        service
            .set_billing_account_responsible(&shared, "missing")
            .is_err()
    );
    service.assign_billing_account(&student, &shared).unwrap();
    service.assign_billing_account(&guardian, &shared).unwrap();
    assert_eq!(service.state().registrations.len(), 1);
    service.add_charge(charge(&service)).unwrap();
    assert_eq!(service.state().charges[0].billing_account_id, shared);
    assert_eq!(service.state().charges[0].payer_id, guardian);

    let class = service.state().classes[0].id.clone();
    let f = enrollment();
    let details = EnrollmentDetails {
        accepted_terms: true,
        plan: f.plan.clone(),
        days: f.days.clone(),
        payment_method: f.payment_method.clone(),
        ..Default::default()
    };
    assert!(
        service
            .subscribe(&guardian, &class, details.clone())
            .is_err()
    );
    service.register_student(&guardian).unwrap();
    assert_eq!(
        service.state().billing_account_for(&guardian).unwrap().id,
        shared
    );
    let m = &service.state().registrations[1];
    assert_eq!(m.fee_cents, Some(models::REGISTRATION_FEE_CENTS));
    let registered_at = m.registered_at.clone();
    assert_eq!(service.state().enrollments.len(), 1);
    service.register_student(&guardian).unwrap();
    service.subscribe(&guardian, &class, details).unwrap();
    service.remove_inscription(0).unwrap();
    service.enroll(f, &class, Some(&guardian)).unwrap();
    assert_eq!(service.state().registrations.len(), 2);
    assert_eq!(
        service.state().registrations[1].registered_at,
        registered_at
    );
    assert_eq!(service.state().people.len(), 2);
    assert_eq!(service.state().charges.len(), 1);

    assert!(
        service
            .set_billing_account_responsible(&shared, &student)
            .is_err()
    );
    service.add_charge(charge(&service)).unwrap();
    service.assign_billing_account(&student, &personal).unwrap();
    service.add_charge(charge(&service)).unwrap();
    assert_eq!(service.state().charges[0].billing_account_id, shared);
    assert_eq!(service.state().charges[0].payer_id, guardian);
    assert_eq!(service.state().charges[1].billing_account_id, shared);
    assert_eq!(service.state().charges[1].payer_id, guardian);
    assert_eq!(service.state().charges[2].billing_account_id, personal);
}

#[test]
fn contacts_and_teacher_share_the_person_and_class_rename_preserves_links() {
    let (mut service, _) = fixture();
    let mut f = enrollment();
    f.cpf = "123.456.789-00".into();
    enroll(&mut service, f.clone()).unwrap();
    let student = service.state().registrations[0].person_id.clone();
    f.email = "SECOND@example.test".into();
    f.whatsapp = "98 97777-7777".into();
    let other = Class::new("Outra turma".into(), 220., "infantil".into());
    let other_id = other.id.clone();
    service.save_class(None, other).unwrap();
    service.enroll(f, &other_id, None).unwrap();
    assert_eq!(service.state().registrations.len(), 1);
    let person = service.state().person(&student).unwrap();
    assert_eq!(person.phone.as_deref(), Some("98977777777"));
    assert_eq!(person.email.as_deref(), Some("second@example.test"));
    let class = service.state().classes[0].id.clone();
    service
        .register_teacher(Some(&student), Person::default())
        .unwrap();
    service.set_class_teacher(&class, Some(&student)).unwrap();
    let mut edited = service.state().classes[0].clone();
    edited.name = "Renomeada".into();
    service.save_class(Some(0), edited).unwrap();
    assert_eq!(service.state().classes[0].id, class);
    assert_eq!(
        service.state().classes[0].teacher_id.as_deref(),
        Some(student.as_str())
    );
    assert_eq!(service.state().enrollment_forms()[1].class, "Renomeada");
    assert!(service.delete_class(0).is_err());
}

#[test]
fn saving_a_class_can_assign_replace_or_clear_its_teacher() {
    let (mut service, memory) = fixture();
    service
        .register_teacher(
            None,
            Person {
                name: "Ana".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let ana = service.state().teachers[0].person_id.clone();
    let bia = service
        .save_person(Person {
            name: "Bia".into(),
            ..Default::default()
        })
        .unwrap();

    let mut class = test_class();
    class.teacher_id = Some(ana.clone());
    service.save_class(None, class.clone()).unwrap();
    service.save_class(Some(0), class).unwrap();
    assert_eq!(service.state().teachers.len(), 1);
    assert!(service.state().registrations.is_empty());

    let mut edited = service.state().classes[0].clone();
    edited.teacher_id = Some(bia.clone());
    assert!(service.save_class(Some(0), edited.clone()).is_err());

    service
        .register_teacher(Some(&bia), Person::default())
        .unwrap();
    memory.borrow_mut().fail_save = true;
    assert!(service.save_class(Some(0), edited.clone()).is_err());
    assert_eq!(service.state().classes[0].teacher_id.as_ref(), Some(&ana));

    memory.borrow_mut().fail_save = false;
    service.save_class(Some(0), edited.clone()).unwrap();
    assert_eq!(service.state().classes[0].teacher_id.as_ref(), Some(&bia));
    edited.teacher_id = None;
    service.save_class(Some(0), edited).unwrap();
    assert!(service.state().classes[0].teacher_id.is_none());
    assert_eq!(service.state().classes[1].teacher_id.as_ref(), Some(&ana));
}

#[test]
fn duplicate_enrollment_does_not_write_and_cancellation_allows_reenrollment() {
    let (mut service, memory) = fixture();
    let class = service.state().classes[0].id.clone();
    let form = enrollment();
    enroll(&mut service, form.clone()).unwrap();
    let student_id = service.state().registrations[0].person_id.clone();
    let registration_time = service.state().registrations[0].registered_at.clone();
    let writes = memory.borrow().writes;
    let error = service
        .enroll_with_billing(form.clone(), &class, None, None, EnrollmentPayer::Student)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "O aluno já tem uma inscrição nesta turma"
    );
    assert_eq!(memory.borrow().writes, writes);
    assert_eq!(service.state().enrollments.len(), 1);
    assert_eq!(
        service
            .enrollment_registration(None, &form.cpf)
            .unwrap()
            .person_id,
        student_id
    );

    service.add_charge(charge(&service)).unwrap();
    service.remove_inscription(0).unwrap();
    assert!(service.state().enrollment_forms().is_empty());
    let cancelled_id = service.state().enrollments[0].id.clone();
    assert!(!service.state().enrollments[0].is_active());
    assert!(service.set_enrollment_confirmed(0, true).is_err());
    assert!(service.state().charges[0].payment.is_none());
    service.enroll(form, &class, Some(&student_id)).unwrap();
    assert_eq!(service.state().registrations.len(), 1);
    assert_eq!(
        service.state().registrations[0].registered_at,
        registration_time
    );
    assert_eq!(service.state().enrollment_forms().len(), 1);
    assert_ne!(service.state().enrollment_forms()[0].id, cancelled_id);
    assert_eq!(service.state().charges.len(), 1);
}

#[test]
fn new_enrollments_use_the_class_schedule_and_price() {
    use models::{ClassSchedule, SpecialKind};

    let (mut service, _) = fixture();
    enroll(&mut service, enrollment()).unwrap();
    let student = service.state().registrations[0].person_id.clone();
    service.remove_inscription(0).unwrap();
    let mut class = service.state().classes[0].clone();
    let time = chrono::NaiveTime::from_hms_opt(17, 30, 0).unwrap();
    let details = EnrollmentDetails {
        payment_method: "PIX".into(),
        accepted_terms: true,
        ..Default::default()
    };

    let end_time = Some(chrono::NaiveTime::from_hms_opt(18, 30, 0).unwrap());
    for (weekdays, end_time) in [(vec![], end_time), (vec![0], None), (vec![0], Some(time))] {
        class.schedule = Some(ClassSchedule::Recurring {
            weekdays,
            time,
            end_time,
        });
        assert!(service.save_class(Some(0), class.clone()).is_err());
    }
    class.schedule = Some(ClassSchedule::Recurring {
        weekdays: vec![0, 4],
        time,
        end_time,
    });
    service.save_class(Some(0), class.clone()).unwrap();
    service
        .subscribe(&student, &class.id, details.clone())
        .unwrap();
    let recurring = &service.state().enrollments[0].details;
    assert_eq!(recurring.days, "seg, sex");
    assert_eq!(recurring.schedule, "17:30–18:30");
    assert_eq!(recurring.amount, 220.);

    let date = |day| NaiveDate::from_ymd_opt(2027, 1, day).unwrap();
    let special = |kind, start, end| {
        Some(ClassSchedule::Special {
            kind,
            start,
            end,
            time,
            end_time,
        })
    };
    let mut class = Class::new("Workshop".into(), 75., "adulto".into());
    class.schedule = special(SpecialKind::Workshop, date(8), date(2));
    assert!(service.save_class(None, class.clone()).is_err());
    class.schedule = special(SpecialKind::Workshop, date(2), date(8));
    assert!(
        service
            .save_class(None, class.clone())
            .unwrap_err()
            .to_string()
            .contains("sala")
    );
    class.schedule = special(SpecialKind::Workshop, date(2), date(3));
    service.save_class(None, class.clone()).unwrap();
    let mut by_day = details.clone();
    by_day.private_days = Some(3);
    assert!(
        service
            .subscribe(&student, &class.id, by_day.clone())
            .is_err()
    );
    service
        .subscribe(
            &student,
            &class.id,
            EnrollmentDetails {
                workshop_due: Some(date(1)),
                ..details.clone()
            },
        )
        .unwrap();
    let workshop = &service.state().enrollments[0].details;
    assert_eq!(workshop.days, "02/01/2027 a 03/01/2027");
    assert_eq!(workshop.amount, 75.);

    let mut class = Class::new("Particular".into(), 75., "adulto".into());
    class.schedule = special(SpecialKind::PrivateLesson, date(2), date(8));
    service.save_class(None, class.clone()).unwrap();
    for days in [None, Some(0), Some(8)] {
        let mut invalid = details.clone();
        invalid.private_days = days;
        assert!(service.subscribe(&student, &class.id, invalid).is_err());
    }
    service.subscribe(&student, &class.id, by_day).unwrap();
    let private = &service.state().enrollments[0].details;
    assert_eq!(private.amount, 225.);
    assert_eq!(private.private_days, Some(3));
    assert_eq!(service.state().enrollments[1].details.plan, "Workshop");
    assert_eq!(service.state().charges.len(), 1);
    assert_eq!(service.state().charges[0].net(), 7500);
}

#[test]
fn billing_requires_both_contacts_but_members_can_have_neither() {
    let (mut service, _) = fixture();
    let mut f = enrollment();
    f.email.clear();
    f.whatsapp.clear();
    enroll(&mut service, f).unwrap();
    let student = service.state().registrations[0].person_id.clone();
    assert!(service.state().billing_account_for(&student).is_none());
    assert!(service.add_charge(charge(&service)).is_err());

    let owner = service
        .save_person(Person {
            name: "Bia".into(),
            cpf: Some("98765432100".into()),
            email: Some(" Bia@Example.test ".into()),
            phone: Some("(98) 98888-8888".into()),
            ..Default::default()
        })
        .unwrap();
    for (email, phone) in [
        (Some("bia@example.test"), None),
        (None, Some("98 98888 8888")),
    ] {
        assert!(
            service
                .save_person(Person {
                    name: "Duplicado".into(),
                    email: email.map(str::to_owned),
                    phone: phone.map(str::to_owned),
                    ..Default::default()
                })
                .is_err()
        );
    }
    assert!(service.create_billing_account("Família", &student).is_err());
    let account = service.create_billing_account("Família", &owner).unwrap();
    service.assign_billing_account(&student, &account).unwrap();
    service.add_charge(charge(&service)).unwrap();
    assert!(
        service
            .set_billing_account_responsible(&account, &student)
            .is_err()
    );

    for missing_email in [true, false] {
        let mut person = service.state().person(&owner).unwrap().clone();
        if missing_email {
            person.email = None;
        } else {
            person.phone = None;
        }
        assert!(service.save_person(person).is_err());
    }
    assert!(service.state().person(&owner).unwrap().can_manage_billing());
}

#[test]
fn minor_needs_an_adult_guardian_even_with_a_financial_responsible() {
    let (mut service, memory) = fixture();
    let class = service.state().classes[0].id.clone();
    let mut form = enrollment();
    let today = chrono::Local::now().date_naive();
    form.birth_date = today.format("%d/%m/%Y").to_string();
    let guardian = |birth_date| Person {
        name: "Responsável".into(),
        birth_date,
        ..Default::default()
    };
    for person in [
        None,
        Some(EnrollmentPerson::New(guardian(String::new()))),
        Some(EnrollmentPerson::New(guardian(form.birth_date.clone()))),
    ] {
        assert!(
            service
                .enroll_with_billing(form.clone(), &class, None, person, EnrollmentPayer::Student)
                .is_err()
        );
    }
    assert_eq!(memory.borrow().writes, 0);
    let adult_birth = today
        .checked_sub_months(chrono::Months::new(18 * 12))
        .unwrap();
    service
        .enroll_with_billing(
            form,
            &class,
            None,
            Some(EnrollmentPerson::New(guardian(
                adult_birth.format("%d/%m/%Y").to_string(),
            ))),
            EnrollmentPayer::Student,
        )
        .unwrap();
    assert_eq!(service.state().registrations.len(), 1);
}

#[test]
fn finance_owner_cannot_open_or_take_over_a_second_account() {
    let (mut service, _) = fixture();
    enroll(&mut service, enrollment()).unwrap();
    let owner = service.state().registrations[0].person_id.clone();
    let other = service
        .save_person(Person {
            name: "Outra pessoa".into(),
            cpf: Some("98765432100".into()),
            email: Some("other@example.test".into()),
            phone: Some("98988888888".into()),
            ..Default::default()
        })
        .unwrap();
    let other_account = service
        .create_billing_account("Outra conta", &other)
        .unwrap();
    assert!(service.create_billing_account("Duplicada", &owner).is_err());
    assert!(
        service
            .set_billing_account_responsible(&other_account, &owner)
            .is_err()
    );
    service.register_student(&other).unwrap();
    assert_eq!(
        service.state().billing_account_for(&other).unwrap().id,
        other_account
    );
    assert_eq!(service.state().billing_accounts.len(), 2);
}

#[test]
fn billing_requires_cpf_for_new_responsibilities_and_legacy_charges() {
    let (mut service, memory) = fixture();
    let mut form = enrollment();
    form.cpf.clear();
    enroll(&mut service, form).unwrap();
    let student = service.state().registrations[0].person_id.clone();
    assert!(service.state().billing_account_for(&student).is_none());
    assert!(
        service
            .create_billing_account("Individual", &student)
            .is_err()
    );

    let owner = service
        .save_person(Person {
            name: "Responsável".into(),
            cpf: Some("98765432100".into()),
            email: Some("responsavel@example.test".into()),
            phone: Some("98988888888".into()),
            ..Default::default()
        })
        .unwrap();
    let account = service.create_billing_account("Família", &owner).unwrap();
    assert!(
        service
            .set_billing_account_responsible(&account, &student)
            .is_err()
    );
    service.assign_billing_account(&student, &account).unwrap();
    service.add_charge(charge(&service)).unwrap();
    let issued = service.state().charges[0].id.clone();
    let mut person = service.state().person(&owner).unwrap().clone();
    person.cpf = None;
    assert!(service.save_person(person).is_err());

    // Simulate a database written before CPF was required.
    memory
        .borrow_mut()
        .data
        .people
        .iter_mut()
        .find(|p| p.id == owner)
        .unwrap()
        .cpf = None;
    let mut service = Service::open(Box::new(MemoryAdapter(memory))).unwrap();
    assert!(service.add_charge(charge(&service)).is_err());
    service
        .settle_charge(&issued, chrono::Local::now().date_naive(), "PIX")
        .unwrap();

    let mut person = service.state().person(&owner).unwrap().clone();
    person.cpf = Some("123.456.789-00".into());
    assert_eq!(service.save_person(person).unwrap(), owner);
    assert_eq!(
        service.state().person(&owner).unwrap().cpf.as_deref(),
        Some("12345678900")
    );
    assert_eq!(
        service
            .state()
            .billing_account(&account)
            .unwrap()
            .responsible_id,
        owner
    );
    service.add_charge(charge(&service)).unwrap();
    assert!(
        service
            .save_person(Person {
                name: "Outra pessoa".into(),
                cpf: Some("12345678900".into()),
                ..Default::default()
            })
            .is_err()
    );
}
