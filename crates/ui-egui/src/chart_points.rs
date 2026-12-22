//! Inspection of the individual data items drawn by a chart.

use egui::{EventFilter, Id, Key, Modifiers, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};
use gridcraft_chart::{ChartData, DataMark, MarkGeometry, format_number, series_value_source};
use gridcraft_engine::core::quote_sheet;
use gridcraft_engine::model::{Chart, Workbook};

use crate::i18n;
use crate::theme::Tokens;

const INSPECT_KEYS: EventFilter = EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: true };

struct Series {
    name: String,
    format: String,
    values: Vec<Option<f64>>,
    x: Option<Vec<Option<f64>>>,
    sizes: Option<Vec<Option<f64>>>,
}

#[derive(Default)]
pub(crate) struct ChartPoints {
    marks: Vec<DataMark>,
    categories: Vec<String>,
    series: Vec<Series>,
}

impl ChartPoints {
    pub(crate) fn new(marks: Vec<DataMark>, data: ChartData) -> Self {
        if marks.is_empty() {
            return Self::default();
        }
        let series =
            data.series.into_iter().map(|s| Series { name: s.name, format: s.number_format, values: s.values, x: s.x, sizes: s.sizes }).collect();
        Self { marks, categories: data.categories, series }
    }

    pub(crate) fn bytes(&self) -> usize {
        self.marks.capacity() * size_of::<DataMark>()
            + self
                .marks
                .iter()
                .map(|m| {
                    let geometry = match &m.geometry {
                        MarkGeometry::Polygon(pts) => pts.capacity() * size_of::<[f32; 2]>(),
                        _ => 0,
                    };
                    geometry + m.summary.as_ref().map_or(0, String::capacity)
                })
                .sum::<usize>()
            + self.categories.capacity() * size_of::<String>()
            + self.categories.iter().map(String::capacity).sum::<usize>()
            + self.series.capacity() * size_of::<Series>()
            + self
                .series
                .iter()
                .map(|s| {
                    let values = s.values.capacity() + s.x.as_ref().map_or(0, Vec::capacity) + s.sizes.as_ref().map_or(0, Vec::capacity);
                    s.name.capacity() + s.format.capacity() + values * size_of::<Option<f64>>()
                })
                .sum::<usize>()
    }

    fn details(&self, index: usize, chart: &Chart, wb: &Workbook, sheet: usize, lang: i18n::Language) -> Option<String> {
        let mark = self.marks.get(index)?;
        if let Some(summary) = &mark.summary {
            return Some(summary.clone());
        }
        let series = self.series.get(mark.series)?;
        let value = series.values.get(mark.point).copied().flatten()?;
        let category = self.categories.get(mark.point).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| (mark.point + 1).to_string());
        let mut text = format!(
            "{}: {}\n{} {category}\n{}: {}",
            lang.tr("Series"),
            series.name,
            lang.tr("Category:"),
            lang.tr("Value"),
            format_number(value, &series.format, None)
        );
        if let Some(x) = series.x.as_ref().and_then(|v| v.get(mark.point)).copied().flatten() {
            text.push_str(&format!("\n{}: {}", lang.tr("X"), format_number(x, "General", None)));
        }
        if let Some(size) = series.sizes.as_ref().and_then(|v| v.get(mark.point)).copied().flatten() {
            text.push_str(&format!("\n{}: {}", lang.tr("Bubble size"), format_number(size, "General", None)));
        }
        if let Some((source_sheet, cell)) = series_value_source(wb, sheet, chart, mark.series, mark.point)
            && let Some(source) = wb.sheet(source_sheet)
        {
            text.push_str(&format!("\n{}: {}!{cell}", lang.tr("Source"), quote_sheet(&source.name)));
        }
        Some(text)
    }
}

pub(crate) struct InspectChart<'a> {
    pub ui: &'a Ui,
    pub grid: &'a Response,
    pub painter: &'a Painter,
    pub chart: &'a Chart,
    pub points: &'a ChartPoints,
    pub workbook: &'a Workbook,
    pub sheet: usize,
    pub id: Id,
    /// Original drawing rectangle and its translated position on a right-to-left sheet.
    pub rect: Rect,
    pub screen_rect: Rect,
    pub zoom: f32,
    pub pointer: Option<Pos2>,
    pub selected: bool,
}

