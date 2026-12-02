//! End-to-end reactive tests verifying non-finite data updates never panic
//! and still render finite points through the chart canvas pipeline.

use hydrolysis_m3::Material3;
use waterui::ViewExt as _;
use waterui::graphics::color::Srgb;
use waterui::reactive::binding;
use waterui::theme::color::Accent;
use waterui_chart::{DataPoint, GaugeChart, GaugeData, GaugeRegion, LineChart};
use waterui_testing::{Snapshot, ui as test_ui};

const BACKDROP: Srgb = Srgb::BLACK;

fn non_black_pixel_count(snapshot: &Snapshot) -> usize {
    snapshot
        .rgba8()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] > 8 || px[1] > 8 || px[2] > 8)
        .count()
}

#[test]
fn reactive_line_chart_handles_inf_and_all_nan_updates_without_panicking() {
    let data = binding(vec![
        DataPoint::new(0.0, 10.0),
        DataPoint::new(1.0, f32::INFINITY),
        DataPoint::new(2.0, f32::NAN),
        DataPoint::new(3.0, 40.0),
    ]);
    let data_for_view = data.clone();
    let mut app = test_ui()
        .viewport(240, 180)
        .theme(Material3::defaults())
        .mount_offscreen(move || {
            LineChart::new(data_for_view.clone())
                .color(Srgb::from_hex("#22C55E"))
                .fill(0.3)
                .size(240.0, 180.0)
                .background(BACKDROP)
        });

    let initial = app.snapshot();
    assert!(
        non_black_pixel_count(&initial) > 50,
        "expected finite points in mixed series to draw"
    );

    data.set(vec![
        DataPoint::new(f32::NAN, f32::NAN),
        DataPoint::new(f32::INFINITY, f32::NEG_INFINITY),
    ]);
    let _all_non_finite = app.snapshot();

    data.set(vec![DataPoint::new(0.0, 20.0), DataPoint::new(1.0, 60.0)]);
    let recovered = app.snapshot();
    assert!(
        non_black_pixel_count(&recovered) > 50,
        "expected chart to recover and draw finite points after all-NaN update"
    );
}

#[test]
fn reactive_gauge_chart_clamps_non_finite_and_out_of_range_updates() {
    let gauge = binding(GaugeData::new(150.0, 0.0, 100.0).region(GaugeRegion::new(50.0, Accent)));
    let gauge_for_view = gauge.clone();
    let mut app = test_ui()
        .viewport(240, 180)
        .theme(Material3::defaults())
        .mount_offscreen(move || {
            GaugeChart::new(gauge_for_view.clone())
                .size(240.0, 180.0)
                .background(BACKDROP)
        });

    let clamped = app.snapshot();
    assert!(
        non_black_pixel_count(&clamped) > 50,
        "expected clamped gauge to render"
    );

    gauge.set(GaugeData::new(f32::NAN, f32::INFINITY, 0.0));
    let fallback = app.snapshot();
    assert!(
        non_black_pixel_count(&fallback) > 50,
        "expected gauge with non-finite inputs to render fallback arc"
    );
}
