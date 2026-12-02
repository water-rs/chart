//! Core data types for chart components.

extern crate alloc;

use alloc::{string::String, vec, vec::Vec};
use core::num::NonZeroU32;
use nami::{impl_constant, signal::IntoComputed};
use num_traits::ToPrimitive as _;
use waterui_graphics::color::{Color, Srgb};

use crate::params::ChartParamError;
use crate::theme_color::{default_scale_stops, into_color};

#[expect(
    clippy::cast_possible_truncation,
    reason = "value is clamped to f32::MIN..=f32::MAX before narrowing"
)]
pub(crate) fn clamp_f64_to_f32(value: f64) -> f32 {
    value.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
}

pub(crate) const fn accumulate_bounds(
    acc: &mut Option<DataBounds>,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) {
    if let Some(b) = acc {
        b.min_x = b.min_x.min(min_x);
        b.max_x = b.max_x.max(max_x);
        b.min_y = b.min_y.min(min_y);
        b.max_y = b.max_y.max(max_y);
    } else {
        *acc = Some(DataBounds::new(min_x, max_x, min_y, max_y));
    }
}

fn finite_value_range(values: impl IntoIterator<Item = f32>, context: &'static str) -> (f32, f32) {
    let mut range: Option<(f32, f32)> = None;
    let mut skipped = 0usize;
    for value in values {
        if !value.is_finite() {
            skipped += 1;
            continue;
        }
        range = Some(match range {
            Some((min, max)) => (min.min(value), max.max(value)),
            None => (value, value),
        });
    }
    if skipped > 0 {
        tracing::warn!(skipped, context, "skipping non-finite chart values");
    }
    range.unwrap_or((0.0, 0.0))
}

fn pad_axis(min: f32, max: f32, padding_ratio: f32) -> (f32, f32) {
    if !min.is_finite() || !max.is_finite() || max < min {
        return (0.0, 0.0);
    }
    let span = max - min;
    if span.is_finite() {
        let pad = span * padding_ratio;
        let padded_min = min - pad;
        let padded_max = max + pad;
        if padded_min.is_finite() && padded_max.is_finite() {
            return (padded_min, padded_max);
        }
    }
    let min64 = f64::from(min);
    let max64 = f64::from(max);
    let pad = (max64 - min64) * f64::from(padding_ratio);
    (clamp_f64_to_f32(min64 - pad), clamp_f64_to_f32(max64 + pad))
}

/// Error returned when chart data violates structural constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartDataError {
    /// A dimension that must be greater than zero was zero.
    ZeroDimension,
    /// Input matrix rows have different lengths.
    RaggedMatrix,
    /// Number of provided values does not match rows * cols.
    ValueCountMismatch {
        /// Expected number of values.
        expected: usize,
        /// Actual number of values.
        actual: usize,
    },
    /// Radar charts require at least 3 axes.
    AxisCountTooSmall {
        /// Provided axis count.
        axis_count: u32,
    },
    /// A collection dimension is too large for the chart data format.
    DimensionTooLarge {
        /// Dimension name.
        dimension: &'static str,
        /// Provided value.
        value: usize,
    },
}

/// A single 2D data point.
#[derive(Debug, Clone, Copy, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct DataPoint {
    /// X coordinate value.
    pub x: f32,
    /// Y coordinate value.
    pub y: f32,
}

impl DataPoint {
    /// Creates a new data point.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// OHLCV candle for financial charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Candle {
    /// Unix timestamp (seconds).
    ///
    /// Stored as `f64` because an `f32` cannot separate adjacent candles at
    /// current Unix time (its representable step there is 128 seconds).
    /// Geometry rebases timestamps to offsets from the series' first candle
    /// via [`Candle::x_offset`] before narrowing to `f32`.
    pub timestamp: f64,
    /// Opening price.
    pub open: f32,
    /// Highest price.
    pub high: f32,
    /// Lowest price.
    pub low: f32,
    /// Closing price.
    pub close: f32,
    /// Trading volume.
    pub volume: f32,
    /// Padding for 32-byte alignment.
    pub pad: f32,
}

impl Candle {
    /// Creates a new candle.
    #[must_use]
    pub const fn new(
        timestamp: f64,
        open: f32,
        high: f32,
        low: f32,
        close: f32,
        volume: f32,
    ) -> Self {
        Self {
            timestamp,
            open,
            high,
            low,
            close,
            volume,
            pad: 0.0,
        }
    }

    /// Returns true if the candle closed higher than it opened (bullish).
    #[must_use]
    pub fn is_bullish(&self) -> bool {
        self.close >= self.open
    }

    /// X position of this candle in chart space: seconds since `epoch`.
    ///
    /// `epoch` is the series' first timestamp (see [`candle_epoch`]); rebasing
    /// before the `f32` narrowing keeps second-resolution candles distinct,
    /// which raw Unix seconds in `f32` cannot.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        reason = "narrowing to f32 after rebasing is the documented contract"
    )]
    pub fn x_offset(&self, epoch: f64) -> f32 {
        let offset = self.timestamp - epoch;
        let narrowed = offset as f32;
        debug_assert!(
            narrowed.is_finite(),
            "candle timestamp offset {offset} does not fit into f32"
        );
        narrowed
    }

    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "checking narrowed offset finiteness before debug_assert in x_offset"
    )]
    pub(crate) fn is_finite_for_epoch(&self, epoch: f64) -> bool {
        self.timestamp.is_finite()
            && epoch.is_finite()
            && ((self.timestamp - epoch) as f32).is_finite()
            && self.open.is_finite()
            && self.high.is_finite()
            && self.low.is_finite()
            && self.close.is_finite()
    }
}

/// The rebasing epoch for a candle series: the first candle's finite timestamp.
#[must_use]
pub fn candle_epoch(candles: &[Candle]) -> f64 {
    candles
        .iter()
        .find_map(|candle| candle.timestamp.is_finite().then_some(candle.timestamp))
        .unwrap_or(0.0)
}

/// A single order book level for depth charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct DepthLevel {
    /// Price level.
    pub price: f32,
    /// Cumulative volume at this price level.
    pub cumulative_volume: f32,
}

impl DepthLevel {
    /// Creates a new depth level.
    #[must_use]
    pub const fn new(price: f32, cumulative_volume: f32) -> Self {
        Self {
            price,
            cumulative_volume,
        }
    }
}

/// Order book depth data for depth charts.
///
/// Contains bid (buy) and ask (sell) levels sorted by price.
/// Bids are sorted descending (highest first), asks ascending (lowest first).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DepthData {
    /// Bid levels (buy orders), sorted by price descending.
    pub bids: Vec<DepthLevel>,
    /// Ask levels (sell orders), sorted by price ascending.
    pub asks: Vec<DepthLevel>,
}

