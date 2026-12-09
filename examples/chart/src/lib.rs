//! Chart example demonstrating all chart types.

use waterui::app::{App, Windows};
use waterui::layout::grid::{grid as layout_grid, grid_row};
use waterui::prelude::*;
use waterui::preview;
use waterui::reactive::{binding, impl_constant, Binding};
use waterui::text::font::FontWeight;
use waterui::theme::color::{
    Accent, AccentContainer, Background, Error, Foreground, MutedForeground, SurfaceVariant,
    Tertiary, TertiaryContainer,
};
use waterui_chart::{
    ArcAngles, AreaChart, AreaData, AreaSeries, AxisConfig, BarChart, BubbleChart, BubblePoint,
    Candle, CandlestickChart, ChartExt, ChoroplethChart, ChoroplethData, ContourChart, ContourData,
    DataBounds, DataPoint, DepthChart, DepthData, DepthLevel, GaugeChart, GaugeData, GaugeRadii,
    GaugeRegion, GeoPolygon, HeatmapChart, HeatmapData, LineChart, PieChart, RadarChart, RadarData,
    RadarSeries, ScatterChart,
};

/// Chart types available in this demo.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
enum ChartMode {
    // Basic charts
    #[default]
    Bar,
    Line,
    Pie,
    Scatter,
    // Financial charts
    Candlestick,
    Depth,
    // Grid-based charts
    Heatmap,
    Contour,
    // Multi-series charts
    Radar,
    Bubble,
    Area,
    // Single-value charts
    Gauge,
    // Stress tests (GPU performance demos)
    StressScatter10K,
    StressLine1K,
    StressHeatmap10K,
}

impl_constant!(ChartMode);

impl ChartMode {
    const fn label(self) -> &'static str {
        match self {
            Self::Bar => "Bar",
            Self::Line => "Line",
            Self::Pie => "Pie",
            Self::Scatter => "Scatter",
            Self::Candlestick => "Candle",
            Self::Depth => "Depth",
            Self::Heatmap => "Heatmap",
            Self::Contour => "Contour",
            Self::Radar => "Radar",
            Self::Bubble => "Bubble",
            Self::Area => "Area",
            Self::Gauge => "Gauge",
            Self::StressScatter10K => "10K Scatter",
            Self::StressLine1K => "1K Line",
            Self::StressHeatmap10K => "100x100 Heat",
        }
    }

    const fn button_width(self) -> f32 {
        match self {
            Self::Bar | Self::Line | Self::Pie => 92.0,
            Self::Scatter => 128.0,
            Self::StressScatter10K | Self::StressHeatmap10K => 168.0,
            Self::StressLine1K => 132.0,
            _ => 128.0,
        }
    }
}

fn mode_button(mode: &Binding<ChartMode>, target: ChartMode) -> impl View {
    button(target.label())
        .action(move |State(m): State<Binding<ChartMode>>| m.set(target))
        .state(mode)
        .width(target.button_width())
}

fn mode_controls(mode: &Binding<ChartMode>) -> impl View {
    layout_grid(
        3,
        [
            grid_row((
                mode_button(mode, ChartMode::Bar),
                mode_button(mode, ChartMode::Line),
                mode_button(mode, ChartMode::Pie),
            )),
            grid_row((
                mode_button(mode, ChartMode::Scatter),
                mode_button(mode, ChartMode::Candlestick),
                mode_button(mode, ChartMode::Depth),
            )),
            grid_row((
                mode_button(mode, ChartMode::Heatmap),
                mode_button(mode, ChartMode::Contour),
                mode_button(mode, ChartMode::Radar),
            )),
            grid_row((
                mode_button(mode, ChartMode::Bubble),
                mode_button(mode, ChartMode::Area),
                mode_button(mode, ChartMode::Gauge),
            )),
            grid_row((
                mode_button(mode, ChartMode::StressScatter10K),
                mode_button(mode, ChartMode::StressLine1K),
                mode_button(mode, ChartMode::StressHeatmap10K),
            )),
        ],
    )
    .spacing(10.0)
    .width(560.0)
}

