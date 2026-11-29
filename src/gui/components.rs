//! Shared presentation for the backoffice and first-run setup.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader};
use gpui_kit::component::form::Field;
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariants as _};
use gpui_kit::component::scroll::{Scrollable, ScrollableElement as _};
use gpui_kit::component::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::*;

pub(super) fn panel(title: &'static str) -> GroupBox {
    GroupBox::new()
        .id(title)
        .outline()
        .content_style(StyleRefinement::default().bg(rgb(0xffffff)).gap_2())
        .child(
            div()
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

pub(super) fn field(label: &str, control: impl IntoElement) -> impl IntoElement {
    let (label, required) = match label.strip_suffix(" *") {
        Some(label) => (label, true),
        None => (label, false),
    };
    let label = SharedString::from(label.to_owned());
    // A standalone Kit Field uses the same internal ID as other standalone fields.
    v_flex()
        .id(label.clone())
        .flex_1()
        .min_w(px(210.))
        .mt_2()
        .child(Field::new().label(label).required(required).child(control))
}

pub(super) fn empty_state(message: &str) -> Empty {
    Empty::new()
        .py_5()
        .header(EmptyHeader::new().description(EmptyDescription::new().child(message.to_owned())))
}

pub(super) fn list_add_action(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    h_flex()
        .w_full()
        .justify_end()
        .child(Button::new(id).primary().label(label).on_click(on_click))
}

/// The header, rows and scroll width share the same column definitions.
/// The last column takes any extra space when the window grows.
pub(super) struct WorkspaceTable<const N: usize>(pub [(&'static str, f32); N]);

impl<const N: usize> WorkspaceTable<N> {
    fn column<E: Styled>(&self, element: E, index: usize) -> E {
        let width = px(self.0[index].1);
        if index == N - 1 {
            element.flex_1().min_w(width)
        } else {
            element.w(width).min_w(width).flex_shrink_0()
        }
    }

    pub fn row<E: IntoElement>(&self, id: impl Into<ElementId>, cells: [E; N]) -> TableRow {
        TableRow::new()
            .id(id)
            .children(cells.into_iter().enumerate().map(|(index, cell)| {
                self.column(TableCell::new().items_start(), index)
                    .child(cell)
            }))
    }

    pub fn render(
        &self,
        id: &'static str,
        label: &'static str,
        rows: impl IntoIterator<Item = TableRow>,
    ) -> Scrollable<Div> {
        let min_width: f32 = self.0.iter().map(|(_, width)| width).sum();
        let header = TableRow::new().children(
            self.0
                .iter()
                .enumerate()
                .map(|(index, &(label, _))| self.column(TableHead::new().child(label), index)),
        );
        // The scrollbar is an overlay; keep it below the last row's controls.
        div().w_full().pb_3().overflow_x_scrollbar().id(id).child(
            Table::new()
                .accessibility_label(label)
                .small()
                .min_w(px(min_width))
                .child(
                    TableHeader::new()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(header),
                )
                .child(TableBody::new().children(rows)),
        )
    }
}