impl DepthData {
    /// Creates new depth data.
    #[must_use]
    pub const fn new(bids: Vec<DepthLevel>, asks: Vec<DepthLevel>) -> Self {
        Self { bids, asks }
    }

    /// Returns the mid price (average of best bid and best ask).
    #[must_use]
    pub fn mid_price(&self) -> Option<f32> {
        let best_bid = self.bids.first().map(|l| l.price)?;
        let best_ask = self.asks.first().map(|l| l.price)?;
        Some(f32::midpoint(best_bid, best_ask))
    }

    /// Computes data bounds for axis scaling.
    #[must_use]
    pub fn bounds(&self) -> DataBounds {
        let mut min_price: Option<f32> = None;
        let mut max_price: Option<f32> = None;
        let mut min_volume = 0.0_f32;
        let mut max_volume = 0.0_f32;
        let mut skipped = 0usize;

        for level in self.bids.iter().chain(&self.asks) {
            if !level.price.is_finite() || !level.cumulative_volume.is_finite() {
                skipped += 1;
                continue;
            }
            min_price = Some(min_price.map_or(level.price, |m| m.min(level.price)));
            max_price = Some(max_price.map_or(level.price, |m| m.max(level.price)));
            min_volume = min_volume.min(level.cumulative_volume);
            max_volume = max_volume.max(level.cumulative_volume);
        }

        if skipped > 0 {
            tracing::warn!(skipped, "skipping non-finite levels in DepthData::bounds");
        }

        match (min_price, max_price) {
            (Some(min_p), Some(max_p)) => DataBounds::new(min_p, max_p, min_volume, max_volume),
            _ => DataBounds::default(),
        }
    }
}

/// Heatmap cell for matrix data.
#[derive(Debug, Clone, Copy, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct HeatmapCell {
    /// Row index.
    pub row: u32,
    /// Column index.
    pub col: u32,
    /// Cell value.
    pub value: f32,
    /// Padding for 16-byte alignment.
    pub pad: f32,
}

impl HeatmapCell {
    /// Creates a new heatmap cell.
    #[must_use]
    pub const fn new(row: u32, col: u32, value: f32) -> Self {
        Self {
            row,
            col,
            value,
            pad: 0.0,
        }
    }
}

/// Heatmap data for matrix visualization.
///
/// Stores a 2D grid of values that are mapped to colors via a color scale.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeatmapData {
    /// Number of rows.
    pub rows: u32,
    /// Number of columns.
    pub cols: u32,
    /// Cell values (row-major order).
    pub values: Vec<f32>,
    /// Minimum value for color mapping.
    pub min_value: f32,
    /// Maximum value for color mapping.
    pub max_value: f32,
}

impl HeatmapData {
    fn validate_grid(
        rows: u32,
        cols: u32,
        value_len: usize,
    ) -> Result<(NonZeroU32, NonZeroU32), ChartDataError> {
        let rows = NonZeroU32::new(rows).ok_or(ChartDataError::ZeroDimension)?;
        let cols = NonZeroU32::new(cols).ok_or(ChartDataError::ZeroDimension)?;
        let expected = rows.get() as usize * cols.get() as usize;
        if expected != value_len {
            return Err(ChartDataError::ValueCountMismatch {
                expected,
                actual: value_len,
            });
        }
        Ok((rows, cols))
    }

    /// Creates a new heatmap from a 2D matrix.
    ///
    /// # Panics
    ///
    /// Panics when the matrix is empty, ragged, or too large for the chart data format.
    #[must_use]
    pub fn from_matrix(matrix: &[&[f32]]) -> Self {
        Self::try_from_matrix(matrix).expect("Invalid heatmap matrix")
    }

    /// Creates a new heatmap from a 2D matrix with validation.
    ///
    /// # Errors
    ///
    /// Returns [`ChartDataError`] when the matrix is empty, ragged, or too large for the chart data format.
    pub fn try_from_matrix(matrix: &[&[f32]]) -> Result<Self, ChartDataError> {
        if matrix.is_empty() || matrix[0].is_empty() {
            return Err(ChartDataError::ZeroDimension);
        }

        let rows = u32::try_from(matrix.len()).map_err(|_| ChartDataError::DimensionTooLarge {
            dimension: "rows",
            value: matrix.len(),
        })?;
        let cols =
            u32::try_from(matrix[0].len()).map_err(|_| ChartDataError::DimensionTooLarge {
                dimension: "cols",
                value: matrix[0].len(),
            })?;
        let cols_len = usize::try_from(cols).map_err(|_| ChartDataError::DimensionTooLarge {
            dimension: "cols",
            value: matrix[0].len(),
        })?;
        for row in matrix {
            if row.len() != cols_len {
                return Err(ChartDataError::RaggedMatrix);
            }
        }

        let rows_len = usize::try_from(rows).map_err(|_| ChartDataError::DimensionTooLarge {
            dimension: "rows",
            value: matrix.len(),
        })?;
        let mut values = Vec::with_capacity(rows_len * cols_len);
        for row in matrix {
            values.extend_from_slice(row);
        }
        let (min_value, max_value) =
            finite_value_range(values.iter().copied(), "HeatmapData::try_from_matrix");

        let (rows, cols) = Self::validate_grid(rows, cols, values.len())?;
        Ok(Self {
            rows: rows.get(),
            cols: cols.get(),
            values,
            min_value,
            max_value,
        })
    }

    /// Creates a new heatmap from row-major values.
    ///
    /// # Panics
    ///
    /// Panics when dimensions are zero or do not match the number of values.
    #[must_use]
    pub fn new(rows: u32, cols: u32, values: Vec<f32>) -> Self {
        Self::try_new(rows, cols, values).expect("Invalid heatmap dimensions or value count")
    }

    /// Creates a new heatmap from row-major values with validation.
    ///
    /// # Errors
    ///
    /// Returns [`ChartDataError`] when dimensions are zero or do not match the number of values.
    pub fn try_new(rows: u32, cols: u32, values: Vec<f32>) -> Result<Self, ChartDataError> {
        let (rows, cols) = Self::validate_grid(rows, cols, values.len())?;
        let (min_value, max_value) =
            finite_value_range(values.iter().copied(), "HeatmapData::try_new");
        Ok(Self {
            rows: rows.get(),
            cols: cols.get(),
            values,
            min_value,
            max_value,
        })
    }

    /// Returns the value at (row, col).
    #[must_use]
    pub fn get(&self, row: u32, col: u32) -> Option<f32> {
        if row < self.rows && col < self.cols {
            Some(self.values[(row * self.cols + col) as usize])
        } else {
            None
        }
    }

