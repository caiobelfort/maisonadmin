//! Persistência transacional. O JSON antigo fica intacto após a migração.
use crate::business::{Repository, models::Store};
use anyhow::{Result, ensure};
use rusqlite::{Connection, params};
use std::path::Path;

pub struct SqliteRepository {
    dir: std::path::PathBuf,
}

impl SqliteRepository {
    pub fn new(dir: std::path::PathBuf) -> Self {
        Self { dir }
    }
}

impl Repository for SqliteRepository {
    fn load(&self) -> Result<Store> {
        load(&self.dir, &self.dir.join("dados.json"))
    }
    fn save(&self, state: &Store) -> Result<()> {
        save(&self.dir, state)
    }
}

fn open(dir: &Path) -> Result<Connection> {
    std::fs::create_dir_all(dir)?;
    let db = Connection::open(dir.join("dados.sqlite3"))?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    db.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS classes (position INTEGER PRIMARY KEY, data TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS enrollments (id TEXT PRIMARY KEY, position INTEGER NOT NULL, data TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS charges (
             id TEXT PRIMARY KEY, enrollment_id TEXT NOT NULL REFERENCES enrollments(id),
             description TEXT NOT NULL, due TEXT NOT NULL,
             cents INTEGER NOT NULL CHECK(cents > 0),
             discount INTEGER NOT NULL CHECK(discount >= 0 AND discount < cents),
             payment TEXT);"
    )?;
    Ok(db)
}

fn load(dir: &Path, legacy: &Path) -> Result<Store> {
    let db = open(dir)?;
    let initialized = db.query_row("SELECT value FROM metadata WHERE key='schema'", [], |r| {
        r.get::<_, String>(0)
    });
    match initialized {
        Ok(version) => ensure!(version == "1", "Versão de banco não suportada: {version}"),
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            let store = if legacy.exists() {
                Store::from_backup(&std::fs::read_to_string(legacy)?)?
            } else {
                Store::default()
            };
            save(dir, &store)?;
            return Ok(store);
        }
        Err(e) => return Err(e.into()),
    }
    // Uma única transação de leitura impede misturar versões das tabelas.
    db.execute_batch("BEGIN")?;
    let mut store = Store::default();
    store.classes.clear();
    for row in db
        .prepare("SELECT data FROM classes ORDER BY position")?
        .query_map([], |r| r.get::<_, String>(0))?
    {
        store.classes.push(serde_json::from_str(&row?)?);
    }
    for row in db
        .prepare("SELECT data FROM enrollments ORDER BY position")?
        .query_map([], |r| r.get::<_, String>(0))?
    {
        store.entries.push(serde_json::from_str(&row?)?);
    }
    let mut stmt = db.prepare("SELECT id,enrollment_id,description,due,cents,discount,payment FROM charges ORDER BY due,id")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let payment: Option<String> = r.get(6)?;
        store.charges.push(crate::business::finance::Charge {
            id: r.get(0)?,
            enrollment_id: r.get(1)?,
            description: r.get(2)?,
            due: r.get::<_, String>(3)?.parse()?,
            cents: r.get(4)?,
            discount: r.get(5)?,
            payment: payment.map(|p| serde_json::from_str(&p)).transpose()?,
        });
    }
    store.validate()?;
    Ok(store)
}

