//! Accessible chart summaries and per-mark child accessibility elements.

extern crate alloc;

use alloc::format;

use nami::{Computed, Signal as _, SignalExt as _};
use waterui_accessibility::{AccessibilityRole, AccessibilityState};
use waterui_core::{Str, layout::Rect};
use waterui_graphics::canvas::{AccessibilityElement, Cx};

use super::{
    canvas::Frame,
    geometry::{is_finite_bubble, is_finite_depth, is_finite_point},
    hit::HitGeometry,
};
use crate::{
    axes::ChartAxisFormats,
    axis::TickFormat,
    composition::ChartAccessibilityLabeler,
    data::{
        AreaData, BubblePoint, Candle, ChoroplethData, ContourData, DataBounds, DataPoint,
        DepthData, GaugeData, HeatmapData, RadarData,
    },
    interaction::{
        AreaDatum, DepthDatum, DepthSide, GridDatum, HitResult, RadarDatum, RegionDatum,
        SelectionBindings, SliceDatum,
    },
};

/// Chart-specific summary and datum-value formatting hooks for accessibility.
pub struct ChartAccessibilitySpec<D, T> {
    pub kind: &'static str,
    pub summarize: fn(&D, &ChartAxisFormats) -> Str,
    pub format_datum: fn(&T, &ChartAxisFormats) -> Str,
}

impl<D, T> Clone for ChartAccessibilitySpec<D, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D, T> Copy for ChartAccessibilitySpec<D, T> {}

#[derive(Clone, PartialEq)]
struct MarkItem<T: Clone + PartialEq> {
    id: u64,
    bounds: Rect,
    result: HitResult<T>,
}

const fn mark_accessibility_id(series: usize, index: usize) -> u64 {
    ((series as u64) << 32) | ((index as u64) & 0xffff_ffff)
}

/// Records one child [`AccessibilityElement`] per active mark in `frame`.
pub fn record_mark_accessibility<D, G, T>(
    cx: &mut Cx,
    frame: &Computed<Frame<D, G>>,
    mark_label: ChartAccessibilityLabeler<T>,
    selection: &SelectionBindings<T>,
    formats: &ChartAxisFormats,
    format_datum: fn(&T, &ChartAxisFormats) -> Str,
) where
    D: Clone + 'static,
    G: HitGeometry<T>,
    T: Clone + PartialEq + 'static,
{
    let marks = frame
        .map(|frame| {
            frame
                .geometry
                .hit_targets()
                .iter()
                .map(|(result, bounds)| MarkItem {
                    id: mark_accessibility_id(result.series, result.index),
                    bounds,
                    result: result.clone(),
                })
                .collect::<alloc::vec::Vec<_>>()
        })
        .computed();
    let selection = selection.clone();
    let formats = formats.clone();
    cx.each(
        marks,
        |item: &MarkItem<T>| item.id,
        move |cx, item| {
            let id = item.snapshot().id;
            let bounds = item.map(|m| m.bounds).computed();
            let label = {
                let mark_label = mark_label.clone();
                item.map(move |m| mark_label(&m.result.value))
            };
            let value = {
                let formats = formats.clone();
                item.map(move |m| format_datum(&m.result.value, &formats))
                    .computed()
            };
            let role = if selection.is_active() {
                AccessibilityRole::Button
            } else {
                AccessibilityRole::Text
            };
            let mut element = AccessibilityElement::new(id, bounds, role)
                .label(label)
                .value(value);
            if selection.is_active() {
                let selected_state = selection
                    .selected_signal()
                    .zip(&item)
                    .map(|(selected, m)| {
                        AccessibilityState::new().selected(selected.is_some_and(|s| {
                            s.series == m.result.series && s.index == m.result.index
                        }))
                    })
                    .computed();
                let item_for_activate = item.clone();
                let selection_for_activate = selection.clone();
                element = element.state(selected_state).on_activate(move || {
                    let hit = item_for_activate.snapshot().result;
                    selection_for_activate.set_focus(Some(hit.clone()));
                    selection_for_activate.set_selected(Some(hit));
                });
            }
            cx.accessibility(element);
        },
    );
}

