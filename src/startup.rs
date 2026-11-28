//! Configuração local da instalação e escolha do repositório.

use anyhow::{Context, Result, ensure};
use maison_admin::{
    business::{Service, models::Class},
    storage::sqlite::{DATABASE_FILENAME, SqliteRepository},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
struct Settings {
    database_directory: PathBuf,
}

pub struct Installation {
    directory: PathBuf,
}

impl Installation {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    pub fn default_database_directory(&self) -> &Path {
        &self.directory
    }

    fn settings_path(&self) -> PathBuf {
        self.directory.join("settings.json")
    }

    /// Só a ausência da configuração caracteriza o primeiro acesso.
    pub fn open(&self) -> Result<Option<Service>> {
        let path = self.settings_path();
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("Não foi possível ler {}", path.display()));
            }
        };
        let settings: Settings = serde_json::from_slice(&bytes)
            .with_context(|| format!("Configuração inválida em {}", path.display()))?;
        let database = settings.database_directory.join(DATABASE_FILENAME);
        ensure!(
            settings.database_directory.is_absolute(),
            "A pasta configurada deve ser um caminho absoluto"
        );
        ensure!(
            database.is_file(),
            "Não foi possível localizar a base configurada em {}",
            database.display()
        );
        Self::open_database(settings.database_directory).map(Some)
    }

    pub fn configure(&self, database_directory: PathBuf, classes: Vec<Class>) -> Result<Service> {
        ensure!(
            database_directory.is_absolute(),
            "Informe um caminho absoluto para a pasta do banco"
        );
        let path = self.settings_path();
        ensure!(
            !path.try_exists()?,
            "O aplicativo já está configurado. Feche e abra novamente"
        );

        fs::create_dir_all(&self.directory)
            .context("Não foi possível criar a pasta de configuração")?;
        let mut file = tempfile::NamedTempFile::new_in(&self.directory)
            .context("Não foi possível preparar a configuração")?;
        let settings = Settings { database_directory };
        serde_json::to_writer_pretty(&mut file, &settings)?;
        file.write_all(b"\n")?;
        file.as_file().sync_all()?;

        let mut service = Self::open_database(settings.database_directory)?;
        service.setup_classes(classes)?;
        file.persist_noclobber(&path)
            .with_context(|| format!("Não foi possível salvar {}", path.display()))?;
        Ok(service)
    }

    fn open_database(directory: PathBuf) -> Result<Service> {
        let location = directory.join(DATABASE_FILENAME);
        let repository = SqliteRepository::new(directory)?;
        Service::open(Box::new(repository))
            .with_context(|| format!("Não foi possível abrir {}", location.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(name: &str) -> Class {
        Class::new(name.into(), 120., "adulto".into())
    }

    #[test]
    fn first_run_remembers_the_chosen_database_and_classes() {
        let root = tempfile::tempdir().unwrap();
        let settings = root.path().join("app");
        let database = root.path().join("dados com espaço");
        let installation = Installation::new(settings.clone());
        assert!(installation.open().unwrap().is_none());
        assert!(!settings.exists());
        assert!(!database.exists());

        let classes = vec![class("Ballet"), class("Jazz")];
        let first = installation
            .configure(database.clone(), classes.clone())
            .unwrap();
        let reopened = Installation::new(settings.clone()).open().unwrap().unwrap();
        assert_eq!(first.state().classes, classes);
        assert_eq!(reopened.state().classes, classes);
        assert!(database.join(DATABASE_FILENAME).is_file());
        assert!(!settings.join(DATABASE_FILENAME).exists());
        assert!(
            installation
                .configure(root.path().join("outra"), vec![])
                .is_err()
        );
        assert!(!root.path().join("outra").exists());
    }

    #[test]
    fn invalid_classes_do_not_complete_setup_and_no_classes_is_allowed() {
        let root = tempfile::tempdir().unwrap();
        let installation = Installation::new(root.path().join("app"));
        let database = root.path().join("db");
        assert!(
            installation
                .configure(PathBuf::from("relative"), vec![])
                .is_err()
        );
        assert!(
            installation
                .configure(database.clone(), vec![class("Válida"), class("")])
                .is_err()
        );
        assert!(installation.open().unwrap().is_none());
        let service = installation.configure(database, vec![]).unwrap();
        assert!(service.state().classes.is_empty());
    }

    #[test]
    fn existing_classes_are_neither_replaced_nor_duplicated() {
        let root = tempfile::tempdir().unwrap();
        let installation = Installation::new(root.path().join("app"));
        let database = root.path().join("db");
        let original = class("Existente");
        Installation::open_database(database.clone())
            .unwrap()
            .setup_classes(vec![original.clone()])
            .unwrap();

        assert!(
            installation
                .configure(database.clone(), vec![class("Outra")])
                .is_err()
        );
        assert!(installation.open().unwrap().is_none());
        let reopened = installation
            .configure(database, vec![class("Existente")])
            .unwrap();
        assert_eq!(reopened.state().classes, vec![original]);
    }

    #[test]
    fn misconfigured_installation_does_not_enter_setup_or_create_an_empty_database() {
        let root = tempfile::tempdir().unwrap();
        let installation = Installation::new(root.path().into());
        fs::write(installation.settings_path(), b"not json").unwrap();
        assert!(installation.open().is_err());
        let missing = root.path().join("unavailable");
        let settings = Settings {
            database_directory: missing.clone(),
        };
        fs::write(
            installation.settings_path(),
            serde_json::to_vec(&settings).unwrap(),
        )
        .unwrap();
        assert!(installation.open().is_err());
        assert!(!missing.exists());
    }
}
