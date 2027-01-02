//! A form for parameters, from their JSON Schema. Its values are only those
//! that differ from their defaults, so that an address with them stays short,
//! and so that a default that changes in the code changes here too.

use dioxus::prelude::*;
use serde_json::{Map, Value, json};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};
use wire::Invalid;

use crate::js;
use crate::list::{ListEditor, Tuple};

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// One of these.
    Options(Vec<Value>),
    Switch,
    Number {
        whole: bool,
        least: Option<f64>,
        most: Option<f64>,
    },
    Text,
    List(Box<List>),
    /// Something with fields of its own, as an item of a list.
    Group(Vec<Entry>),
    /// Something that no other field holds, as JSON.
    Json,
}

/// What a list holds.
#[derive(Debug, Clone, PartialEq)]
pub struct List {
    pub item: Kind,
    /// How many items it may have.
    pub least: usize,
    pub most: Option<usize>,
    /// What an item is before a person sets it.
    fresh: Value,
}

impl List {
    /// Whether it always has the same number of items.
    fn is_fixed(&self) -> bool {
        self.most == Some(self.least)
    }

    /// An item to add after the last one. Text starts empty, and anything
    /// else as the last is, which is likelier to be right than a zero.
    pub fn another(&self, last: Option<&Value>) -> Value {
        match (&self.item, last) {
            (Kind::Text, _) | (_, None) => self.fresh.clone(),
            (_, Some(last)) => last.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    name: String,
    /// Its name and those of the groups it's in.
    path: Vec<String>,
    about: String,
    kind: Kind,
    default: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Field(Field),
    Group {
        name: String,
        about: String,
        entries: Vec<Entry>,
    },
}

/// Whole numbers without a fraction, as an address and a person have them.
fn tidy(value: &Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(x) if x.fract() == 0.0 && x.abs() < 1e15 => json!(x as i64),
            _ => value.clone(),
        },
        Value::Array(all) => all.iter().map(tidy).collect(),
        Value::Object(all) => {
            let all = all.iter().map(|(name, value)| (name.clone(), tidy(value)));
            Value::Object(all.collect())
        }
        _ => value.clone(),
    }
}

/// A schema with what it refers to in place.
fn resolved(schema: &Value, root: &Value) -> Value {
    let at = |path: &str| root.pointer(path.trim_start_matches('#'));
    let other = match (&schema["$ref"], &schema["allOf"]) {
        (Value::String(path), _) => at(path),
        (_, Value::Array(all)) if all.len() == 1 => all.first(),
        _ => None,
    };
    let Some(Value::Object(mut all)) = other.map(|other| resolved(other, root)) else {
        return schema.clone();
    };
    for (name, value) in schema.as_object().into_iter().flatten() {
        if name != "$ref" && name != "allOf" {
            all.insert(name.clone(), value.clone());
        }
    }
    Value::Object(all)
}

fn kind(schema: &Value, root: &Value) -> Kind {
    let options = match (&schema["enum"], &schema["oneOf"]) {
        (Value::Array(options), _) => options.clone(),
        (_, Value::Array(options)) => {
            let named = options.iter().filter_map(|option| option.get("const"));
            named.cloned().collect()
        }
        _ => Vec::new(),
    };
    if !options.is_empty() {
        return Kind::Options(options);
    }
    // One that may be left out also has the type "null".
    let named = match &schema["type"] {
        Value::Array(all) => all.iter().find(|one| *one != "null"),
        one => Some(one),
    };
    match named.and_then(Value::as_str) {
        Some("boolean") => Kind::Switch,
        Some("string") => Kind::Text,
        Some(number @ ("number" | "integer")) => Kind::Number {
            whole: number == "integer",
            least: schema["minimum"].as_f64(),
            most: schema["maximum"].as_f64(),
        },
        Some("array") if schema["items"].is_object() => {
            let item = resolved(&schema["items"], root);
            let count = |name: &str| schema[name].as_u64().map(|count| count as usize);
            let kind = kind(&item, root);
            Kind::List(Box::new(List {
                least: count("minItems").unwrap_or(0),
                most: count("maxItems"),
                fresh: item.get("default").map_or_else(|| kind.fresh(), tidy),
                item: kind,
            }))
        }
        _ if schema["properties"].is_object() => {
            Kind::Group(entries(schema, root, &[], &schema["default"]))
        }
        _ => Kind::Json,
    }
}

