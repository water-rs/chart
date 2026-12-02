//! Area chart component.

use nami::{Binding, Signal};
use waterui_core::{Environment, View};

use crate::charts::canvas::{
    ChartAccessibilitySpec, area_bounds, area_geometry, format_area_datum,
    interactive_cartesian_signal_canvas, record_area, summarize_area,
};
use crate::composition::ChartComposition;
use crate::data::AreaData;
use crate::interaction::{
    AreaDatum, CartesianSelectionBindings, CartesianViewportBindings, HitResult, SelectionBindings,
};

/// Stacked area chart for cumulative data visualization.
pub struct AreaChart<S: Signal<Output = AreaData>> {
    data: S,
    selection: SelectionBindings<AreaDatum>,
    cartesian_selection: CartesianSelectionBindings,
    cartesian_viewport: CartesianViewportBindings,
    composition: ChartComposition<AreaDatum>,
}

crate::charts::impl_chart_debug!(AreaChart, S, AreaData);

impl<S: Signal<Output = AreaData>> AreaChart<S> {
    /// Creates an area chart from reactive area-series data.
    #[must_use]
    pub fn new(data: S) -> Self {
        Self {
            data,
            selection: SelectionBindings::new(),
            cartesian_selection: CartesianSelectionBindings::default(),
            cartesian_viewport: CartesianViewportBindings::default(),
            composition: ChartComposition::default(),
        }
    }

    crate::interaction::chart_x_selection_methods!();

    crate::composition::chart_composition_methods!(AreaDatum);

    /// Tracks the currently focused area datum in an external binding.
    #[must_use]
    pub fn chart_focus(mut self, focused: &Binding<Option<HitResult<AreaDatum>>>) -> Self {
        self.selection = self.selection.with_focused(focused);
        self
    }

    /// Tracks the currently selected area datum in an external binding.
    #[must_use]
    pub fn chart_selection(mut self, selected: &Binding<Option<HitResult<AreaDatum>>>) -> Self {
        self.selection = self.selection.with_selected(selected);
        self
    }
}

impl<S: Signal<Output = AreaData> + Clone + 'static> View for AreaChart<S> {
    fn body(self, env: &Environment) -> impl View {
        let draw_env = env.clone();
        interactive_cartesian_signal_canvas(
            env,
            self.data,
            area_bounds,
            area_geometry,
            move |cx, frame| record_area(cx, frame, &draw_env),
            self.selection,
            self.cartesian_selection,
            self.cartesian_viewport,
            self.composition,
            ChartAccessibilitySpec {
                kind: "Area chart",
                summarize: summarize_area,
                format_datum: format_area_datum,
            },
        )
    }
}

/// Convenience constructor for [`AreaChart`]. Equivalent to [`AreaChart::new`].
#[must_use]
pub fn area_chart<S: Signal<Output = AreaData>>(data: S) -> AreaChart<S> {
    AreaChart::new(data)
}
