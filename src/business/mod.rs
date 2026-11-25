//! Casos de uso e contratos de persistência. Não depende de GUI nem de storage.
pub mod finance;
pub mod models;

use anyhow::{Result, ensure};
use chrono::NaiveDate;
use finance::Charge;
use models::{Matricula, Store, Turma};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Implementações devem gravar tudo ou nada e propagar erros de leitura.
pub trait Repository {
    fn load(&self) -> Result<Store>;
    fn save(&self, state: &Store) -> Result<()>;
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub backup_dir: Option<PathBuf>,
}

/// Arquivos auxiliares são separados do banco: trocar SQLite não troca backups.
pub trait Files {
    fn load_config(&self) -> Result<Config>;
    fn save_config(&self, config: &Config) -> Result<()>;
    fn backup(&self, state: &Store, dir: &Path) -> Result<()>;
    fn preserve_before_restore(&self, state: &Store) -> Result<()>;
    fn read_backup(&self, path: &Path) -> Result<Store>;
    fn export(&self, path: &Path, content: &str) -> Result<()>;
}

pub struct BackupStatus {
    pub ok: bool,
    pub message: String,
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
    files: Box<dyn Files>,
    state: Store,
    config: Config,
    backup_status: Option<BackupStatus>,
}

impl Service {
    pub fn open(repository: Box<dyn Repository>, files: Box<dyn Files>) -> Result<Self> {
        let state = repository.load()?;
        state.validate()?;
        let config = files.load_config()?;
        let mut service = Self {
            repository,
            files,
            state,
            config,
            backup_status: None,
        };
        service.backup_now();
        Ok(service)
    }

    pub fn state(&self) -> &Store {
        &self.state
    }
    pub fn config(&self) -> &Config {
        &self.config
    }
    pub fn backup_status(&self) -> Option<&BackupStatus> {
        self.backup_status.as_ref()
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
        // Falhar o backup não desfaz uma operação já gravada no banco.
        self.backup_now();
        Ok(())
    }

    pub fn enroll(&mut self, mut entry: Matricula) -> Result<()> {
        ensure!(!entry.nome.trim().is_empty(), "Informe o nome");
        ensure!(entry.nascimento.len() >= 10, "Informe a data de nascimento");
        ensure!(entry.whatsapp.len() >= 14, "Informe o WhatsApp");
        ensure!(entry.contrato, "É necessário aceitar o contrato");
        ensure!(
            models::DIAS.contains(&entry.dias.as_str()),
            "Selecione os dias"
        );
        ensure!(
            models::PAGAMENTOS.contains(&entry.pagamento.as_str()),
            "Selecione a forma de pagamento"
        );
        let class = self
            .state
            .classes
            .iter()
            .find(|c| c.nome() == entry.turma)
            .ok_or_else(|| anyhow::anyhow!("Turma indisponível"))?;
        let plan = models::planos_da_turma(class)
            .into_iter()
            .find(|p| p.rotulo == entry.plano)
            .ok_or_else(|| anyhow::anyhow!("Plano indisponível"))?;
        entry.valor = plan.valor;
        entry.id = uuid::Uuid::new_v4().to_string();
        entry.status = models::STATUS_AGUARDANDO.into();
        entry.criado = chrono::Local::now()
            .format("%d/%m/%Y, %H:%M:%S")
            .to_string();
        self.change(move |s| {
            s.entries.insert(0, entry);
            Ok(())
        })
    }

    pub fn toggle_status(&mut self, index: usize) -> Result<()> {
        self.change(|s| {
            let e = s
                .entries
                .get_mut(index)
                .ok_or_else(|| anyhow::anyhow!("Matrícula indisponível"))?;
            e.status = if e.confirmada() {
                models::STATUS_AGUARDANDO
            } else {
                models::STATUS_CONFIRMADA
            }
            .into();
            Ok(())
        })
    }

    pub fn remove_enrollment(&mut self, index: usize) -> Result<()> {
        self.change(|s| {
            let e = s
                .entries
                .get(index)
                .ok_or_else(|| anyhow::anyhow!("Matrícula indisponível"))?;
            ensure!(
                !s.charges.iter().any(|c| c.enrollment_id == e.id),
                "Esta matrícula possui cobranças e não pode ser excluída."
            );
            s.entries.remove(index);
            Ok(())
        })
    }

    pub fn save_class(&mut self, index: Option<usize>, class: Turma) -> Result<()> {
        ensure!(
            models::CATEGORIAS.contains(&class.2.as_str()),
            "Categoria inválida"
        );
        self.change(move |s| {
            match index {
                Some(i) => {
                    *s.classes
                        .get_mut(i)
                        .ok_or_else(|| anyhow::anyhow!("Turma indisponível"))? = class
                }
                None => s.classes.push(class),
            }
            Ok(())
        })
    }

    pub fn delete_class(&mut self, index: usize) -> Result<()> {
        self.change(|s| {
            ensure!(index < s.classes.len(), "Turma indisponível");
            s.classes.remove(index);
            Ok(())
        })
    }

    pub fn add_charge(&mut self, mut charge: Charge) -> Result<()> {
        charge.id = uuid::Uuid::new_v4().to_string();
        ensure!(
            charge.payment.is_none(),
            "Cadastre o pagamento em uma operação separada"
        );
        self.change(move |s| {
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

    pub fn read_backup(&self, path: &Path) -> Result<Store> {
        self.files.read_backup(path)
    }
    pub fn export(&self, path: &Path, content: &str) -> Result<()> {
        self.files.export(path, content)
    }

    pub fn restore(&mut self, replacement: Store) -> Result<()> {
        replacement.validate()?;
        self.files.preserve_before_restore(&self.state)?;
        self.change(move |s| {
            *s = replacement;
            Ok(())
        })
    }

    pub fn configure_backup(&mut self, directory: Option<PathBuf>) -> Result<()> {
        let config = Config {
            backup_dir: directory,
        };
        self.files.save_config(&config)?;
        self.config = config;
        self.backup_status = None;
        self.backup_now();
        Ok(())
    }

    pub fn backup_now(&mut self) {
        let Some(dir) = &self.config.backup_dir else {
            return;
        };
        let time = chrono::Local::now().format("%d/%m/%Y %H:%M");
        self.backup_status = Some(match self.files.backup(&self.state, dir) {
            Ok(()) => BackupStatus {
                ok: true,
                message: format!("Último backup: {time}"),
            },
            Err(e) => BackupStatus {
                ok: false,
                message: format!("Falha no backup ({time}): {e:#}"),
            },
        });
    }
}

#[cfg(test)]
mod tests;