fn entries(schema: &Value, root: &Value, path: &[String], defaults: &Value) -> Vec<Entry> {
    let properties = schema["properties"].as_object();
    properties
        .into_iter()
        .flatten()
        .map(|(name, raw)| {
            let property = resolved(raw, root);
            let own = [
                raw.get("default"),
                defaults.get(name),
                property.get("default"),
            ];
            let default = own.into_iter().flatten().next().unwrap_or(&Value::Null);
            let path = [path, std::slice::from_ref(name)].concat();
            let about = property["description"].as_str().unwrap_or_default();
            let about = about.replace('\n', " ");
            let name = name.replace('_', " ");
            if property["properties"].is_object() {
                return Entry::Group {
                    name,
                    about,
                    entries: entries(&property, root, &path, default),
                };
            }
            Entry::Field(Field {
                name,
                path,
                about,
                kind: kind(&property, root),
                default: tidy(default),
            })
        })
        .collect()
}

fn get<'a>(values: &'a Value, path: &[String]) -> Option<&'a Value> {
    path.iter().try_fold(values, |at, name| at.get(name))
}

/// Sets a value, or takes it out, and with it any group that leaves empty.
fn set(values: &mut Map<String, Value>, path: &[String], value: Option<Value>) {
    match (path, value) {
        ([], _) => {}
        ([name], Some(value)) => {
            values.insert(name.clone(), value);
        }
        ([name], None) => {
            values.remove(name);
        }
        ([name, rest @ ..], value) => {
            let group = values.entry(name.clone()).or_insert_with(|| json!({}));
            if !group.is_object() {
                *group = json!({});
            }
            if let Some(group) = group.as_object_mut() {
                set(group, rest, value);
                if group.is_empty() {
                    values.remove(name);
                }
            }
        }
    }
}

impl Kind {
    /// A value as the field shows it.
    fn shown(&self, value: &Value) -> String {
        match (self, value) {
            (Kind::Json | Kind::Options(_), value) => value.to_string(),
            (_, Value::Null) => String::new(),
            (_, Value::String(text)) => text.clone(),
            (_, value) => value.to_string(),
        }
    }

    /// What a person put in, or what is wrong with it.
    fn read(&self, text: &str) -> Result<Value, String> {
        match self {
            Kind::Switch => Ok(json!(text == "true")),
            Kind::Text => Ok(json!(text)),
            Kind::Options(_) | Kind::Json | Kind::List(_) | Kind::Group(_) => {
                let value = serde_json::from_str(text).map_err(|e| e.to_string())?;
                Ok(tidy(&value))
            }
            Kind::Number { whole, least, most } => {
                let Ok(x) = text.trim().parse::<f64>() else {
                    return Err("A number is needed.".into());
                };
                if *whole && x.fract() != 0.0 {
                    return Err("A whole number is needed.".into());
                }
                if let Some(least) = least.filter(|least| x < *least) {
                    return Err(format!("It can’t be less than {least}."));
                }
                if let Some(most) = most.filter(|most| x > *most) {
                    return Err(format!("It can’t be more than {most}."));
                }
                Ok(tidy(&json!(x)))
            }
        }
    }

    /// A value to start from, for one that has no default.
    fn fresh(&self) -> Value {
        match self {
            Kind::Options(options) => options.first().cloned().unwrap_or_default(),
            Kind::Switch => json!(false),
            Kind::Number { least, .. } => tidy(&json!(least.unwrap_or(0.0))),
            Kind::Text => json!(""),
            Kind::List(list) => vec![list.fresh.clone(); list.least].into(),
            Kind::Group(entries) => {
                let mut all = Map::new();
                fill(entries, &mut all);
                Value::Object(all)
            }
            Kind::Json => Value::Null,
        }
    }

