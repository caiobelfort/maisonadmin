//! Modelos e regras: sem GPUI, caminhos locais ou driver de banco.

use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};

pub const STATUS_CONFIRMADA: &str = "Confirmada";
pub const STATUS_AGUARDANDO: &str = "Aguardando pagamento/validação";
pub const TAXA_MATRICULA: f64 = 50.0;
pub const AULA_EXPERIMENTAL: f64 = 30.0;
pub const AULA_PARTICULAR: f64 = 95.0;

pub const DIAS: &[&str] = &[
    "Segunda e quarta",
    "Terça e quinta",
    "Quarta e sexta",
    "Sábado",
    "A combinar com a secretaria",
];
pub const PAGAMENTOS: &[&str] = &["PIX", "Dinheiro", "Cartão de débito", "Cartão de crédito"];
pub const CATEGORIAS: &[&str] = &["infantil", "adulto"];

/// Turma serializada como `[nome, valor, categoria]`, igual ao backup da versão web.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Turma(pub String, pub f64, pub String);

impl Turma {
    pub fn nome(&self) -> &str {
        &self.0
    }
    pub fn is_infantil(&self) -> bool {
        self.2 == "infantil"
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Matricula {
    pub id: String,
    pub nome: String,
    pub nascimento: String,
    pub cpf: String,
    pub whatsapp: String,
    pub email: String,
    pub responsavel: String,
    pub turma: String,
    pub plano: String,
    pub dias: String,
    pub horario: String,
    pub pagamento: String,
    pub valor: f64,
    pub observacoes: String,
    pub status: String,
    pub criado: String,
    pub contrato: bool,
    pub imagem: bool,
}

impl Matricula {
    pub fn confirmada(&self) -> bool {
        self.status == STATUS_CONFIRMADA
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Store {
    pub classes: Vec<Turma>,
    pub entries: Vec<Matricula>,
    #[serde(default)]
    pub charges: Vec<super::finance::Charge>,
}

impl Default for Store {
    fn default() -> Self {
        let t = |n: &str, v: f64, c: &str| Turma(n.into(), v, c.into());
        Self {
            classes: vec![
                t("Baby", 220., "infantil"),
                t("Infantil", 220., "infantil"),
                t("Juvenil", 200., "adulto"),
                t("Adulto", 200., "adulto"),
                t("Dança do Ventre", 200., "adulto"),
                t("K-pop / Hip Hop", 200., "adulto"),
            ],
            entries: vec![],
            charges: vec![],
        }
    }
}

/// Um plano disponível para a turma: rótulo exibido e valor.
#[derive(Clone, Debug)]
pub struct Plano {
    pub rotulo: String,
    pub valor: f64,
    pub particular: bool,
}

pub fn planos_da_turma(turma: &Turma) -> Vec<Plano> {
    let base: &[(&str, f64)] = if turma.nome() == "Baby" {
        &[
            ("2x na semana", 220.),
            ("1x na semana", 150.),
            ("Sábado (1h)", 170.),
        ]
    } else if turma.is_infantil() {
        &[
            ("2x na semana", 220.),
            ("1x na semana", 150.),
            ("Sábado (Baby, 1h)", 170.),
        ]
    } else {
        &[
            ("2x na semana", 200.),
            ("1x na semana", 150.),
            ("Sábado (1h30)", 190.),
        ]
    };
    let mut planos: Vec<Plano> = base
        .iter()
        .map(|(r, v)| Plano {
            rotulo: format!("{r} — {}", money(*v)),
            valor: *v,
            particular: false,
        })
        .collect();
    planos.push(Plano {
        rotulo: format!("Aula particular (1h) — {}", money(AULA_PARTICULAR)),
        valor: AULA_PARTICULAR,
        particular: true,
    });
    planos
}

/// Formata em BRL: `R$ 1.234,50`.
pub fn money(v: f64) -> String {
    let neg = v < 0.0;
    let cents = (v.abs() * 100.0).round() as u64;
    let (int, frac) = (cents / 100, cents % 100);
    let digits = int.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    format!("{}R$ {grouped},{frac:02}", if neg { "-" } else { "" })
}

/// Aceita "150", "150,50", "1.234,50" ou "150.5".
pub fn parse_money(s: &str) -> Option<f64> {
    let s = s.trim().trim_start_matches("R$").trim();
    if s.is_empty() {
        return None;
    }
    let normalized = if s.contains(',') {
        s.replace('.', "").replace(',', ".")
    } else {
        s.to_string()
    };
    normalized
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
}

impl Store {
    pub fn validate(&self) -> Result<()> {
        let mut ids = std::collections::HashSet::new();
        for e in &self.entries {
            ensure!(
                !e.id.is_empty() && ids.insert(&e.id),
                "Matrícula sem identificador ou duplicada"
            );
            ensure!(
                e.valor.is_finite() && e.valor >= 0.,
                "Valor de matrícula inválido"
            );
        }
        for c in &self.classes {
            ensure!(
                !c.0.trim().is_empty() && c.1.is_finite() && c.1 >= 0.,
                "Turma inválida"
            );
        }
        let mut charges = std::collections::HashSet::new();
        for c in &self.charges {
            c.validate()?;
            ensure!(
                ids.contains(&c.enrollment_id),
                "Cobrança sem matrícula correspondente"
            );
            ensure!(charges.insert(&c.id), "Cobrança duplicada");
        }
        Ok(())
    }

    /// Formato portável compartilhado por importação e migração do legado.
    pub fn from_backup(json: &str) -> Result<Self> {
        let mut store: Self = serde_json::from_str(json).context("arquivo de backup inválido")?;
        for entry in &mut store.entries {
            if entry.id.is_empty() {
                entry.id = uuid::Uuid::new_v4().to_string();
            }
        }
        store.validate()?;
        Ok(store)
    }

    pub fn to_backup(&self) -> Result<String> {
        self.validate()?;
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn to_csv(&self) -> String {
        let cols = [
            "nome",
            "nascimento",
            "cpf",
            "whatsapp",
            "email",
            "responsavel",
            "turma",
            "dias",
            "horario",
            "valor",
            "pagamento",
            "status",
            "criado",
        ];
        let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut out = String::from("\u{feff}");
        out.push_str(&cols.join(";"));
        for m in &self.entries {
            let valor = m.valor.to_string();
            let row = [
                &m.nome,
                &m.nascimento,
                &m.cpf,
                &m.whatsapp,
                &m.email,
                &m.responsavel,
                &m.turma,
                &m.dias,
                &m.horario,
                &valor,
                &m.pagamento,
                &m.status,
                &m.criado,
            ];
            out.push('\n');
            out.push_str(&row.iter().map(|s| q(s)).collect::<Vec<_>>().join(";"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formata_moeda() {
        assert_eq!(money(95.0), "R$ 95,00");
        assert_eq!(money(1234.5), "R$ 1.234,50");
    }

    #[test]
    fn le_moeda() {
        assert_eq!(parse_money("150"), Some(150.0));
        assert_eq!(parse_money("1.234,50"), Some(1234.5));
        assert_eq!(parse_money("abc"), None);
    }

    #[test]
    fn backup_compativel_com_versao_web() {
        let json = r#"{"classes":[["Baby",220,"infantil"]],"entries":[{"nome":"Ana","valor":220,"status":"Confirmada"}]}"#;
        let s = Store::from_backup(json).unwrap();
        assert_eq!(s.classes[0].nome(), "Baby");
        assert!(s.entries[0].confirmada());
    }

    #[test]
    fn planos_incluem_particular() {
        let p = planos_da_turma(&Turma("Adulto".into(), 200., "adulto".into()));
        assert_eq!(p.len(), 4);
        assert!(p[3].particular);
    }
}
