//! The part of a form that edits a list. It wraps whatever its items are: each
//! gets a handle to drag it by and a button to remove it.

use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::{Element as Node, HtmlElement};

use crate::form::{Editor, List};
use crate::js;

fn items(value: &Value) -> Vec<Value> {
    value.as_array().cloned().unwrap_or_default()
}

/// Moves one of some things to another place among them.
fn shifted<T>(all: &mut Vec<T>, from: usize, to: usize) {
    let one = all.remove(from);
    all.insert(to, one);
}

/// An item that is being dragged.
#[derive(Debug, Clone, PartialEq)]
struct Drag {
    from: usize,
    /// The place it would go to if it were dropped now.
    to: usize,
    /// How far down it was dragged, in pixels, and where that started.
    by: f64,
    start: f64,
    /// Each row's top and bottom when that started.
    rows: Vec<[f64; 2]>,
}

impl Drag {
    fn new(from: usize, start: f64, rows: Vec<[f64; 2]>) -> Self {
        Self {
            from,
            to: from,
            by: 0.0,
            start,
            rows,
        }
    }

    fn drag_to(&mut self, y: f64) {
        let middle = |[top, bottom]: [f64; 2]| f64::midpoint(top, bottom);
        self.by = y - self.start;
        let at = middle(self.rows[self.from]) + self.by;
        let others = self
            .rows
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.from);
        self.to = others.filter(|(_, row)| middle(**row) < at).count();
    }

    /// How far a row is from its place for now, in pixels: the others make
    /// room for the one that is dragged.
    fn offset(&self, row: usize) -> f64 {
        let Self { from, to, .. } = *self;
        let [top, bottom] = self.rows[from];
        let gap = match &self.rows[..] {
            [[_, end], [next, _], ..] => next - end,
            _ => 0.0,
        };
        let room = bottom - top + gap;
        if row == from {
            self.by
        } else if from < row && row <= to {
            -room
        } else if to <= row && row < from {
            room
        } else {
            0.0
        }
    }
}

/// Something to do to the items.
type Change = Box<dyn FnOnce(&mut Vec<Value>)>;

/// The items' identities, so that what a person is doing with one stays with
/// it when it moves.
#[derive(Default)]
struct Keys {
    all: Vec<u32>,
    made: u32,
}

impl Keys {
    /// As many as there are items, which also change from elsewhere.
    fn fit(&mut self, count: usize) -> Vec<u32> {
        self.all.truncate(count);
        while self.all.len() < count {
            self.all.push(self.made);
            self.made += 1;
        }
        self.all.clone()
    }
}

/// A list that always has the same number of items, whose places mean
/// something: a width and a height, say.
#[component]
pub fn Tuple(
    id: String,
    label: String,
    list: List,
    color: bool,
    value: Value,
    onchange: Callback<Value>,
    onwrong: Callback<String>,
) -> Element {
    let all = items(&value);
    rsx! {
        div { id: "{id}", class: "tuple", role: "group", aria_label: "{label}",
            for (i , item) in all.iter().cloned().enumerate() {
                div { key: "{i}", class: "inputs",
                    Editor {
                        id: "{id}.{i}",
                        label: "{label} {i + 1}",
                        kind: list.item.clone(),
                        color,
                        lines: false,
                        value: item,
                        onchange: {
                            let all = all.clone();
                            move |item| {
                                let mut all = all.clone();
                                all[i] = item;
                                onchange.call(Value::Array(all));
                            }
                        },
                        onwrong,
                    }
                }
            }
        }
    }
}

