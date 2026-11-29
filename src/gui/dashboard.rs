//! Agenda da secretaria: grade cadastrada e posição atual das cobranças.

use chrono::{Datelike, Local, NaiveDate};
use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{INK, LINE, MUTED, MaisonApp, PLUM_DARK, Page, empty_state, h_flex, v_flex};
use crate::business::{
    finance::brl,
    models::{Class, ClassSchedule, SpecialKind, Store},
};

const MINT: u32 = 0xe1f3ed;
const LILAC: u32 = 0xf1e9f7;

impl MaisonApp {
    pub(super) fn render_dashboard(&self, window: &Window, cx: &Context<Self>) -> Div {
        let today = Local::now().date_naive();
        let date = self.agenda_date.unwrap_or(today);
        let side_by_side = window.viewport_size().width >= px(1000.);
        let finance = self.service.financial_summary(today);
        let agenda = self.render_day(date, today, cx);

        let billing = dashboard_card()
            .gap_3()
            .child(section_title("Financeiro"))
            .child(note("Todas as cobranças, sem filtro pela agenda."))
            .child(balance("Recebido", finance.paid, INK, 0xffffff))
            .child(balance("A vencer", finance.pending, MINT, INK))
            .child(balance("Vencido", finance.overdue, LILAC, INK))
            .child(self.dashboard_link(
                "dashboard-finance",
                "Abrir cobranças",
                Page::Receivables,
                cx,
            ));

        div()
            .flex()
            .items_start()
            .w_full()
            .gap_4()
            .when(!side_by_side, |layout| layout.flex_col())
            .child(if side_by_side {
                agenda.flex_1().min_w_0()
            } else {
                agenda.w_full()
            })
            .child(if side_by_side {
                billing.w(px(232.)).flex_shrink_0()
            } else {
                billing.w_full()
            })
    }

    fn render_day(&self, date: NaiveDate, today: NaiveDate, cx: &Context<Self>) -> Div {
        let store = self.service.state();
        let (sessions, private_windows) = day_schedule(store, date);
        let without_schedule = store
            .classes
            .iter()
            .filter(|t| t.schedule.is_none())
            .count();
        let date_title = format!(
            "{}, {}",
            [
                "Segunda-feira",
                "Terça-feira",
                "Quarta-feira",
                "Quinta-feira",
                "Sexta-feira",
                "Sábado",
                "Domingo",
            ][date.weekday().num_days_from_monday() as usize],
            date.format("%d/%m/%Y")
        );

        dashboard_card()
            .gap_4()
            .child(
                h_flex()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(section_title(date_title))
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("agenda-previous")
                                    .small()
                                    .label("Anterior")
                                    .accessibility_label("Dia anterior")
                                    .disabled(date.pred_opt().is_none())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.agenda_date = date.pred_opt().filter(|d| *d != today);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("agenda-today")
                                    .small()
                                    .label("Hoje")
                                    .disabled(date == today)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.agenda_date = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("agenda-next")
                                    .small()
                                    .label("Próximo")
                                    .accessibility_label("Próximo dia")
                                    .disabled(date.succ_opt().is_none())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.agenda_date = date.succ_opt().filter(|d| *d != today);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(section_label("Turmas e workshops"))
                    .when(sessions.is_empty(), |list| {
                        list.child(empty_state("Nenhuma turma ou workshop para este dia."))
                    })
                    .children(
                        sessions
                            .into_iter()
                            .map(|(class, schedule)| schedule_row(store, class, schedule)),
                    ),
            )
            .when(!private_windows.is_empty(), |card| {
                card.child(
                    v_flex()
                        .gap_2()
                        .child(section_label("Janelas de aulas particulares"))
                        .child(note("Períodos cadastrados; não representam reservas."))
                        .children(
                            private_windows
                                .into_iter()
                                .map(|(class, schedule)| schedule_row(store, class, schedule)),
                        ),
                )
            })
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_3()
                    .when(without_schedule > 0, |row| {
                        row.child(note(if without_schedule == 1 {
                            "1 turma sem horário cadastrado".to_owned()
                        } else {
                            format!("{without_schedule} turmas sem horário cadastrado")
                        }))
                    })
                    .child(self.dashboard_link(
                        "dashboard-classes",
                        "Abrir turmas e planos",
                        Page::Classes,
                        cx,
                    )),
            )
    }

    fn dashboard_link(
        &self,
        id: &'static str,
        label: &'static str,
        page: Page,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id)
            .small()
            .label(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.page = page;
                cx.notify();
            }))
    }
}