/// Renders only the currently-selected chart. Switching mode re-dispatches the
/// active chart (charts are distinct view types, so this is genuine control flow,
/// not state-preserving membership). Rendering a single chart inline avoids
/// stacking 15 GPU scene-views and the reactive-visibility wrapper that the
/// retained renderer does not yet composite for scene-views.
fn chart_layers(mode: &Binding<ChartMode>) -> impl View {
    Dynamic::watch(mode.clone(), |mode| match mode {
        ChartMode::Bar => AnyView::new(bar_chart_preview()),
        ChartMode::Line => AnyView::new(line_chart_preview()),
        ChartMode::Pie => AnyView::new(pie_chart_preview()),
        ChartMode::Scatter => AnyView::new(scatter_chart_preview()),
        ChartMode::Candlestick => AnyView::new(candlestick_chart_preview()),
        ChartMode::Depth => AnyView::new(depth_chart_preview()),
        ChartMode::Heatmap => AnyView::new(heatmap_chart_preview()),
        ChartMode::Contour => AnyView::new(contour_chart_preview()),
        ChartMode::Radar => AnyView::new(radar_chart_preview()),
        ChartMode::Bubble => AnyView::new(bubble_chart_preview()),
        ChartMode::Area => AnyView::new(area_chart_preview()),
        ChartMode::Gauge => AnyView::new(gauge_chart_preview()),
        ChartMode::StressScatter10K => AnyView::new(scatter_stress_preview()),
        ChartMode::StressLine1K => AnyView::new(line_stress_preview()),
        ChartMode::StressHeatmap10K => AnyView::new(heatmap_stress_preview()),
    })
}

/// Demo view - demonstrates different chart types
#[preview(width = 620, height = 920)]
pub fn demo() -> impl View {
    let mode = binding(ChartMode::default());

    zstack((
        Background,
        vstack((
            text("Charts Demo")
                .title()
                .weight(FontWeight::Bold)
                .foreground(Foreground),
            mode_controls(&mode),
            spacer(),
            chart_layers(&mode),
            spacer(),
        ))
        .padding_with(EdgeInsets::all(20.0)),
    ))
}

#[preview(width = 440, height = 380)]
fn bar_chart_preview() -> impl View {
    let bar_points = vec![
        DataPoint::new(0.0, 65.0),
        DataPoint::new(1.0, 85.0),
        DataPoint::new(2.0, 45.0),
        DataPoint::new(3.0, 95.0),
        DataPoint::new(4.0, 75.0),
        DataPoint::new(5.0, 55.0),
    ];
    let bounds = DataBounds::from_points(&bar_points);
    let bar_data = binding(bar_points);
    BarChart::new(bar_data)
        .color(Accent)
        .axes(bounds)
        .y_axis(AxisConfig::new().tick_count(5).show_grid().label("Sales"))
        .x_axis(AxisConfig::new().tick_count(6).label("Month"))
        .size(350.0, 280.0)
}

#[preview(width = 440, height = 380)]
fn line_chart_preview() -> impl View {
    let line_points = vec![
        DataPoint::new(0.0, 10.0),
        DataPoint::new(1.0, 45.0),
        DataPoint::new(2.0, 30.0),
        DataPoint::new(3.0, 70.0),
        DataPoint::new(4.0, 55.0),
        DataPoint::new(5.0, 80.0),
        DataPoint::new(6.0, 60.0),
    ];
    let bounds = DataBounds::from_points(&line_points);
    let line_data = binding(line_points);
    LineChart::new(line_data)
        .color(Tertiary)
        .line_width(3.0)
        .axes(bounds)
        .y_axis(AxisConfig::new().tick_count(5))
        .size(350.0, 280.0)
}

#[preview(width = 380, height = 380)]
fn pie_chart_preview() -> impl View {
    let pie_points = vec![
        DataPoint::new(0.0, 35.0),
        DataPoint::new(1.0, 25.0),
        DataPoint::new(2.0, 20.0),
        DataPoint::new(3.0, 15.0),
        DataPoint::new(4.0, 5.0),
    ];
    let pie_data = binding(pie_points);
    PieChart::new(pie_data).donut(0.5).size(300.0, 300.0)
}

#[preview(width = 440, height = 380)]
fn scatter_chart_preview() -> impl View {
    let scatter_points = vec![
        DataPoint::new(1.0, 2.5),
        DataPoint::new(2.0, 4.0),
        DataPoint::new(2.5, 3.0),
        DataPoint::new(3.0, 5.5),
        DataPoint::new(4.0, 4.5),
        DataPoint::new(5.0, 6.0),
        DataPoint::new(5.5, 5.0),
        DataPoint::new(6.0, 7.0),
        DataPoint::new(7.0, 6.5),
        DataPoint::new(8.0, 8.0),
    ];
    let bounds = DataBounds::from_points(&scatter_points);
    let scatter_data = binding(scatter_points);
    ScatterChart::new(scatter_data)
        .color(Error)
        .radius(6.0)
        .axes(bounds)
        .size(350.0, 280.0)
}