fn format_cartesian_summary(
    series_count: usize,
    bounds: Option<DataBounds>,
    formats: &ChartAxisFormats,
) -> Str {
    let Some(bounds) = bounds else {
        return Str::from("0 series, empty");
    };
    format!(
        "{series_count} series, x: {} to {}, y: {} to {}",
        formats.x.format(bounds.min_x),
        formats.x.format(bounds.max_x),
        formats.y.format(bounds.min_y),
        formats.y.format(bounds.max_y),
    )
    .into()
}

const fn accumulate_quiet(
    bounds: &mut Option<DataBounds>,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) {
    *bounds = Some(match *bounds {
        Some(current) => DataBounds::new(
            current.min_x.min(min_x),
            current.max_x.max(max_x),
            current.min_y.min(min_y),
            current.max_y.max(max_y),
        ),
        None => DataBounds::new(min_x, max_x, min_y, max_y),
    });
}

pub fn summarize_points(data: &[DataPoint], formats: &ChartAxisFormats) -> Str {
    let mut bounds = None;
    for point in data {
        if is_finite_point(*point) {
            accumulate_quiet(&mut bounds, point.x, point.x, point.y, point.y);
        }
    }
    format_cartesian_summary(usize::from(bounds.is_some()), bounds, formats)
}

pub fn summarize_bubbles(data: &[BubblePoint], formats: &ChartAxisFormats) -> Str {
    let mut bounds = None;
    for point in data {
        if is_finite_bubble(point) {
            accumulate_quiet(&mut bounds, point.x, point.x, point.y, point.y);
        }
    }
    format_cartesian_summary(usize::from(bounds.is_some()), bounds, formats)
}

pub fn summarize_candles(data: &[Candle], formats: &ChartAxisFormats) -> Str {
    let epoch = data
        .iter()
        .find(|candle| candle.timestamp.is_finite())
        .map_or(0.0, |candle| candle.timestamp);
    let mut bounds = None;
    for candle in data {
        if candle.is_finite_for_epoch(epoch) {
            let x = candle.x_offset(epoch);
            let low = candle.low.min(candle.high);
            let high = candle.low.max(candle.high);
            accumulate_quiet(&mut bounds, x, x, low, high);
        }
    }
    format_cartesian_summary(usize::from(bounds.is_some()), bounds, formats)
}

pub fn summarize_area(data: &AreaData, formats: &ChartAxisFormats) -> Str {
    if data.x_values.is_empty() || data.series.is_empty() {
        return Str::from("0 series, empty");
    }
    let mut x_range: Option<(f32, f32)> = None;
    let mut y_range: Option<(f32, f32)> = None;
    for (index, &x) in data.x_values.iter().enumerate() {
        if !x.is_finite() {
            continue;
        }
        x_range = Some(match x_range {
            Some((min_x, max_x)) => (min_x.min(x), max_x.max(x)),
            None => (x, x),
        });
        let mut cumulative = 0.0_f64;
        for series in &data.series {
            let Some(&value) = series.values.get(index) else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let y = if data.stacked {
                cumulative += f64::from(value);
                crate::data::clamp_f64_to_f32(cumulative)
            } else {
                value
            };
            y_range = Some(match y_range {
                Some((min_y, max_y)) => (min_y.min(y), max_y.max(y)),
                None => (y, y),
            });
        }
    }
    let bounds = match (x_range, y_range) {
        (Some((min_x, max_x)), Some((min_y, max_y))) => {
            Some(DataBounds::new(min_x, max_x, min_y, max_y))
        }
        _ => None,
    };
    format_cartesian_summary(data.series.len(), bounds, formats)
}

