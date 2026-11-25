//! Casos de uso sem banco, arquivos ou janela: prova da fronteira de storage.
use super::*;
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct Memory {
    data: Store,
    config: Config,
    fail_save: bool,
    fail_backup: bool,
    fail_config: bool,
    fail_preserve: bool,
    writes: usize,
    preserved: Vec<Store>,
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
impl Files for MemoryAdapter {
    fn load_config(&self) -> Result<Config> {
        Ok(self.0.borrow().config.clone())
    }
    fn save_config(&self, config: &Config) -> Result<()> {
        let mut memory = self.0.borrow_mut();
        ensure!(!memory.fail_config, "Falha simulada de configuração");
        memory.config = config.clone();
        Ok(())
    }
    fn backup(&self, _: &Store, _: &Path) -> Result<()> {
        ensure!(!self.0.borrow().fail_backup, "Drive indisponível");
        Ok(())
    }
    fn preserve_before_restore(&self, data: &Store) -> Result<()> {
        let mut memory = self.0.borrow_mut();
        ensure!(!memory.fail_preserve, "Sem espaço para cópia");
        memory.preserved.push(data.clone());
        Ok(())
    }
    fn read_backup(&self, _: &Path) -> Result<Store> {
        Ok(self.0.borrow().data.clone())
    }
    fn export(&self, _: &Path, _: &str) -> Result<()> {
        Ok(())
    }
}

fn fixture() -> (Service, Rc<RefCell<Memory>>) {
    let memory = Rc::new(RefCell::new(Memory::default()));
    let adapter = MemoryAdapter(memory.clone());
    let service = Service::open(Box::new(adapter.clone()), Box::new(adapter)).unwrap();
    (service, memory)
}

fn enrollment() -> Matricula {
    let class = &Store::default().classes[0];
    Matricula {
        nome: "Ana".into(),
        nascimento: "01/01/2000".into(),
        whatsapp: "(98) 99999-9999".into(),
        turma: class.nome().into(),
        plano: models::planos_da_turma(class)[0].rotulo.clone(),
        dias: models::DIAS[0].into(),
        pagamento: "PIX".into(),
        contrato: true,
        ..Default::default()
    }
}

fn charge(service: &Service) -> Charge {
    Charge {
        id: String::new(),
        enrollment_id: service.state().entries[0].id.clone(),
        description: "Mensalidade".into(),
        due: chrono::Local::now().date_naive(),
        cents: 22000,
        discount: 2000,
        payment: None,
    }
}

#[test]
fn full_workflow_without_sqlite_or_gui() {
    let (mut service, memory) = fixture();
    service.enroll(enrollment()).unwrap();
    assert!(!service.state().entries[0].id.is_empty());
    service.toggle_status(0).unwrap();
    assert!(service.state().entries[0].confirmada());
    service.add_charge(charge(&service)).unwrap();
    let id = service.state().charges[0].id.clone();
    assert!(service.remove_enrollment(0).is_err());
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
    assert!(service.enroll(enrollment()).is_err());
    assert!(service.state().entries.is_empty());
    memory.borrow_mut().fail_save = false;
    service.enroll(enrollment()).unwrap();
    memory.borrow_mut().fail_save = true;
    assert!(service.toggle_status(0).is_err());
    assert!(!service.state().entries[0].confirmada());
    assert!(service.add_charge(charge(&service)).is_err());
    assert!(service.state().charges.is_empty());
    assert!(service.remove_enrollment(0).is_err());
    assert_eq!(service.state().entries.len(), 1);
    let original = service.state().classes.len();
    assert!(
        service
            .save_class(None, Turma("Nova".into(), 100., "adulto".into()))
            .is_err()
    );
    assert!(service.delete_class(0).is_err());
    assert_eq!(service.state().classes.len(), original);
}

#[test]
fn backup_failure_does_not_undo_committed_payment() {
    let (mut service, memory) = fixture();
    service.configure_backup(Some("drive".into())).unwrap();
    service.enroll(enrollment()).unwrap();
    service.add_charge(charge(&service)).unwrap();
    memory.borrow_mut().fail_backup = true;
    let id = service.state().charges[0].id.clone();
    service
        .settle_charge(&id, chrono::Local::now().date_naive(), "PIX")
        .unwrap();
    assert!(memory.borrow().data.charges[0].payment.is_some());
    assert!(!service.backup_status().unwrap().ok);
    assert!(
        service
            .backup_status()
            .unwrap()
            .message
            .contains("Drive indisponível")
    );
}

#[test]
fn validation_cannot_be_bypassed_by_a_different_gui() {
    let (mut service, memory) = fixture();
    let mut invalid = enrollment();
    invalid.contrato = false;
    assert!(service.enroll(invalid).is_err());
    let mut valid = enrollment();
    valid.valor = 1.;
    service.enroll(valid).unwrap();
    assert_eq!(service.state().entries[0].valor, 220.);
    let mut orphan = charge(&service);
    orphan.enrollment_id = "missing".into();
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
fn restore_requires_safety_copy_and_successful_commit() {
    let (mut service, memory) = fixture();
    service.enroll(enrollment()).unwrap();
    memory.borrow_mut().fail_preserve = true;
    assert!(service.restore(Store::default()).is_err());
    assert_eq!(service.state().entries.len(), 1);
    memory.borrow_mut().fail_preserve = false;
    memory.borrow_mut().fail_save = true;
    assert!(service.restore(Store::default()).is_err());
    assert_eq!(service.state().entries.len(), 1);
    memory.borrow_mut().fail_save = false;
    service.restore(Store::default()).unwrap();
    assert!(service.state().entries.is_empty());
    assert_eq!(memory.borrow().preserved.last().unwrap().entries.len(), 1);
}

#[test]
fn failed_config_does_not_change_the_active_backup_folder() {
    let (mut service, memory) = fixture();
    service.configure_backup(Some("original".into())).unwrap();
    memory.borrow_mut().fail_config = true;
    assert!(service.configure_backup(Some("other".into())).is_err());
    assert_eq!(service.config().backup_dir, Some("original".into()));
    assert!(service.configure_backup(None).is_err());
    assert_eq!(service.config().backup_dir, Some("original".into()));
}

#[test]
fn class_crud_and_restore_are_storage_independent() {
    let (mut service, _) = fixture();
    service
        .save_class(None, Turma("Pilates".into(), 120., "adulto".into()))
        .unwrap();
    let i = service.state().classes.len() - 1;
    service
        .save_class(Some(i), Turma("Pilates 2".into(), 150., "adulto".into()))
        .unwrap();
    assert_eq!(service.state().classes[i].nome(), "Pilates 2");
    service.delete_class(i).unwrap();
    assert_eq!(service.state().classes.len(), 6);
    assert!(service.delete_class(999).is_err());
}

#[test]
fn financial_summary_respects_due_date_and_payment() {
    let (mut service, _) = fixture();
    service.enroll(enrollment()).unwrap();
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
    let files = MemoryAdapter(Rc::new(RefCell::new(Memory::default())));
    assert!(Service::open(Box::new(Unreadable), Box::new(files)).is_err());
}

#[test]
fn failed_payment_save_is_not_shown_as_paid() {
    let (mut service, memory) = fixture();
    service.enroll(enrollment()).unwrap();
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
