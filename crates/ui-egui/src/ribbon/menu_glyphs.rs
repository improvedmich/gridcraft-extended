//! Original miniature charts and shapes for ribbon menu rows; see ATTRIBUTION.md.

use egui::{Color32, Painter, Pos2, Rect, Response, Shape, Stroke, StrokeKind, Ui, pos2};
use gridcraft_engine::cmd::insert::chart_kind;
use gridcraft_engine::model::ChartKind;

use crate::theme::Tokens;
use crate::widgets::menu_icon_row;

pub(super) fn chart_type_row(ui: &mut Ui, label: &str, kind: &str, subtype: &str) -> Response {
    glyph_row(ui, label, 180.0, |g| g.chart(chart_kind(kind, subtype)))
}

pub(super) fn glyph_row(ui: &mut Ui, label: &str, width: f32, paint: impl FnOnce(&Glyph<'_>)) -> Response {
    let accent = if ui.is_enabled() { Some(Tokens::get(ui.ctx()).accent) } else { None };
    menu_icon_row(ui, label, width, |p, rect, ink| {
        paint(&Glyph { p, rect, ink, accent: accent.unwrap_or(ink) });
    })
}

/// A glyph's coordinates are on the menu icon's 20 × 20 design grid.
pub(super) struct Glyph<'a> {
    p: &'a Painter,
    rect: Rect,
    ink: Color32,
    accent: Color32,
}

type Point = (f32, f32);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grouping {
    Clustered,
    Stacked,
    Percent,
}

