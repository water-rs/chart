//! Where a chart's data lands in the canvas: data windows, the plot area and
//! the hit geometry derived from them.

extern crate alloc;

use core::f32::consts::{FRAC_PI_2, TAU};

use num_traits::ToPrimitive as _;
use waterui_core::layout::{Point, Rect, Size};

use super::hit::{CartesianGeometry, HitTargets};
use crate::{
    data::{
        AreaData, BubblePoint, Candle, ChoroplethData, ContourData, DataBounds, DataPoint,
        DepthData, GaugeData, HeatmapData, RadarData,
    },
    interaction::{
        AreaDatum, ChartViewport, DepthDatum, DepthSide, GridDatum, HitResult, RadarDatum,
        RegionDatum, SliceDatum,
    },
};

pub(super) const PLOT_PADDING_RATIO: f32 = 0.1;

pub(super) fn usize_to_f32(value: usize) -> f32 {
    value
        .to_f32()
        .expect("chart collection length should fit f32")
}

pub(super) fn u32_to_f32(value: u32) -> f32 {
    value.to_f32().expect("chart dimension should fit f32")
}

pub(super) fn u32_to_usize(value: u32) -> usize {
    usize::try_from(value).expect("chart dimension should fit usize")
}

pub(super) fn warn_skipped(skipped: usize, context: &'static str) {
    if skipped > 0 {
        tracing::warn!(skipped, context, "skipping non-finite chart items");
    }
}

pub(super) const fn is_finite_point(point: DataPoint) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

pub(super) const fn is_finite_bubble(point: &BubblePoint) -> bool {
    point.x.is_finite() && point.y.is_finite() && point.size.is_finite()
}

pub(super) const fn is_finite_depth(level: crate::data::DepthLevel) -> bool {
    level.price.is_finite() && level.cumulative_volume.is_finite()
}

fn normalize_axis(min: f32, max: f32) -> (f32, f32, bool) {
    if !min.is_finite() || !max.is_finite() {
        return (0.0, 1.0, true);
    }
    if max <= min {
        let step = (min.abs() * 1e-3).max(1.0);
        if (min + step).is_finite() && (min + step) > min {
            return (min, min + step, false);
        }
        if (min - step).is_finite() && (min - step) < min {
            return (min - step, min, false);
        }
        return (0.0, 1.0, false);
    }
    (min, max, false)
}

#[inline]
pub(super) fn normalize_bounds(bounds: DataBounds) -> DataBounds {
    let (min_x, max_x, non_finite_x) = normalize_axis(bounds.min_x, bounds.max_x);
    let (min_y, max_y, non_finite_y) = normalize_axis(bounds.min_y, bounds.max_y);
    if non_finite_x || non_finite_y {
        tracing::warn!(?bounds, "normalizing non-finite chart bounds");
    }
    DataBounds::new(min_x, max_x, min_y, max_y)
}

#[inline]
pub fn point_bounds(data: &[DataPoint]) -> DataBounds {
    normalize_bounds(DataBounds::from_points(data).with_padding(0.1))
}

pub fn bar_bounds(data: &[DataPoint]) -> DataBounds {
    let source_bounds = DataBounds::from_points(data);
    normalize_bounds(DataBounds::new(
        source_bounds.min_x,
        source_bounds.max_x,
        source_bounds.min_y.min(0.0),
        source_bounds.max_y.max(0.0),
    ))
}

pub fn bubble_bounds(data: &[BubblePoint]) -> DataBounds {
    let mut bounds: Option<DataBounds> = None;
    let mut skipped = 0usize;

    for point in data {
        if !is_finite_bubble(point) {
            skipped += 1;
            continue;
        }
        crate::data::accumulate_bounds(&mut bounds, point.x, point.x, point.y, point.y);
    }

    warn_skipped(skipped, "bubble_bounds");
    normalize_bounds(bounds.unwrap_or_default().with_padding(0.1))
}

pub fn candlestick_bounds(data: &[Candle]) -> DataBounds {
    normalize_bounds(DataBounds::from_candles(data).with_padding(0.05))
}

pub fn depth_bounds(data: &DepthData) -> DataBounds {
    normalize_bounds(data.bounds().with_padding(0.04))
}

pub fn area_bounds(data: &AreaData) -> DataBounds {
    normalize_bounds(data.bounds().with_padding(0.05))
}

