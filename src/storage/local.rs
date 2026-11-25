//! Configuração e snapshots JSON. Não conhece GPUI.
use crate::business::{Config, Files, models::Store};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

const KEEP: usize = 30;
const PREFIX: &str = "maison-backup-";

pub struct LocalFiles {
    dir: PathBuf,
}

impl LocalFiles {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }
}

impl Files for LocalFiles {
    fn load_config(&self) -> Result<Config> {
        match std::fs::read_to_string(self.dir.join("config.json")) {
            Ok(json) => Ok(serde_json::from_str(&json).context("Configuração inválida")?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e.into()),
        }
    }
    fn save_config(&self, config: &Config) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        write_atomic(
            &self.dir.join("config.json"),
            &serde_json::to_string_pretty(config)?,
        )
    }
    fn backup(&self, state: &Store, dir: &Path) -> Result<()> {
        write_backup(state, dir).map(|_| ())
    }
    fn preserve_before_restore(&self, state: &Store) -> Result<()> {
        self.backup(
            state,
            &self
                .dir
                .join("antes-restauracao")
                .join(uuid::Uuid::new_v4().to_string()),
        )
    }
    fn read_backup(&self, path: &Path) -> Result<Store> {
        Store::from_backup(&std::fs::read_to_string(path)?)
    }
    fn export(&self, path: &Path, content: &str) -> Result<()> {
        std::fs::write(path, content)?;
        Ok(())
    }
}

fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, text).with_context(|| format!("Gravando {}", path.display()))?;
    std::fs::rename(temporary, path)?;
    Ok(())
}

pub fn write_backup(state: &Store, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("Criando {}", dir.display()))?;
    let json = state.to_backup()?;
    let daily = dir.join(format!(
        "{PREFIX}{}.json",
        chrono::Local::now().format("%Y-%m-%d")
    ));
    write_atomic(&dir.join(format!("{PREFIX}latest.json")), &json)?;
    write_atomic(&daily, &json)?;
    prune(dir, KEEP);
    Ok(daily)
}

fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_prefix(PREFIX))
                .and_then(|n| n.strip_suffix(".json"))
                .is_some_and(|date| {
                    date.len() == 10 && chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
                })
        })
        .collect();
    files.sort();
    for old in files.iter().take(files.len().saturating_sub(keep)) {
        let _ = std::fs::remove_file(old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_rotation_restore_and_settings() {
        let dir = std::env::temp_dir().join(format!("maison-files-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for day in 1..=5 {
            std::fs::write(dir.join(format!("{PREFIX}2020-01-0{day}.json")), "{}").unwrap();
        }
        let unrelated = dir.join("maison-backup-2020-important.json");
        std::fs::write(&unrelated, "keep").unwrap();
        let daily = write_backup(&Store::default(), &dir).unwrap();
        prune(&dir, 3);
        assert!(!dir.join(format!("{PREFIX}2020-01-01.json")).exists());
        assert!(dir.join(format!("{PREFIX}latest.json")).exists());
        assert!(unrelated.exists());
        let files = LocalFiles::new(dir.clone());
        assert_eq!(files.read_backup(&daily).unwrap().classes.len(), 6);
        files
            .save_config(&Config {
                backup_dir: Some(dir.clone()),
            })
            .unwrap();
        assert_eq!(files.load_config().unwrap().backup_dir, Some(dir.clone()));
        std::fs::write(dir.join("config.json"), "broken").unwrap();
        assert!(files.load_config().is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