pub fn summarize_depth(data: &DepthData, formats: &ChartAxisFormats) -> Str {
    let mut has_bid = false;
    let mut has_ask = false;
    let mut bounds = None;
    for level in &data.bids {
        if is_finite_depth(*level) {
            has_bid = true;
            accumulate_quiet(
                &mut bounds,
                level.price,
                level.price,
                level.cumulative_volume,
                level.cumulative_volume,
            );
        }
    }
    for level in &data.asks {
        if is_finite_depth(*level) {
            has_ask = true;
            accumulate_quiet(
                &mut bounds,
                level.price,
                level.price,
                level.cumulative_volume,
                level.cumulative_volume,
            );
        }
    }
    let series_count = usize::from(has_bid) + usize::from(has_ask);
    format_cartesian_summary(series_count, bounds, formats)
}

pub fn summarize_pie(data: &[DataPoint], formats: &ChartAxisFormats) -> Str {
    let mut count = 0_usize;
    let mut min_val = f32::INFINITY;
    let mut max_val = f32::NEG_INFINITY;
    for point in data {
        if point.y.is_finite() && point.y > 0.0 {
            count += 1;
            min_val = min_val.min(point.y);
            max_val = max_val.max(point.y);
        }
    }
    if count == 0 {
        return Str::from("0 series, empty");
    }
    let slice_word = if count == 1 { "slice" } else { "slices" };
    format!(
        "1 series, {count} {slice_word}, value: {} to {}",
        formats.y.format(min_val),
        formats.y.format(max_val),
    )
    .into()
}

pub fn summarize_gauge(data: &GaugeData, formats: &ChartAxisFormats) -> Str {
    format!(
        "1 series, value: {} ({} to {})",
        formats.y.format(data.value),
        formats.y.format(data.min_value),
        formats.y.format(data.max_value),
    )
    .into()
}

pub fn summarize_radar(data: &RadarData, formats: &ChartAxisFormats) -> Str {
    if data.series.is_empty() || data.axis_count == 0 {
        return Str::from("0 series, empty");
    }
    let max_value = if data.max_value.is_finite() {
        data.max_value.max(1.0)
    } else {
        1.0
    };
    format!(
        "{} series, {} axes, value: {} to {}",
        data.series.len(),
        data.axis_count,
        formats.y.format(0.0),
        formats.y.format(max_value),
    )
    .into()
}

fn summarize_grid(rows: u32, cols: u32, values: &[f32], formats: &ChartAxisFormats) -> Str {
    let mut min_val = f32::INFINITY;
    let mut max_val = f32::NEG_INFINITY;
    let mut any = false;
    for &value in values {
        if value.is_finite() {
            any = true;
            min_val = min_val.min(value);
            max_val = max_val.max(value);
        }
    }
    if !any || rows == 0 || cols == 0 {
        return Str::from("0 series, empty");
    }
    format!(
        "1 series, {rows}x{cols} grid, value: {} to {}",
        formats.y.format(min_val),
        formats.y.format(max_val),
    )
    .into()
}

pub fn summarize_heatmap(data: &HeatmapData, formats: &ChartAxisFormats) -> Str {
    summarize_grid(data.rows, data.cols, &data.values, formats)
}

pub fn summarize_contour(data: &ContourData, formats: &ChartAxisFormats) -> Str {
    summarize_grid(data.rows, data.cols, &data.values, formats)
}

pub fn summarize_choropleth(data: &ChoroplethData, formats: &ChartAxisFormats) -> Str {
    let mut count = 0_usize;
    let mut min_val = f32::INFINITY;
    let mut max_val = f32::NEG_INFINITY;
    for polygon in &data.polygons {
        if polygon.value.is_finite() {
            count += 1;
            min_val = min_val.min(polygon.value);
            max_val = max_val.max(polygon.value);
        }
    }
    if count == 0 {
        return Str::from("0 series, empty");
    }
    let region_word = if count == 1 { "region" } else { "regions" };
    format!(
        "1 series, {count} {region_word}, value: {} to {}",
        formats.y.format(min_val),
        formats.y.format(max_val),
    )
    .into()
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "uniform fn(&T, &ChartAxisFormats) -> Str signature across Copy and non-Copy chart data"
)]
pub fn format_point(datum: &DataPoint, formats: &ChartAxisFormats) -> Str {
    formats.y.format(datum.y)
}

pub fn format_area_datum(datum: &AreaDatum, formats: &ChartAxisFormats) -> Str {
    formats.y.format(datum.y)
}

