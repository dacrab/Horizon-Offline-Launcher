//! Arrows for the top bar's page tabs when they overflow, each on an edge that fades into the
//! plate.
use crate::glass_ui as ui;
use crate::theme::Theme;
use gpui::{div, prelude::*, px, Div, ScrollHandle, Window};
use horizon_theme::glass::{fill, ink, radius};
use std::cell::Cell;
use std::rc::Rc;

/// An arrow's button.
const ARROW: f32 = 32.;
/// The fading edge an arrow sits on: solid for its first 60%, then clear.
const EDGE: f32 = 52.;

/// The tabs' scroll, and the ends it last drew arrows for.
#[derive(Clone, Default)]
pub struct NavStrip {
    scroll: ScrollHandle,
    drawn: Rc<Cell<(bool, bool)>>,
}

/// GPUI may briefly report an offset past an end while handling the wheel.
fn edges(offset: f32, max: f32) -> (bool, bool) {
    let max = max.max(0.);
    let position = (-offset).clamp(0., max);
    (position > 0.5, max - position > 0.5)
}

fn next_offset(offset: f32, max: f32, width: f32, right: bool) -> f32 {
    let step = (width * 0.75).max(32.);
    (offset + if right { -step } else { step }).clamp(-max.max(0.), 0.)
}

impl NavStrip {
    fn edges(&self) -> (bool, bool) {
        edges(
            self.scroll.offset().x.into(),
            self.scroll.max_offset().x.into(),
        )
    }

    fn changed(&self) -> bool {
        self.edges() != self.drawn.get()
    }

    /// The strip around `tabs`. Arrows appear and scroll the tabs at once; no frame animation is
    /// needed, so moving the top bar never re-renders the launcher.
    pub fn render(&self, tabs: Div, t: &Theme, _window: &mut Window) -> Div {
        let (left, right) = self.edges();
        self.drawn.set((left, right));
        let measured = self.clone();
        let moved = self.clone();
        let tabs = tabs
            .on_children_prepainted(move |_, window, _| {
                // The first layout and resizing can change which ends have hidden tabs.
                if measured.changed() {
                    window.refresh();
                }
            })
            .id("nav-pages")
            .relative()
            .overflow_x_scroll()
            .track_scroll(&self.scroll)
            .on_scroll(move |_, window, cx| {
                cx.stop_propagation();
                let moved = moved.clone();
                // Retained scroll layers can move without rendering this view again.
                window.on_next_frame(move |window, _| {
                    if moved.changed() {
                        window.refresh();
                    }
                });
            });
        crate::glass::plate(radius::LARGE)
            .p(px(4.))
            .min_w_0()
            .flex_shrink(1.)
            .overflow_hidden()
            .child(tabs)
            .children(left.then(|| self.arrow(false, t)))
            .children(right.then(|| self.arrow(true, t)))
    }

    fn arrow(&self, right: bool, t: &Theme) -> Div {
        let strip = self.clone();
        let button = div()
            .id(if right {
                "nav-scroll-right"
            } else {
                "nav-scroll-left"
            })
            .flex_none()
            .size(px(ARROW))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius::CONTROL))
            .bg(ui::white(fill::BUTTON))
            .child(
                ui::icon("arrow-right-01", 18., ui::white(ink::FULL)).when(!right, |glyph| {
                    glyph.with_transformation(gpui::Transformation::rotate(gpui::radians(
                        std::f32::consts::PI,
                    )))
                }),
            );
        let button = crate::keyboard(button, t)
            .block_mouse_except_scroll()
            .hover(|s| s.bg(ui::white(fill::BUTTON_HOVER)))
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                let mut offset = strip.scroll.offset();
                offset.x = px(next_offset(
                    offset.x.into(),
                    strip.scroll.max_offset().x.into(),
                    strip.scroll.bounds().size.width.into(),
                    right,
                ));
                strip.scroll.set_offset(offset);
                cx.stop_propagation();
            });
        // The plate's own colour: its solid fill in Performance mode, else what the glass is
        // tinted with.
        let shade = crate::glass::plain_fill().unwrap_or_else(|| {
            if ui::light() {
                gpui::white()
            } else {
                ui::color(ui::look().base)
            }
        });
        div()
            .absolute()
            .top(px(4.))
            .bottom(px(4.))
            .w(px(EDGE))
            .flex()
            .items_center()
            // Square: the strip cuts the tabs straight at its edges (GPUI clips to rectangles),
            // and this hides the cut, a selected tab's included.
            .when(right, |d| d.right(px(4.)).justify_end())
            .when(!right, |d| d.left(px(4.)))
            .bg(gpui::linear_gradient(
                if right { 270. } else { 90. },
                gpui::linear_color_stop(shade.opacity(0.98), 0.6),
                gpui::linear_color_stop(shade.opacity(0.), 1.),
            ))
            .child(button)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_reveal_more_tabs_and_disappear_at_each_end_or_when_the_tabs_fit() {
        assert_eq!(edges(0., 420.), (false, true));
        let mut offset = 0.;
        for expected in [-150., -300., -420.] {
            offset = next_offset(offset, 420., 200., true);
            assert_eq!(offset, expected);
            assert_eq!(edges(offset, 420.), (true, expected > -420.));
        }
        assert_eq!(next_offset(offset, 420., 200., true), -420.);
        for expected in [-270., -120., 0.] {
            offset = next_offset(offset, 420., 200., false);
            assert_eq!(offset, expected);
        }
        assert_eq!(edges(offset, 420.), (false, true));
        assert_eq!(edges(-500., 420.), (true, false), "wheel past the end");
        assert_eq!(edges(20., 420.), (false, true), "wheel past the start");
        assert_eq!(
            edges(-300., 0.),
            (false, false),
            "a wider window fits all tabs"
        );
        assert_eq!(next_offset(-300., 0., 800., false), 0.);
    }
}