    /// Whether it needs more room than there is beside its name.
    fn is_wide(&self) -> bool {
        matches!(self, Kind::List(_) | Kind::Group(_))
    }
}

/// Sets the fields that have no default, which what reads them needs.
fn fill(entries: &[Entry], all: &mut Map<String, Value>) {
    for entry in entries {
        match entry {
            Entry::Field(field) if field.default.is_null() => {
                set(all, &field.path, Some(field.kind.fresh()));
            }
            Entry::Field(_) => {}
            Entry::Group { entries, .. } => fill(entries, all),
        }
    }
}

impl Field {
    /// Whether it is a color, or a list of them.
    fn is_color(&self) -> bool {
        let (text, default) = match &self.kind {
            Kind::List(list) => (list.item == Kind::Text, self.default.get(0)),
            kind => (*kind == Kind::Text, Some(&self.default)),
        };
        let default = default.and_then(Value::as_str);
        text && (self.path.iter().any(|name| name.contains("color"))
            || default.is_some_and(|default| hex(default).is_some()))
    }
}

/// A CSS color as `#rrggbb`, for a color picker, if it is one.
fn hex(color: &str) -> Option<String> {
    let canvas = js::window().document()?.create_element("canvas").ok()?;
    let canvas: HtmlCanvasElement = canvas.unchecked_into();
    let paint = canvas.get_context("2d").ok()??;
    let paint: CanvasRenderingContext2d = paint.unchecked_into();
    // Something that isn't a color leaves the one before.
    let read = |before: &str| {
        paint.set_fill_style_str(before);
        paint.set_fill_style_str(color);
        paint.fill_style().as_string()
    };
    let (one, other) = (read("#000001")?, read("#000002")?);
    (one == other && one.starts_with('#')).then_some(one)
}

/// Whether a form for `schema` has a field for a parameter, to show what is
/// wrong with the parameter at.
pub fn has(schema: &Value, path: &str) -> bool {
    fn any(entries: &[Entry], path: &str) -> bool {
        entries.iter().any(|entry| match entry {
            Entry::Field(field) => field.path.join(".") == path,
            Entry::Group { entries, .. } => any(entries, path),
        })
    }
    any(&entries(schema, schema, &[], &Value::Null), path)
}

/// Fields for what `schema` describes. `onchange` is given all the values that
/// differ from their defaults, whenever one changes.
#[component]
pub fn Form(
    /// What its fields' ids start with.
    name: String,
    schema: ReadSignal<Value>,
    values: ReadSignal<Value>,
    invalid: ReadSignal<Option<Invalid>>,
    onchange: Callback<Value>,
) -> Element {
    let all = use_memo(move || {
        let schema = schema.read();
        entries(&schema, &schema, &[], &Value::Null)
    });
    let all = all.read();
    if all.is_empty() {
        return rsx! {
            p { class: "quiet", "No parameters." }
        };
    }
    rsx! {
        form { autocomplete: "off", onsubmit: |event| event.prevent_default(),
            Entries { name, entries: all.clone(), values, invalid, onchange }
        }
    }
}

#[component]
fn Entries(
    name: String,
    entries: Vec<Entry>,
    values: ReadSignal<Value>,
    invalid: ReadSignal<Option<Invalid>>,
    onchange: Callback<Value>,
) -> Element {
    rsx! {
        for entry in entries {
            match entry {
                Entry::Field(field) => rsx! {
                    Input { key: "{field.path:?}", form: name.clone(), field, values, invalid, onchange }
                },
                Entry::Group { name: title, about, entries } => rsx! {
                    fieldset { key: "{title}", title: "{about}",
                        legend { "{title}" }
                        Entries { name: name.clone(), entries, values, invalid, onchange }
                    }
                },
            }
        }
    }
}

