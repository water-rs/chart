//! Bar chart component.

extern crate alloc;

use alloc::vec::Vec;

use nami::{Binding, Signal, signal::IntoComputed};
use waterui_core::{Environment, View};
use waterui_graphics::color::Color;

use crate::charts::canvas::{
    ChartAccessibilitySpec, bar_bounds, bar_geometry, format_point,
    interactive_cartesian_signal_canvas, record_bar, summarize_points,
};
use crate::composition::ChartComposition;
use crate::data::DataPoint;
use crate::interaction::{
    CartesianSelectionBindings, CartesianViewportBindings, HitResult, SelectionBindings,
};
use crate::theme_color::into_color;

/// Bar chart visualization.
pub struct BarChart<S: Signal<Output = Vec<DataPoint>>> {
    data: S,
    color: Color,
    selection: SelectionBindings<DataPoint>,
    cartesian_selection: CartesianSelectionBindings,
    cartesian_viewport: CartesianViewportBindings,
    composition: ChartComposition<DataPoint>,
}

crate::charts::impl_chart_debug!(BarChart, S, Vec<DataPoint>);

impl<S: Signal<Output = Vec<DataPoint>>> BarChart<S> {
    /// Creates a bar chart from reactive point data.
    #[must_use]
    pub fn new(data: S) -> Self {
        Self {
            data,
            color: Color::accent(),
            selection: SelectionBindings::default(),
            cartesian_selection: CartesianSelectionBindings::default(),
            cartesian_viewport: CartesianViewportBindings::default(),
            composition: ChartComposition::default(),
        }
    }

    crate::interaction::chart_x_selection_methods!();

    crate::composition::chart_composition_methods!(DataPoint);

    /// Sets the fill color used for all bars.
    #[must_use]
    pub fn color(mut self, color: impl IntoComputed<Color>) -> Self {
        self.color = into_color(color);
        self
    }

    /// Tracks the currently focused bar datum in an external binding.
    #[must_use]
    pub fn chart_focus(mut self, focused: &Binding<Option<HitResult<DataPoint>>>) -> Self {
        self.selection = self.selection.with_focused(focused);
        self
    }

    /// Tracks the currently selected bar datum in an external binding.
    #[must_use]
    pub fn chart_selection(mut self, selected: &Binding<Option<HitResult<DataPoint>>>) -> Self {
        self.selection = self.selection.with_selected(selected);
        self
    }
}

impl<S: Signal<Output = Vec<DataPoint>> + Clone + 'static> View for BarChart<S> {
    fn body(self, env: &Environment) -> impl View {
        let color = self.color.resolve(env);
        interactive_cartesian_signal_canvas(
            env,
            self.data,
            |data: &Vec<DataPoint>| bar_bounds(data),
            move |size, data, bounds| bar_geometry(size, data, bounds),
            move |cx, frame| record_bar(cx, frame, &color),
            self.selection,
            self.cartesian_selection,
            self.cartesian_viewport,
            self.composition,
            ChartAccessibilitySpec {
                kind: "Bar chart",
                summarize: |data, formats| summarize_points(data, formats),
                format_datum: format_point,
            },
        )
    }
}

/// Convenience constructor for [`BarChart`]. Equivalent to [`BarChart::new`].
#[must_use]
pub fn bar_chart<S: Signal<Output = Vec<DataPoint>>>(data: S) -> BarChart<S> {
    BarChart::new(data)
}