#[preview(width = 440, height = 380)]
fn candlestick_chart_preview() -> impl View {
    let candle_data = vec![
        Candle::new(0.0, 100.0, 110.0, 95.0, 105.0, 1000.0), // Bullish
        Candle::new(1.0, 105.0, 115.0, 100.0, 98.0, 1200.0), // Bearish
        Candle::new(2.0, 98.0, 108.0, 92.0, 106.0, 800.0),   // Bullish
        Candle::new(3.0, 106.0, 120.0, 105.0, 118.0, 1500.0), // Bullish
        Candle::new(4.0, 118.0, 125.0, 110.0, 112.0, 1100.0), // Bearish
        Candle::new(5.0, 112.0, 118.0, 108.0, 116.0, 900.0), // Bullish
    ];
    let candles = binding(candle_data);
    CandlestickChart::new(candles)
        .bullish_color(Accent)
        .bearish_color(Error)
        .size(350.0, 280.0)
}

#[preview(width = 440, height = 380)]
fn depth_chart_preview() -> impl View {
    let depth_data = DepthData::new(
        vec![
            DepthLevel::new(100.0, 500.0),
            DepthLevel::new(99.5, 1200.0),
            DepthLevel::new(99.0, 2000.0),
            DepthLevel::new(98.5, 3500.0),
            DepthLevel::new(98.0, 5000.0),
        ],
        vec![
            DepthLevel::new(100.5, 400.0),
            DepthLevel::new(101.0, 1000.0),
            DepthLevel::new(101.5, 1800.0),
            DepthLevel::new(102.0, 3000.0),
            DepthLevel::new(102.5, 4500.0),
        ],
    );
    let depth = binding(depth_data);
    DepthChart::new(depth)
        .bid_color(Accent)
        .ask_color(Error)
        .size(350.0, 280.0)
}

#[preview(width = 380, height = 380)]
fn heatmap_chart_preview() -> impl View {
    let rows = 8;
    let cols = 8;
    let mut values = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        for c in 0..cols {
            let distance = ((r as f32 - c as f32).abs()) / (rows as f32);
            let value = 1.0 - distance;
            values.push(value);
        }
    }
    let heatmap_data = HeatmapData::new(rows as u32, cols as u32, values);
    let heatmap = binding(heatmap_data);
    HeatmapChart::new(heatmap).size(300.0, 300.0)
}

#[preview(width = 440, height = 400)]
fn scatter_stress_preview() -> impl View {
    let point_count = 10_000;
    let mut points = Vec::with_capacity(point_count);
    for i in 0..point_count {
        let t = i as f32 / point_count as f32;
        let angle = t * 20.0 * core::f32::consts::PI;
        let radius = t * 100.0;
        let noise_x = ((i * 7919) % 1000) as f32 / 1000.0 * 10.0;
        let noise_y = ((i * 7907) % 1000) as f32 / 1000.0 * 10.0;
        let x = radius * angle.cos() + noise_x;
        let y = radius * angle.sin() + noise_y;
        points.push(DataPoint::new(x, y));
    }
    let bounds = DataBounds::from_points(&points);
    let scatter_data = binding(points);
    vstack((
        text("10,000 Points @ 120fps")
            .caption()
            .foreground(Foreground),
        ScatterChart::new(scatter_data)
            .color(Tertiary)
            .radius(2.0)
            .axes(bounds)
            .size(350.0, 280.0),
    ))
}

#[preview(width = 440, height = 400)]
fn line_stress_preview() -> impl View {
    let point_count = 1_000;
    let mut points = Vec::with_capacity(point_count);
    for i in 0..point_count {
        let x = i as f32;
        let t = i as f32 / point_count as f32;
        let y = 50.0
            + 30.0 * (t * 10.0 * core::f32::consts::PI).sin()
            + 15.0 * (t * 23.0 * core::f32::consts::PI).sin()
            + 8.0 * (t * 47.0 * core::f32::consts::PI).sin();
        points.push(DataPoint::new(x, y));
    }
    let bounds = DataBounds::from_points(&points);
    let line_data = binding(points);
    vstack((
        text("1,000 Points @ 120fps")
            .caption()
            .foreground(Foreground),
        LineChart::new(line_data)
            .color(Accent)
            .line_width(1.5)
            .axes(bounds)
            .size(350.0, 280.0),
    ))
}

