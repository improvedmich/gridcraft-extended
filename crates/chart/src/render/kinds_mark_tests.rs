use gridcraft_model::{Anchor, ChartKind, LegendPos, Series};

use crate::{ApproxMeasure, ChartLabels, DataMark, render_with_marks};

use super::*;

/// Synthetic chart data constructed in the test to exercise source indices and grouped values.
fn render_marks(kind: ChartKind, categories: &[&str], values: &[f64]) -> Vec<DataMark> {
    let chart = Chart {
        id: 1,
        kind,
        anchor: Anchor::default(),
        title: None,
        series: vec![Series { categories: Some("A1:A3".into()), ..Series::default() }],
        legend: LegendPos::None,
        data_labels: false,
        data_table: None,
        gridlines: false,
        style: 0,
        hole_size: 50,
        first_slice_angle: 0,
        x_title: None,
        y_title: None,
        source: None,
        by_rows: false,
        pivot: None,
    };
    let data = ChartData {
        categories: categories.iter().map(|c| (*c).into()).collect(),
        category_levels: vec![],
        palette: vec![],
        series: vec![SeriesData {
            name: "Sample".into(),
            values: values.iter().copied().map(Some).collect(),
            x: None,
            sizes: None,
            color: UP,
            kind,
            secondary: false,
            smooth: false,
            trendlines: vec![],
            number_format: "General".into(),
        }],
    };
    let mut marks = Vec::new();
    render_with_marks(&chart, &data, 440.0, 320.0, &ApproxMeasure, &ChartLabels::default(), (&mut marks, &|key| key));
    marks
}

#[test]
fn pareto_sort_keeps_source_for_singletons_but_not_group_totals() {
    let marks = render_marks(ChartKind::Pareto, &["West", "East", "East"], &[2.0, 1.0, 4.0]);
    let columns: Vec<_> = marks.iter().filter(|mark| matches!(mark.geometry, MarkGeometry::Rect(_))).collect();
    assert_eq!(columns.len(), 2);
    assert!(columns[0].summary.as_deref().is_some_and(|text| text.contains("East") && text.ends_with('5')));
    assert!(columns[1].summary.is_none());
    assert_eq!(columns[1].point, 0, "West retains its source position after sorting");
}

#[test]
fn waterfall_hover_reports_the_drawn_total_when_no_value_supplies_it() {
    for (categories, values) in [(&["Start", "Change"][..], &[6.0, -2.0][..]), (&["Start", "Change", "Total"][..], &[6.0, -2.0, 0.0][..])] {
        let marks = render_marks(ChartKind::Waterfall, categories, values);
        let summary = marks.last().and_then(|mark| mark.summary.as_deref());
        assert!(summary.is_some_and(|text| text.contains("Total") && text.ends_with('4')));
    }
}