fn save(dir: &Path, store: &Store) -> Result<()> {
    store.validate()?;
    let mut db = open(dir)?;
    let tx = db.transaction()?;
    tx.execute_batch("DELETE FROM charges; DELETE FROM enrollments; DELETE FROM classes;")?;
    for (i, c) in store.classes.iter().enumerate() {
        tx.execute(
            "INSERT INTO classes VALUES (?1,?2)",
            params![i as i64, serde_json::to_string(c)?],
        )?;
    }
    for (i, e) in store.entries.iter().enumerate() {
        tx.execute(
            "INSERT INTO enrollments VALUES (?1,?2,?3)",
            params![e.id, i as i64, serde_json::to_string(e)?],
        )?;
    }
    for c in &store.charges {
        tx.execute(
            "INSERT INTO charges VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![
                c.id,
                c.enrollment_id,
                c.description,
                c.due.to_string(),
                c.cents,
                c.discount,
                c.payment.as_ref().map(serde_json::to_string).transpose()?
            ],
        )?;
    }
    tx.execute("INSERT OR REPLACE INTO metadata VALUES ('schema','1')", [])?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::finance::Charge;

    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("maison-sqlite-{}", uuid::Uuid::new_v4())))
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn migration_is_once_preserves_source_and_finance_survives_restart() {
        let dir = Fixture::new();
        std::fs::create_dir_all(&dir.0).unwrap();
        let legacy = dir.0.join("dados.json");
        let source =
            r#"{"classes":[["Baby",220,"infantil"]],"entries":[{"nome":"Ana","valor":220}]}"#;
        std::fs::write(&legacy, source).unwrap();
        let mut store = load(&dir.0, &legacy).unwrap();
        let id = store.entries[0].id.clone();
        assert!(!id.is_empty());
        assert_eq!(std::fs::read_to_string(&legacy).unwrap(), source);
        let today = chrono::Local::now().date_naive();
        let mut charge = Charge {
            id: uuid::Uuid::new_v4().to_string(),
            enrollment_id: id.clone(),
            description: "Mensalidade janeiro".into(),
            due: today,
            cents: 22000,
            discount: 1500,
            payment: None,
        };
        charge.settle(today, "PIX", today).unwrap();
        store.charges.push(charge);
        save(&dir.0, &store).unwrap();
        // O JSON legado não é relido depois que o banco foi inicializado.
        std::fs::write(&legacy, "inválido").unwrap();
        let reopened = load(&dir.0, &legacy).unwrap();
        assert_eq!(reopened.entries[0].id, id);
        assert_eq!(reopened.charges[0].payment.as_ref().unwrap().cents, 20500);
        let backup = crate::storage::local::write_backup(&reopened, &dir.0.join("drive")).unwrap();
        let restored = Store::from_backup(&std::fs::read_to_string(backup).unwrap()).unwrap();
        let second = Fixture::new();
        save(&second.0, &restored).unwrap();
        assert_eq!(
            load(&second.0, &second.0.join("dados.json"))
                .unwrap()
                .charges[0]
                .net(),
            20500
        );
    }

    #[test]
    fn bad_migration_can_be_retried_and_invalid_save_keeps_previous_data() {
        let dir = Fixture::new();
        std::fs::create_dir_all(&dir.0).unwrap();
        let legacy = dir.0.join("dados.json");
        std::fs::write(&legacy, "{broken").unwrap();
        assert!(load(&dir.0, &legacy).is_err());
        std::fs::write(&legacy, Store::default().to_backup().unwrap()).unwrap();
        let mut store = load(&dir.0, &legacy).unwrap();
        store
            .entries
            .push(crate::business::models::Matricula::default());
        assert!(save(&dir.0, &store).is_err());
        assert!(load(&dir.0, &legacy).unwrap().entries.is_empty());
    }

    #[test]
    fn invalid_references_and_duplicate_ids_are_rejected() {
        let mut store = Store::from_backup(r#"{"classes":[],"entries":[{"nome":"Ana"}]}"#).unwrap();
        store.entries.push(store.entries[0].clone());
        assert!(store.validate().is_err());
        store.entries.pop();
        store.charges.push(Charge {
            id: "charge".into(),
            enrollment_id: "missing".into(),
            description: "Mensalidade".into(),
            due: chrono::Local::now().date_naive(),
            cents: 10000,
            discount: 0,
            payment: None,
        });
        assert!(store.validate().is_err());
        store.charges[0].enrollment_id = store.entries[0].id.clone();
        store.validate().unwrap();
    }

    #[test]
    fn damaged_sqlite_is_not_replaced_with_defaults() {
        let dir = Fixture::new();
        std::fs::create_dir_all(&dir.0).unwrap();
        let file = dir.0.join("dados.sqlite3");
        std::fs::write(&file, "not a database").unwrap();
        assert!(load(&dir.0, &dir.0.join("dados.json")).is_err());
        assert_eq!(std::fs::read_to_string(file).unwrap(), "not a database");
    }
}
