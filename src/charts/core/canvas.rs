//! The canvas every chart is drawn on.
//!
//! A chart derives one [`Frame`] — the data, the geometry laid out for the
//! canvas's current size, and the hit geometry — as a signal of the data, the
//! viewport and the [`CanvasSize`] the canvas is laid out into. The canvas
//! closure, which runs once at mount, records the chart as keyed
//! sub-recordings over that signal, so a change updates operands in place
//! instead of recording again; pointer input and chart composition read the
//! same signal. A data change carrying an [`Animation`](waterui_animation::animation::Animation)
//! animates its live operands with that animation; an unanimated change applies
//! immediately.

extern crate alloc;

use nami::{Binding, Computed, Signal, SignalExt as _, binding};
use waterui_core::{
    AnyView, Environment, Metadata, Str,
    layout::{Point, Size},
};
use waterui_graphics::canvas::{Canvas, CanvasSize, Cx};
use waterui_interaction::event::{HoverEvent, OnEvent};
use waterui_interaction::gesture::{
    DragEvent, DragGesture, GestureObserver, GesturePhase, TapEvent, TapGesture,
};

pub(crate) use super::accessibility::{
    ChartAccessibilitySpec, format_area_datum, format_bubble, format_candle, format_depth_datum,
    format_grid_datum, format_point, format_radar_datum, format_region_datum, format_slice_datum,
    record_mark_accessibility, summarize_area, summarize_bubbles, summarize_candles,
    summarize_choropleth, summarize_contour, summarize_depth, summarize_gauge, summarize_heatmap,
    summarize_pie, summarize_points, summarize_radar,
};
pub(crate) use super::geometry::{
    area_bounds, area_geometry, bar_bounds, bar_geometry, bubble_bounds, bubble_geometry,
    candlestick_bounds, candlestick_geometry, choropleth_geometry, contour_geometry, depth_bounds,
    depth_geometry, gauge_geometry, heatmap_geometry, pie_geometry, point_bounds, point_geometry,
    radar_geometry,
};
pub(crate) use super::hit::{CartesianGeometry, HitGeometry};
pub(crate) use super::record::{
    record_area, record_bar, record_bubble, record_candlestick, record_choropleth, record_contour,
    record_depth, record_gauge, record_heatmap, record_line, record_pie, record_radar,
    record_scatter,
};
use super::{
    geometry::normalize_bounds,
    hit::{cartesian_x_from_point, cartesian_y_from_point, normalized_scalar_range},
};
use crate::{
    axes::ChartAxisFormats,
    composition::ChartComposition,
    data::DataBounds,
    interaction::{
        CartesianSelectionBindings, CartesianViewportBindings, ChartViewport, SelectionBindings,
    },
};

/// Everything a chart draws and answers input from, for one state of its
/// data, viewport and canvas size.
#[derive(Debug, Clone)]
pub(crate) struct Frame<D, G> {
    /// The data drawn.
    pub data: D,
    /// The geometry laid out for [`size`](Self::size), which also answers
    /// pointer input.
    pub geometry: G,
    /// The canvas's size the geometry is laid out for.
    pub size: Size,
}

/// A frame of a chart over a data window.
pub(crate) type CartesianFrame<D, T> = Frame<D, CartesianGeometry<T>>;

