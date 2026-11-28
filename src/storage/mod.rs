//! Adaptadores locais. A inicialização do aplicativo escolhe o repositório.
mod entities;
mod migration;
pub mod sqlite;

pub fn default_directory() -> anyhow::Result<std::path::PathBuf> {
    Ok(dirs::data_dir()
        .ok_or_else(|| anyhow::anyhow!("Diretório de dados indisponível"))?
        .join("MaisonLumiere"))
}