impl InspectChart<'_> {
    fn pos(&self, [x, y]: [f32; 2]) -> Pos2 {
        self.rect.min + vec2(x, y) * self.zoom
    }

    fn bounds(&self, geometry: &MarkGeometry) -> Rect {
        let bounds = match geometry {
            MarkGeometry::Rect([x, y, w, h]) => Rect::from_min_size(self.pos([*x, *y]), vec2(*w, *h) * self.zoom),
            MarkGeometry::Point { center, radius } => {
                Rect::from_center_size(self.pos(*center), egui::Vec2::splat(2.0 * (radius * self.zoom).max(4.0)))
            }
            MarkGeometry::Wedge { center, outer, .. } => Rect::from_center_size(self.pos(*center), egui::Vec2::splat(2.0 * outer * self.zoom)),
            MarkGeometry::Polygon(pts) => {
                let mut bounds = Rect::NOTHING;
                for &point in pts {
                    bounds.extend_with(self.pos(point));
                }
                bounds
            }
        };
        bounds.intersect(self.rect).intersect(self.painter.clip_rect())
    }

    fn hovered(&self, pointer: Pos2) -> Option<usize> {
        if !self.painter.clip_rect().contains(pointer) {
            return None;
        }
        let p = (pointer - self.rect.min) / self.zoom;
        let mut nearest = None;
        let mut best = 6.0 / self.zoom;
        for (index, mark) in self.points.marks.iter().enumerate().rev() {
            if mark.geometry.contains([p.x, p.y], 0.0) {
                return Some(index);
            }
            if let MarkGeometry::Point { center: [x, y], .. } = mark.geometry {
                let distance = (p.x - x).hypot(p.y - y);
                if distance < best {
                    best = distance;
                    nearest = Some(index);
                }
            }
        }
        nearest
    }

    fn highlight(&self, geometry: &MarkGeometry, rect: Rect, tokens: &Tokens) -> Rect {
        let outer = Stroke::new(3.0, tokens.sheet_control_text);
        let inner = Stroke::new(1.0, tokens.sheet_control_bg);
        match geometry {
            MarkGeometry::Rect(_) => {
                self.painter.rect_stroke(rect, 0.0, Stroke::new(2.0, tokens.sheet_control_text), StrokeKind::Outside);
                self.painter.rect_stroke(rect, 0.0, inner, StrokeKind::Inside);
            }
            MarkGeometry::Point { center, radius } => {
                let center = self.pos(*center);
                let radius = (radius * self.zoom).max(4.0);
                self.painter.circle_stroke(center, radius, outer);
                self.painter.circle_stroke(center, radius, inner);
            }
            MarkGeometry::Polygon(pts) => {
                let outline: Vec<_> = pts.iter().map(|&p| self.pos(p)).collect();
                self.painter.add(egui::Shape::closed_line(outline.clone(), outer));
                self.painter.add(egui::Shape::closed_line(outline, inner));
            }
            MarkGeometry::Wedge { center, outer: r, inner: hole, start, end } => {
                let sweep = end - start;
                let steps = ((sweep / 0.05).ceil() as usize).clamp(2, 400);
                let at = |a: f32, radius: f32| self.pos([center[0] + radius * a.sin(), center[1] - radius * a.cos()]);
                let arc = |i: usize, radius| at(start + sweep * i as f32 / steps as f32, radius);
                let mut outline: Vec<_> = (0..=steps).map(|i| arc(i, *r)).collect();
                if *hole > 0.0 {
                    outline.extend((0..=steps).rev().map(|i| arc(i, *hole)));
                } else {
                    outline.push(self.pos(*center));
                }
                self.painter.add(egui::Shape::closed_line(outline.clone(), outer));
                self.painter.add(egui::Shape::closed_line(outline, inner));
                let anchor = at(start + sweep / 2.0, (r + hole) / 2.0);
                return Rect::from_center_size(rect.clamp(anchor), egui::Vec2::splat(8.0));
            }
        }
        rect
    }

    pub(crate) fn show(&self, enter: &mut bool) {
        let marks = &self.points.marks;
        let Some(first) = marks.iter().position(|mark| self.bounds(&mark.geometry).is_positive()) else { return };
        let delta = self.screen_rect.min - self.rect.min;
        let surface = self.painter.clip_rect().intersect(self.rect).translate(delta);
        let response = self.ui.interact(surface, self.id, Sense::focusable_noninteractive());
        let lang = i18n::current(self.ui.ctx());
        let name = self.chart.title.as_deref().filter(|s| !s.is_empty()).unwrap_or(lang.tr("Chart data points"));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::GraphicsDocument, true, name));
        if *enter {
            self.ui.ctx().memory_mut(|m| m.request_focus_with_filter(response.id, INSPECT_KEYS));
            *enter = false;
        }

        let hovered = self.pointer.and_then(|p| self.hovered(p - delta));
        let pin_id = self.id.with("pinned_point");
        let key = |index: usize| (index, marks[index].series, marks[index].point);
        if self.grid.clicked_by(egui::PointerButton::Primary) {
            self.ui.data_mut(|d| {
                if let Some(index) = hovered {
                    d.insert_temp(pin_id, key(index));
                } else {
                    d.remove::<(usize, usize, usize)>(pin_id);
                }
            });
        }
        let focused = response.has_focus().then(|| self.keyboard_index(&response, first)).flatten();
        let pinned = if self.selected && self.grid.has_focus() {
            self.ui
                .data(|d| d.get_temp::<(usize, usize, usize)>(pin_id))
                .and_then(|saved| (saved.0 < marks.len() && key(saved.0) == saved).then_some(saved.0))
        } else {
            None
        };
        let Some(index) = focused.or(hovered).or(pinned) else { return };
        let Some(mark) = marks.get(index) else { return };
        let rect = self.bounds(&mark.geometry);
        if !rect.is_positive() {
            return;
        }
        let Some(details) = self.points.details(index, self.chart, self.workbook, self.sheet, lang) else { return };
        let tokens = Tokens::get(self.ui.ctx());
        let rect = self.highlight(&mark.geometry, rect, &tokens);
        let anchor = if focused.is_some() || hovered.is_none() { rect.translate(delta).into() } else { egui::PopupAnchor::Pointer };
        egui::Tooltip::always_open(self.ui.ctx().clone(), self.ui.layer_id(), self.id.with("point_tip"), anchor).show(|ui| {
            let label = ui.label(details);
            if focused.is_some() || pinned.is_some() {
                ui.ctx().accesskit_node_builder(label.id, |node| node.set_live(egui::accesskit::Live::Polite));
            }
        });
    }

    fn keyboard_index(&self, response: &Response, first: usize) -> Option<usize> {
        let ctx = self.ui.ctx();
        ctx.memory_mut(|m| m.set_focus_lock_filter(response.id, INSPECT_KEYS));
        let id = response.id.with("focused_point");
        let (exit, next, prev) = self.ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.consume_key(Modifiers::NONE, Key::ArrowRight) || i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowLeft) || i.consume_key(Modifiers::NONE, Key::ArrowUp),
            )
        });
        if exit {
            self.grid.request_focus();
            ctx.data_mut(|d| d.remove::<usize>(id));
            return None;
        }
        let marks = &self.points.marks;
        let visible = |mark: &DataMark| self.bounds(&mark.geometry).is_positive();
        let current = ctx.data(|d| d.get_temp::<usize>(id)).filter(|&i| marks.get(i).is_some_and(visible)).unwrap_or(first);
        let index = match (next, prev) {
            (true, false) => marks.iter().enumerate().skip(current + 1).find(|(_, mark)| visible(mark)),
            (false, true) => marks[..current].iter().enumerate().rev().find(|(_, mark)| visible(mark)),
            _ => None,
        }
        .map_or(current, |(i, _)| i);
        ctx.data_mut(|d| d.insert_temp(id, index));
        Some(index)
    }
}
