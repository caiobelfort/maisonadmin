//! Adaptador SeaORM para persistência transacional no SQLite.
use super::entities::{
    charge, class, class_enrollment, person, person_email, person_phone, student_registration,
    teacher,
};
use crate::business::{
    Repository,
    finance::Charge,
    models::{
        Class, ClassEnrollment, Person, PersonEmail, PersonPhone, Store, StudentRegistration,
        Teacher,
    },
};
use anyhow::Result;
use sea_orm::{
    ConnectionTrait, DatabaseConnection, DatabaseTransaction, DbBackend, EntityTrait,
    IntoActiveModel, QueryOrder, SqlxSqliteConnector, Statement, TransactionTrait,
    sea_query::Expr,
    sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::runtime::{Builder, Runtime};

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
    std::fs::create_dir_all(dir)?;
    let options = SqliteConnectOptions::new()
        .filename(dir.join("dados.sqlite3"))
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    // Caminho nativo (inclusive no Windows) e PRAGMAs por conexão.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    let db = SqlxSqliteConnector::from_sqlx_sqlite_pool(pool);
    initialize(&db).await?;
    Ok(db)
}

async fn initialize(db: &DatabaseConnection) -> Result<()> {
    let tx = db.begin().await?;
    if !has_application_schema(&tx).await? {
        if let Err(error) = tx.execute_unprepared(include_str!("schema.sql")).await {
            tx.rollback().await?;
            // Outra instância pode ter inicializado a base após a leitura do catálogo.
            if has_application_schema(db).await? {
                return Ok(());
            }
            return Err(error.into());
        }
    }
    tx.commit().await?;
    Ok(())
}

async fn has_application_schema(db: &impl ConnectionTrait) -> Result<bool> {
    Ok(db
        .query_one(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT 1 FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' LIMIT 1",
        ))
        .await?
        .is_some())
}

async fn read_store(db: &DatabaseTransaction) -> Result<Store> {
    let store = Store {
        // O rowid preserva a ordem de inserção das listas sem coluna de posição.
        people: person::Entity::find()
            .order_by_asc(Expr::cust("rowid"))
            .all(db)
            .await?
            .into_iter()
            .map(|p| Person {
                id: p.id,
                name: p.name,
                birth_date: p.birth_date,
                cpf: p.cpf,
            })
            .collect(),
        phones: person_phone::Entity::find()
            .order_by_asc(Expr::cust("rowid"))
            .all(db)
            .await?
            .into_iter()
            .map(|p| PersonPhone {
                id: p.id,
                person_id: p.person_id,
                number: p.number,
                has_whatsapp: p.has_whatsapp,
            })
            .collect(),
        emails: person_email::Entity::find()
            .order_by_asc(Expr::cust("rowid"))
            .all(db)
            .await?
            .into_iter()
            .map(|e| PersonEmail {
                id: e.id,
                person_id: e.person_id,
                address: e.address,
            })
            .collect(),
        teachers: teacher::Entity::find()
            .order_by_asc(Expr::cust("rowid"))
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
            .map(|c| Class {
                id: c.id,
                teacher_id: c.teacher_id,
                name: c.name,
                amount: c.amount,
                category: c.category,
            })
            .collect(),
        registrations: student_registration::Entity::find()
            .order_by_asc(Expr::cust("rowid"))
            .all(db)
            .await?
            .into_iter()
            .map(|r| StudentRegistration {
                person_id: r.person_id,
                guardian_id: r.guardian_id,
                payer_id: r.payer_id,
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
                    payer_id: c.payer_id,
                    description: c.description,
                    due: c.due.parse()?,
                    cents: c.cents,
                    discount: c.discount,
                    payment: c.payment.as_deref().map(serde_json::from_str).transpose()?,
                })
            })
            .collect::<Result<_>>()?,
    };
    store.validate()?;
    Ok(store)
}