    /// Returns the total number of cells.
    #[must_use]
    pub const fn cell_count(&self) -> usize {
        (self.rows * self.cols) as usize
    }
}

/// Contour data for isoline visualization.
///
/// Stores a 2D grid of scalar values plus contour levels (thresholds)
/// where isolines should be drawn using the marching squares algorithm.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContourData {
    /// Number of rows in the grid.
    pub rows: u32,
    /// Number of columns in the grid.
    pub cols: u32,
    /// Scalar field values (row-major order).
    pub values: Vec<f32>,
    /// Contour levels (threshold values for isolines).
    pub levels: Vec<f32>,
    /// Minimum value in the field.
    pub min_value: f32,
    /// Maximum value in the field.
    pub max_value: f32,
}

impl ContourData {
    fn validate_grid(
        rows: u32,
        cols: u32,
        value_len: usize,
    ) -> Result<(NonZeroU32, NonZeroU32), ChartDataError> {
        let rows = NonZeroU32::new(rows).ok_or(ChartDataError::ZeroDimension)?;
        let cols = NonZeroU32::new(cols).ok_or(ChartDataError::ZeroDimension)?;
        let expected = rows.get() as usize * cols.get() as usize;
        if expected != value_len {
            return Err(ChartDataError::ValueCountMismatch {
                expected,
                actual: value_len,
            });
        }
        Ok((rows, cols))
    }

    /// Creates contour data from a grid with auto-computed levels.
    ///
    /// Generates evenly-spaced contour levels between min and max values.
    ///
    /// # Panics
    ///
    /// Panics when dimensions are zero or do not match the number of values.
    #[must_use]
    pub fn new(rows: u32, cols: u32, values: Vec<f32>, num_levels: usize) -> Self {
        Self::try_new(rows, cols, values, num_levels)
            .expect("Invalid contour dimensions or value count")
    }

    /// Creates contour data from a grid with validation.
    ///
    /// # Errors
    ///
    /// Returns [`ChartDataError`] when dimensions are zero or do not match the number of values.
    pub fn try_new(
        rows: u32,
        cols: u32,
        values: Vec<f32>,
        num_levels: usize,
    ) -> Result<Self, ChartDataError> {
        let (rows, cols) = Self::validate_grid(rows, cols, values.len())?;
        let (min_value, max_value) =
            finite_value_range(values.iter().copied(), "ContourData::try_new");

        // Generate evenly-spaced levels
        let range = f64::from(max_value) - f64::from(min_value);
        let levels = if range > 0.0 && num_levels > 0 {
            let denominator =
                (num_levels + 1)
                    .to_f32()
                    .ok_or(ChartDataError::DimensionTooLarge {
                        dimension: "levels",
                        value: num_levels + 1,
                    })?;
            (1..=num_levels)
                .map(|i| {
                    let numerator = i.to_f32().ok_or(ChartDataError::DimensionTooLarge {
                        dimension: "levels",
                        value: i,
                    })?;
                    Ok(clamp_f64_to_f32(range.mul_add(
                        f64::from(numerator) / f64::from(denominator),
                        f64::from(min_value),
                    )))
                })
                .collect::<Result<Vec<_>, ChartDataError>>()?
        } else {
            Vec::new()
        };

        Ok(Self {
            rows: rows.get(),
            cols: cols.get(),
            values,
            levels,
            min_value,
            max_value,
        })
    }

    /// Creates contour data with explicit contour levels.
    ///
    /// # Panics
    ///
    /// Panics when dimensions are zero or do not match the number of values.
    #[must_use]
    pub fn with_levels(rows: u32, cols: u32, values: Vec<f32>, levels: Vec<f32>) -> Self {
        Self::try_with_levels(rows, cols, values, levels)
            .expect("Invalid contour dimensions or value count")
    }

    /// Creates contour data with explicit contour levels and validation.
    ///
    /// # Errors
    ///
    /// Returns [`ChartDataError`] when dimensions are zero or do not match the number of values.
    pub fn try_with_levels(
        rows: u32,
        cols: u32,
        values: Vec<f32>,
        levels: Vec<f32>,
    ) -> Result<Self, ChartDataError> {
        let (rows, cols) = Self::validate_grid(rows, cols, values.len())?;
        let (min_value, max_value) =
            finite_value_range(values.iter().copied(), "ContourData::try_with_levels");
        Ok(Self {
            rows: rows.get(),
            cols: cols.get(),
            values,
            levels,
            min_value,
            max_value,
        })
    }

    /// Returns the value at (row, col).
    #[must_use]
    pub fn get(&self, row: u32, col: u32) -> Option<f32> {
        if row < self.rows && col < self.cols {
            Some(self.values[(row * self.cols + col) as usize])
        } else {
            None
        }
    }

    /// Returns the total number of cells.
    #[must_use]
    pub const fn cell_count(&self) -> usize {
        (self.rows * self.cols) as usize
    }

    /// Returns the number of contour levels.
    #[must_use]
    pub const fn level_count(&self) -> usize {
        self.levels.len()
    }
}

/// A bubble data point with position and size.
#[derive(Debug, Clone, Default)]
pub struct BubblePoint {
    /// X coordinate.
    pub x: f32,
    /// Y coordinate.
    pub y: f32,
    /// Bubble size (radius will be scaled proportionally).
    pub size: f32,
    /// Optional color override (uses the chart's color when `None`).
    pub color: Option<Color>,
}

impl PartialEq for BubblePoint {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x && self.y == other.y && self.size == other.size
    }
}

impl BubblePoint {
    /// Creates a new bubble point.
    #[must_use]
    pub const fn new(x: f32, y: f32, size: f32) -> Self {
        Self {
            x,
            y,
            size,
            color: None,
        }
    }

    /// Sets a custom color for this bubble point.
    #[must_use]
    pub fn color(mut self, color: impl IntoComputed<Color>) -> Self {
        self.color = Some(into_color(color));
        self
    }
}

/// A single data series for radar charts.
#[derive(Debug, Clone, Default)]
pub struct RadarSeries {
    /// Series name for legend.
    pub name: String,
    /// Values for each axis (must match axis count).
    pub values: Vec<f32>,
    /// Optional series color (uses the theme categorical palette when `None`).
    pub color: Option<Color>,
}

impl RadarSeries {
    /// Creates a new radar series.
    #[must_use]
    pub fn new(name: impl Into<String>, values: Vec<f32>) -> Self {
        Self {
            name: name.into(),
            values,
            color: None,
        }
    }

