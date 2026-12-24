//! The AutoFilter value list scrolls with the pointer anywhere over it, not only over the values
//! themselves (issue #432): the list takes the menu's full width, so its scroll bar and wheel area do too.

use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, TouchPhase, pos2, vec2};
use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_engine::core::CellRef;
use gridcraft_ui_egui::{SheetApp, grid};
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

/// A1:A81 holds a header and 80 distinct values, with the AutoFilter's menu open on column A.
fn filter_menu_on_a_long_list() -> Harness {
    let mut session = Session::new();
    session.new_workbook();
    let mut values = vec![vec![json!("Code")]];
    values.extend((1..=80).map(|i| vec![json!(format!("ITEM-{i:03}"))]));
    session.execute("range.setValues", json!({"range": "A1", "values": values})).unwrap();
    session.execute("data.filter", json!({"range": "A1:A81"})).unwrap();
    let mut h = crate::common::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(session),
    );
    h.run_steps(4);
    let button = {
        let app = h.state();
        let sh = app.session.active().unwrap().wb.active().unwrap();
        let geo = grid::Geo::new(sh, app.grid.rect.unwrap(), app.view().scroll);
        grid::filter_button_rect(&geo, sh, CellRef::parse("A1").unwrap()).center()
    };
    h.input_mut().events.push(Event::PointerMoved(button));
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos: button, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(4);
    assert!(h.state().grid.filter_menu.is_some(), "the filter menu opens");
    h
}

#[test]
/// A wheel event over the menu's blank right area scrolls the value list.
fn filter_list_scrolls_with_the_pointer_right_of_the_values() {
    let mut h = filter_menu_on_a_long_list();
    let first = h.get_by_label("ITEM-001").rect();
    // The menu is 230 points wide; the value labels end well before this point.
    let pointer = pos2(first.left() + 200.0, first.center().y);
    h.input_mut().events.push(Event::PointerMoved(pointer));
    h.run_steps(2);
    h.input_mut().events.push(Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        source: egui::MouseWheelSource::Unknown,
        delta: vec2(0.0, -3.0),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(20);
    let now = h.query_by_label("ITEM-001").map(|n| n.rect().top());
    assert!(now.is_none_or(|y| y < first.top() - 20.0), "the wheel scrolls the list: ITEM-001 was at {}, now {now:?}", first.top());
}

#[test]
fn dragging_the_filter_corner_resizes_the_list_without_discarding_checks() {
    let mut h = filter_menu_on_a_long_list();
    let grip = |h: &Harness| h.get_by_label("Resize filter menu").rect().center();
    let start = grip(&h);
    let original_footer = h.get_by_label("Apply").rect();
    let original_list_top = h.get_by_label("ITEM-001").rect().top();
    let first = h.get_by_label("ITEM-001").rect().center();
    h.input_mut().events.push(Event::PointerMoved(first));
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos: first, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    assert!(!h.state().grid.filter_checks.as_ref().unwrap().iter().find(|c| c.label == "ITEM-001").unwrap().checked);
    let drag = |h: &mut Harness, from, to| {
        h.input_mut().events.push(Event::PointerMoved(from));
        h.run_steps(2);
        h.input_mut().events.push(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.run_steps(2);
        h.input_mut().events.push(Event::PointerMoved(to));
        h.run_steps(3);
        h.input_mut().events.push(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run_steps(3);
    };
    drag(&mut h, start, start + vec2(150.0, 90.0));
    assert!(h.state().grid.filter_menu.is_some());
    let enlarged = grip(&h);
    let enlarged_size = h.state().grid.filter_menu_size.unwrap();
    let enlarged_footer = h.get_by_label("Apply").rect();
    let enlarged_list_top = h.get_by_label("ITEM-001").rect().top();
    assert!(
        enlarged_footer.top() - enlarged_list_top > original_footer.top() - original_list_top + 50.0,
        "the value viewport must grow, not just the popup frame"
    );
    assert!((enlarged_footer.center().y - enlarged.y).abs() < 16.0, "the grip must stay in the footer row");
    let frame = h.ctx.memory(|m| m.area_rect(egui::Id::unique("filter_menu"))).unwrap();
    assert!(frame.bottom() - enlarged.y < 30.0, "no unused space beneath the footer: {frame:?}, grip {enlarged:?}");
    assert!(enlarged.x > start.x + 100.0 && enlarged.y > start.y + 50.0, "{start:?} -> {enlarged:?}");
    assert!(!h.state().grid.filter_checks.as_ref().unwrap().iter().find(|c| c.label == "ITEM-001").unwrap().checked);
    drag(&mut h, enlarged, enlarged - vec2(110.0, 70.0));
    let shrunk = grip(&h);
    let shrunk_size = h.state().grid.filter_menu_size.unwrap();
    let shrunk_footer = h.get_by_label("Apply").rect();
    assert!(shrunk_footer.top() - h.get_by_label("ITEM-001").rect().top() < enlarged_footer.top() - enlarged_list_top - 40.0);
    assert!(shrunk_size.x < enlarged_size.x - 70.0 && shrunk_size.y < enlarged_size.y - 40.0, "{enlarged_size:?} -> {shrunk_size:?}");
    assert!(shrunk.x < enlarged.x && shrunk.y < enlarged.y, "{enlarged:?} -> {shrunk:?}");
    assert!(h.query_by_label("Apply").is_some());
}
