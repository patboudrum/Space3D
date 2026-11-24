//! The guided tour: a dimmed screen with one element left bright, and a card that explains it.
//!
//! The shell notes where its main elements were drawn this frame ([`Tour::note`]); the tour is
//! drawn last and looks the elements up, so it follows resizes and layout changes. A step whose
//! element is not on screen (a panel the user closed) is shown centred, without a highlight.

use std::collections::BTreeMap;

use egui::{
    Area, Color32, Context, CornerRadius, Frame, Id, Key, Modifiers, Order, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Vec2, vec2,
};

use super::Shell;
use crate::strings::{self, TourText};
use crate::theme;
use crate::workspace::Workspace;

/// An element of the window the tour can point at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum TourTarget {
    FileMenu,
    AddMenu,
    Workspaces,
    Outliner,
    Viewport,
    Properties,
    History,
    Palette,
    ModeSwitch,
    Help,
    Assistant,
}

impl TourTarget {
    /// Name used in the message keys (`tour-<slug>-title`, `tour-<slug>-body`).
    pub(super) fn slug(self) -> &'static str {
        match self {
            TourTarget::FileMenu => "file",
            TourTarget::AddMenu => "add",
            TourTarget::Workspaces => "workspaces",
            TourTarget::Outliner => "outliner",
            TourTarget::Viewport => "viewport",
            TourTarget::Properties => "properties",
            TourTarget::History => "history",
            TourTarget::Palette => "palette",
            TourTarget::ModeSwitch => "mode",
            TourTarget::Help => "help",
            TourTarget::Assistant => "assistant",
        }
    }
}

/// The steps of the tour in Advanced mode.
pub(super) const ADVANCED_STEPS: [TourTarget; 10] = [
    TourTarget::FileMenu,
    TourTarget::AddMenu,
    TourTarget::Workspaces,
    TourTarget::Outliner,
    TourTarget::Viewport,
    TourTarget::Properties,
    TourTarget::History,
    TourTarget::Palette,
    TourTarget::ModeSwitch,
    TourTarget::Help,
];

/// The steps of the tour in Easy mode.
pub(super) const EASY_STEPS: [TourTarget; 6] = [
    TourTarget::Assistant,
    TourTarget::Viewport,
    TourTarget::ModeSwitch,
    TourTarget::History,
    TourTarget::Palette,
    TourTarget::Help,
];

/// Width of the explanation card, in points.
const CARD_WIDTH: f32 = 320.0;
/// Height the placement leaves for the card (its real height depends on the text).
const CARD_HEIGHT: f32 = 170.0;
/// Space between the highlighted element and the card, and between the card and the window edge.
const GAP: f32 = 12.0;
/// How far the highlight frame goes beyond the element.
const HALO: f32 = 4.0;

/// State of the tour: the current step and where the elements were drawn this frame.
#[derive(Default)]
pub(super) struct Tour {
    step: Option<usize>,
    rects: BTreeMap<TourTarget, Rect>,
}

impl Tour {
    /// Forgets the elements of the previous frame.
    pub(super) fn begin_frame(&mut self) {
        self.rects.clear();
    }

    /// Notes that `target` was drawn in `rect` (several notes are merged: a group of buttons).
    pub(super) fn note(&mut self, target: TourTarget, rect: Rect) {
        self.rects
            .entry(target)
            .and_modify(|known| *known = known.union(rect))
            .or_insert(rect);
    }

    /// Where `target` was drawn this frame.
    #[cfg(test)]
    pub(super) fn rect(&self, target: TourTarget) -> Option<Rect> {
        self.rects.get(&target).copied()
    }

    /// Whether the tour is showing.
    pub(super) fn active(&self) -> bool {
        self.step.is_some()
    }
}

/// Where the card goes: its top-left corner for a given size. Below the element when it fits, else
/// above, else beside, else over the element; centred when there is no element.
pub(super) fn card_position(target: Option<Rect>, screen: Rect, size: Vec2) -> Pos2 {
    let fits = |pos: Pos2| {
        screen
            .shrink(GAP / 2.0)
            .contains_rect(Rect::from_min_size(pos, size))
    };
    let clamp_x = |x: f32| {
        x.clamp(
            screen.left() + GAP,
            (screen.right() - size.x - GAP).max(screen.left()),
        )
    };
    let clamp_y = |y: f32| {
        y.clamp(
            screen.top() + GAP,
            (screen.bottom() - size.y - GAP).max(screen.top()),
        )
    };
    let Some(target) = target else {
        return (screen.center() - size / 2.0).max(screen.min);
    };
    let x = clamp_x(target.center().x - size.x / 2.0);
    let candidates = [
        Pos2::new(x, target.bottom() + GAP),
        Pos2::new(x, target.top() - GAP - size.y),
        Pos2::new(
            target.right() + GAP,
            clamp_y(target.center().y - size.y / 2.0),
        ),
        Pos2::new(
            target.left() - GAP - size.x,
            clamp_y(target.center().y - size.y / 2.0),
        ),
    ];
    candidates
        .into_iter()
        .find(|&pos| fits(pos))
        .unwrap_or_else(|| {
            // The element fills the window: the card sits inside it, near its top.
            Pos2::new(
                clamp_x(target.center().x - size.x / 2.0),
                clamp_y(target.top() + GAP * 2.0),
            )
        })
}

impl Shell {
    /// Starts the tour at its first step. In Advanced mode it shows the Model workspace, which has
    /// the panels the tour talks about.
    pub fn start_tour(&mut self) {
        self.welcome_open = false;
        self.settings.onboarded = true;
        if !self.is_easy() {
            self.layouts.active = Workspace::Model;
        }
        self.tour.step = Some(0);
    }