    /// Sets the series color.
    #[must_use]
    pub fn color(mut self, color: impl IntoComputed<Color>) -> Self {
        self.color = Some(into_color(color));
        self
    }
}

/// Radar/Spider chart data.
///
/// Displays multivariate data on radial axes emanating from a center point.
/// Each axis represents a variable, and data series form polygons connecting
/// the values on each axis.
#[derive(Debug, Clone, Default)]
pub struct RadarData {
    /// Number of axes (dimensions).
    pub axis_count: u32,
    /// Optional axis labels.
    pub labels: Vec<alloc::string::String>,
    /// Data series to display.
    pub series: Vec<RadarSeries>,
    /// Maximum value for scaling (auto-computed if not set).
    pub max_value: f32,
}

impl RadarData {
    /// Creates radar data with the specified number of axes.
    ///
    /// # Panics
    ///
    /// Panics when `axis_count < 3`.
    #[must_use]
    pub fn new(axis_count: u32) -> Self {
        Self::try_new(axis_count).expect("Radar charts require axis_count >= 3")
    }

    /// Creates radar data with validation.
    ///
    /// # Errors
    ///
    /// Returns [`ChartDataError`] when `axis_count < 3`.
    pub const fn try_new(axis_count: u32) -> Result<Self, ChartDataError> {
        if axis_count < 3 {
            return Err(ChartDataError::AxisCountTooSmall { axis_count });
        }

        Ok(Self {
            axis_count,
            labels: Vec::new(),
            series: Vec::new(),
            max_value: 1.0,
        })
    }

    /// Creates radar data from a compile-time validated non-zero axis count.
    ///
    /// # Panics
    ///
    /// Panics when `axis_count < 3`.
    #[must_use]
    pub fn from_non_zero_axis_count(axis_count: NonZeroU32) -> Self {
        Self::try_new(axis_count.get()).expect("Radar charts require axis_count >= 3")
    }

    /// Sets axis labels.
    #[must_use]
    pub fn labels(mut self, labels: Vec<impl Into<alloc::string::String>>) -> Self {
        self.labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Adds a data series.
    #[must_use]
    pub fn series(mut self, series: RadarSeries) -> Self {
        let mut skipped = 0usize;
        for &v in &series.values {
            if !v.is_finite() {
                skipped += 1;
                continue;
            }
            if v > self.max_value {
                self.max_value = v;
            }
        }
        if skipped > 0 {
            tracing::warn!(skipped, "skipping non-finite values in RadarData::series");
        }
        self.series.push(series);
        self
    }

    /// Sets the maximum value for scaling.
    #[must_use]
    pub const fn max_value(mut self, max: f32) -> Self {
        self.max_value = max;
        self
    }

    /// Returns the number of series.
    #[must_use]
    pub const fn series_count(&self) -> usize {
        self.series.len()
    }

    /// Returns total vertex count for all series (for GPU instancing).
    #[must_use]
    pub const fn total_vertices(&self) -> usize {
        self.series.len() * self.axis_count as usize
    }
}

/// Geographic polygon for choropleth maps.
#[derive(Debug, Clone, PartialEq)]
pub struct GeoPolygon {
    /// Unique identifier.
    pub id: u32,
    /// Data value for coloring.
    pub value: f32,
    /// Polygon vertices as [x, y] pairs (lon, lat).
    pub vertices: Vec<[f32; 2]>,
    /// Triangle indices for tessellation.
    pub indices: Vec<u32>,
}

impl GeoPolygon {
    /// Creates a new polygon from vertices (auto-tessellates).
    ///
    /// # Panics
    ///
    /// Panics when the polygon has more vertices than fit in `u32` indices.
    #[must_use]
    pub fn new(id: u32, value: f32, vertices: Vec<[f32; 2]>) -> Self {
        // Simple fan triangulation for convex polygons
        // For complex polygons, use ear-clipping or other algorithms
        let indices = if vertices.len() >= 3 {
            let mut idx = Vec::with_capacity((vertices.len() - 2) * 3);
            for i in 1..(vertices.len() - 1) {
                idx.push(0);
                idx.push(u32::try_from(i).expect("polygon vertex index should fit u32"));
                idx.push(u32::try_from(i + 1).expect("polygon vertex index should fit u32"));
            }
            idx
        } else {
            Vec::new()
        };
        Self {
            id,
            value,
            vertices,
            indices,
        }
    }

    /// Creates a polygon with pre-computed triangle indices.
    #[must_use]
    pub const fn with_indices(
        id: u32,
        value: f32,
        vertices: Vec<[f32; 2]>,
        indices: Vec<u32>,
    ) -> Self {
        Self {
            id,
            value,
            vertices,
            indices,
        }
    }

    /// Returns the bounding box [`min_x`, `min_y`, `max_x`, `max_y`].
    #[must_use]
    pub fn bounds(&self) -> [f32; 4] {
        let mut bounds: Option<[f32; 4]> = None;
        let mut skipped = 0usize;
        for &[x, y] in &self.vertices {
            if !x.is_finite() || !y.is_finite() {
                skipped += 1;
                continue;
            }
            bounds = Some(match bounds {
                Some([min_x, min_y, max_x, max_y]) => {
                    [min_x.min(x), min_y.min(y), max_x.max(x), max_y.max(y)]
                }
                None => [x, y, x, y],
            });
        }
        if skipped > 0 {
            tracing::warn!(
                skipped,
                "skipping non-finite vertices in GeoPolygon::bounds"
            );
        }
        bounds.unwrap_or([0.0, 0.0, 0.0, 0.0])
    }
}

/// Choropleth map data for geographic visualization.
///
/// Displays regions colored by data values using a color scale.
/// Supports multiple polygons with tessellated geometry.
#[derive(Debug, Clone, Default)]
pub struct ChoroplethData {
    /// Geographic polygons to render.
    pub polygons: Vec<GeoPolygon>,
    /// Minimum data value for color mapping.
    pub min_value: f32,
    /// Maximum data value for color mapping.
    pub max_value: f32,
    /// Color scale for mapping values to colors.
    pub color_scale: ColorScale,
}

impl ChoroplethData {
    /// Creates new choropleth data from polygons.
    #[must_use]
    pub fn new(polygons: Vec<GeoPolygon>) -> Self {
        let (min_value, max_value) =
            finite_value_range(polygons.iter().map(|p| p.value), "ChoroplethData::new");
        Self {
            polygons,
            min_value,
            max_value,
            color_scale: ColorScale::default(),
        }
    }

    /// Sets the color scale.
    #[must_use]
    pub fn color_scale(mut self, scale: ColorScale) -> Self {
        self.color_scale = scale;
        self
    }