/// A list that items can be added to, removed from and moved in.
#[component]
pub fn ListEditor(
    id: String,
    label: String,
    list: List,
    color: bool,
    value: Value,
    onchange: Callback<Value>,
    onwrong: Callback<String>,
) -> Element {
    let mut drag = use_signal(|| None::<Drag>);
    let mut keys = use_hook(|| CopyValue::new(Keys::default()));
    // The id of what to focus once the list has changed.
    let mut focus = use_hook(|| CopyValue::new(None::<String>));
    use_effect(use_reactive(&value, move |_| {
        if let Some(id) = focus.take()
            && let Some(found) = js::window()
                .document()
                .and_then(|d| d.get_element_by_id(&id))
        {
            let _ = found.unchecked_into::<HtmlElement>().focus();
        }
    }));
    let all = items(&value);
    let count = all.len();

    let change = use_callback({
        let all = all.clone();
        move |how: Change| {
            let mut all = all.clone();
            how(&mut all);
            onchange.call(Value::Array(all));
        }
    });
    let shift = use_callback(move |(from, to): (usize, usize)| {
        shifted(&mut keys.write().all, from, to);
        change.call(Box::new(move |all| shifted(all, from, to)));
    });
    let add = {
        let (id, list) = (id.clone(), list.clone());
        move |_| {
            let list = list.clone();
            focus.set(Some(format!("{id}.{count}")));
            change.call(Box::new(move |all| all.push(list.another(all.last()))));
        }
    };
    let mut grab = move |event: PointerEvent, from: usize| {
        if event.trigger_button() != Some(MouseButton::Primary) {
            return;
        }
        let web = event.data().as_web_event();
        let Some(handle) = web.target().and_then(|t| t.dyn_into::<Node>().ok()) else {
            return;
        };
        let Some(rows) = handle.closest("ol").ok().flatten() else {
            return;
        };
        // The pointer stays the handle's until it goes up, wherever it is.
        let _ = handle.set_pointer_capture(web.pointer_id());
        let rows = rows.children();
        let rows = (0..rows.length()).filter_map(|i| rows.item(i));
        let rows = rows.map(|row| {
            let row = row.get_bounding_client_rect();
            [row.top(), row.bottom()]
        });
        let start = event.client_coordinates().y;
        drag.set(Some(Drag::new(from, start, rows.collect())));
    };
    let dragged = move |event: PointerEvent| {
        if let Some(drag) = &mut *drag.write() {
            drag.drag_to(event.client_coordinates().y);
        }
    };
    let drop = move |_| {
        // The list may have changed meanwhile, as when its code did.
        if let Some(Drag { from, to, rows, .. }) = drag.take()
            && from != to
            && rows.len() == count
        {
            shift.call((from, to));
        }
    };
    let keyed = {
        let id = id.clone();
        move |event: KeyboardEvent, from: usize| {
            let to = match event.key() {
                Key::ArrowUp => from.checked_sub(1),
                Key::ArrowDown => Some(from + 1).filter(|to| *to < count),
                _ => return,
            };
            event.prevent_default();
            if let Some(to) = to {
                focus.set(Some(format!("{id}.{to}.handle")));
                shift.call((from, to));
            }
        }
    };

    let rows = keys.write().fit(count);
    let now = drag.read().clone();
    let now = now.filter(|drag| drag.rows.len() == count);
    rsx! {
        div { id: "{id}", class: "list-editor", role: "group", aria_label: "{label}",
            ol { class: if now.is_some() { "dragging" },
                for (i , (item , key)) in all.into_iter().zip(rows).enumerate() {
                    li {
                        key: "{key}",
                        class: if now.as_ref().is_some_and(|drag| drag.from == i) { "dragged" },
                        transform: now.as_ref().map(|drag| format!("translateY({}px)", drag.offset(i))),
                        button {
                            id: "{id}.{i}.handle",
                            r#type: "button",
                            class: "handle",
                            title: "Drag to move, or press the up and down arrows",
                            aria_label: "Move {label} {i + 1}",
                            onpointerdown: move |event| grab(event, i),
                            onpointermove: dragged,
                            onpointerup: drop,
                            onpointercancel: move |_| drag.set(None),
                            onkeydown: {
                                let mut keyed = keyed.clone();
                                move |event| keyed(event, i)
                            },
                            svg { view_box: "0 0 10 16", width: "10", height: "16", fill: "currentColor",
                                for y in [3, 8, 13] {
                                    circle { cx: "2.5", cy: "{y}", r: "1.4" }
                                    circle { cx: "7.5", cy: "{y}", r: "1.4" }
                                }
                            }
                        }
                        div { class: "inputs",
                            Editor {
                                id: "{id}.{i}",
                                label: "{label} {i + 1}",
                                kind: list.item.clone(),
                                color,
                                lines: true,
                                value: item,
                                onchange: move |item| change.call(Box::new(move |all| all[i] = item)),
                                onwrong,
                            }
                        }
                        button {
                            r#type: "button",
                            class: "remove",
                            title: "Remove",
                            aria_label: "Remove {label} {i + 1}",
                            disabled: count <= list.least,
                            onclick: move |_| {
                                keys.write().all.remove(i);
                                change.call(Box::new(move |all| { all.remove(i); }));
                            },
                            svg {
                                view_box: "0 0 16 16",
                                width: "14",
                                height: "14",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "1.4",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                path { d: "M2.5 4.5h11M6 4.5v-2h4v2M4 4.5l.6 9h6.8l.6-9M6.7 7v4M9.3 7v4" }
                            }
                        }
                    }
                }
            }
            button {
                r#type: "button",
                class: "add",
                title: "Add",
                aria_label: "Add to {label}",
                disabled: list.most.is_some_and(|most| count >= most),
                onclick: add,
                "+"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows that are 20 high and 4 apart, the second twice as high.
    fn drag(from: usize, by: f64) -> Drag {
        let rows = vec![[0.0, 20.0], [24.0, 64.0], [68.0, 88.0]];
        let mut drag = Drag::new(from, 100.0, rows);
        drag.drag_to(100.0 + by);
        drag
    }

    #[test]
    fn an_item_goes_where_its_middle_passes_others() {
        assert_eq!(drag(0, 30.0).to, 0);
        assert_eq!(drag(0, 40.0).to, 1);
        assert_eq!(drag(0, 500.0).to, 2);
        assert_eq!(drag(2, -500.0).to, 0);
    }

    #[test]
    fn the_others_make_room() {
        let down = drag(0, 40.0);
        assert_eq!([0, 1, 2].map(|row| down.offset(row)), [40.0, -24.0, 0.0]);
        let up = drag(2, -500.0);
        assert_eq!([0, 1, 2].map(|row| up.offset(row)), [24.0, 24.0, -500.0]);
    }

    #[test]
    fn identities_follow_their_items() {
        let mut keys = Keys::default();
        assert_eq!(keys.fit(3), [0, 1, 2]);
        shifted(&mut keys.all, 0, 2);
        assert_eq!(keys.fit(3), [1, 2, 0]);
        keys.all.remove(1);
        // One that is added is none of those before.
        assert_eq!(keys.fit(3), [1, 0, 3]);
    }
}