/// The plot area: the canvas inset by `padding_ratio` of each dimension.
pub(super) fn plot_rect(size: Size, padding_ratio: f32) -> Rect {
    let inset_x = size.width * padding_ratio;
    let inset_y = size.height * padding_ratio;
    Rect::new(
        Point::new(inset_x, inset_y),
        Size::new(
            inset_x.mul_add(-2.0, size.width).max(1.0),
            inset_y.mul_add(-2.0, size.height).max(1.0),
        ),
    )
}

#[inline]
const fn chart_viewport_from_rect(rect: Rect) -> ChartViewport {
    ChartViewport::new(rect.min_x(), rect.min_y(), rect.width(), rect.height())
}

#[inline]
#[expect(
    clippy::cast_possible_truncation,
    reason = "normalized coordinates fall back to f64 only when f32 subtraction overflows"
)]
fn normalize_coord(value: f32, min: f32, max: f32) -> f32 {
    let span = max - min;
    if span > 0.0 && span.is_finite() {
        return (value - min) / span;
    }
    let span64 = f64::from(max) - f64::from(min);
    if span64 > 0.0 && span64.is_finite() {
        ((f64::from(value) - f64::from(min)) / span64) as f32
    } else {
        0.0
    }
}

/// Where data coordinates `(x, y)` land in `plot`, showing the window
/// `bounds`.
#[inline]
pub(super) fn map_xy(plot: Rect, bounds: DataBounds, x: f32, y: f32) -> Point {
    let nx = normalize_coord(x, bounds.min_x, bounds.max_x);
    let ny = normalize_coord(y, bounds.min_y, bounds.max_y);
    Point::new(
        nx.mul_add(plot.width(), plot.min_x()),
        ny.mul_add(-plot.height(), plot.max_y()),
    )
}

pub fn point_geometry(
    size: Size,
    data: &[DataPoint],
    bounds: DataBounds,
    radius: f32,
) -> CartesianGeometry<DataPoint> {
    let plot = plot_rect(size, PLOT_PADDING_RATIO);
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    let mut skipped = 0usize;
    for (index, point) in data.iter().enumerate() {
        if !is_finite_point(*point) {
            skipped += 1;
            continue;
        }
        let anchor = map_xy(plot, bounds, point.x, point.y);
        targets.push_circle(HitResult::new(0, index, *point, anchor), anchor, radius);
    }
    warn_skipped(skipped, "point_geometry");
    CartesianGeometry::new(bounds, chart_viewport_from_rect(plot), targets)
}

pub fn bar_geometry(
    size: Size,
    data: &[DataPoint],
    bounds: DataBounds,
) -> CartesianGeometry<DataPoint> {
    let plot = plot_rect(size, PLOT_PADDING_RATIO);
    let bar_width = if data.is_empty() {
        1.0
    } else {
        (plot.width() / usize_to_f32(data.len()) * 0.7).max(1.0)
    };
    let baseline_y = map_xy(plot, bounds, bounds.min_x, 0.0).y;
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    let mut skipped = 0usize;
    for (index, point) in data.iter().enumerate() {
        if !is_finite_point(*point) {
            skipped += 1;
            continue;
        }
        let center = map_xy(plot, bounds, point.x, point.y);
        let top = center.y.min(baseline_y);
        let bottom = center.y.max(baseline_y);
        let rect = Rect::new(
            Point::new(f32::mul_add(bar_width, -0.5, center.x), top),
            Size::new(bar_width, (bottom - top).max(1.0)),
        );
        let anchor = Point::new(center.x, top);
        targets.push_rect(HitResult::new(0, index, *point, anchor), rect);
    }
    warn_skipped(skipped, "bar_geometry");
    CartesianGeometry::new(bounds, chart_viewport_from_rect(plot), targets)
}

pub fn bubble_geometry(
    size: Size,
    data: &[BubblePoint],
    bounds: DataBounds,
    min_radius: f32,
    max_radius: f32,
) -> CartesianGeometry<BubblePoint> {
    let plot = plot_rect(size, PLOT_PADDING_RATIO);
    let radii = BubbleRadii::new(data, min_radius, max_radius);
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    let mut skipped = 0usize;
    for (index, point) in data.iter().enumerate() {
        if !is_finite_bubble(point) {
            skipped += 1;
            continue;
        }
        let anchor = map_xy(plot, bounds, point.x, point.y);
        targets.push_circle(
            HitResult::new(0, index, point.clone(), anchor),
            anchor,
            radii.radius(point).max(6.0),
        );
    }
    warn_skipped(skipped, "bubble_geometry");
    CartesianGeometry::new(bounds, chart_viewport_from_rect(plot), targets)
}