    /// Sets explicit value range.
    #[must_use]
    pub const fn range(mut self, min: f32, max: f32) -> Self {
        self.min_value = min;
        self.max_value = max;
        self
    }

    /// Returns total vertex count across all polygons.
    #[must_use]
    pub fn total_vertices(&self) -> usize {
        self.polygons.iter().map(|p| p.vertices.len()).sum()
    }

    /// Returns total triangle count across all polygons.
    #[must_use]
    pub fn total_triangles(&self) -> usize {
        self.polygons.iter().map(|p| p.indices.len() / 3).sum()
    }

    /// Computes geographic bounds [`min_lon`, `min_lat`, `max_lon`, `max_lat`].
    #[must_use]
    pub fn bounds(&self) -> [f32; 4] {
        let mut bounds: Option<[f32; 4]> = None;
        let mut skipped = 0usize;
        for &[x, y] in self.polygons.iter().flat_map(|p| p.vertices.iter()) {
            if !x.is_finite() || !y.is_finite() {
                skipped += 1;
                continue;
            }
            bounds = Some(match bounds {
                Some([min_x, min_y, max_x, max_y]) => {
                    [min_x.min(x), min_y.min(y), max_x.max(x), max_y.max(y)]
                }
                None => [x, y, x, y],
            });
        }
        if skipped > 0 {
            tracing::warn!(
                skipped,
                "skipping non-finite vertices in ChoroplethData::bounds"
            );
        }
        bounds.unwrap_or([0.0, 0.0, 0.0, 0.0])
    }
}

/// Color scale for continuous data mapping.
#[derive(Debug, Clone)]
pub struct ColorScale {
    /// Color stops as (`value_ratio`, `color`) pairs.
    /// `value_ratio` is 0.0 to 1.0 representing min to max.
    pub stops: Vec<(f32, Color)>,
}

impl Default for ColorScale {
    fn default() -> Self {
        Self {
            stops: default_scale_stops(),
        }
    }
}

impl ColorScale {
    /// Creates a sequential color scale from one color to another.
    #[must_use]
    pub fn sequential(from: impl IntoComputed<Color>, to: impl IntoComputed<Color>) -> Self {
        Self {
            stops: vec![(0.0, into_color(from)), (1.0, into_color(to))],
        }
    }

    /// Creates a diverging color scale.
    #[must_use]
    pub fn diverging(
        low: impl IntoComputed<Color>,
        mid: impl IntoComputed<Color>,
        high: impl IntoComputed<Color>,
    ) -> Self {
        Self {
            stops: vec![
                (0.0, into_color(low)),
                (0.5, into_color(mid)),
                (1.0, into_color(high)),
            ],
        }
    }

    /// Creates a Viridis-like color scale (perceptually uniform).
    #[must_use]
    pub fn viridis() -> Self {
        Self {
            stops: vec![
                (0.0, Color::from(Srgb::from_hex("#440154"))),
                (0.25, Color::from(Srgb::from_hex("#3B528B"))),
                (0.5, Color::from(Srgb::from_hex("#21918C"))),
                (0.75, Color::from(Srgb::from_hex("#5EC962"))),
                (1.0, Color::from(Srgb::from_hex("#FDE725"))),
            ],
        }
    }

    /// Creates a heat color scale (blue to red).
    #[must_use]
    pub fn heat() -> Self {
        Self {
            stops: vec![
                (0.0, Color::from(Srgb::from_hex("#0000FF"))),
                (0.5, Color::from(Srgb::from_hex("#FFFF00"))),
                (1.0, Color::from(Srgb::from_hex("#FF0000"))),
            ],
        }
    }
}

/// A single data series for stacked area charts.
#[derive(Debug, Clone, Default)]
pub struct AreaSeries {
    /// Series name for legend.
    pub name: String,
    /// Y values for each X position (must have same length across all series).
    pub values: Vec<f32>,
    /// Optional series color (uses the theme categorical palette when `None`).
    pub color: Option<Color>,
}

impl AreaSeries {
    /// Creates a new area series.
    #[must_use]
    pub fn new(name: impl Into<String>, values: Vec<f32>) -> Self {
        Self {
            name: name.into(),
            values,
            color: None,
        }
    }

    /// Sets the series color.
    #[must_use]
    pub fn color(mut self, color: impl IntoComputed<Color>) -> Self {
        self.color = Some(into_color(color));
        self
    }
}

/// Stacked area chart data.
///
/// Contains multiple data series that stack on top of each other.
/// All series must have the same number of data points.
#[derive(Debug, Clone, Default)]
pub struct AreaData {
    /// X values shared by all series.
    pub x_values: Vec<f32>,
    /// Data series to stack (rendered bottom to top).
    pub series: Vec<AreaSeries>,
    /// Whether areas should be stacked or overlaid.
    pub stacked: bool,
}

impl AreaData {
    /// Creates new area data with the given X values.
    #[must_use]
    pub const fn new(x_values: Vec<f32>) -> Self {
        Self {
            x_values,
            series: Vec::new(),
            stacked: true,
        }
    }

    /// Adds a data series.
    #[must_use]
    pub fn series(mut self, series: AreaSeries) -> Self {
        self.series.push(series);
        self
    }

    /// Sets whether areas should be stacked.
    #[must_use]
    pub const fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = stacked;
        self
    }

    /// Returns the number of data points.
    #[must_use]
    pub const fn point_count(&self) -> usize {
        self.x_values.len()
    }

    /// Returns the number of series.
    #[must_use]
    pub const fn series_count(&self) -> usize {
        self.series.len()
    }

    /// Computes data bounds for axis scaling.
    #[must_use]
    pub fn bounds(&self) -> DataBounds {
        if self.x_values.is_empty() || self.series.is_empty() {
            return DataBounds::default();
        }

        let mut x_range: Option<(f32, f32)> = None;
        let mut max_y = 0.0_f32;
        let mut min_y = 0.0_f32;
        let mut skipped = 0usize;

        for (i, &x) in self.x_values.iter().enumerate() {
            if !x.is_finite() {
                skipped += 1;
                continue;
            }
            x_range = Some(match x_range {
                Some((min_x, max_x)) => (min_x.min(x), max_x.max(x)),
                None => (x, x),
            });

            let mut cumulative = 0.0_f64;
            for series in &self.series {
                if let Some(&v) = series.values.get(i) {
                    if !v.is_finite() {
                        skipped += 1;
                        continue;
                    }
                    if self.stacked {
                        cumulative += f64::from(v);
                    } else {
                        max_y = max_y.max(v);
                        min_y = min_y.min(v);
                    }
                }
            }
            if self.stacked {
                let stacked_y = clamp_f64_to_f32(cumulative);
                max_y = max_y.max(stacked_y);
                min_y = min_y.min(stacked_y);
            }
        }

        if skipped > 0 {
            tracing::warn!(skipped, "skipping non-finite values in AreaData::bounds");
        }

        match x_range {
            Some((min_x, max_x)) => DataBounds::new(min_x, max_x, min_y, max_y),
            None => DataBounds::default(),
        }
    }
}

