//! Heatmap chart component.

use nami::{Binding, Signal};
use waterui_core::{Environment, View};

use crate::charts::canvas::{
    ChartAccessibilitySpec, format_grid_datum, heatmap_geometry, interactive_signal_canvas,
    record_heatmap, summarize_heatmap,
};
use crate::composition::ChartComposition;
use crate::data::{ColorScale, HeatmapData};
use crate::interaction::{GridDatum, HitResult, SelectionBindings};
use crate::theme_color::resolve_color_scale;

/// Heatmap chart for matrix visualization.
pub struct HeatmapChart<S: Signal<Output = HeatmapData>> {
    data: S,
    color_scale: ColorScale,
    selection: SelectionBindings<GridDatum>,
    composition: ChartComposition<GridDatum>,
}

crate::charts::impl_chart_debug!(HeatmapChart, S, HeatmapData);

impl<S: Signal<Output = HeatmapData>> HeatmapChart<S> {
    /// Creates a heatmap chart from reactive grid data.
    #[must_use]
    pub fn new(data: S) -> Self {
        Self {
            data,
            color_scale: ColorScale::default(),
            selection: SelectionBindings::new(),
            composition: ChartComposition::default(),
        }
    }

    crate::composition::chart_composition_methods!(GridDatum);

    /// Sets the color scale used to map cell values to colors.
    #[must_use]
    pub fn color_scale(mut self, scale: ColorScale) -> Self {
        self.color_scale = scale;
        self
    }

    /// Tracks the currently focused heatmap cell in an external binding.
    #[must_use]
    pub fn chart_focus(mut self, focused: &Binding<Option<HitResult<GridDatum>>>) -> Self {
        self.selection = self.selection.with_focused(focused);
        self
    }

    /// Tracks the currently selected heatmap cell in an external binding.
    #[must_use]
    pub fn chart_selection(mut self, selected: &Binding<Option<HitResult<GridDatum>>>) -> Self {
        self.selection = self.selection.with_selected(selected);
        self
    }
}

impl<S: Signal<Output = HeatmapData> + Clone + 'static> View for HeatmapChart<S> {
    fn body(self, env: &Environment) -> impl View {
        let color_scale = resolve_color_scale(&self.color_scale, env);
        interactive_signal_canvas(
            env,
            self.data,
            heatmap_geometry,
            move |cx, frame| record_heatmap(cx, frame, &color_scale),
            self.selection,
            self.composition,
            ChartAccessibilitySpec {
                kind: "Heatmap chart",
                summarize: summarize_heatmap,
                format_datum: format_grid_datum,
            },
        )
    }
}

/// Convenience constructor for [`HeatmapChart`]. Equivalent to [`HeatmapChart::new`].
#[must_use]
pub fn heatmap_chart<S: Signal<Output = HeatmapData>>(data: S) -> HeatmapChart<S> {
    HeatmapChart::new(data)
}