async fn write_store(db: &DatabaseTransaction, store: &Store) -> Result<()> {
    // Substitui o estado inteiro, removendo dependentes antes dos pais.
    charge::Entity::delete_many().exec(db).await?;
    class_enrollment::Entity::delete_many().exec(db).await?;
    class::Entity::delete_many().exec(db).await?;
    student_registration::Entity::delete_many().exec(db).await?;
    teacher::Entity::delete_many().exec(db).await?;
    person_phone::Entity::delete_many().exec(db).await?;
    person_email::Entity::delete_many().exec(db).await?;
    person::Entity::delete_many().exec(db).await?;

    for p in &store.people {
        person::Entity::insert(
            person::Model {
                id: p.id.clone(),
                name: p.name.clone(),
                birth_date: p.birth_date.clone(),
                cpf: p.cpf.clone(),
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    for p in &store.phones {
        person_phone::Entity::insert(
            person_phone::Model {
                id: p.id.clone(),
                person_id: p.person_id.clone(),
                number: p.number.clone(),
                has_whatsapp: p.has_whatsapp,
            }
            .into_active_model(),
        )
        .exec_without_returning(db)
        .await?;
    }
    for e in &store.emails {
        person_email::Entity::insert(
            person_email::Model {
                id: e.id.clone(),
                person_id: e.person_id.clone(),
                address: e.address.clone(),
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
                payer_id: r.payer_id.clone(),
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
    for c in &store.charges {
        charge::Entity::insert(
            charge::Model {
                id: c.id.clone(),
                student_id: c.student_id.clone(),
                payer_id: c.payer_id.clone(),
                description: c.description.clone(),
                due: c.due.to_string(),
                cents: c.cents,
                discount: c.discount,
                payment: c.payment.as_ref().map(serde_json::to_string).transpose()?,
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
    use sea_orm::{ActiveModelTrait, ColumnTrait, ModelTrait, QueryFilter, Set};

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

    #[test]
    fn real_sqlite_enforces_references_and_persists_person_roles() {
        let dir = Fixture::new();
        let repo = dir.repository();
        let mut service = Service::open(Box::new(repo)).unwrap();
        let id = service
            .save_person(Person {
                name: "Ana".into(),
                ..Default::default()
            })
            .unwrap();
        let class = service.state().classes[0].id.clone();
        service.set_class_teacher(&class, Some(&id)).unwrap();
        service.register_student(&id).unwrap();
        service.add_phone(&id, "98 99999-9999", true).unwrap();
        service.add_phone(&id, "98 98888-8888", false).unwrap();
        service.add_email(&id, "ana@example.test").unwrap();
        let store = dir.repository().load().unwrap();
        assert_eq!(store.classes[0].teacher_id.as_deref(), Some(id.as_str()));
        assert_eq!(store.phones.len(), 2);
        assert_eq!(store.emails.len(), 1);
        assert_eq!(
            store.registrations[0].fee_cents,
            Some(models::REGISTRATION_FEE_CENTS)
        );
        assert!(store.charges.is_empty());
        let repo = dir.repository();
        repo.runtime.block_on(async {
            let db = open(&dir.0).await.unwrap();
            let phone = person_phone::Entity::find()
                .order_by_asc(Expr::cust("rowid"))
                .one(&db)
                .await
                .unwrap()
                .unwrap();
            let owner = phone
                .find_related(person::Entity)
                .one(&db)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(owner.id, id);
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
                    payer_id: Set(None),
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
    }

    #[test]
    fn seaorm_round_trips_an_enrollment_and_a_paid_charge() {
        let dir = Fixture::new();
        let mut service = Service::open(Box::new(dir.repository())).unwrap();
        let student_id = service
            .save_person(Person {
                name: "Ana".into(),
                ..Default::default()
            })
            .unwrap();
        let payer_id = service
            .save_person(Person {
                name: "Bia".into(),
                ..Default::default()
            })
            .unwrap();
        let class = &service.state().classes[0];
        let class_id = class.id.clone();
        let plan = models::class_plans(class)[0].label.clone();
        service.register_student(&student_id).unwrap();
        service
            .set_financial_responsible(&student_id, Some(&payer_id))
            .unwrap();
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
                payer_id: String::new(),
                description: "Mensalidade".into(),
                due: today,
                cents: 22000,
                discount: 2000,
                payment: None,
            })
            .unwrap();
        let charge_id = service.state().charges[0].id.clone();
        service.settle_charge(&charge_id, today, "PIX").unwrap();

        let reopened = dir.repository().load().unwrap();
        assert_eq!(reopened.enrollments[0].student_id, student_id);
        assert_eq!(reopened.enrollments[0].class_id, class_id);
        assert_eq!(reopened.enrollments[0].details.plan, plan);
        assert_eq!(reopened.charges[0].payer_id, payer_id);
        assert_eq!(reopened.charges[0].due, today);
        assert_eq!(reopened.charges[0].payment.as_ref().unwrap().cents, 20000);
    }

    #[test]
    fn seaorm_rolls_back_the_snapshot_when_an_insert_fails() {
        let dir = Fixture::new();
        let repo = dir.repository();
        let mut store = repo.load().unwrap();
        repo.runtime.block_on(async {
            let db = open(&dir.0).await.unwrap();
            // Falha depois dos DELETEs, mesmo com um snapshot válido no domínio.
            db.execute_unprepared(
                "CREATE TRIGGER reject_class BEFORE INSERT ON turma
                 WHEN NEW.nome = 'Bloqueada'
                 BEGIN SELECT RAISE(ABORT, 'insert rejected'); END;",
            )
            .await
            .unwrap();
            db.close().await.unwrap();
        });
        store.classes[0].name = "Bloqueada".into();
        assert!(repo.save(&store).is_err());
        let reopened = repo.load().unwrap();
        assert_eq!(reopened.classes.len(), 6);
        assert_eq!(reopened.classes[0].name, "Baby");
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
    fn initializes_and_seeds_a_fresh_database_only_once() {
        let dir = Fixture::new();
        let repo = dir.repository();
        let mut store = repo.load().unwrap();
        assert!(store.people.is_empty());
        assert_eq!(store.classes.len(), 6);
        assert_eq!(store.classes[0].name, "Baby");
        store.classes.clear();
        repo.save(&store).unwrap();
        assert!(repo.load().unwrap().classes.is_empty());
    }

    #[test]
    fn fresh_database_has_no_migration_history() {
        let dir = Fixture::new();
        let repo = dir.repository();
        repo.runtime.block_on(async {
            let db = open(&dir.0).await.unwrap();
            let history = db
                .query_one(Statement::from_string(
                    DbBackend::Sqlite,
                    "SELECT 1 FROM sqlite_schema WHERE name = '_sqlx_migrations'",
                ))
                .await
                .unwrap();
            assert!(history.is_none());
            db.close().await.unwrap();
        });
    }
}