/// Data bounds for axis scaling.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DataBounds {
    /// Minimum X value.
    pub min_x: f32,
    /// Maximum X value.
    pub max_x: f32,
    /// Minimum Y value.
    pub min_y: f32,
    /// Maximum Y value.
    pub max_y: f32,
}

impl DataBounds {
    /// Creates new bounds.
    #[must_use]
    pub const fn new(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> Self {
        Self {
            min_x,
            max_x,
            min_y,
            max_y,
        }
    }

    /// Computes bounds from data points, skipping non-finite points.
    #[must_use]
    pub fn from_points(points: &[DataPoint]) -> Self {
        let mut bounds: Option<Self> = None;
        let mut skipped = 0usize;

        for p in points {
            if !p.x.is_finite() || !p.y.is_finite() {
                skipped += 1;
                continue;
            }
            accumulate_bounds(&mut bounds, p.x, p.x, p.y, p.y);
        }

        if skipped > 0 {
            tracing::warn!(
                skipped,
                "skipping non-finite points in DataBounds::from_points"
            );
        }

        bounds.unwrap_or_default()
    }

    /// Computes bounds from candles, skipping non-finite candles.
    #[must_use]
    pub fn from_candles(candles: &[Candle]) -> Self {
        let epoch = candle_epoch(candles);
        let mut bounds: Option<Self> = None;
        let mut skipped = 0usize;

        for c in candles {
            if !c.is_finite_for_epoch(epoch) {
                skipped += 1;
                continue;
            }
            let x = c.x_offset(epoch);
            let low = c.low.min(c.high);
            let high = c.low.max(c.high);
            accumulate_bounds(&mut bounds, x, x, low, high);
        }

        if skipped > 0 {
            tracing::warn!(
                skipped,
                "skipping non-finite candles in DataBounds::from_candles"
            );
        }

        bounds.unwrap_or_default()
    }

    /// Returns the width (X range).
    #[must_use]
    pub fn width(&self) -> f32 {
        self.max_x - self.min_x
    }

    /// Returns the height (Y range).
    #[must_use]
    pub fn height(&self) -> f32 {
        self.max_y - self.min_y
    }

    /// Expands bounds to include padding without overflowing `f32`.
    #[must_use]
    pub fn with_padding(mut self, padding_ratio: f32) -> Self {
        if !padding_ratio.is_finite() {
            tracing::warn!(
                padding_ratio,
                "ignoring non-finite padding ratio in DataBounds::with_padding"
            );
            return self;
        }
        if padding_ratio <= 0.0 {
            return self;
        }
        if !self.min_x.is_finite()
            || !self.max_x.is_finite()
            || !self.min_y.is_finite()
            || !self.max_y.is_finite()
            || self.max_x < self.min_x
            || self.max_y < self.min_y
        {
            tracing::warn!(
                ?self,
                "sanitizing non-finite or inverted bounds in DataBounds::with_padding"
            );
        }
        let (min_x, max_x) = pad_axis(self.min_x, self.max_x, padding_ratio);
        let (min_y, max_y) = pad_axis(self.min_y, self.max_y, padding_ratio);
        self.min_x = min_x;
        self.max_x = max_x;
        self.min_y = min_y;
        self.max_y = max_y;
        self
    }
}

/// Gauge region for colored threshold zones.
#[derive(Debug, Clone)]
pub struct GaugeRegion {
    /// Threshold value (region applies up to this value).
    pub threshold: f32,
    /// Region color.
    pub color: Color,
}

impl Default for GaugeRegion {
    fn default() -> Self {
        Self {
            threshold: 0.0,
            color: Color::accent(),
        }
    }
}

impl GaugeRegion {
    /// Creates a new gauge region.
    #[must_use]
    pub fn new(threshold: f32, color: impl IntoComputed<Color>) -> Self {
        Self {
            threshold,
            color: into_color(color),
        }
    }
}

/// Gauge chart data for speedometer-style visualization.
///
/// Displays a single value within a range using a circular arc gauge.
/// Supports colored threshold regions and an optional needle indicator.
#[derive(Debug, Clone, Default)]
pub struct GaugeData {
    /// Current gauge value.
    pub value: f32,
    /// Minimum value.
    pub min_value: f32,
    /// Maximum value.
    pub max_value: f32,
    /// Colored threshold regions (sorted by threshold).
    pub regions: Vec<GaugeRegion>,
    /// Whether to show the needle indicator.
    pub show_needle: bool,
}

impl GaugeData {
    /// Creates a new gauge with value and range, clamping out-of-range values
    /// and falling back safely on non-finite or inverted bounds.
    ///
    /// Use [`GaugeData::try_new`] when invalid inputs should return an error.
    #[must_use]
    pub fn new(value: f32, min: f32, max: f32) -> Self {
        let (min_value, max_value) = if min.is_finite() && max.is_finite() && max > min {
            (min, max)
        } else {
            tracing::warn!(
                min,
                max,
                "GaugeData::new requires finite max > min; falling back to 0.0..=1.0"
            );
            (0.0, 1.0)
        };
        let clamped_value = if value.is_finite() {
            value.clamp(min_value, max_value)
        } else {
            tracing::warn!(
                value,
                min = min_value,
                max = max_value,
                "GaugeData::new received non-finite value; clamping to gauge range"
            );
            if value.is_nan() || value.is_sign_negative() {
                min_value
            } else {
                max_value
            }
        };
        Self {
            value: clamped_value,
            min_value,
            max_value,
            regions: Vec::new(),
            show_needle: true,
        }
    }

    /// Creates a validated gauge with value and range.
    ///
    /// # Errors
    ///
    /// Returns [`ChartParamError`] when any input is non-finite, `max <= min`,
    /// or `value` lies outside `min..=max`.
    pub fn try_new(value: f32, min: f32, max: f32) -> Result<Self, ChartParamError> {
        if !value.is_finite() {
            return Err(ChartParamError::NonFinite {
                param: "value",
                value,
            });
        }
        if !min.is_finite() {
            return Err(ChartParamError::NonFinite {
                param: "min",
                value: min,
            });
        }
        if !max.is_finite() {
            return Err(ChartParamError::NonFinite {
                param: "max",
                value: max,
            });
        }
        if max <= min {
            return Err(ChartParamError::InvalidOrder {
                start: min,
                end: max,
            });
        }
        if !(min..=max).contains(&value) {
            return Err(ChartParamError::OutOfRange {
                param: "value",
                value,
                min,
                max,
            });
        }
        Ok(Self {
            value,
            min_value: min,
            max_value: max,
            regions: Vec::new(),
            show_needle: true,
        })
    }