#[component]
fn Input(
    form: String,
    field: Field,
    values: ReadSignal<Value>,
    invalid: ReadSignal<Option<Invalid>>,
    onchange: Callback<Value>,
) -> Element {
    // What is wrong with what was put in, before the design sees it.
    let mut wrong = use_signal(|| None::<String>);
    let path = field.path.join(".");
    let value = values.with(|values| get(values, &field.path).map(tidy));
    let value = value.unwrap_or_else(|| field.default.clone());
    let changed = value != field.default;
    let refused = invalid.with(|invalid| {
        let own = invalid.as_ref().filter(|invalid| invalid.field == path);
        own.map(|invalid| invalid.why.clone())
    });
    let problem = wrong.read().clone().or(refused);

    let commit = use_callback({
        let field = field.clone();
        move |value: Value| {
            wrong.set(None);
            let mut all = values.peek().as_object().cloned().unwrap_or_default();
            set(
                &mut all,
                &field.path,
                (value != field.default).then_some(value),
            );
            onchange.call(Value::Object(all));
        }
    });
    let id = format!("{form}-{path}");
    let color = use_hook(|| field.is_color());
    let wide = field.kind.is_wide();
    let default = field.default.clone();
    let back = format!("Back to {default}");
    let undo = rsx! {
        button {
            r#type: "button",
            class: "undo",
            title: "{back}",
            aria_label: "{back}",
            onclick: move |_| commit.call(default.clone()),
            "↺"
        }
    };
    let editor = rsx! {
        Editor {
            id: "{id}",
            label: "{field.name}",
            kind: field.kind.clone(),
            color,
            lines: false,
            value,
            onchange: commit,
            onwrong: move |why| wrong.set(Some(why)),
        }
    };
    rsx! {
        div { class: "field", class: if changed { "changed" }, class: if wide { "wide" },
            if wide {
                span { class: "name", "{field.name}" }
                {undo}
                {editor}
            } else {
                label { class: "name", r#for: "{id}", "{field.name}" }
                div { class: "inputs",
                    {editor}
                    {undo}
                }
            }
            if !field.about.is_empty() {
                div { class: "about", "{field.about}" }
            }
            if let Some(problem) = problem {
                div { class: "problem", role: "alert", "{problem}" }
            }
        }
    }
}

/// Edits one value of any kind. `onchange` is given the whole value, and
/// `onwrong` why what was put in is none.
#[component]
pub fn Editor(
    id: String,
    label: String,
    kind: Kind,
    /// Whether it is a color, or holds colors.
    color: bool,
    /// Whether text may have several lines.
    lines: bool,
    value: Value,
    onchange: Callback<Value>,
    onwrong: Callback<String>,
) -> Element {
    let shown = kind.shown(&value);
    let put_in = {
        let kind = kind.clone();
        move |event: FormEvent| match kind.read(&event.value()) {
            Ok(value) => onchange.call(value),
            Err(why) => onwrong.call(why),
        }
    };
    match kind {
        Kind::List(list) if list.is_fixed() => rsx! {
            Tuple { id, label, list: *list, color, value, onchange, onwrong }
        },
        Kind::List(list) => rsx! {
            ListEditor { id, label, list: *list, color, value, onchange, onwrong }
        },
        Kind::Group(entries) => rsx! {
            Group { id, entries, value, onchange }
        },
        Kind::Options(options) => rsx! {
            select { id: "{id}", aria_label: "{label}", value: "{shown}", onchange: put_in,
                for option in options {
                    option { key: "{option}", value: "{option}", selected: option == value,
                        {option.as_str().map_or_else(|| option.to_string(), Into::into)}
                    }
                }
            }
        },
        Kind::Switch => rsx! {
            input { id: "{id}", aria_label: "{label}", r#type: "checkbox", checked: value == true, onchange: put_in }
        },
        Kind::Number { whole, least, most } => rsx! {
            input {
                id: "{id}",
                aria_label: "{label}",
                r#type: "number",
                step: if whole { "1" } else { "any" },
                min: least.map(|x| x.to_string()),
                max: most.map(|x| x.to_string()),
                value: "{shown}",
                onchange: put_in,
            }
        },
        Kind::Text if color => rsx! {
            input {
                r#type: "color",
                title: "Pick a color",
                value: hex(&shown).unwrap_or_else(|| "#cccccc".into()),
                onchange: move |event| onchange.call(json!(event.value())),
            }
            input { id: "{id}", aria_label: "{label}", r#type: "text", spellcheck: false, value: "{shown}", onchange: put_in }
        },
        Kind::Text if lines => rsx! {
            textarea {
                id: "{id}",
                aria_label: "{label}",
                rows: shown.split('\n').count().to_string(),
                spellcheck: false,
                value: "{shown}",
                onchange: put_in,
            }
        },
        Kind::Text | Kind::Json => rsx! {
            input { id: "{id}", aria_label: "{label}", r#type: "text", spellcheck: false, value: "{shown}", onchange: put_in }
        },
    }
}

/// The fields of a list's item that has several.
#[component]
fn Group(id: String, entries: Vec<Entry>, value: Value, onchange: Callback<Value>) -> Element {
    let values = use_memo(use_reactive(&value, |value| value));
    let invalid = use_signal(|| None);
    rsx! {
        div { class: "group-editor",
            Entries { name: id, entries, values, invalid, onchange }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box's, as schemars writes them: a group is a reference, and only the
    /// outer default has the group's values.
    fn schema() -> Value {
        json!({
            "properties": {
                "stack": {"type": "number", "default": 40.0, "minimum": 12.0},
                "lid": {"$ref": "#/$defs/Lid", "default": {"overlap": 3.5}},
                "sleeve": {"type": "array", "default": [66.5, 92.0], "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
                "names": {"type": "array", "default": ["One"], "items": {"type": "string"}},
                "lids": {"type": "array", "items": {"$ref": "#/$defs/Lid"}},
            },
            "$defs": {"Lid": {"properties": {"overlap": {"type": "number", "description": "How\nfar."}}}},
        })
    }

    fn fields() -> Vec<Field> {
        fn flat(entries: Vec<Entry>) -> Vec<Field> {
            let one = |entry| match entry {
                Entry::Field(field) => vec![field],
                Entry::Group { entries, .. } => flat(entries),
            };
            entries.into_iter().flat_map(one).collect()
        }
        let schema = schema();
        flat(entries(&schema, &schema, &[], &Value::Null))
    }

    fn field(path: &str) -> Field {
        let mut all = fields().into_iter();
        all.find(|field| field.path.join(".") == path).unwrap()
    }

    #[test]
    fn a_groups_fields_have_its_defaults() {
        let overlap = field("lid.overlap");
        assert_eq!(overlap.default, json!(3.5));
        assert_eq!(overlap.about, "How far.");
    }

    #[test]
    fn whole_numbers_are_shown_without_a_fraction() {
        let stack = field("stack");
        assert_eq!(stack.kind.shown(&stack.default), "40");
        assert_eq!(stack.kind.read("40.0").unwrap(), stack.default);
        let sleeve = field("sleeve");
        assert_eq!(sleeve.default.to_string(), "[66.5,92]");
    }

    #[test]
    fn what_can_not_be_is_turned_down() {
        assert!(field("stack").kind.read("11").is_err());
        assert!(field("stack").kind.read("").is_err());
        assert!(Kind::Json.read("[66.5,").is_err());
    }

    fn list(path: &str) -> List {
        match field(path).kind {
            Kind::List(list) => *list,
            other => panic!("{path} is {other:?}"),
        }
    }

    #[test]
    fn a_list_knows_what_it_holds() {
        assert!(list("sleeve").is_fixed());
        assert!(!list("names").is_fixed());
        assert_eq!(list("names").item, Kind::Text);
    }

    #[test]
    fn an_added_item_is_complete() {
        assert_eq!(list("names").another(Some(&json!("One"))), json!(""));
        let lids = list("lids");
        assert_eq!(lids.another(None), json!({"overlap": 0}));
        let last = json!({"overlap": 7});
        assert_eq!(lids.another(Some(&last)), last);
    }

    #[test]
    fn a_group_goes_with_its_last_value() {
        let mut values = Map::new();
        let path = field("lid.overlap").path;
        set(&mut values, &path, Some(json!(5)));
        assert_eq!(
            Value::Object(values.clone()),
            json!({"lid": {"overlap": 5}})
        );
        set(&mut values, &path, None);
        assert!(values.is_empty());
    }
}
