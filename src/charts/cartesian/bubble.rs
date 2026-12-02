//! Bubble chart component.

use nami::{Binding, Signal, signal::IntoComputed};
use waterui_core::{Environment, View};
use waterui_graphics::color::Color;

use crate::charts::canvas::{
    ChartAccessibilitySpec, bubble_bounds, bubble_geometry, format_bubble,
    interactive_cartesian_signal_canvas, record_bubble, summarize_bubbles,
};
use crate::composition::ChartComposition;
use crate::data::BubblePoint;
use crate::interaction::{
    CartesianSelectionBindings, CartesianViewportBindings, HitResult, SelectionBindings,
};
use crate::params::{PositiveF32, UnitInterval};
use crate::theme_color::into_color;

/// Bubble chart for 3D data visualization.
pub struct BubbleChart<S: Signal<Output = Vec<BubblePoint>>> {
    data: S,
    color: Color,
    min_radius: f32,
    max_radius: f32,
    opacity: f32,
    selection: SelectionBindings<BubblePoint>,
    cartesian_selection: CartesianSelectionBindings,
    cartesian_viewport: CartesianViewportBindings,
    composition: ChartComposition<BubblePoint>,
}

crate::charts::impl_chart_debug!(BubbleChart, S, Vec<BubblePoint>);

impl<S: Signal<Output = Vec<BubblePoint>>> BubbleChart<S> {
    /// Creates a bubble chart from reactive bubble data.
    #[must_use]
    pub fn new(data: S) -> Self {
        Self {
            data,
            color: Color::accent(),
            min_radius: 5.0,
            max_radius: 30.0,
            opacity: 0.7,
            selection: SelectionBindings::default(),
            cartesian_selection: CartesianSelectionBindings::default(),
            cartesian_viewport: CartesianViewportBindings::default(),
            composition: ChartComposition::default(),
        }
    }

    crate::interaction::chart_x_selection_methods!();

    crate::composition::chart_composition_methods!(BubblePoint);

    /// Sets the bubble fill color.
    #[must_use]
    pub fn color(mut self, color: impl IntoComputed<Color>) -> Self {
        self.color = into_color(color);
        self
    }

    /// Sets the minimum bubble radius.
    ///
    /// Accepts any value convertible into [`PositiveF32`]. Passing a raw
    /// `f32` panics on `NaN`, infinity, or non-positive values. If the
    /// minimum exceeds the current maximum, the maximum is widened to match.
    #[must_use]
    pub fn min_radius(mut self, radius: impl Into<PositiveF32>) -> Self {
        self.min_radius = radius.into().get();
        if self.max_radius < self.min_radius {
            self.max_radius = self.min_radius;
        }
        self
    }

    /// Sets the maximum bubble radius.
    ///
    /// Accepts any value convertible into [`PositiveF32`]. Passing a raw
    /// `f32` panics on `NaN`, infinity, or non-positive values. If the
    /// maximum is less than the current minimum, the minimum is reduced to
    /// match.
    #[must_use]
    pub fn max_radius(mut self, radius: impl Into<PositiveF32>) -> Self {
        self.max_radius = radius.into().get();
        if self.max_radius < self.min_radius {
            self.min_radius = self.max_radius;
        }
        self
    }

    /// Sets bubble fill opacity.
    ///
    /// Accepts any value convertible into [`UnitInterval`]. Passing a raw
    /// `f32` panics on `NaN`, infinity, or values outside `[0.0, 1.0]`.
    #[must_use]
    pub fn fill_opacity(mut self, opacity: impl Into<UnitInterval>) -> Self {
        self.opacity = opacity.into().get();
        self
    }

    /// Tracks the currently focused bubble in an external binding.
    #[must_use]
    pub fn chart_focus(mut self, focused: &Binding<Option<HitResult<BubblePoint>>>) -> Self {
        self.selection = self.selection.with_focused(focused);
        self
    }

    /// Tracks the currently selected bubble in an external binding.
    #[must_use]
    pub fn chart_selection(mut self, selected: &Binding<Option<HitResult<BubblePoint>>>) -> Self {
        self.selection = self.selection.with_selected(selected);
        self
    }
}

impl<S: Signal<Output = Vec<BubblePoint>> + Clone + 'static> View for BubbleChart<S> {
    fn body(self, env: &Environment) -> impl View {
        let color = self.color.resolve(env);
        let draw_env = env.clone();
        let min_radius = self.min_radius;
        let max_radius = self.max_radius;
        let opacity = self.opacity;
        interactive_cartesian_signal_canvas(
            env,
            self.data,
            |data: &Vec<BubblePoint>| bubble_bounds(data),
            move |size, data, bounds| bubble_geometry(size, data, bounds, min_radius, max_radius),
            move |cx, frame| {
                record_bubble(
                    cx, frame, &draw_env, &color, min_radius, max_radius, opacity,
                );
            },
            self.selection,
            self.cartesian_selection,
            self.cartesian_viewport,
            self.composition,
            ChartAccessibilitySpec {
                kind: "Bubble chart",
                summarize: |data, formats| summarize_bubbles(data, formats),
                format_datum: format_bubble,
            },
        )
    }
}

/// Convenience constructor for [`BubbleChart`]. Equivalent to [`BubbleChart::new`].
#[must_use]
pub fn bubble_chart<S: Signal<Output = Vec<BubblePoint>>>(data: S) -> BubbleChart<S> {
    BubbleChart::new(data)
}