    /// Adds a colored threshold region.
    #[must_use]
    pub fn region(mut self, region: GaugeRegion) -> Self {
        self.regions.push(region);
        // Sort by threshold
        self.regions.sort_by(|a, b| {
            a.threshold
                .partial_cmp(&b.threshold)
                .unwrap_or(core::cmp::Ordering::Equal)
        });
        self
    }

    /// Sets whether to show the needle.
    #[must_use]
    pub const fn show_needle(mut self, show: bool) -> Self {
        self.show_needle = show;
        self
    }

    /// Returns the normalized value (0.0 to 1.0).
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "ratio is clamped to 0.0..=1.0 before narrowing to f32"
    )]
    pub fn normalized_value(&self) -> f32 {
        if !self.value.is_finite()
            || !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.max_value <= self.min_value
        {
            if !self.value.is_finite() || !self.min_value.is_finite() || !self.max_value.is_finite()
            {
                tracing::warn!(
                    value = self.value,
                    min_value = self.min_value,
                    max_value = self.max_value,
                    "GaugeData::normalized_value encountered non-finite values"
                );
            }
            return 0.0;
        }
        let span = f64::from(self.max_value) - f64::from(self.min_value);
        let ratio = (f64::from(self.value) - f64::from(self.min_value)) / span;
        ratio.clamp(0.0, 1.0) as f32
    }
}

// ============================================================================
// Dedicated chart data types
// ============================================================================

// ============================================================================
// impl_constant! for all data types
// ============================================================================
// These allow data types to be passed directly to chart components without
// wrapping in a Binding/Computed signal.

impl_constant!(DataPoint);
impl_constant!(Candle);
impl_constant!(DepthLevel);
impl_constant!(DepthData);
impl_constant!(HeatmapCell);
impl_constant!(HeatmapData);
impl_constant!(ContourData);
impl_constant!(BubblePoint);
impl_constant!(RadarSeries);
impl_constant!(RadarData);
impl_constant!(GeoPolygon);
impl_constant!(ChoroplethData);
impl_constant!(ColorScale);
impl_constant!(AreaSeries);
impl_constant!(AreaData);
impl_constant!(DataBounds);
impl_constant!(GaugeRegion);
impl_constant!(GaugeData);

#[cfg(test)]
mod tests {
    use super::{
        AreaData, AreaSeries, Candle, ChartDataError, ChoroplethData, ContourData, DataBounds,
        DataPoint, DepthData, DepthLevel, GaugeData, GeoPolygon, HeatmapData, RadarData,
        RadarSeries,
    };
    use crate::params::ChartParamError;

    #[test]
    fn heatmap_try_new_rejects_zero_dimension() {
        let err = HeatmapData::try_new(0, 2, vec![]).expect_err("zero rows must fail");
        assert_eq!(err, ChartDataError::ZeroDimension);
    }

    #[test]
    fn heatmap_try_new_rejects_value_count_mismatch() {
        let err = HeatmapData::try_new(2, 2, vec![1.0, 2.0]).expect_err("mismatched len must fail");
        assert_eq!(
            err,
            ChartDataError::ValueCountMismatch {
                expected: 4,
                actual: 2,
            }
        );
    }

    #[test]
    fn heatmap_try_from_matrix_rejects_ragged_input() {
        let rows = [&[1.0, 2.0][..], &[3.0][..]];
        let err = HeatmapData::try_from_matrix(&rows).expect_err("ragged matrix must fail");
        assert_eq!(err, ChartDataError::RaggedMatrix);
    }

    #[test]
    fn contour_try_new_rejects_value_count_mismatch() {
        let err =
            ContourData::try_new(3, 3, vec![0.0; 4], 5).expect_err("mismatched len must fail");
        assert_eq!(
            err,
            ChartDataError::ValueCountMismatch {
                expected: 9,
                actual: 4,
            }
        );
    }

    #[test]
    fn radar_try_new_rejects_axis_count_too_small() {
        let err = RadarData::try_new(2).expect_err("axis count < 3 must fail");
        assert_eq!(err, ChartDataError::AxisCountTooSmall { axis_count: 2 });
    }

    #[test]
    fn data_bounds_from_points_skips_nan_and_infinities() {
        let bounds = DataBounds::from_points(&[
            DataPoint::new(f32::NAN, 5.0),
            DataPoint::new(1.0, f32::INFINITY),
            DataPoint::new(2.0, 10.0),
            DataPoint::new(f32::NEG_INFINITY, 20.0),
            DataPoint::new(6.0, 30.0),
            DataPoint::new(8.0, f32::NEG_INFINITY),
        ]);
        assert_eq!(bounds, DataBounds::new(2.0, 6.0, 10.0, 30.0));
    }

    #[test]
    fn data_bounds_from_points_all_non_finite_returns_default() {
        let all_nan = DataBounds::from_points(&[
            DataPoint::new(f32::NAN, f32::NAN),
            DataPoint::new(1.0, f32::NAN),
        ]);
        assert_eq!(all_nan, DataBounds::default());

        let all_inf = DataBounds::from_points(&[
            DataPoint::new(f32::INFINITY, 1.0),
            DataPoint::new(2.0, f32::NEG_INFINITY),
        ]);
        assert_eq!(all_inf, DataBounds::default());
    }

    #[test]
    fn data_bounds_with_padding_does_not_overflow_or_emit_nan() {
        let wide = DataBounds::new(-f32::MAX, f32::MAX, -f32::MAX, f32::MAX).with_padding(0.1);
        assert!(wide.min_x.is_finite());
        assert!(wide.max_x.is_finite());
        assert!(wide.min_y.is_finite());
        assert!(wide.max_y.is_finite());

        let bad_axes =
            DataBounds::new(f32::NAN, f32::NAN, f32::NEG_INFINITY, f32::INFINITY).with_padding(0.1);
        assert!(bad_axes.min_x.is_finite());
        assert!(bad_axes.max_x.is_finite());
        assert!(bad_axes.min_y.is_finite());
        assert!(bad_axes.max_y.is_finite());
    }