/// The chart's frame and plot area, as the signals chart composition lays
/// out against.
fn composition_frames<D: Clone + 'static, G: Clone + 'static>(
    frame: &Computed<Frame<D, G>>,
    plot_area: impl Fn(&G) -> ChartViewport + Clone + 'static,
) -> (Computed<ChartViewport>, Computed<ChartViewport>) {
    let chart_frame = frame
        .map(|frame| ChartViewport::new(0.0, 0.0, frame.size.width, frame.size.height))
        .computed();
    let plot_area = frame
        .map(move |frame| plot_area(&frame.geometry))
        .computed();
    (chart_frame, plot_area)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Internal builder consolidating Canvas creation, accessibility summary, mark elements, and lifecycle hooks"
)]
fn build_chart_canvas<D, G, T, F, M>(
    env: &Environment,
    data: &Computed<D>,
    frame: &Computed<Frame<D, G>>,
    size: CanvasSize,
    draw_chart: F,
    on_mount: M,
    selection: &SelectionBindings<T>,
    composition: &ChartComposition<T>,
    accessibility: ChartAccessibilitySpec<D, T>,
) -> AnyView
where
    D: Clone + 'static,
    G: HitGeometry<T>,
    T: Clone + PartialEq + 'static,
    F: Fn(&mut Cx, &Computed<Frame<D, G>>) + 'static,
    M: FnOnce(&mut Cx) + 'static,
{
    let formats = env.get::<ChartAxisFormats>().cloned().unwrap_or_default();
    let summary_value = {
        let formats = formats.clone();
        data.map(move |data| Some((accessibility.summarize)(&data, &formats)))
            .computed()
    };
    let mark_label = composition.accessibility_label();
    let selection = selection.clone();
    let frame = frame.clone();
    AnyView::new(
        Canvas::new(move |cx| {
            on_mount(cx);
            draw_chart(cx, &frame);
            if let Some(mark_label) = mark_label {
                record_mark_accessibility(
                    cx,
                    &frame,
                    mark_label,
                    &selection,
                    &formats,
                    accessibility.format_datum,
                );
            }
        })
        .sized_by(size)
        .offered_label(Str::from(accessibility.kind))
        .offered_value(summary_value),
    )
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::needless_pass_by_value,
    reason = "This internal adapter owns generic callbacks and bindings so they can move into Canvas' static event closures without extra type erasure"
)]
pub(crate) fn interactive_cartesian_signal_canvas<S, D, T, B, G, F>(
    env: &Environment,
    signal: S,
    bounds_of: B,
    build_geometry: G,
    draw_chart: F,
    mut selection: SelectionBindings<T>,
    cartesian_selection: CartesianSelectionBindings,
    cartesian_viewport: CartesianViewportBindings,
    composition: ChartComposition<T>,
    accessibility: ChartAccessibilitySpec<D, T>,
) -> impl waterui_core::View
where
    S: Signal<Output = D> + 'static,
    S::Guard: 'static,
    D: Clone + 'static,
    T: Clone + PartialEq + 'static,
    B: Fn(&D) -> DataBounds + Clone + 'static,
    G: Fn(Size, &D, DataBounds) -> CartesianGeometry<T> + Clone + 'static,
    F: Fn(&mut Cx, &Computed<CartesianFrame<D, T>>) + 'static,
{
    cartesian_selection.validate();
    cartesian_viewport.validate();
    if !composition.is_empty() {
        selection = selection.activate_proxy();
    }
    if selection.is_active() {
        selection = selection.persist_internal();
    }
    let x_range_start: Binding<Option<f32>> = binding(None);
    let y_range_start: Binding<Option<f32>> = binding(None);
    let size = CanvasSize::new();
    let data = Computed::new(signal);
    let base_bounds_signal = data
        .map(move |data| normalize_bounds(bounds_of(&data)))
        .computed();
    let frame = {
        data.zip(&base_bounds_signal)
            .zip(&cartesian_viewport.state_signal())
            .zip(&size.signal())
            .map(move |(((data, base_bounds), viewport_state), size)| {
                let visible_bounds =
                    CartesianViewportBindings::resolve_bounds(base_bounds, viewport_state);
                let geometry = build_geometry(size, &data, visible_bounds).within(base_bounds);
                Frame {
                    data,
                    geometry,
                    size,
                }
            })
            .computed()
    };
    let on_mount = {
        let cartesian_viewport = cartesian_viewport.clone();
        move |cx: &mut Cx| {
            if let Some(guard) = cartesian_viewport.watch_positions(&base_bounds_signal) {
                cx.keep(guard);
            }
        }
    };
    let mut canvas = build_chart_canvas(
        env,
        &data,
        &frame,
        size,
        draw_chart,
        on_mount,
        &selection,
        &composition,
        accessibility,
    );
    if selection.is_active() || cartesian_selection.is_active() {
        canvas = AnyView::new(Metadata::new(
            canvas,
            GestureObserver::new(TapGesture::new(), {
                let frame = frame.clone();
                let selection = selection.clone();
                let cartesian_selection = cartesian_selection.clone();
                move |tap: TapEvent| {
                    let location = tap.location();
                    let point = Point::new(location.x, location.y);
                    let Frame { geometry, .. } = frame.snapshot();
                    let hit = geometry.hit_test(point);
                    selection.set_focus(hit.clone());
                    selection.set_selected(hit);
                    if cartesian_selection.tracks_x_value() {
                        cartesian_selection
                            .set_x_value(cartesian_x_from_point(&geometry, point, false));
                    }
                    if cartesian_selection.tracks_y_value() {
                        cartesian_selection
                            .set_y_value(cartesian_y_from_point(&geometry, point, false));
                    }
                }
            }),
        ));
    }
    if selection.is_active()
        || cartesian_selection.is_active()
        || cartesian_viewport.allows_horizontal_drag()
        || cartesian_viewport.allows_vertical_drag()
    {
        canvas = AnyView::new(Metadata::new(
            canvas,
            GestureObserver::new(DragGesture::new(0.0), {
                let frame = frame.clone();
                let selection = selection.clone();
                let cartesian_selection = cartesian_selection;
                let cartesian_viewport = cartesian_viewport;
                let x_range_start = x_range_start;
                let y_range_start = y_range_start;
                move |drag_event: DragEvent| {
                    let handles_selection_drag = selection.is_active()
                        || cartesian_selection.is_active()
                        || (!cartesian_viewport.allows_horizontal_drag()
                            && !cartesian_viewport.allows_vertical_drag());
                    let Frame { geometry, .. } = frame.snapshot();
                    let location = drag_event.location();
                    let point = Point::new(location.x, location.y);

                    if handles_selection_drag {
                        match drag_event.phase() {
                            GesturePhase::Started => {
                                let hit = geometry.hit_test(point);
                                selection.set_focus(hit);
                                let start_point = Point::new(
                                    point.x - drag_event.translation().x,
                                    point.y - drag_event.translation().y,
                                );
                                if cartesian_selection.tracks_x_range() {
                                    if let Some(start) =
                                        cartesian_x_from_point(&geometry, start_point, true)
                                    {
                                        x_range_start.set(Some(start));
                                        if let Some(end) =
                                            cartesian_x_from_point(&geometry, point, true)
                                        {
                                            cartesian_selection.set_x_range(Some(
                                                normalized_scalar_range(start, end),
                                            ));
                                        }
                                    }
                                } else if cartesian_selection.tracks_x_value() {
                                    cartesian_selection.set_x_value(cartesian_x_from_point(
                                        &geometry, point, true,
                                    ));
                                }
                                if cartesian_selection.tracks_y_range() {
                                    if let Some(start) =
                                        cartesian_y_from_point(&geometry, start_point, true)
                                    {
                                        y_range_start.set(Some(start));
                                        if let Some(end) =
                                            cartesian_y_from_point(&geometry, point, true)
                                        {
                                            cartesian_selection.set_y_range(Some(
                                                normalized_scalar_range(start, end),
                                            ));
                                        }
                                    }
                                } else if cartesian_selection.tracks_y_value() {
                                    cartesian_selection.set_y_value(cartesian_y_from_point(
                                        &geometry, point, true,
                                    ));
                                }
                            }
                            GesturePhase::Updated => {
                                let hit = geometry.hit_test(point);
                                selection.set_focus(hit);
                                if cartesian_selection.tracks_x_range() {
                                    if let (Some(start), Some(end)) = (
                                        x_range_start.snapshot(),
                                        cartesian_x_from_point(&geometry, point, true),
                                    ) {
                                        cartesian_selection
                                            .set_x_range(Some(normalized_scalar_range(start, end)));
                                    }
                                } else if cartesian_selection.tracks_x_value() {
                                    cartesian_selection.set_x_value(cartesian_x_from_point(
                                        &geometry, point, true,
                                    ));
                                }
                                if cartesian_selection.tracks_y_range() {
                                    if let (Some(start), Some(end)) = (
                                        y_range_start.snapshot(),
                                        cartesian_y_from_point(&geometry, point, true),
                                    ) {
                                        cartesian_selection
                                            .set_y_range(Some(normalized_scalar_range(start, end)));
                                    }
                                } else if cartesian_selection.tracks_y_value() {
                                    cartesian_selection.set_y_value(cartesian_y_from_point(
                                        &geometry, point, true,
                                    ));
                                }
                            }
                            GesturePhase::Ended => {
                                let hit = geometry.hit_test(point);
                                selection.set_selected(hit);
                                selection.clear_focus();
                                if cartesian_selection.tracks_x_range() {
                                    if let (Some(start), Some(end)) = (
                                        x_range_start.snapshot(),
                                        cartesian_x_from_point(&geometry, point, true),
                                    ) {
                                        cartesian_selection
                                            .set_x_range(Some(normalized_scalar_range(start, end)));
                                    }
                                    x_range_start.set(None);
                                } else if cartesian_selection.tracks_x_value() {
                                    cartesian_selection.set_x_value(cartesian_x_from_point(
                                        &geometry, point, true,
                                    ));
                                }
                                if cartesian_selection.tracks_y_range() {
                                    if let (Some(start), Some(end)) = (
                                        y_range_start.snapshot(),
                                        cartesian_y_from_point(&geometry, point, true),
                                    ) {
                                        cartesian_selection
                                            .set_y_range(Some(normalized_scalar_range(start, end)));
                                    }
                                    y_range_start.set(None);
                                } else if cartesian_selection.tracks_y_value() {
                                    cartesian_selection.set_y_value(cartesian_y_from_point(
                                        &geometry, point, true,
                                    ));
                                }
                            }
                            GesturePhase::Cancelled => {
                                selection.clear_focus();
                                if cartesian_selection.tracks_x_range() {
                                    x_range_start.set(None);
                                }
                                if cartesian_selection.tracks_y_range() {
                                    y_range_start.set(None);
                                }
                            }
                        }
                        return;
                    }

                    let base_bounds = geometry.base_bounds;
                    let plot_viewport = geometry.viewport();
                    match drag_event.phase() {
                        GesturePhase::Started => {
                            selection.clear_focus();
                            if cartesian_viewport.allows_horizontal_drag() {
                                x_range_start.set(Some(geometry.bounds.min_x));
                            }
                            if cartesian_viewport.allows_vertical_drag() {
                                y_range_start.set(Some(geometry.bounds.min_y));
                            }
                        }
                        GesturePhase::Updated | GesturePhase::Ended => {
                            if cartesian_viewport.allows_horizontal_drag() {
                                if let Some(start) = x_range_start.snapshot() {
                                    let visible_width = geometry.bounds.width();
                                    let max_start =
                                        (base_bounds.max_x - visible_width).max(base_bounds.min_x);
                                    let candidate = (drag_event.translation().x
                                        / plot_viewport.width)
                                        .mul_add(-visible_width, start);
                                    let clamped = if max_start <= base_bounds.min_x {
                                        base_bounds.min_x
                                    } else {
                                        candidate.clamp(base_bounds.min_x, max_start)
                                    };
                                    cartesian_viewport.set_x_position(clamped);
                                }
                                if matches!(drag_event.phase(), GesturePhase::Ended) {
                                    x_range_start.set(None);
                                }
                            }
                            if cartesian_viewport.allows_vertical_drag() {
                                if let Some(start) = y_range_start.snapshot() {
                                    let visible_height = geometry.bounds.height();
                                    let max_start =
                                        (base_bounds.max_y - visible_height).max(base_bounds.min_y);
                                    let candidate = (drag_event.translation().y
                                        / plot_viewport.height)
                                        .mul_add(-visible_height, start);
                                    let clamped = if max_start <= base_bounds.min_y {
                                        base_bounds.min_y
                                    } else {
                                        candidate.clamp(base_bounds.min_y, max_start)
                                    };
                                    cartesian_viewport.set_y_position(clamped);
                                }
                                if matches!(drag_event.phase(), GesturePhase::Ended) {
                                    y_range_start.set(None);
                                }
                            }
                        }
                        GesturePhase::Cancelled => {
                            x_range_start.set(None);
                            y_range_start.set(None);
                        }
                    }
                }
            }),
        ));
    }
    let (chart_frame, plot_area_frame) =
        composition_frames(&frame, |geometry: &CartesianGeometry<T>| {
            geometry.viewport()
        });
    let canvas = hover_events(canvas, &frame, &selection);
    composition.apply(canvas, chart_frame, plot_area_frame, &selection)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "This internal adapter moves callback ownership into the canvas' static closure"
)]
pub(crate) fn interactive_signal_canvas<S, D, G, T, B, F>(
    env: &Environment,
    signal: S,
    build_geometry: B,
    draw_chart: F,
    mut selection: SelectionBindings<T>,
    composition: ChartComposition<T>,
    accessibility: ChartAccessibilitySpec<D, T>,
) -> impl waterui_core::View
where
    S: Signal<Output = D> + 'static,
    S::Guard: 'static,
    D: Clone + 'static,
    G: HitGeometry<T>,
    T: Clone + PartialEq + 'static,
    B: Fn(Size, &D) -> G + Clone + 'static,
    F: Fn(&mut Cx, &Computed<Frame<D, G>>) + 'static,
{
    if !composition.is_empty() {
        selection = selection.activate_proxy();
    }
    if selection.is_active() {
        selection = selection.persist_internal();
    }

    let size = CanvasSize::new();
    let data = Computed::new(signal);
    let frame = data
        .zip(&size.signal())
        .map(move |(data, size)| Frame {
            geometry: build_geometry(size, &data),
            data,
            size,
        })
        .computed();
    let mut canvas = build_chart_canvas(
        env,
        &data,
        &frame,
        size,
        draw_chart,
        |_| {},
        &selection,
        &composition,
        accessibility,
    );
    if selection.is_active() {
        canvas = AnyView::new(Metadata::new(
            canvas,
            GestureObserver::new(TapGesture::new(), {
                let frame = frame.clone();
                let selection = selection.clone();
                move |tap: TapEvent| {
                    let location = tap.location();
                    let hit = frame
                        .snapshot()
                        .geometry
                        .hit_test(Point::new(location.x, location.y));
                    selection.set_focus(hit.clone());
                    selection.set_selected(hit);
                }
            }),
        ));
        canvas = AnyView::new(Metadata::new(
            canvas,
            GestureObserver::new(DragGesture::new(0.0), {
                let frame = frame.clone();
                let selection = selection.clone();
                move |drag_event: DragEvent| {
                    let hit_at = || {
                        let location = drag_event.location();
                        frame
                            .snapshot()
                            .geometry
                            .hit_test(Point::new(location.x, location.y))
                    };
                    match drag_event.phase() {
                        GesturePhase::Started | GesturePhase::Updated => {
                            selection.set_focus(hit_at());
                        }
                        GesturePhase::Ended => {
                            selection.set_selected(hit_at());
                            selection.clear_focus();
                        }
                        GesturePhase::Cancelled => selection.clear_focus(),
                    }
                }
            }),
        ));
    }
    let (chart_frame, plot_area_frame) =
        composition_frames(&frame, |geometry: &G| geometry.viewport());
    let canvas = hover_events(canvas, &frame, &selection);
    composition.apply(canvas, chart_frame, plot_area_frame, &selection)
}

/// Adds hover tracking to `canvas`: the datum under the pointer is the
/// focus, and leaving the chart clears it.
fn hover_events<D, G, T>(
    canvas: AnyView,
    frame: &Computed<Frame<D, G>>,
    selection: &SelectionBindings<T>,
) -> AnyView
where
    D: Clone + 'static,
    G: HitGeometry<T>,
    T: Clone + PartialEq + 'static,
{
    if !selection.is_active() {
        return canvas;
    }
    let canvas = Metadata::new(
        canvas,
        OnEvent::hover_move({
            let frame = frame.clone();
            let selection = selection.clone();
            move |hover: HoverEvent| {
                let hit = frame.snapshot().geometry.hit_test(hover.location());
                selection.set_focus(hit);
            }
        }),
    );
    AnyView::new(Metadata::new(
        canvas,
        OnEvent::hover_exit({
            let selection = selection.clone();
            move || selection.clear_focus()
        }),
    ))
}