pub fn format_bubble(datum: &BubblePoint, formats: &ChartAxisFormats) -> Str {
    format!(
        "{}, size {}",
        formats.y.format(datum.y),
        TickFormat::Auto.format(datum.size),
    )
    .into()
}

pub fn format_candle(datum: &Candle, formats: &ChartAxisFormats) -> Str {
    format!(
        "open {}, high {}, low {}, close {}",
        formats.y.format(datum.open),
        formats.y.format(datum.high),
        formats.y.format(datum.low),
        formats.y.format(datum.close),
    )
    .into()
}

pub fn format_depth_datum(datum: &DepthDatum, formats: &ChartAxisFormats) -> Str {
    let side = match datum.side {
        DepthSide::Bid => "bid",
        DepthSide::Ask => "ask",
    };
    format!(
        "{side}: {}, volume {}",
        formats.x.format(datum.price),
        formats.y.format(datum.cumulative_volume),
    )
    .into()
}

pub fn format_slice_datum(datum: &SliceDatum, formats: &ChartAxisFormats) -> Str {
    formats.y.format(datum.value)
}

pub fn format_radar_datum(datum: &RadarDatum, formats: &ChartAxisFormats) -> Str {
    formats.y.format(datum.value)
}

pub fn format_grid_datum(datum: &GridDatum, formats: &ChartAxisFormats) -> Str {
    formats.y.format(datum.value)
}

pub fn format_region_datum(datum: &RegionDatum, formats: &ChartAxisFormats) -> Str {
    formats.y.format(datum.value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{AreaSeries, DepthLevel, GeoPolygon, RadarSeries};

    #[test]
    fn summaries_reflect_series_count_and_tick_formats() {
        let points = vec![
            DataPoint::new(0.0, 0.25),
            DataPoint::new(2_000.0, 0.75),
            DataPoint::new(f32::NAN, 1.0),
        ];
        let formats = ChartAxisFormats {
            x: TickFormat::SI,
            y: TickFormat::Percent,
        };
        assert_eq!(
            summarize_points(&points, &formats),
            "1 series, x: 0.00 to 2.0K, y: 25% to 75%"
        );
        assert_eq!(summarize_points(&[], &formats), "0 series, empty");

        let area = AreaData::new(vec![0.0, 1.0])
            .series(AreaSeries::new("A", vec![10.0, 20.0]))
            .series(AreaSeries::new("B", vec![5.0, 15.0]))
            .stacked(true);
        assert_eq!(
            summarize_area(&area, &ChartAxisFormats::default()),
            "2 series, x: 0 to 1, y: 10 to 35"
        );

        let depth = DepthData::new(
            vec![DepthLevel::new(99.0, 12.0)],
            vec![DepthLevel::new(101.0, 18.0)],
        );
        assert_eq!(
            summarize_depth(&depth, &ChartAxisFormats::default()),
            "2 series, x: 99 to 101, y: 12 to 18"
        );

        let gauge = GaugeData::new(45.0, 0.0, 100.0);
        assert_eq!(
            summarize_gauge(&gauge, &ChartAxisFormats::default()),
            "1 series, value: 45 (0 to 100)"
        );

        let radar = RadarData::new(3)
            .series(RadarSeries::new("Score", vec![40.0, 70.0, 90.0]))
            .max_value(100.0);
        assert_eq!(
            summarize_radar(&radar, &ChartAxisFormats::default()),
            "1 series, 3 axes, value: 0 to 100"
        );

        let choro = ChoroplethData::new(vec![GeoPolygon::new(
            1,
            25.0,
            vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        )]);
        assert_eq!(
            summarize_choropleth(&choro, &ChartAxisFormats::default()),
            "1 series, 1 region, value: 25 to 25"
        );
    }

    #[test]
    fn mark_ids_are_unique_across_series_and_indices() {
        assert_ne!(mark_accessibility_id(0, 1), mark_accessibility_id(1, 1));
        assert_ne!(mark_accessibility_id(0, 1), mark_accessibility_id(0, 2));
    }
}