impl Glyph<'_> {
    fn point(&self, (x, y): Point) -> Pos2 {
        pos2(self.rect.left() + x * self.rect.width() / 20.0, self.rect.top() + y * self.rect.height() / 20.0)
    }

    fn line(&self, points: &[Point], color: Color32) {
        self.p.add(Shape::line(points.iter().map(|&p| self.point(p)).collect(), Stroke::new(1.25, color)));
    }

    fn polygon(&self, points: &[Point], color: Color32) {
        self.p.add(Shape::convex_polygon(points.iter().map(|&p| self.point(p)).collect(), color, Stroke::NONE));
    }

    fn rect(&self, a: Point, b: Point) -> Rect {
        Rect::from_two_pos(self.point(a), self.point(b))
    }

    fn fill(&self, a: Point, b: Point, color: Color32) {
        self.p.rect_filled(self.rect(a, b), 0.0, color);
    }

    fn outline(&self, a: Point, b: Point, rounding: f32) {
        self.p.rect_stroke(self.rect(a, b), rounding, Stroke::new(1.25, self.ink), StrokeKind::Inside);
    }

    fn dot(&self, point: Point, radius: f32, color: Color32) {
        self.p.circle_filled(self.point(point), radius, color);
    }

    fn ring(&self, point: Point, radius: f32, color: Color32) {
        self.p.circle_stroke(self.point(point), radius, Stroke::new(1.25, color));
    }

    fn chart(&self, kind: ChartKind) {
        use ChartKind::*;
        use Grouping::{Clustered, Percent, Stacked};
        match kind {
            ColumnClustered => self.columns(false, Clustered),
            ColumnStacked => self.columns(false, Stacked),
            ColumnStacked100 => self.columns(false, Percent),
            BarClustered => self.columns(true, Clustered),
            BarStacked => self.columns(true, Stacked),
            BarStacked100 => self.columns(true, Percent),
            Line => self.lines(Clustered, false),
            LineMarkers => self.lines(Clustered, true),
            LineStacked => self.lines(Stacked, false),
            LineStacked100 => self.lines(Percent, false),
            LineStacked100Markers => self.lines(Percent, true),
            Area => self.areas(Clustered),
            AreaStacked => self.areas(Stacked),
            AreaStacked100 => self.areas(Percent),
            Pie => self.sectors(0.0, 0.0),
            Doughnut => self.sectors(3.6, 0.0),
            Sunburst => self.sectors(1.5, 4.6),
            Scatter => self.scatter(false, false),
            ScatterLines => self.scatter(true, false),
            Bubble => self.scatter(false, true),
            Radar => self.radar(),
            Histogram => self.histogram(false),
            Pareto => self.histogram(true),
            BoxWhisker => self.stock(true),
            Stock => self.stock(false),
            Waterfall => self.waterfall(),
            Funnel => self.funnel(),
            Treemap => self.treemap(),
            Combo => self.combo(),
        }
    }

    fn columns(&self, horizontal: bool, group: Grouping) {
        // Swap the category and value directions without rotating the chart's baseline.
        let plot = |cat: f32, value: f32| if horizontal { (2.0 + value, cat) } else { (cat, 18.0 - value) };
        let bar = |cat, width, start, end, color| self.fill(plot(cat, start), plot(cat + width, end), color);
        self.line(&[plot(1.0, 0.0), plot(19.0, 0.0)], self.ink);
        for (cat, split, stack) in [(3.0, 5.0, 10.0), (8.0, 9.0, 14.0), (13.0, 7.0, 12.0)] {
            if group == Grouping::Clustered {
                bar(cat, 1.6, 0.0, split, self.accent);
                bar(cat + 2.2, 1.6, 0.0, stack - 3.0, self.ink);
            } else {
                bar(cat, 3.7, 0.0, split, self.accent);
                bar(cat, 3.7, split + 1.0, if group == Grouping::Percent { 15.0 } else { stack }, self.ink);
            }
        }
    }

    fn lines(&self, group: Grouping, markers: bool) {
        let line = |points: &[Point], color| {
            self.line(points, color);
            if markers {
                for &point in points {
                    self.dot(point, 1.5, color);
                }
            }
        };
        self.line(&[(2.0, 18.0), (18.0, 18.0)], self.ink);
        if group != Grouping::Clustered {
            let top = if group == Grouping::Percent { [3.0; 4] } else { [8.0, 4.0, 6.0, 2.0] };
            line(&[(3.0, top[0]), (8.0, top[1]), (12.0, top[2]), (17.0, top[3])], self.ink);
        }
        line(&[(3.0, 14.0), (8.0, 9.0), (12.0, 12.0), (17.0, 7.0)], self.accent);
    }

    fn areas(&self, group: Grouping) {
        let base = [(2.0, 12.0), (7.0, 8.0), (12.0, 13.0), (18.0, 10.0)];
        let upper = if group == Grouping::Percent { [3.0; 4] } else { [7.0, 3.0, 5.0, 2.0] };
        // Fill each interval separately so even a zigzag area consists of convex polygons.
        for (i, pair) in base.windows(2).enumerate() {
            let [(x0, y0), (x1, y1)] = [pair[0], pair[1]];
            self.polygon(&[(x0, y0), (x1, y1), (x1, 17.0), (x0, 17.0)], self.accent);
            if group != Grouping::Clustered {
                self.polygon(&[(x0, upper[i]), (x1, upper[i + 1]), (x1, y1 - 1.0), (x0, y0 - 1.0)], self.ink);
            }
        }
        self.line(&[(2.0, 18.0), (18.0, 18.0)], self.ink);
    }

    fn sectors(&self, hole: f32, inner_ring: f32) {
        // Tessellate each slice with short chords. Gaps preserve the dividers in monochrome.
        let ring = |inner, outer, slices: &[(f32, f32, Color32)]| {
            let point = |angle: f32, radius| (10.0 + radius * angle.cos(), 10.0 + radius * angle.sin());
            for &(start, end, color) in slices {
                let step = (end - start) / 8.0;
                for i in 0..8 {
                    let a = start + i as f32 * step;
                    let b = a + step;
                    if inner == 0.0 {
                        self.polygon(&[(10.0, 10.0), point(a, outer), point(b, outer)], color);
                    } else {
                        self.polygon(&[point(a, inner), point(a, outer), point(b, outer), point(b, inner)], color);
                    }
                }
            }
        };
        let slices = [(-1.48, 0.55, self.accent), (0.72, 2.5, self.ink), (2.67, 4.62, self.accent)];
        if inner_ring > 0.0 {
            ring(hole, inner_ring, &[(-1.48, 1.5, self.ink), (1.65, 4.62, self.accent)]);
            ring(inner_ring + 1.0, 8.0, &slices);
        } else {
            ring(hole, 8.0, &slices);
        }
    }

    fn scatter(&self, connect: bool, bubbles: bool) {
        self.line(&[(2.0, 3.0), (2.0, 18.0), (18.0, 18.0)], self.ink);
        let points = [(5.5, 13.5), (9.0, 6.0), (13.0, 11.5), (16.5, 5.5)];
        if connect {
            self.line(&points, self.accent);
        }
        for (point, radius) in points.into_iter().zip([1.5, 2.4, 3.0, 1.7]) {
            if bubbles {
                self.ring(point, radius, self.accent);
            } else {
                self.dot(point, 1.35, self.accent);
            }
        }
    }

    fn radar(&self) {
        self.line(&[(10.0, 2.0), (18.0, 8.0), (15.0, 17.0), (5.0, 17.0), (2.0, 8.0), (10.0, 2.0)], self.ink);
        self.line(&[(10.0, 5.0), (15.0, 9.0), (12.0, 13.0), (6.0, 15.0), (7.0, 9.0), (10.0, 5.0)], self.accent);
    }

    fn histogram(&self, pareto: bool) {
        let tops = if pareto { [6.5, 10.0, 12.0, 14.0] } else { [13.0, 8.0, 5.0, 11.0] };
        for (x, y) in [2.0, 6.0, 10.0, 14.0].into_iter().zip(tops) {
            self.fill((x, y), (x + 3.4, 18.0), self.accent);
        }
        if pareto {
            self.line(&[(3.0, 11.0), (8.0, 6.5), (13.0, 4.0), (18.0, 3.0)], self.ink);
        }
        self.line(&[(1.0, 18.0), (19.0, 18.0)], self.ink);
    }

    fn stock(&self, boxes: bool) {
        for (x, top, bottom) in [(5.5, 5.0, 17.0), (14.5, 2.0, 14.0)] {
            let box_top = top + 3.0;
            let box_bottom = bottom - 3.0;
            self.line(&[(x, top), (x, box_top)], self.ink);
            self.line(&[(x, box_bottom), (x, bottom)], self.ink);
            if boxes {
                self.outline((x - 3.0, box_top), (x + 3.0, box_bottom), 0.0);
                self.line(&[(x - 2.5, box_top + 2.4), (x + 2.5, box_top + 2.4)], self.accent);
                self.line(&[(x - 1.8, top), (x + 1.8, top)], self.ink);
                self.line(&[(x - 1.8, bottom), (x + 1.8, bottom)], self.ink);
            } else {
                self.fill((x - 1.6, box_top), (x + 1.6, box_bottom), if x < 10.0 { self.accent } else { self.ink });
            }
        }
    }

    fn waterfall(&self) {
        self.fill((2.0, 10.0), (5.0, 18.0), self.accent);
        self.fill((6.0, 4.0), (9.0, 10.0), self.accent);
        self.fill((10.0, 4.0), (13.0, 7.0), self.ink);
        self.fill((14.0, 7.0), (17.0, 18.0), self.accent);
        for (x, y) in [(5.0, 10.0), (9.0, 4.0), (13.0, 7.0)] {
            self.line(&[(x, y), (x + 1.0, y)], self.ink);
        }
        self.line(&[(1.0, 18.0), (19.0, 18.0)], self.ink);
    }

    fn funnel(&self) {
        for (x, y, taper, color) in [(2.0, 3.0, 1.7, self.accent), (4.3, 8.5, 1.7, self.ink), (6.6, 14.0, 1.5, self.accent)] {
            self.polygon(&[(x, y), (20.0 - x, y), (20.0 - x - taper, y + 4.0), (x + taper, y + 4.0)], color);
        }
    }

    fn treemap(&self) {
        self.fill((2.0, 3.0), (10.0, 17.0), self.accent);
        self.fill((11.0, 3.0), (18.0, 10.0), self.ink);
        self.fill((11.0, 11.0), (14.0, 17.0), self.ink);
        self.fill((15.0, 11.0), (18.0, 17.0), self.accent);
    }

    fn combo(&self) {
        for (x, top) in [(3.0, 11.0), (8.0, 9.0), (13.0, 12.0)] {
            self.fill((x, top), (x + 3.2, 18.0), self.accent);
        }
        self.line(&[(3.0, 8.0), (8.0, 4.0), (12.0, 6.0), (17.0, 2.0)], self.ink);
        self.line(&[(1.0, 18.0), (19.0, 18.0)], self.ink);
    }

    pub(super) fn shape(&self, kind: &str) {
        match kind {
            "rectangle" => self.outline((2.0, 4.5), (18.0, 15.5), 0.0),
            "roundedRectangle" => self.outline((2.0, 4.5), (18.0, 15.5), 4.0),
            "ellipse" => {
                self.p.add(Shape::ellipse_stroke(self.point((10.0, 10.0)), egui::vec2(7.0, 5.0), Stroke::new(1.25, self.ink)));
            }
            "triangle" => self.line(&[(3.0, 16.0), (10.0, 3.0), (17.0, 16.0), (3.0, 16.0)], self.ink),
            "line" => self.line(&[(3.0, 16.0), (17.0, 4.0)], self.ink),
            "arrow" => {
                self.line(&[(3.0, 16.0), (17.0, 4.0), (10.5, 4.5)], self.ink);
                self.line(&[(17.0, 4.0), (16.0, 10.5)], self.ink);
            }
            _ => {}
        }
    }

    pub(super) fn picture_in_cell(&self) {
        self.outline((2.0, 3.0), (18.0, 17.0), 0.0);
        self.line(&[(2.0, 7.0), (18.0, 7.0)], self.ink);
        self.line(&[(7.0, 3.0), (7.0, 17.0)], self.ink);
        self.dot((10.5, 9.7), 0.9, self.accent);
        self.polygon(&[(8.3, 15.0), (13.6, 10.5), (16.6, 15.0)], self.accent);
    }

    pub(super) fn win_loss(&self) {
        self.line(&[(1.0, 10.0), (19.0, 10.0)], self.ink);
        for (x, win) in [(2.0, true), (6.0, false), (10.0, true), (14.0, false)] {
            let (top, bottom) = if win { (4.0, 10.0) } else { (10.0, 16.0) };
            self.fill((x, top), (x + 3.0, bottom), if win { self.accent } else { self.ink });
        }
    }
}
