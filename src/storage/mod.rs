//! Adaptadores locais. Apenas main escolhe e instancia estas implementações.
pub mod local;
pub mod sqlite;

pub fn default_directory() -> anyhow::Result<std::path::PathBuf> {
    Ok(dirs::data_dir()
        .ok_or_else(|| anyhow::anyhow!("Diretório de dados indisponível"))?
        .join("MaisonLumiere"))
}