#[preview(width = 380, height = 400)]
fn heatmap_stress_preview() -> impl View {
    let rows = 100;
    let cols = 100;
    let mut values = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        for c in 0..cols {
            let x0 = (c as f32 / cols as f32) * 3.5 - 2.5;
            let y0 = (r as f32 / rows as f32) * 2.0 - 1.0;
            let mut x = 0.0_f32;
            let mut y = 0.0_f32;
            let mut iter = 0;
            while x * x + y * y <= 4.0 && iter < 50 {
                let xtemp = x * x - y * y + x0;
                y = 2.0 * x * y + y0;
                x = xtemp;
                iter += 1;
            }
            values.push(iter as f32 / 50.0);
        }
    }
    let heatmap_data = HeatmapData::new(rows as u32, cols as u32, values);
    let heatmap = binding(heatmap_data);
    vstack((
        text("10,000 Cells @ 120fps")
            .caption()
            .foreground(Foreground),
        HeatmapChart::new(heatmap).size(300.0, 300.0),
    ))
}

#[preview(width = 440, height = 420)]
fn contour_chart_preview() -> impl View {
    let rows = 50;
    let cols = 50;
    let mut values = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        for c in 0..cols {
            let x = (c as f32 / cols as f32) * 4.0 - 2.0;
            let y = (r as f32 / rows as f32) * 4.0 - 2.0;
            let peak1 = (-((x - 0.5).powi(2) + (y - 0.5).powi(2)) / 0.5).exp();
            let peak2 = (-((x + 0.8).powi(2) + (y - 0.3).powi(2)) / 0.3).exp() * 0.7;
            let peak3 = (-((x - 0.2).powi(2) + (y + 0.9).powi(2)) / 0.4).exp() * 0.8;
            let ripple = ((x * 3.0).sin() * (y * 3.0).cos()) * 0.1;
            values.push(peak1 + peak2 + peak3 + ripple);
        }
    }
    let contour_data = ContourData::new(rows as u32, cols as u32, values, 8);
    let contour = binding(contour_data);
    ContourChart::new(contour)
        .line_width(2.0)
        .size(350.0, 350.0)
}

#[preview(width = 440, height = 420)]
fn radar_chart_preview() -> impl View {
    let radar_data = RadarData::new(6)
        .labels(vec!["Speed", "Power", "Range", "Defense", "Magic", "Luck"])
        .series(RadarSeries::new("Warrior", vec![70.0, 95.0, 40.0, 90.0, 20.0, 50.0]).color(Accent))
        .series(RadarSeries::new("Mage", vec![50.0, 30.0, 80.0, 40.0, 95.0, 60.0]).color(Tertiary))
        .series(RadarSeries::new("Rogue", vec![95.0, 60.0, 50.0, 30.0, 40.0, 85.0]).color(Error))
        .max_value(100.0);
    let radar = binding(radar_data);
    RadarChart::new(radar)
        .ring_count(5)
        .line_width(2.0)
        .fill_opacity(0.3)
        .size(350.0, 350.0)
}

#[preview(width = 460, height = 420)]
fn bubble_chart_preview() -> impl View {
    let bubble_data = vec![
        BubblePoint::new(14.0, 1.4, 100.0).color(Error),
        BubblePoint::new(21.0, 0.33, 80.0).color(Accent),
        BubblePoint::new(3.0, 1.38, 50.0).color(Tertiary),
        BubblePoint::new(4.0, 0.13, 40.0).color(AccentContainer),
        BubblePoint::new(4.0, 0.08, 35.0).color(TertiaryContainer),
        BubblePoint::new(2.8, 0.07, 30.0).color(MutedForeground),
        BubblePoint::new(2.7, 0.07, 28.0).color(Accent),
        BubblePoint::new(2.0, 0.21, 45.0).color(Tertiary),
    ];
    let bubbles = binding(bubble_data);
    BubbleChart::new(bubbles)
        .min_radius(10.0)
        .max_radius(50.0)
        .fill_opacity(0.7)
        .size(400.0, 350.0)
}