/// Scales bubble sizes into `min_radius..=max_radius` across a data set.
pub(super) struct BubbleRadii {
    min_size: f32,
    size_span: f64,
    min_radius: f32,
    max_radius: f32,
}

impl BubbleRadii {
    pub(super) fn new(data: &[BubblePoint], min_radius: f32, max_radius: f32) -> Self {
        let mut range: Option<(f32, f32)> = None;
        for point in data {
            if !is_finite_bubble(point) {
                continue;
            }
            range = Some(match range {
                Some((min, max)) => (min.min(point.size), max.max(point.size)),
                None => (point.size, point.size),
            });
        }
        let (min_size, max_size) = range.unwrap_or((0.0, 0.0));
        Self {
            min_size,
            size_span: (f64::from(max_size) - f64::from(min_size)).max(1.0),
            min_radius,
            max_radius,
        }
    }

    /// The radius of `point`'s bubble.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "normalized bubble size ratio narrows to f32 after f64 span division"
    )]
    pub(super) fn radius(&self, point: &BubblePoint) -> f32 {
        let t = ((f64::from(point.size) - f64::from(self.min_size)) / self.size_span) as f32;
        (self.max_radius - self.min_radius).mul_add(t, self.min_radius)
    }
}

/// The layout of one candle in the plot: its x, wick ends, and body edges.
pub(super) struct CandleLayout {
    pub x: f32,
    pub high: f32,
    pub low: f32,
    pub open: f32,
    pub close: f32,
}

pub(super) fn candle_layout(
    plot: Rect,
    bounds: DataBounds,
    candle: &Candle,
    epoch: f64,
) -> CandleLayout {
    let time = candle.x_offset(epoch);
    CandleLayout {
        x: map_xy(plot, bounds, time, candle.close).x,
        high: map_xy(plot, bounds, time, candle.high).y,
        low: map_xy(plot, bounds, time, candle.low).y,
        open: map_xy(plot, bounds, time, candle.open).y,
        close: map_xy(plot, bounds, time, candle.close).y,
    }
}

pub fn candlestick_geometry(
    size: Size,
    data: &[Candle],
    bounds: DataBounds,
) -> CartesianGeometry<Candle> {
    let plot = plot_rect(size, PLOT_PADDING_RATIO);
    let candle_width = if data.is_empty() {
        1.0
    } else {
        (plot.width() / usize_to_f32(data.len()) * 0.65).max(1.0)
    };
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    let epoch = crate::data::candle_epoch(data);
    let mut skipped = 0usize;
    for (index, candle) in data.iter().enumerate() {
        if !candle.is_finite_for_epoch(epoch) {
            skipped += 1;
            continue;
        }
        let CandleLayout {
            x,
            high,
            low,
            open,
            close,
        } = candle_layout(plot, bounds, candle, epoch);
        let top = open.min(close);
        let bottom = open.max(close);
        let rect = Rect::new(
            Point::new(f32::mul_add(candle_width, -0.5, x), top.min(high)),
            Size::new(
                candle_width.max(4.0),
                (bottom.max(low) - top.min(high)).max(4.0),
            ),
        );
        let anchor = Point::new(x, f32::midpoint(top, bottom));
        targets.push_rect(HitResult::new(0, index, *candle, anchor), rect);
    }
    warn_skipped(skipped, "candlestick_geometry");
    CartesianGeometry::new(bounds, chart_viewport_from_rect(plot), targets)
}

pub fn depth_geometry(
    size: Size,
    data: &DepthData,
    bounds: DataBounds,
) -> CartesianGeometry<DepthDatum> {
    let plot = plot_rect(size, PLOT_PADDING_RATIO);
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    let mut skipped = 0usize;
    for (index, level) in data.bids.iter().enumerate() {
        if !is_finite_depth(*level) {
            skipped += 1;
            continue;
        }
        let anchor = map_xy(plot, bounds, level.price, level.cumulative_volume);
        let value = DepthDatum::new(DepthSide::Bid, level.price, level.cumulative_volume);
        targets.push_circle(HitResult::new(0, index, value, anchor), anchor, 10.0);
    }
    for (index, level) in data.asks.iter().enumerate() {
        if !is_finite_depth(*level) {
            skipped += 1;
            continue;
        }
        let anchor = map_xy(plot, bounds, level.price, level.cumulative_volume);
        let value = DepthDatum::new(DepthSide::Ask, level.price, level.cumulative_volume);
        targets.push_circle(HitResult::new(1, index, value, anchor), anchor, 10.0);
    }
    warn_skipped(skipped, "depth_geometry");
    CartesianGeometry::new(bounds, chart_viewport_from_rect(plot), targets)
}

