use super::*;
use crate::business::finance::{Charge, brl};

pub(super) struct CorrectionForm {
    source: Option<String>,
    targets: Vec<String>,
    target: Sel,
    operator: Entity<InputState>,
    reason: Entity<InputState>,
}

impl CorrectionForm {
    pub(super) fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            source: None,
            targets: Vec::new(),
            target: select(window, cx, vec![]),
            operator: input(window, cx, ""),
            reason: input(window, cx, ""),
        }
    }
}

impl MaisonApp {
    fn charge_label(&self, charge: &Charge) -> String {
        let student = self
            .service
            .state()
            .person(&charge.student_id)
            .map_or("Aluno indisponível", |p| p.name.as_str());
        let period = charge
            .origin
            .as_ref()
            .map(|origin| format!(" · {}", origin.period_label()))
            .unwrap_or_default();
        format!(
            "{student} — {}{period} · vence em {} · {}",
            charge.description,
            charge.due.format("%d/%m/%Y"),
            brl(charge.net())
        )
    }

    pub(super) fn review_correction(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let charges = &self.service.state().charges;
        let Some(source) = charges.iter().find(|c| c.id == id) else {
            return;
        };
        let (ids, options): (Vec<_>, Vec<_>) = charges
            .iter()
            .filter(|c| c.can_receive_payment_from(source))
            .map(|c| (c.id.clone(), SharedString::from(self.charge_label(c))))
            .unzip();
        let form = &mut self.finance.correction;
        form.target.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(options), window, cx);
            s.set_selected_index(None, window, cx);
        });
        for field in [&form.operator, &form.reason] {
            field.update(cx, |s, cx| s.set_value("", window, cx));
        }
        form.source = Some(id.into());
        form.targets = ids;
        cx.notify();
    }

    fn confirm_correction(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = &self.finance.correction;
        let result = (|| {
            let source = form
                .source
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("Cobrança indisponível"))?;
            let target = selected(&form.target, cx)
                .and_then(|i| form.targets.get(i))
                .ok_or_else(|| anyhow::anyhow!("Selecione a cobrança de destino"))?;
            self.service.correct_payment(
                source,
                target,
                &value(&form.operator, cx),
                &value(&form.reason, cx),
            )
        })();
        if self.completed(result, window, cx) {
            self.finance.correction.source = None;
            window.push_notification(
                Notification::success("Baixa transferida para a cobrança correta."),
                cx,
            );
        }
    }

    pub(super) fn render_payment_correction(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let form = &self.finance.correction;
        let id = form.source.as_deref()?;
        let source = self
            .service
            .state()
            .charges
            .iter()
            .find(|c| c.id == id && c.payment.is_some())?;
        let available = !form.targets.is_empty();
        Some(panel("Corrigir baixa")
            .child(small(format!("Origem: {}", self.charge_label(source))))
            .child(muted("A correção move o pagamento original. Não devolve dinheiro nem altera documento fiscal."))
            .when_else(available, |this| this
                .child(field("Cobrança de destino", Select::new(&form.target).placeholder("Selecione")))
                .child(grid()
                    .child(field("Nome do operador *", Input::new(&form.operator)))
                    .child(field("Motivo *", Input::new(&form.reason)))),
                |this| this.child(muted("Não há outra cobrança em aberto do mesmo pagador com o mesmo valor líquido.")))
            .child(h_flex().gap_2()
                .when(available, |this| this.child(Button::new("confirm-correction").primary().label("Confirmar correção")
                    .on_click(cx.listener(|this, _, window, cx| this.confirm_correction(window, cx)))))
                .child(Button::new("cancel-correction").label("Cancelar")
                    .on_click(cx.listener(|this, _, _, cx| { this.finance.correction.source = None; cx.notify(); }))))
            .into_any_element())
    }

    pub(super) fn render_correction_history(&self) -> Option<impl IntoElement> {
        let charges = &self.service.state().charges;
        let mut events: Vec<_> = charges
            .iter()
            .filter_map(|c| c.payment.as_ref())
            .flat_map(|p| &p.corrections)
            .collect();
        if events.is_empty() {
            return None;
        }
        events.sort_by_key(|event| std::cmp::Reverse(event.corrected_at));
        let label = |id: &str| {
            charges
                .iter()
                .find(|c| c.id == id)
                .map(|c| self.charge_label(c))
                .unwrap_or_else(|| id.to_owned())
        };
        Some(
            panel("Histórico de correções").children(events.into_iter().map(|event| {
                v_flex()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(small(format!(
                        "{} — {}: {}",
                        event
                            .corrected_at
                            .with_timezone(&chrono::Local)
                            .format("%d/%m/%Y %H:%M"),
                        event.operator,
                        event.reason
                    )))
                    .child(small(format!("De: {}", label(&event.from_charge_id))))
                    .child(small(format!("Para: {}", label(&event.to_charge_id))))
            })),
        )
    }
}