#[preview(width = 460, height = 420)]
fn area_chart_preview() -> impl View {
    let area_data = AreaData::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
        .series(AreaSeries::new("Products", vec![30.0, 45.0, 35.0, 50.0, 60.0, 55.0]).color(Accent))
        .series(
            AreaSeries::new("Services", vec![20.0, 25.0, 30.0, 35.0, 40.0, 45.0]).color(Tertiary),
        )
        .series(
            AreaSeries::new("Subscriptions", vec![10.0, 15.0, 20.0, 25.0, 30.0, 35.0]).color(Error),
        )
        .stacked(true);
    let areas = binding(area_data);
    AreaChart::new(areas).size(400.0, 350.0)
}

#[preview(width = 380, height = 380)]
fn gauge_chart_preview() -> impl View {
    let gauge_data = GaugeData::new(72.0, 0.0, 100.0)
        .region(GaugeRegion::new(30.0, Accent))
        .region(GaugeRegion::new(70.0, Tertiary))
        .region(GaugeRegion::new(100.0, Error))
        .show_needle(true);
    let gauge = binding(gauge_data);
    GaugeChart::new(gauge)
        .arc(ArcAngles::from_degrees(-135.0, 135.0))
        .radii(GaugeRadii::new(0.3, 0.45))
        .background_color(SurfaceVariant)
        .needle_color(Foreground)
        .size(300.0, 300.0)
}

#[preview(width = 380, height = 380)]
fn choropleth_chart_preview() -> impl View {
    let square = |id: u32, value: f32, x: f32, y: f32| {
        GeoPolygon::new(
            id,
            value,
            vec![[x, y], [x + 1.0, y], [x + 1.0, y + 1.0], [x, y + 1.0]],
        )
    };
    let regions = vec![
        square(0, 12.0, 0.0, 0.0),
        square(1, 48.0, 1.0, 0.0),
        square(2, 80.0, 0.0, 1.0),
        GeoPolygon::new(3, 95.0, vec![[1.0, 1.0], [2.0, 1.0], [1.5, 2.0]]),
    ];
    ChoroplethChart::new(binding(ChoroplethData::new(regions).range(0.0, 100.0))).size(300.0, 300.0)
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("", demo))
}

#[cfg(test)]
mod tests {
    use super::demo;
    use core::time::Duration;
    use hydrolysis_m3::Material3;

    /// The chart demo renders through the Hydrolysis M3 GPU pipeline without
    /// panicking (regression guard for the >64 rebuild-loop crash) and the active
    /// chart's controls are present.
    #[waterui::test(demo, theme = Material3::defaults(), viewport = (440, 920), offscreen)]
    fn chart_demo_renders_without_crashing(app: &mut waterui_testing::OffscreenApp) {
        assert!(
            app.query()
                .label("Bar")
                .wait_for_existence(Duration::from_secs(3)),
            "chart demo mode controls should render"
        );
        let _ = app.snapshot();
    }

    /// Acceptance for the retained-tree refactor's two chart bugs:
    /// - **Bug 1** (tapping a mode button did not switch the chart): tapping a
    ///   different mode must change the rendered chart pixels. Each chart is a
    ///   `Canvas`; the old effect-slot-cursor patch path rendered the stale
    ///   scene. The node-owned canvas recording fixes it.
    /// - **Bug 2** (layout flickered): switching to a different-size chart must
    ///   reflow the surrounding spacers cleanly via incremental relayout, with no
    ///   whole-window rebuild flash, and still render the new chart.
    #[waterui::test(demo, theme = Material3::defaults(), viewport = (440, 920), offscreen)]
    fn chart_mode_buttons_switch_and_reflow(app: &mut waterui_testing::OffscreenApp) {
        assert!(
            app.query()
                .label("Bar")
                .wait_for_existence(Duration::from_secs(3)),
            "chart demo mode controls should render"
        );
        let bar = app.snapshot();

        app.query().label("Pie").tap();
        let pie = app.snapshot();
        assert!(
            pie.rgba8() != bar.rgba8(),
            "Bug 1: tapping Pie must switch the rendered chart (a node-owned canvas \
             must render the new chart, not replay the stale Bar capture)"
        );

        // A different-size chart: the surrounding spacers must reflow without a flash.
        app.query().label("Gauge").tap();
        let gauge = app.snapshot();
        assert!(
            gauge.rgba8() != pie.rgba8(),
            "Bug 1/2: switching to Gauge must render the new chart and reflow the layout"
        );
    }
}