/// The baseline and top edge of each series of `data` at each x, in data
/// coordinates: stacked series sit on the ones before them.
pub(super) fn area_layers(
    data: &AreaData,
) -> alloc::vec::Vec<(alloc::vec::Vec<f32>, alloc::vec::Vec<f32>)> {
    let mut cumulative = alloc::vec![0.0f32; data.x_values.len()];
    let mut skipped = 0usize;
    let layers = data
        .series
        .iter()
        .map(|series| {
            let count = series.values.len().min(data.x_values.len());
            let mut base = alloc::vec![0.0f32; count];
            let mut top = alloc::vec![0.0f32; count];
            for index in 0..count {
                let value = series.values[index];
                if !value.is_finite() {
                    skipped += 1;
                    base[index] = f32::NAN;
                    top[index] = f32::NAN;
                    continue;
                }
                if data.stacked {
                    base[index] = cumulative[index];
                    top[index] = crate::data::clamp_f64_to_f32(
                        f64::from(cumulative[index]) + f64::from(value),
                    );
                    cumulative[index] = top[index];
                } else {
                    top[index] = value;
                }
            }
            (base, top)
        })
        .collect();
    warn_skipped(skipped, "area_layers");
    layers
}

pub fn area_geometry(
    size: Size,
    data: &AreaData,
    bounds: DataBounds,
) -> CartesianGeometry<AreaDatum> {
    let plot = plot_rect(size, PLOT_PADDING_RATIO);
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    let mut skipped = 0usize;
    for (series_index, (_, top)) in area_layers(data).into_iter().enumerate() {
        for (index, (y, x)) in top.iter().zip(&data.x_values).enumerate() {
            if !x.is_finite() || !y.is_finite() {
                skipped += 1;
                continue;
            }
            let anchor = map_xy(plot, bounds, *x, *y);
            let value = AreaDatum::new(series_index, *x, *y);
            targets.push_circle(
                HitResult::new(series_index, index, value, anchor),
                anchor,
                10.0,
            );
        }
    }
    warn_skipped(skipped, "area_geometry");
    CartesianGeometry::new(bounds, chart_viewport_from_rect(plot), targets)
}

/// The slices of a pie: `(data index, start angle, end angle)` for each
/// positive value, clockwise from the top.
#[expect(
    clippy::cast_possible_truncation,
    reason = "slice angle ratio falls back to f64 only when f32 sum overflows"
)]
pub(super) fn pie_slices(data: &[DataPoint]) -> alloc::vec::Vec<(usize, f32, f32)> {
    let mut total_f32 = 0.0_f32;
    let mut total = 0.0_f64;
    let mut skipped = 0usize;
    for point in data {
        if !point.y.is_finite() {
            skipped += 1;
            continue;
        }
        let value = point.y.max(0.0);
        total_f32 += value;
        total += f64::from(value);
    }
    warn_skipped(skipped, "pie_slices");
    let mut angle = -FRAC_PI_2;
    let mut slices = alloc::vec::Vec::new();
    if total <= 0.0 || !total.is_finite() {
        return slices;
    }
    let use_f32 = total_f32.is_finite() && total_f32 > 0.0;
    for (index, point) in data.iter().enumerate() {
        if !point.y.is_finite() {
            continue;
        }
        let value = point.y.max(0.0);
        if value <= 0.0 {
            continue;
        }
        let sweep = if use_f32 {
            TAU * (value / total_f32)
        } else {
            (f64::from(TAU) * (f64::from(value) / total)) as f32
        };
        let end = angle + sweep;
        slices.push((index, angle, end));
        angle = end;
    }
    slices
}

pub(super) const PIE_PADDING_RATIO: f32 = 0.06;

/// The centre and outer radius of a pie in `size`.
pub(super) fn pie_circle(size: Size) -> (Point, f32) {
    let plot = plot_rect(size, PIE_PADDING_RATIO);
    (plot.center(), plot.width().min(plot.height()) * 0.45)
}