type ScheduledClass<'a> = (&'a Class, &'a ClassSchedule);

fn day_schedule(
    store: &Store,
    date: NaiveDate,
) -> (Vec<ScheduledClass<'_>>, Vec<ScheduledClass<'_>>) {
    let weekday = date.weekday().num_days_from_monday() as usize;
    let mut entries: Vec<_> = store
        .classes
        .iter()
        .filter_map(|class| {
            let schedule = class.schedule.as_ref()?;
            let scheduled_on_day = match schedule {
                ClassSchedule::Recurring { weekdays, .. } => weekdays.contains(&weekday),
                ClassSchedule::Special { start, end, .. } => (*start..=*end).contains(&date),
            };
            scheduled_on_day.then_some((class, schedule))
        })
        .collect();
    entries.sort_by_key(|(class, schedule)| (schedule.time(), class.name()));
    entries.into_iter().partition(|(_, schedule)| {
        !matches!(
            schedule,
            ClassSchedule::Special {
                kind: SpecialKind::PrivateLesson,
                ..
            }
        )
    })
}

fn dashboard_card() -> Div {
    v_flex()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(rgb(LINE))
        .bg(rgb(0xffffff))
}

fn section_title(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.into())
}

fn section_label(label: &'static str) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(label)
}

fn note(text: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(rgb(MUTED)).child(text.into())
}

fn schedule_row(store: &Store, class: &Class, schedule: &ClassSchedule) -> Div {
    let teacher = class
        .teacher_id
        .as_deref()
        .and_then(|id| store.person(id))
        .map_or("Sem professor", |person| &person.name);
    h_flex()
        .items_start()
        .gap_3()
        .py_2()
        .border_t_1()
        .border_color(rgb(LINE))
        .child(
            div()
                .w(px(100.))
                .flex_shrink_0()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(PLUM_DARK))
                .child(schedule.hours()),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(class.name.clone()),
                )
                .child(note(format!("{} · {teacher}", schedule.label()))),
        )
}

fn balance(label: &'static str, cents: i64, background: u32, foreground: u32) -> Div {
    v_flex()
        .gap_1()
        .p_3()
        .rounded_md()
        .bg(rgb(background))
        .text_color(rgb(foreground))
        .child(div().text_xs().child(label))
        .child(
            div()
                .text_size(px(21.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(brl(cents)),
        )
}

#[cfg(test)]
mod tests {
    use super::{Class, ClassSchedule, NaiveDate, SpecialKind, Store, day_schedule};

    #[test]
    fn agenda_orders_sessions_and_separates_private_windows() {
        let monday = NaiveDate::from_ymd_opt(2026, 4, 6).unwrap();
        let tuesday = monday.succ_opt().unwrap();
        let time = |hour| chrono::NaiveTime::from_hms_opt(hour, 0, 0).unwrap();
        let class = |name: &str, schedule| Class {
            schedule,
            ..Class::new(name.into(), 100., "adulto".into())
        };
        let special = |kind| ClassSchedule::Special {
            kind,
            start: monday,
            end: tuesday,
            time: time(9),
            end_time: None,
        };
        let store = Store {
            classes: vec![
                class("Sem grade", None),
                class(
                    "Turma da tarde",
                    Some(ClassSchedule::Recurring {
                        weekdays: vec![0],
                        time: time(14),
                        end_time: Some(time(15)),
                    }),
                ),
                class("Particular", Some(special(SpecialKind::PrivateLesson))),
                class("Workshop", Some(special(SpecialKind::Workshop))),
            ],
            ..Store::default()
        };

        let (sessions, private) = day_schedule(&store, monday);
        assert_eq!(
            sessions.iter().map(|(c, _)| c.name()).collect::<Vec<_>>(),
            ["Workshop", "Turma da tarde"]
        );
        assert_eq!(private.len(), 1);
        assert_eq!(private[0].0.name(), "Particular");
        let (sessions, private) = day_schedule(&store, tuesday);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].0.name(), "Workshop");
        assert_eq!(private.len(), 1);
        for date in [monday.pred_opt().unwrap(), tuesday.succ_opt().unwrap()] {
            let (sessions, private) = day_schedule(&store, date);
            assert!(sessions.is_empty() && private.is_empty());
        }
    }
}