    /// Whether the tour is showing.
    pub fn tour_is_open(&self) -> bool {
        self.tour.active()
    }

    /// Ends the tour.
    pub fn close_tour(&mut self) {
        self.tour.step = None;
    }

    /// The steps of the tour in the current mode.
    pub(super) fn tour_steps(&self) -> &'static [TourTarget] {
        if self.is_easy() {
            &EASY_STEPS
        } else {
            &ADVANCED_STEPS
        }
    }

    /// The step showing (0-based), if the tour is open.
    pub fn tour_step(&self) -> Option<usize> {
        self.tour.step
    }

    /// Goes to the next step; the last one ends the tour.
    pub fn tour_next(&mut self) {
        if let Some(step) = self.tour.step {
            self.tour.step = (step + 1 < self.tour_steps().len()).then_some(step + 1);
        }
    }

    /// Goes back one step (the first stays the first).
    pub fn tour_previous(&mut self) {
        if let Some(step) = self.tour.step {
            self.tour.step = Some(step.saturating_sub(1));
        }
    }

    /// Draws the tour over everything else, and reads its buttons and keys.
    pub(super) fn tour_overlay(&mut self, ctx: &Context) {
        let Some(step) = self.tour.step else {
            return;
        };
        // A mode switch in the middle of the tour can leave the step past the end.
        let steps = self.tour_steps();
        let Some(&target) = steps.get(step) else {
            self.tour.step = None;
            return;
        };
        let total = steps.len();
        let screen = ctx.content_rect();
        let rect = self.tour.rects.get(&target).copied();
        paint_dim(ctx, screen, rect);
        let size = vec2(CARD_WIDTH, CARD_HEIGHT);
        let mut action = TourAction::None;
        Area::new(Id::new("tour_card"))
            .order(Order::Tooltip)
            .fixed_pos(card_position(rect, screen, size))
            .show(ctx, |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(CARD_WIDTH - 24.0);
                    action = card_content(ui, target, step, total);
                });
            });
        let key = ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                TourAction::Close
            } else if i.consume_key(Modifiers::NONE, Key::ArrowRight)
                || i.consume_key(Modifiers::NONE, Key::Enter)
            {
                TourAction::Next
            } else if i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                TourAction::Previous
            } else {
                TourAction::None
            }
        });
        match if action == TourAction::None {
            key
        } else {
            action
        } {
            TourAction::Next => self.tour_next(),
            TourAction::Previous => self.tour_previous(),
            TourAction::Close => self.close_tour(),
            TourAction::None => {}
        }
    }
}

/// What the user asked for in the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TourAction {
    None,
    Next,
    Previous,
    Close,
}

/// Dims the window except `hole`, which gets a frame; the dimmed layer also takes the clicks, so
/// nothing is done by accident while the tour is showing.
fn paint_dim(ctx: &Context, screen: Rect, hole: Option<Rect>) {
    Area::new(Id::new("tour_mask"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.allocate_rect(screen, Sense::click_and_drag());
            let painter = ui.painter();
            let dim = Color32::from_black_alpha(165);
            let Some(hole) = hole.map(|r| r.expand(HALO).intersect(screen)) else {
                painter.rect_filled(screen, CornerRadius::ZERO, dim);
                return;
            };
            let parts = [
                Rect::from_min_max(screen.min, Pos2::new(screen.right(), hole.top())),
                Rect::from_min_max(Pos2::new(screen.left(), hole.bottom()), screen.max),
                Rect::from_min_max(
                    Pos2::new(screen.left(), hole.top()),
                    Pos2::new(hole.left(), hole.bottom()),
                ),
                Rect::from_min_max(
                    Pos2::new(hole.right(), hole.top()),
                    Pos2::new(screen.right(), hole.bottom()),
                ),
            ];
            for part in parts {
                painter.rect_filled(part, CornerRadius::ZERO, dim);
            }
            painter.rect_stroke(
                hole,
                4,
                Stroke::new(2.0, theme::accent()),
                StrokeKind::Outside,
            );
        });
}

/// The inside of the card: title, text, progress and buttons.
fn card_content(ui: &mut egui::Ui, target: TourTarget, step: usize, total: usize) -> TourAction {
    let (title, body) = strings::tour_step(target.slug());
    let mut action = TourAction::None;
    ui.label(
        RichText::new(title)
            .strong()
            .size(theme::scaled(16.0))
            .color(theme::accent()),
    );
    ui.label(body);
    ui.add_space(6.0);
    ui.label(
        RichText::new(strings::tour_progress(step + 1, total))
            .small()
            .color(theme::text_dim()),
    );
    ui.horizontal(|ui| {
        let skip = ui
            .button(strings::tour(TourText::Skip))
            .on_hover_text(strings::tour(TourText::SkipHint));
        if skip.clicked() {
            action = TourAction::Close;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let last = step + 1 == total;
            let (next, hint) = if last {
                (TourText::Finish, TourText::FinishHint)
            } else {
                (TourText::Next, TourText::NextHint)
            };
            if ui
                .button(RichText::new(strings::tour(next)).strong())
                .on_hover_text(strings::tour(hint))
                .clicked()
            {
                action = TourAction::Next;
            }
            let back = ui.add_enabled(
                step > 0,
                egui::Button::new(strings::tour(TourText::Previous)),
            );
            let hint = strings::tour(TourText::PreviousHint);
            let back = back.on_hover_text(&hint).on_disabled_hover_text(&hint);
            if back.clicked() {
                action = TourAction::Previous;
            }
        });
    });
    action
}