pub fn pie_geometry(size: Size, data: &[DataPoint], inner_radius: f32) -> HitTargets<SliceDatum> {
    let plot = plot_rect(size, PIE_PADDING_RATIO);
    let (center, outer_r) = pie_circle(size);
    let inner_r = outer_r * inner_radius;
    let mid_r = f32::midpoint(inner_r, outer_r);
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    for (index, start, end) in pie_slices(data) {
        let mid = (end - start).mul_add(0.5, start);
        let anchor = Point::new(
            mid.cos().mul_add(mid_r, center.x),
            mid.sin().mul_add(mid_r, center.y),
        );
        let datum = SliceDatum::new(index, data[index].y, start, end);
        targets.push_sector(
            HitResult::new(0, index, datum, anchor),
            center,
            inner_r,
            outer_r,
            start,
            end,
        );
    }
    targets
}

pub(super) const GAUGE_PADDING_RATIO: f32 = 0.02;

/// The centre, inner radius and outer radius of a gauge in `size`.
pub(super) fn gauge_ring(size: Size, inner_radius: f32, outer_radius: f32) -> (Point, f32, f32) {
    let area = plot_rect(size, GAUGE_PADDING_RATIO);
    let min_dim = area.width().min(area.height());
    (
        area.center(),
        (min_dim * inner_radius).max(0.5),
        (min_dim * outer_radius).max(1.0),
    )
}

pub fn gauge_geometry(
    size: Size,
    data: &GaugeData,
    start_angle: f32,
    end_angle: f32,
    inner_radius: f32,
    outer_radius: f32,
) -> HitTargets<SliceDatum> {
    let area = plot_rect(size, GAUGE_PADDING_RATIO);
    let (center, inner_r, outer_r) = gauge_ring(size, inner_radius, outer_radius);
    let normalized = data.normalized_value();
    let value_end = (end_angle - start_angle).mul_add(normalized, start_angle);
    let mid = (value_end - start_angle).mul_add(0.5, start_angle);
    let mid_r = f32::midpoint(inner_r, outer_r);
    let anchor = Point::new(
        mid.cos().mul_add(mid_r, center.x),
        mid.sin().mul_add(mid_r, center.y),
    );
    let mut targets = HitTargets::new(chart_viewport_from_rect(area));
    let datum = SliceDatum::new(0, data.value, start_angle, value_end);
    targets.push_sector(
        HitResult::new(0, 0, datum, anchor),
        center,
        inner_r,
        outer_r,
        start_angle,
        value_end,
    );
    targets
}

pub(super) const RADAR_PADDING_RATIO: f32 = 0.08;

/// The centre and radius of a radar's web in `size`.
pub(super) fn radar_circle(size: Size) -> (Point, f32) {
    let plot = plot_rect(size, RADAR_PADDING_RATIO);
    (plot.center(), plot.width().min(plot.height()) * 0.45)
}

/// The angle of radar axis `axis` of `axis_count`, from the top.
pub(super) fn radar_angle(axis: usize, axis_count: usize) -> f32 {
    usize_to_f32(axis).mul_add(TAU / usize_to_f32(axis_count), -FRAC_PI_2)
}

pub(super) fn radar_max_value(data: &RadarData) -> f32 {
    if data.max_value.is_finite() {
        data.max_value.max(1.0)
    } else {
        tracing::warn!(
            max_value = data.max_value,
            "non-finite RadarData::max_value; using 1.0"
        );
        1.0
    }
}

pub fn radar_geometry(size: Size, data: &RadarData) -> HitTargets<RadarDatum> {
    let plot = plot_rect(size, RADAR_PADDING_RATIO);
    let (center, radius) = radar_circle(size);
    let axis_count = u32_to_usize(data.axis_count);
    let max_value = radar_max_value(data);
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    let mut skipped = 0usize;
    for (series_index, series) in data.series.iter().enumerate() {
        if series.values.len() < axis_count {
            continue;
        }
        for (axis, &value) in series.values.iter().take(axis_count).enumerate() {
            if !value.is_finite() {
                skipped += 1;
                continue;
            }
            let ratio = (value / max_value).clamp(0.0, 1.0);
            let angle = radar_angle(axis, axis_count);
            let anchor = Point::new(
                (angle.cos() * radius).mul_add(ratio, center.x),
                (angle.sin() * radius).mul_add(ratio, center.y),
            );
            let label = data.labels.as_slice().get(axis).cloned();
            let datum = RadarDatum::new(axis, label, value);
            targets.push_circle(
                HitResult::new(series_index, axis, datum, anchor),
                anchor,
                10.0,
            );
        }
    }
    warn_skipped(skipped, "radar_geometry");
    targets
}

