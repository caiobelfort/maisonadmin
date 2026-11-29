//! Adaptador SeaORM para persistência transacional no SQLite.
use super::entities::{
    academic_cycle_settings, billing_account, billing_account_member, charge, class,
    class_enrollment, person, student_registration, teacher,
};
use crate::business::{
    Repository,
    finance::Charge,
    models::{
        AcademicCycle, BillingAccount, BillingAccountMember, Class, ClassEnrollment, Person, Store,
        StudentRegistration, Teacher,
    },
};
use anyhow::Result;
use sea_orm::{
    DatabaseConnection, DatabaseTransaction, EntityTrait, IntoActiveModel, QueryOrder,
    SqlxSqliteConnector, TransactionTrait,
    sea_query::{Alias, Expr},
    sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use sea_orm_migration::MigratorTrait;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::runtime::{Builder, Runtime};

pub const DATABASE_FILENAME: &str = "dados.sqlite3";

pub struct SqliteRepository {
    dir: PathBuf,
    runtime: Runtime,
}

impl SqliteRepository {
    pub fn new(dir: PathBuf) -> Result<Self> {
        Ok(Self {
            dir,
            runtime: Builder::new_current_thread().enable_all().build()?,
        })
    }
}

impl Repository for SqliteRepository {
    fn load(&self) -> Result<Store> {
        self.runtime.block_on(async {
            let db = open(&self.dir).await?;
            let tx = db.begin().await?;
            let store = read_store(&tx).await?;
            tx.commit().await?;
            Ok(store)
        })
    }

    fn save(&self, state: &Store) -> Result<()> {
        state.validate()?;
        self.runtime.block_on(async {
            let db = open(&self.dir).await?;
            let tx = db.begin().await?;
            write_store(&tx, state).await?;
            tx.commit().await?;
            Ok(())
        })
    }
}

async fn open(dir: &Path) -> Result<DatabaseConnection> {
    let db = connect(dir).await?;
    // SQLite migrations and the migration-history entry commit together.
    let tx = db.begin().await?;
    super::migration::Migrator::up(&tx, None).await?;
    tx.commit().await?;
    Ok(db)
}

async fn connect(dir: &Path) -> Result<DatabaseConnection> {
    std::fs::create_dir_all(dir)?;
    let options = SqliteConnectOptions::new()
        .filename(dir.join(DATABASE_FILENAME))
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    // Caminho nativo (inclusive no Windows) e PRAGMAs por conexão.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    Ok(SqlxSqliteConnector::from_sqlx_sqlite_pool(pool))
}

async fn read_store(db: &DatabaseTransaction) -> Result<Store> {
    let settings = academic_cycle_settings::Entity::find_by_id(1)
        .one(db)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Configuração do ciclo letivo indisponível"))?;
    let store = Store {
        academic_cycle: AcademicCycle::new(settings.start_day.try_into()?)?,
        trial_price_cents: settings.trial_price_cents,
        // O rowid preserva a ordem de inserção das listas sem coluna de posição.
        people: person::Entity::find()
            .order_by_asc(Expr::col(Alias::new("rowid")))
            .all(db)
            .await?
            .into_iter()
            .map(|p| Person {
                id: p.id,
                name: p.name,
                birth_date: p.birth_date,
                cpf: p.cpf,
                email: p.email,
                phone: p.phone,
            })
            .collect(),
        teachers: teacher::Entity::find()
            .order_by_asc(Expr::col(Alias::new("rowid")))
            .all(db)
            .await?
            .into_iter()
            .map(|t| Teacher {
                person_id: t.person_id,
            })
            .collect(),
        classes: class::Entity::find()
            .order_by_asc(class::Column::Position)
            .all(db)
            .await?
            .into_iter()
            .map(|c| {
                Ok(Class {
                    id: c.id,
                    teacher_id: c.teacher_id,
                    name: c.name,
                    amount: c.amount,
                    category: c.category,
                    schedule: c
                        .schedule
                        .as_deref()
                        .map(serde_json::from_str)
                        .transpose()?,
                })
            })
            .collect::<Result<_>>()?,
        registrations: student_registration::Entity::find()
            .order_by_asc(Expr::col(Alias::new("rowid")))
            .all(db)
            .await?
            .into_iter()
            .map(|r| StudentRegistration {
                person_id: r.person_id,
                guardian_id: r.guardian_id,
                registered_at: r.registered_at,
                fee_cents: r.fee_cents,
            })
            .collect(),
        enrollments: class_enrollment::Entity::find()
            .order_by_asc(class_enrollment::Column::Position)
            .all(db)
            .await?
            .into_iter()
            .map(|e| {
                Ok(ClassEnrollment {
                    id: e.id,
                    student_id: e.student_id,
                    class_id: e.class_id,
                    details: serde_json::from_str(&e.details)?,
                })
            })
            .collect::<Result<_>>()?,
        billing_accounts: billing_account::Entity::find()
            .order_by_asc(Expr::col(Alias::new("rowid")))
            .all(db)
            .await?
            .into_iter()
            .map(|a| BillingAccount {
                id: a.id,
                name: a.name,
                responsible_id: a.responsible_id,
            })
            .collect(),
        billing_account_members: billing_account_member::Entity::find()
            .order_by_asc(Expr::col(Alias::new("rowid")))
            .all(db)
            .await?
            .into_iter()
            .map(|m| BillingAccountMember {
                person_id: m.person_id,
                account_id: m.account_id,
            })
            .collect(),
        charges: charge::Entity::find()
            .order_by_asc(charge::Column::Due)
            .order_by_asc(charge::Column::Id)
            .all(db)
            .await?
            .into_iter()
            .map(|c| {
                Ok(Charge {
                    id: c.id,
                    student_id: c.student_id,
                    billing_account_id: c.billing_account_id,
                    payer_id: c.payer_id,
                    description: c.description,
                    due: c.due.parse()?,
                    cents: c.cents,
                    discount: c.discount,
                    payment: c.payment.as_deref().map(serde_json::from_str).transpose()?,
                    origin: c.origin.as_deref().map(serde_json::from_str).transpose()?,
                })
            })
            .collect::<Result<_>>()?,
    };
    store.validate()?;
    Ok(store)
}

async fn write_store(db: &DatabaseTransaction, store: &Store) -> Result<()> {
    academic_cycle_settings::Entity::update(academic_cycle_settings::ActiveModel {
        id: sea_orm::Unchanged(1),
        start_day: sea_orm::Set(store.academic_cycle.start_day() as i32),
        trial_price_cents: sea_orm::Set(store.trial_price_cents),
    })
    .exec(db)
    .await?;
    // Substitui o estado inteiro, removendo dependentes antes dos pais.
    charge::Entity::delete_many().exec(db).await?;
    billing_account_member::Entity::delete_many()
        .exec(db)
        .await?;
    billing_account::Entity::delete_many().exec(db).await?;
    class_enrollment::Entity::delete_many().exec(db).await?;
    class::Entity::delete_many().exec(db).await?;
    student_registration::Entity::delete_many().exec(db).await?;
    teacher::Entity::delete_many().exec(db).await?;
    person::Entity::delete_many().exec(db).await?;

    for p in &store.people {
        person::Entity::insert(
            person::Model {
                id: p.id.clone(),
                name: p.name.clone(),
                birth_date: p.birth_date.clone(),
                cpf: p.cpf.clone(),
                email: p.email.clone(),
                phone: p.phone.clone(),
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    for t in &store.teachers {
        teacher::Entity::insert(
            teacher::Model {
                person_id: t.person_id.clone(),
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    for (position, c) in store.classes.iter().enumerate() {
        class::Entity::insert(
            class::Model {
                id: c.id.clone(),
                teacher_id: c.teacher_id.clone(),
                name: c.name.clone(),
                amount: c.amount,
                category: c.category.clone(),
                position: position as i64,
                schedule: c.schedule.as_ref().map(serde_json::to_string).transpose()?,
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    for r in &store.registrations {
        student_registration::Entity::insert(
            student_registration::Model {
                person_id: r.person_id.clone(),
                guardian_id: r.guardian_id.clone(),
                registered_at: r.registered_at.clone(),
                fee_cents: r.fee_cents,
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    for (position, e) in store.enrollments.iter().enumerate() {
        class_enrollment::Entity::insert(
            class_enrollment::Model {
                id: e.id.clone(),
                student_id: e.student_id.clone(),
                class_id: e.class_id.clone(),
                position: position as i64,
                details: serde_json::to_string(&e.details)?,
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    for a in &store.billing_accounts {
        billing_account::Entity::insert(
            billing_account::Model {
                id: a.id.clone(),
                name: a.name.clone(),
                responsible_id: a.responsible_id.clone(),
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    for m in &store.billing_account_members {
        billing_account_member::Entity::insert(
            billing_account_member::Model {
                person_id: m.person_id.clone(),
                account_id: m.account_id.clone(),
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    for c in &store.charges {
        charge::Entity::insert(
            charge::Model {
                id: c.id.clone(),
                student_id: c.student_id.clone(),
                billing_account_id: c.billing_account_id.clone(),
                payer_id: c.payer_id.clone(),
                description: c.description.clone(),
                due: c.due.to_string(),
                cents: c.cents,
                discount: c.discount,
                payment: c.payment.as_ref().map(serde_json::to_string).transpose()?,
                origin: c.origin.as_ref().map(serde_json::to_string).transpose()?,
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::{Service, models};
    use sea_orm::{ActiveModelTrait, ColumnTrait, ConnectionTrait, QueryFilter, Set};
    use sea_orm_migration::prelude::{ColumnDef, SchemaManager, Table};

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("maison-sqlite-{}", uuid::Uuid::new_v4())))
        }

        fn repository(&self) -> SqliteRepository {
            SqliteRepository::new(self.0.clone()).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn test_class() -> Class {
        Class::new("Turma de teste".into(), 220., "infantil".into())
    }

    #[test]
    fn real_sqlite_enforces_references_and_persists_person_roles() {
        let dir = Fixture::new();
        let repo = dir.repository();
        let mut service = Service::open(Box::new(repo)).unwrap();
        let id = service
            .save_person(Person {
                name: "Ana".into(),
                email: Some(" ANA@example.test ".into()),
                phone: Some("(98) 99999-9999".into()),
                ..Default::default()
            })
            .unwrap();
        service
            .register_teacher(Some(&id), Person::default())
            .unwrap();
        let mut class = test_class();
        class.teacher_id = Some(id.clone());
        service.save_class(None, class).unwrap();
        service.register_student(&id).unwrap();
        let store = dir.repository().load().unwrap();
        assert_eq!(store.classes[0].teacher_id.as_deref(), Some(id.as_str()));
        assert_eq!(store.people[0].phone.as_deref(), Some("98999999999"));
        assert_eq!(store.people[0].email.as_deref(), Some("ana@example.test"));
        assert_eq!(
            store.registrations[0].fee_cents,
            Some(models::REGISTRATION_FEE_CENTS)
        );
        assert!(store.charges.is_empty());
        let repo = dir.repository();
        repo.runtime.block_on(async {
            let db = open(&dir.0).await.unwrap();
            for (email, phone) in [
                (Some("ana@example.test"), None),
                (Some("ANA@example.test"), None),
                (None, Some("98999999999")),
                (None, Some("(98) 99999-9999")),
            ] {
                let duplicate = person::ActiveModel {
                    id: Set("duplicate".into()),
                    name: Set("Outra pessoa".into()),
                    birth_date: Set(String::new()),
                    cpf: Set(None),
                    email: Set(email.map(str::to_owned)),
                    phone: Set(phone.map(str::to_owned)),
                };
                assert!(duplicate.insert(&db).await.is_err());
            }
            assert!(
                teacher::Entity::insert(teacher::ActiveModel {
                    person_id: Set("missing".into())
                })
                .exec_without_returning(&db)
                .await
                .is_err()
            );
            assert!(
                student_registration::Entity::insert(student_registration::ActiveModel {
                    person_id: Set(id.clone()),
                    guardian_id: Set(None),
                    registered_at: Set(String::new()),
                    fee_cents: Set(Some(5000)),
                })
                .exec_without_returning(&db)
                .await
                .is_err()
            );
            db.close().await.unwrap();
        });
        let mut invalid = store;
        invalid.classes[0].teacher_id = Some("missing".into());
        assert!(dir.repository().save(&invalid).is_err());
        assert_eq!(
            dir.repository().load().unwrap().classes[0]
                .teacher_id
                .as_deref(),
            Some(id.as_str())
        );
        let mut class = service.state().classes[0].clone();
        class.teacher_id = None;
        service.save_class(Some(0), class).unwrap();
        assert!(
            dir.repository().load().unwrap().classes[0]
                .teacher_id
                .is_none()
        );
    }

    #[test]
    fn seaorm_round_trips_an_enrollment_and_a_paid_charge() {
        let dir = Fixture::new();
        let mut service = Service::open(Box::new(dir.repository())).unwrap();
        service.save_class(None, test_class()).unwrap();
        let student_id = service
            .save_person(Person {
                name: "Ana".into(),
                birth_date: "01/01/2000".into(),
                ..Default::default()
            })
            .unwrap();
        let payer_id = service
            .save_person(Person {
                name: "Bia".into(),
                cpf: Some("98765432100".into()),
                email: Some("bia@example.test".into()),
                phone: Some("98988888888".into()),
                ..Default::default()
            })
            .unwrap();
        let class = &service.state().classes[0];
        let class_id = class.id.clone();
        let plan = models::class_plans(class)[0].label.clone();
        service.register_student(&student_id).unwrap();
        let account = service
            .create_billing_account("Família", &payer_id)
            .unwrap();
        service
            .assign_billing_account(&student_id, &account)
            .unwrap();
        service.assign_billing_account(&payer_id, &account).unwrap();
        service
            .subscribe(
                &student_id,
                &class_id,
                models::EnrollmentDetails {
                    plan: plan.clone(),
                    days: models::DAYS[0].into(),
                    payment_method: "PIX".into(),
                    accepted_terms: true,
                    ..Default::default()
                },
            )
            .unwrap();
        let today = chrono::Local::now().date_naive();
        service
            .add_charge(Charge {
                id: String::new(),
                student_id: student_id.clone(),
                billing_account_id: String::new(),
                payer_id: String::new(),
                description: "Mensalidade".into(),
                due: today,
                cents: 22000,
                discount: 2000,
                payment: None,
                origin: None,
            })
            .unwrap();
        let charge_id = service.state().charges[0].id.clone();
        service.settle_charge(&charge_id, today, "PIX").unwrap();

        let reopened = dir.repository().load().unwrap();
        assert_eq!(reopened.enrollments[0].student_id, student_id);
        assert_eq!(reopened.enrollments[0].class_id, class_id);
        assert_eq!(reopened.enrollments[0].details.plan, plan);
        assert_eq!(reopened.billing_account_for(&payer_id).unwrap().id, account);
        assert_eq!(
            reopened.billing_account_for(&student_id).unwrap().id,
            account
        );
        assert_eq!(reopened.charges[0].billing_account_id, account);
        assert_eq!(reopened.charges[0].payer_id, payer_id);
        assert_eq!(reopened.charges[0].due, today);
        assert_eq!(reopened.charges[0].payment.as_ref().unwrap().cents, 20000);
        assert_eq!(
            reopened.charges[0]
                .payment
                .as_ref()
                .unwrap()
                .proof
                .as_ref()
                .unwrap()
                .bytes,
            b"%PDF"
        );
        let mut destination = reopened.charges[0].clone();
        destination.description = "Outra competência".into();
        destination.payment = None;
        service.add_charge(destination).unwrap();
        let target_id = service.state().charges[1].id.clone();
        service
            .correct_payment(
                &charge_id,
                &target_id,
                "Secretaria",
                "Competência incorreta",
            )
            .unwrap();
        let persisted = dir.repository().load().unwrap();
        let original = persisted
            .charges
            .iter()
            .find(|c| c.id == charge_id)
            .unwrap();
        let corrected = persisted
            .charges
            .iter()
            .find(|c| c.id == target_id)
            .unwrap();
        assert!(original.payment.is_none());
        let payment = corrected.payment.as_ref().unwrap();
        assert_eq!(payment.date, today);
        assert_eq!(payment.proof.as_ref().unwrap().bytes, b"%PDF");
        assert_eq!(payment.corrections[0].from_charge_id, charge_id);
        assert_eq!(payment.corrections[0].to_charge_id, target_id);
    }

    #[test]
    fn workshop_enrollment_round_trips_waiver_and_charge_origin() {
        use models::{ClassSchedule, SpecialKind};
        let dir = Fixture::new();
        let mut service = Service::open(Box::new(dir.repository())).unwrap();
        let service_day = chrono::NaiveDate::from_ymd_opt(2027, 1, 3).unwrap();
        let mut workshop = models::Class::new("Workshop de janeiro".into(), 75., "adulto".into());
        workshop.schedule = Some(ClassSchedule::Special {
            kind: SpecialKind::Workshop,
            start: service_day,
            end: service_day,
            time: chrono::NaiveTime::from_hms_opt(14, 0, 0).unwrap(),
            end_time: chrono::NaiveTime::from_hms_opt(15, 0, 0),
        });
        service.save_class(None, workshop.clone()).unwrap();
        let regular = test_class();
        service.save_class(None, regular.clone()).unwrap();
        let mut form = models::EnrollmentForm {
            name: "Ana".into(),
            birth_date: "01/01/2000".into(),
            cpf: "12345678900".into(),
            email: "ana@example.test".into(),
            whatsapp: "98999999999".into(),
            accepted_terms: true,
            payment_method: "PIX".into(),
            ..Default::default()
        };
        let due = service_day.pred_opt().unwrap();
        assert!(
            service
                .enroll_with_billing(
                    form.clone(),
                    &workshop.id,
                    None,
                    None,
                    crate::business::EnrollmentPayer::Student
                )
                .is_err()
        );
        assert!(dir.repository().load().unwrap().people.is_empty());
        form.workshop_due = Some(due);
        form.workshop_discount = Some(7500);
        assert!(
            service
                .enroll_with_billing(
                    form.clone(),
                    &workshop.id,
                    None,
                    None,
                    crate::business::EnrollmentPayer::Student
                )
                .is_err()
        );
        assert!(dir.repository().load().unwrap().people.is_empty());
        form.workshop_discount = Some(1000);
        service
            .enroll_with_billing(
                form.clone(),
                &workshop.id,
                None,
                None,
                crate::business::EnrollmentPayer::Student,
            )
            .unwrap();
        assert!(
            service
                .enroll_with_billing(
                    form.clone(),
                    &workshop.id,
                    None,
                    None,
                    crate::business::EnrollmentPayer::Student
                )
                .is_err()
        );
        assert!(service.remove_inscription(0).is_err());
        let mut service = Service::open(Box::new(dir.repository())).unwrap();
        let student_id = service.state().people[0].id.clone();
        form.workshop_due = None;
        form.workshop_discount = None;
        form.plan = models::class_plans(&regular)[0].label.clone();
        form.days = models::DAYS[0].into();
        service
            .enroll_with_billing(
                form,
                &regular.id,
                Some(&student_id),
                None,
                crate::business::EnrollmentPayer::Student,
            )
            .unwrap();
        let store = dir.repository().load().unwrap();
        assert_eq!(store.registrations.len(), 1);
        assert_eq!(store.registrations[0].fee_cents, Some(0));
        assert_eq!(store.charges.len(), 1);
        let charge = &store.charges[0];
        assert_eq!(charge.due, due);
        assert_eq!(charge.net(), 6500);
        assert_eq!(store.enrollments[1].details.workshop_discount, Some(1000));
        let origin = charge.origin.as_ref().unwrap();
        assert_eq!(origin.enrollment_id, store.enrollments[1].id);
        assert_eq!(origin.service_start, service_day);
        assert_eq!(origin.service_end, service_day);
    }

    #[test]
    fn seaorm_rolls_back_the_snapshot_when_an_insert_fails() {
        let dir = Fixture::new();
        let repo = dir.repository();
        let mut store = repo.load().unwrap();
        store.classes.push(test_class());
        repo.save(&store).unwrap();
        repo.runtime.block_on(async {
            let db = open(&dir.0).await.unwrap();
            // Falha depois dos DELETEs, mesmo com um snapshot válido no domínio.
            SchemaManager::new(&db)
                .alter_table(
                    Table::alter()
                        .table(class::Entity)
                        .add_column(
                            ColumnDef::new(Alias::new("test_guard"))
                                .integer()
                                .not_null()
                                .default(0)
                                .check(Expr::col(class::Column::Name).ne("Bloqueada")),
                        )
                        .take(),
                )
                .await
                .unwrap();
            db.close().await.unwrap();
        });
        store.classes[0].name = "Bloqueada".into();
        assert!(repo.save(&store).is_err());
        let reopened = repo.load().unwrap();
        assert_eq!(reopened.classes.len(), 1);
        assert_eq!(reopened.classes[0].name, "Turma de teste");
    }

    #[test]
    fn seaorm_tutorial_crud() {
        let dir = Fixture::new();
        let repo = dir.repository();
        repo.runtime.block_on(async {
            let db = open(&dir.0).await.unwrap();
            let tx = db.begin().await.unwrap();
            let created = person::ActiveModel {
                id: Set("tutorial-person".into()),
                name: Set("Ana".into()),
                birth_date: Set(String::new()),
                cpf: Set(None),
                email: Set(None),
                phone: Set(None),
            }
            .insert(&tx)
            .await
            .unwrap();
            let found = person::Entity::find()
                .filter(person::Column::Name.eq("Ana"))
                .one(&tx)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(found.id, created.id);
            let mut changes = found.into_active_model();
            changes.name = Set("Ana Silva".into());
            let updated = changes.update(&tx).await.unwrap();
            assert_eq!(updated.name, "Ana Silva");

            let deleted = person::Entity::delete_by_id(updated.id.clone())
                .exec(&tx)
                .await
                .unwrap();
            assert_eq!(deleted.rows_affected, 1);
            assert!(
                person::Entity::find_by_id(updated.id)
                    .one(&tx)
                    .await
                    .unwrap()
                    .is_none()
            );
            tx.rollback().await.unwrap();
            db.close().await.unwrap();
        });
    }

    #[test]
    fn damaged_sqlite_is_not_replaced_with_defaults() {
        let dir = Fixture::new();
        std::fs::create_dir_all(&dir.0).unwrap();
        let file = dir.0.join("dados.sqlite3");
        std::fs::write(&file, "not a database").unwrap();
        assert!(dir.repository().load().is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not a database");
    }

    #[test]
    fn old_schema_is_not_overwritten() {
        let dir = Fixture::new();
        std::fs::create_dir_all(&dir.0).unwrap();
        let repo = dir.repository();
        repo.runtime.block_on(async {
            let options = SqliteConnectOptions::new()
                .filename(dir.0.join("dados.sqlite3"))
                .create_if_missing(true);
            let pool = SqlitePoolOptions::new()
                .connect_with(options)
                .await
                .unwrap();
            let db = SqlxSqliteConnector::from_sqlx_sqlite_pool(pool);
            let schema = SchemaManager::new(&db);
            schema
                .create_table(
                    Table::create()
                        .table(Alias::new("pessoa"))
                        .col(ColumnDef::new(Alias::new("id")).text().primary_key())
                        .take(),
                )
                .await
                .unwrap();
            let error = open(&dir.0).await.unwrap_err();
            assert!(error.to_string().contains("Esquema anterior não suportado"));
            assert!(schema.has_table("pessoa").await.unwrap());
            assert!(!schema.has_table("person").await.unwrap());
        });
    }

    #[test]
    fn initializes_a_fresh_database_without_seed_data() {
        let dir = Fixture::new();
        let repo = dir.repository();
        let store = repo.load().unwrap();
        assert!(store.people.is_empty());
        assert!(store.classes.is_empty());
        assert!(store.billing_accounts.is_empty());
        assert!(store.charges.is_empty());
        assert!(repo.load().unwrap().classes.is_empty());
    }

    #[test]
    fn fresh_database_records_the_seaorm_migrations() {
        let dir = Fixture::new();
        let repo = dir.repository();
        repo.runtime.block_on(async {
            let db = open(&dir.0).await.unwrap();
            let applied = super::super::migration::Migrator::get_applied_migrations(&db)
                .await
                .unwrap();
            assert_eq!(applied.len(), 5);
            let schema = SchemaManager::new(&db);
            assert!(schema.has_table("billing_account").await.unwrap());
            assert!(!schema.has_table("pessoa").await.unwrap());
            db.close().await.unwrap();
        });
    }

    #[test]
    fn academic_cycle_defaults_on_open_and_survives_reopening() {
        let dir = Fixture::new();
        let mut service = Service::open(Box::new(dir.repository())).unwrap();
        assert_eq!(service.state().academic_cycle.start_day(), 10);
        service
            .set_academic_cycle(AcademicCycle::new(15).unwrap())
            .unwrap();
        let reopened = Service::open(Box::new(dir.repository())).unwrap();
        assert_eq!(reopened.state().academic_cycle.start_day(), 15);
    }

    #[test]
    fn trial_price_starts_unconfigured_and_persists_valid_values() {
        let dir = Fixture::new();
        let mut service = Service::open(Box::new(dir.repository())).unwrap();
        assert_eq!(service.state().trial_price_cents, None);
        assert!(service.set_trial_price(0).is_err());
        service.set_trial_price(3250).unwrap();
        assert!(service.set_trial_price(-1).is_err());
        let reopened = Service::open(Box::new(dir.repository())).unwrap();
        assert_eq!(reopened.state().trial_price_cents, Some(3250));
        assert_eq!(reopened.state().academic_cycle.start_day(), 10);
    }

    #[test]
    fn schedule_migration_preserves_existing_classes_and_round_trips_private_lessons() {
        use models::{ClassSchedule, EnrollmentDetails, SpecialKind};

        let dir = Fixture::new();
        let repo = dir.repository();
        repo.runtime.block_on(async {
            let db = connect(&dir.0).await.unwrap();
            super::super::migration::Migrator::up(&db, Some(1)).await.unwrap();
            db.execute_unprepared(
                "INSERT INTO class (id, name, amount, category, position) VALUES ('legacy', 'Jazz', 200, 'adulto', 0)",
            )
            .await
            .unwrap();
            db.close().await.unwrap();
        });

        let mut service = Service::open(Box::new(repo)).unwrap();
        assert_eq!(service.state().academic_cycle.start_day(), 10);
        let legacy = service.state().classes[0].clone();
        assert_eq!(legacy.id, "legacy");
        assert!(legacy.schedule.is_none());
        let mut class = Class::new("Particular".into(), 95., "adulto".into());
        class.schedule = Some(ClassSchedule::Special {
            kind: SpecialKind::PrivateLesson,
            start: chrono::NaiveDate::from_ymd_opt(2027, 1, 3).unwrap(),
            end: chrono::NaiveDate::from_ymd_opt(2027, 1, 6).unwrap(),
            time: chrono::NaiveTime::from_hms_opt(14, 0, 0).unwrap(),
            end_time: chrono::NaiveTime::from_hms_opt(15, 0, 0),
        });
        service.save_class(None, class.clone()).unwrap();
        let student = service
            .save_person(Person {
                name: "Ana".into(),
                birth_date: "01/01/2000".into(),
                ..Default::default()
            })
            .unwrap();
        service.register_student(&student).unwrap();
        service
            .subscribe(
                &student,
                &class.id,
                EnrollmentDetails {
                    private_days: Some(2),
                    accepted_terms: true,
                    payment_method: "PIX".into(),
                    ..Default::default()
                },
            )
            .unwrap();

        let store = dir.repository().load().unwrap();
        assert_eq!(store.classes, vec![legacy, class]);
        assert_eq!(store.enrollments[0].details.private_days, Some(2));
        assert_eq!(store.enrollments[0].details.amount, 190.);
        assert_eq!(store.enrollments[0].details.schedule, "14:00–15:00");
    }
}