    #[test]
    fn data_bounds_from_candles_skips_non_finite_and_nan_leading_timestamp() {
        let bounds = DataBounds::from_candles(&[
            Candle::new(f64::NAN, 10.0, 12.0, 9.0, 11.0, 1.0),
            Candle::new(100.0, 10.0, 15.0, 8.0, 12.0, 1.0),
            Candle::new(160.0, 12.0, f32::INFINITY, 11.0, 13.0, 1.0),
            Candle::new(220.0, 13.0, 20.0, 12.0, 18.0, 1.0),
        ]);
        assert_eq!(bounds, DataBounds::new(0.0, 120.0, 8.0, 20.0));

        let all_bad = DataBounds::from_candles(&[
            Candle::new(f64::INFINITY, 1.0, 2.0, 0.5, 1.5, 1.0),
            Candle::new(10.0, f32::NAN, 2.0, 0.5, 1.5, 1.0),
        ]);
        assert_eq!(all_bad, DataBounds::default());
    }

    #[test]
    fn depth_and_area_bounds_skip_non_finite_values() {
        let depth = DepthData::new(
            vec![
                DepthLevel::new(f32::NAN, 10.0),
                DepthLevel::new(99.0, 5.0),
                DepthLevel::new(98.0, f32::INFINITY),
            ],
            vec![
                DepthLevel::new(101.0, 8.0),
                DepthLevel::new(f32::INFINITY, 12.0),
            ],
        );
        assert_eq!(depth.bounds(), DataBounds::new(99.0, 101.0, 0.0, 8.0));

        let empty_finite_depth = DepthData::new(vec![DepthLevel::new(f32::NAN, 1.0)], vec![]);
        assert_eq!(empty_finite_depth.bounds(), DataBounds::default());

        let area = AreaData::new(vec![f32::NAN, 1.0, 2.0, f32::INFINITY])
            .series(AreaSeries::new("a", vec![10.0, 4.0, f32::INFINITY, 5.0]))
            .series(AreaSeries::new("b", vec![1.0, 6.0, 3.0, 1.0]));
        assert_eq!(area.bounds(), DataBounds::new(1.0, 2.0, 0.0, 10.0));

        let all_bad_area = AreaData::new(vec![f32::NAN, f32::INFINITY])
            .series(AreaSeries::new("a", vec![1.0, 2.0]));
        assert_eq!(all_bad_area.bounds(), DataBounds::default());
    }

    #[test]
    fn grid_radar_and_choropleth_skip_non_finite_values() {
        let heatmap = HeatmapData::new(2, 2, vec![f32::NAN, 2.0, f32::INFINITY, 8.0]);
        assert!((heatmap.min_value - 2.0).abs() <= f32::EPSILON);
        assert!((heatmap.max_value - 8.0).abs() <= f32::EPSILON);

        let contour = ContourData::new(2, 2, vec![f32::NAN, 2.0, f32::NEG_INFINITY, 10.0], 3);
        assert!((contour.min_value - 2.0).abs() <= f32::EPSILON);
        assert!((contour.max_value - 10.0).abs() <= f32::EPSILON);
        assert!(contour.levels.iter().all(|v| v.is_finite()));

        let radar =
            RadarData::new(3).series(RadarSeries::new("s", vec![f32::INFINITY, f32::NAN, 4.5]));
        assert!((radar.max_value - 4.5).abs() <= f32::EPSILON);

        let choropleth = ChoroplethData::new(vec![
            GeoPolygon::new(0, f32::INFINITY, vec![[f32::NAN, 1.0], [2.0, 3.0]]),
            GeoPolygon::new(
                1,
                12.0,
                vec![[1.0, 2.0], [3.0, 2.0], [2.0, 4.0], [f32::INFINITY, 0.0]],
            ),
        ]);
        assert!((choropleth.min_value - 12.0).abs() <= f32::EPSILON);
        assert!((choropleth.max_value - 12.0).abs() <= f32::EPSILON);
        assert_eq!(choropleth.bounds(), [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn gauge_data_new_clamps_out_of_range_and_non_finite_values() {
        let high = GaugeData::new(150.0, 0.0, 100.0);
        assert!((high.value - 100.0).abs() <= f32::EPSILON);
        assert!((high.normalized_value() - 1.0).abs() <= f32::EPSILON);

        let low = GaugeData::new(-25.0, 0.0, 100.0);
        assert!((low.value - 0.0).abs() <= f32::EPSILON);
        assert!((low.normalized_value() - 0.0).abs() <= f32::EPSILON);

        let pos_inf = GaugeData::new(f32::INFINITY, 10.0, 50.0);
        assert!((pos_inf.value - 50.0).abs() <= f32::EPSILON);

        let neg_inf = GaugeData::new(f32::NEG_INFINITY, 10.0, 50.0);
        assert!((neg_inf.value - 10.0).abs() <= f32::EPSILON);

        let nan = GaugeData::new(f32::NAN, 10.0, 50.0);
        assert!((nan.value - 10.0).abs() <= f32::EPSILON);

        let bad_bounds = GaugeData::new(50.0, 100.0, f32::NAN);
        assert!((bad_bounds.min_value - 0.0).abs() <= f32::EPSILON);
        assert!((bad_bounds.max_value - 1.0).abs() <= f32::EPSILON);
        assert!((bad_bounds.value - 1.0).abs() <= f32::EPSILON);

        let wide = GaugeData::new(0.0, -f32::MAX, f32::MAX);
        assert!(wide.normalized_value().is_finite());
    }

    #[test]
    fn gauge_data_try_new_validates_inputs() {
        let ok = GaugeData::try_new(50.0, 0.0, 100.0).expect("valid gauge should succeed");
        assert!((ok.value - 50.0).abs() <= f32::EPSILON);

        assert!(matches!(
            GaugeData::try_new(f32::NAN, 0.0, 100.0),
            Err(ChartParamError::NonFinite { param: "value", .. })
        ));
        assert!(matches!(
            GaugeData::try_new(f32::INFINITY, 0.0, 100.0),
            Err(ChartParamError::NonFinite { param: "value", .. })
        ));
        assert!(matches!(
            GaugeData::try_new(50.0, f32::NEG_INFINITY, 100.0),
            Err(ChartParamError::NonFinite { param: "min", .. })
        ));
        assert!(matches!(
            GaugeData::try_new(50.0, 0.0, f32::INFINITY),
            Err(ChartParamError::NonFinite { param: "max", .. })
        ));
        assert!(matches!(
            GaugeData::try_new(50.0, 100.0, 100.0),
            Err(ChartParamError::InvalidOrder {
                start: 100.0,
                end: 100.0
            })
        ));
        assert!(matches!(
            GaugeData::try_new(120.0, 0.0, 100.0),
            Err(ChartParamError::OutOfRange {
                param: "value",
                min: 0.0,
                max: 100.0,
                ..
            })
        ));
    }
}