/// The rectangle of grid cell `(row, col)` in a `rows` by `cols` grid
/// filling `plot`.
pub(super) fn grid_cell(plot: Rect, rows: u32, cols: u32, row: usize, col: usize) -> Rect {
    let cell_w = plot.width() / u32_to_f32(cols.max(1));
    let cell_h = plot.height() / u32_to_f32(rows.max(1));
    Rect::new(
        Point::new(
            usize_to_f32(col).mul_add(cell_w, plot.min_x()),
            usize_to_f32(row).mul_add(cell_h, plot.min_y()),
        ),
        Size::new(cell_w.max(1.0), cell_h.max(1.0)),
    )
}

pub fn heatmap_geometry(size: Size, data: &HeatmapData) -> HitTargets<GridDatum> {
    let plot = plot_rect(size, PLOT_PADDING_RATIO);
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    let rows = u32_to_usize(data.rows);
    let cols = u32_to_usize(data.cols);
    let mut skipped = 0usize;
    for row in 0..rows {
        for col in 0..cols {
            let idx = row * cols + col;
            let value = data.values[idx];
            if !value.is_finite() {
                skipped += 1;
                continue;
            }
            let rect = grid_cell(plot, data.rows, data.cols, row, col);
            let datum = GridDatum::new(row, col, value);
            targets.push_rect(HitResult::new(0, idx, datum, rect.center()), rect);
        }
    }
    warn_skipped(skipped, "heatmap_geometry");
    targets
}

pub fn contour_geometry(size: Size, data: &ContourData) -> HitTargets<GridDatum> {
    let plot = plot_rect(size, PLOT_PADDING_RATIO);
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    if data.rows < 2 || data.cols < 2 {
        return targets;
    }
    let cell_w = plot.width() / u32_to_f32(data.cols - 1);
    let cell_h = plot.height() / u32_to_f32(data.rows - 1);
    let rows = u32_to_usize(data.rows);
    let cols = u32_to_usize(data.cols);
    let mut skipped = 0usize;
    for row in 0..(rows - 1) {
        for col in 0..(cols - 1) {
            let i00 = row * cols + col;
            let i10 = i00 + 1;
            let i01 = (row + 1) * cols + col;
            let i11 = i01 + 1;
            let (v00, v10, v01, v11) = (
                data.values[i00],
                data.values[i10],
                data.values[i01],
                data.values[i11],
            );
            if !v00.is_finite() || !v10.is_finite() || !v01.is_finite() || !v11.is_finite() {
                skipped += 1;
                continue;
            }
            let average = (v00 + v10 + v01 + v11) * 0.25;
            if !average.is_finite() {
                skipped += 1;
                continue;
            }
            let rect = Rect::new(
                Point::new(
                    usize_to_f32(col).mul_add(cell_w, plot.min_x()),
                    usize_to_f32(row).mul_add(cell_h, plot.min_y()),
                ),
                Size::new(cell_w.max(1.0), cell_h.max(1.0)),
            );
            let datum = GridDatum::new(row, col, average);
            targets.push_rect(HitResult::new(0, i00, datum, rect.center()), rect);
        }
    }
    warn_skipped(skipped, "contour_geometry");
    targets
}

pub(super) const CHOROPLETH_PADDING_RATIO: f32 = 0.04;

/// Maps a choropleth's geographic coordinates into `size`, keeping the
/// aspect ratio and centring the map.
pub(super) struct MapProjection {
    min_x: f32,
    max_y: f32,
    scale: f32,
    offset_x: f32,
    offset_y: f32,
}

