//! Cobranças locais: valores inteiros em centavos e baixa integral manual.
use anyhow::{Result, ensure};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Payment {
    pub date: NaiveDate,
    pub method: String,
    pub cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Charge {
    pub id: String,
    pub student_id: String,
    pub billing_account_id: String,
    /// Responsável na emissão, independente de transferências posteriores.
    pub payer_id: String,
    pub description: String,
    pub due: NaiveDate,
    pub cents: i64,
    pub discount: i64,
    pub payment: Option<Payment>,
}

impl Charge {
    pub fn net(&self) -> i64 {
        self.cents - self.discount
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.id.is_empty()
                && !self.student_id.is_empty()
                && !self.billing_account_id.is_empty()
                && !self.payer_id.is_empty(),
            "Identificador ausente"
        );
        ensure!(!self.description.trim().is_empty(), "Informe a descrição");
        ensure!(
            self.cents > 0 && self.discount >= 0 && self.discount < self.cents,
            "Valor deve ser positivo; desconto deve ser menor que o valor"
        );
        if let Some(p) = &self.payment {
            ensure!(
                p.cents == self.net(),
                "Pagamento deve quitar o valor líquido"
            );
            ensure!(
                super::models::PAYMENT_METHODS.contains(&p.method.as_str()),
                "Forma de pagamento inválida"
            );
        }
        Ok(())
    }

    pub fn status(&self, today: NaiveDate) -> &'static str {
        if self.payment.is_some() {
            "Paga"
        } else if self.due < today {
            "Vencida"
        } else {
            "Pendente"
        }
    }

    pub fn settle(&mut self, date: NaiveDate, method: &str, today: NaiveDate) -> Result<()> {
        ensure!(self.payment.is_none(), "Cobrança já paga");
        ensure!(date <= today, "Pagamento não pode ter data futura");
        ensure!(
            super::models::PAYMENT_METHODS.contains(&method),
            "Selecione a forma de pagamento"
        );
        self.payment = Some(Payment {
            date,
            method: method.into(),
            cents: self.net(),
        });
        Ok(())
    }
}

/// Decimal sem ponto flutuante. Aceita 150, 150,50 ou 1.234,50.
pub fn cents(text: &str) -> Result<i64> {
    let text = text.trim().trim_start_matches("R$").trim();
    let normalized = if text.contains(',') {
        text.replace('.', "").replace(',', ".")
    } else {
        text.into()
    };
    let parts: Vec<_> = normalized.split('.').collect();
    ensure!(parts.len() <= 2 && !parts[0].is_empty(), "Valor inválido");
    ensure!(
        parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())),
        "Valor inválido"
    );
    let fraction = parts.get(1).copied().unwrap_or("");
    ensure!(fraction.len() <= 2, "Use no máximo duas casas decimais");
    let whole: i64 = parts[0].parse()?;
    let fraction: i64 = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>()? * 10,
        _ => fraction.parse()?,
    };
    whole
        .checked_mul(100)
        .and_then(|v| v.checked_add(fraction))
        .ok_or_else(|| anyhow::anyhow!("Valor muito alto"))
}

pub fn brl(cents: i64) -> String {
    format!("R$ {},{:02}", cents / 100, cents % 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decimal_and_overflow() {
        assert_eq!(cents("1.234,56").unwrap(), 123456);
        assert_eq!(cents("0,10").unwrap(), 10);
        for bad in ["-1", "NaN", "1.001", "", "99999999999999999999"] {
            assert!(cents(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn payment_and_status() {
        let today = NaiveDate::from_ymd_opt(2026, 1, 10).unwrap();
        let mut c = Charge {
            id: "a".into(),
            student_id: "b".into(),
            billing_account_id: "conta".into(),
            payer_id: "b".into(),
            description: "Janeiro".into(),
            due: today.pred_opt().unwrap(),
            cents: 20000,
            discount: 1000,
            payment: None,
        };
        assert_eq!(c.status(today), "Vencida");
        assert!(c.settle(today.succ_opt().unwrap(), "PIX", today).is_err());
        c.settle(today, "PIX", today).unwrap();
        assert_eq!(c.payment.as_ref().unwrap().cents, 19000);
        assert_eq!(c.status(today), "Paga");
        assert!(c.settle(today, "PIX", today).is_err());
        c.validate().unwrap();
        c.discount = 20000;
        assert!(c.validate().is_err());
    }
}