impl MapProjection {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "projection scale is computed in f64 to avoid f32 overflow on wide geographic bounds"
    )]
    pub(super) fn new(size: Size, data: &ChoroplethData) -> Self {
        let plot = plot_rect(size, CHOROPLETH_PADDING_RATIO);
        let [raw_min_x, raw_min_y, raw_max_x, raw_max_y] = data.bounds();
        let (min_x, min_y, max_x, max_y) = if raw_min_x.is_finite()
            && raw_min_y.is_finite()
            && raw_max_x.is_finite()
            && raw_max_y.is_finite()
        {
            (raw_min_x, raw_min_y, raw_max_x, raw_max_y)
        } else {
            (0.0, 0.0, 1.0, 1.0)
        };
        let width = (f64::from(max_x) - f64::from(min_x)).max(1.0);
        let height = (f64::from(max_y) - f64::from(min_y)).max(1.0);
        let scale =
            ((f64::from(plot.width()) / width).min(f64::from(plot.height()) / height)) as f32;
        let content_w = (width * f64::from(scale)) as f32;
        let content_h = (height * f64::from(scale)) as f32;
        Self {
            min_x,
            max_y,
            scale,
            offset_x: (plot.width() - content_w).mul_add(0.5, plot.min_x()),
            offset_y: (plot.height() - content_h).mul_add(0.5, plot.min_y()),
        }
    }

    pub(super) fn point(&self, vertex: [f32; 2]) -> Point {
        Point::new(
            (vertex[0] - self.min_x).mul_add(self.scale, self.offset_x),
            (self.max_y - vertex[1]).mul_add(self.scale, self.offset_y),
        )
    }

    fn center_of(&self, bounds: [f32; 4]) -> Point {
        let [min_x, min_y, max_x, max_y] = bounds;
        Point::new(
            (min_x + max_x)
                .mul_add(0.5, -self.min_x)
                .mul_add(self.scale, self.offset_x),
            (min_y + max_y)
                .mul_add(-0.5, self.max_y)
                .mul_add(self.scale, self.offset_y),
        )
    }
}

pub fn choropleth_geometry(size: Size, data: &ChoroplethData) -> HitTargets<RegionDatum> {
    let plot = plot_rect(size, CHOROPLETH_PADDING_RATIO);
    let projection = MapProjection::new(size, data);
    let mut targets = HitTargets::new(chart_viewport_from_rect(plot));
    let mut skipped = 0usize;
    for (index, polygon) in data.polygons.iter().enumerate() {
        let vertices: alloc::vec::Vec<Point> = polygon
            .vertices
            .iter()
            .filter_map(|vertex| {
                if vertex[0].is_finite() && vertex[1].is_finite() {
                    Some(projection.point(*vertex))
                } else {
                    skipped += 1;
                    None
                }
            })
            .collect();
        if vertices.len() < 3 {
            continue;
        }
        let anchor = projection.center_of(polygon.bounds());
        let datum = RegionDatum::new(index, polygon.id, polygon.value);
        targets.push_polygon(HitResult::new(0, index, datum, anchor), vertices);
    }
    warn_skipped(skipped, "choropleth_geometry");
    targets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::core::hit::HitGeometry as _;
    use crate::data::{AreaSeries, DepthLevel, GeoPolygon, RadarSeries};

    #[test]
    fn normalize_bounds_handles_non_finite_and_collapsed_axes() {
        let bad_x = normalize_bounds(DataBounds::new(f32::NAN, f32::INFINITY, 2.0, 8.0));
        assert_eq!(bad_x, DataBounds::new(0.0, 1.0, 2.0, 8.0));

        let bad_all = normalize_bounds(DataBounds::new(
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NAN,
            f32::NAN,
        ));
        assert_eq!(bad_all, DataBounds::new(0.0, 1.0, 0.0, 1.0));

        let large_collapsed = normalize_bounds(DataBounds::new(1.0e9, 1.0e9, f32::MAX, f32::MAX));
        assert!(large_collapsed.max_x > large_collapsed.min_x);
        assert!(large_collapsed.max_y > large_collapsed.min_y);
        assert!((large_collapsed.max_x - large_collapsed.min_x).is_finite());
        assert!((large_collapsed.max_y - large_collapsed.min_y).is_finite());
    }

    #[test]
    fn bounds_helpers_handle_non_finite_and_all_nan_inputs() {
        let pts = [
            DataPoint::new(f32::NAN, 1.0),
            DataPoint::new(2.0, f32::INFINITY),
            DataPoint::new(3.0, 4.0),
        ];
        assert!(point_bounds(&pts).min_x.is_finite());
        assert!(bar_bounds(&pts).max_y.is_finite());

        let all_nan = [
            DataPoint::new(f32::NAN, f32::NAN),
            DataPoint::new(f32::INFINITY, f32::NEG_INFINITY),
        ];
        assert_eq!(point_bounds(&all_nan), DataBounds::new(0.0, 1.0, 0.0, 1.0));
        assert_eq!(bar_bounds(&all_nan), DataBounds::new(0.0, 1.0, 0.0, 1.0));

        let bubbles = [
            BubblePoint::new(1.0, 2.0, f32::NAN),
            BubblePoint::new(f32::INFINITY, 3.0, 4.0),
            BubblePoint::new(5.0, 6.0, 7.0),
        ];
        let b_bounds = bubble_bounds(&bubbles);
        assert!(b_bounds.min_x.is_finite() && b_bounds.max_x > b_bounds.min_x);
        assert_eq!(
            bubble_bounds(&[BubblePoint::new(f32::NAN, 0.0, 1.0)]),
            DataBounds::new(0.0, 1.0, 0.0, 1.0)
        );

        let candles = [Candle::new(f64::NAN, 1.0, 2.0, 0.5, 1.5, 1.0)];
        assert_eq!(
            candlestick_bounds(&candles),
            DataBounds::new(0.0, 1.0, 0.0, 1.0)
        );

        let depth = DepthData::new(vec![DepthLevel::new(f32::INFINITY, 1.0)], vec![]);
        assert_eq!(depth_bounds(&depth), DataBounds::new(0.0, 1.0, 0.0, 1.0));

        let area = AreaData::new(vec![f32::NAN]).series(AreaSeries::new("s", vec![f32::INFINITY]));
        assert_eq!(area_bounds(&area), DataBounds::new(0.0, 1.0, 0.0, 1.0));
    }

    #[test]
    fn geometries_skip_non_finite_items_and_hit_finite_points() {
        let size = Size::new(200.0, 100.0);
        let points = [
            DataPoint::new(f32::NAN, 10.0),
            DataPoint::new(2.0, f32::INFINITY),
            DataPoint::new(5.0, 20.0),
        ];
        let bounds = point_bounds(&points);
        let geom = point_geometry(size, &points, bounds, 12.0);
        let plot = plot_rect(size, PLOT_PADDING_RATIO);
        let anchor = map_xy(plot, bounds, 5.0, 20.0);
        let hit = geom
            .hit_test(anchor)
            .expect("finite point should still hit-test");
        assert_eq!(hit.index, 2);

        let bar_geom = bar_geometry(size, &points, bar_bounds(&points));
        let bar_anchor = map_xy(plot, bar_bounds(&points), 5.0, 20.0);
        assert_eq!(
            bar_geom
                .hit_test(bar_anchor)
                .expect("finite bar should hit-test")
                .index,
            2
        );

        let pie_geom = pie_geometry(
            size,
            &[
                DataPoint::new(0.0, f32::INFINITY),
                DataPoint::new(1.0, f32::NAN),
                DataPoint::new(2.0, 10.0),
            ],
            0.0,
        );
        let (center, outer_r) = pie_circle(size);
        let pie_hit = pie_geom
            .hit_test(Point::new(f32::mul_add(outer_r, 0.5, center.x), center.y))
            .expect("finite pie slice should hit-test");
        assert_eq!(pie_hit.index, 2);

        let radar =
            RadarData::new(3).series(RadarSeries::new("s", vec![f32::NAN, f32::INFINITY, 5.0]));
        let radar_geom = radar_geometry(size, &radar);
        let radar_anchor = {
            let (rc, rr) = radar_circle(size);
            let angle = radar_angle(2, 3);
            let ratio = (5.0 / radar_max_value(&radar)).clamp(0.0, 1.0);
            Point::new(
                (angle.cos() * rr).mul_add(ratio, rc.x),
                (angle.sin() * rr).mul_add(ratio, rc.y),
            )
        };
        assert_eq!(
            radar_geom
                .hit_test(radar_anchor)
                .expect("finite radar axis should hit-test")
                .index,
            2
        );

        let heatmap = HeatmapData::new(1, 2, vec![f32::NAN, 4.0]);
        let hm_geom = heatmap_geometry(size, &heatmap);
        let cell1 = grid_cell(plot, 1, 2, 0, 1);
        assert_eq!(
            hm_geom.hit_test(cell1.center()).expect("finite cell").index,
            1
        );

        let contour = ContourData::new(2, 2, vec![f32::NAN, 1.0, 2.0, 3.0], 2);
        assert!(
            contour_geometry(size, &contour)
                .hit_test(plot.center())
                .is_none()
        );

        let choropleth = ChoroplethData::new(vec![
            GeoPolygon::new(0, 1.0, vec![[f32::NAN, 0.0], [1.0, 0.0], [1.0, 1.0]]),
            GeoPolygon::new(1, 2.0, vec![[0.0, 0.0], [2.0, 0.0], [1.0, 2.0]]),
        ]);
        let ch_geom = choropleth_geometry(size, &choropleth);
        assert!(ch_geom.hit_test(plot.center()).is_some());
    }
}
