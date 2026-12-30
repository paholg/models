//! A form for parameters, from their JSON Schema. Its values are only those
//! that differ from their defaults, so that an address with them stays short,
//! and so that a default that changes in the code changes here too.

use dioxus::prelude::*;
use serde_json::{Map, Value, json};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};
use wire::Invalid;

use crate::js;

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    /// One of these.
    Options(Vec<Value>),
    Switch,
    Number {
        whole: bool,
        least: Option<f64>,
        most: Option<f64>,
    },
    Text,
    /// A list, or something that no simple field holds, as JSON.
    Json,
}

#[derive(Debug, Clone, PartialEq)]
struct Field {
    name: String,
    /// Its name and those of the groups it's in.
    path: Vec<String>,
    about: String,
    kind: Kind,
    default: Value,
}

#[derive(Debug, Clone, PartialEq)]
enum Entry {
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

fn kind(schema: &Value) -> Kind {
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
                kind: kind(&property),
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

impl Field {
    /// A value as the field shows it.
    fn shown(&self, value: &Value) -> String {
        match (&self.kind, value) {
            (Kind::Json | Kind::Options(_), value) => value.to_string(),
            (_, Value::Null) => String::new(),
            (_, Value::String(text)) => text.clone(),
            (_, value) => value.to_string(),
        }
    }

    /// What a person put in, or what is wrong with it.
    fn read(&self, text: &str) -> Result<Value, String> {
        match &self.kind {
            Kind::Switch => Ok(json!(text == "true")),
            Kind::Text => Ok(json!(text)),
            Kind::Options(_) | Kind::Json => {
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

    fn is_color(&self) -> bool {
        let text = self.default.as_str();
        self.kind == Kind::Text
            && (self.path.iter().any(|name| name.contains("color"))
                || text.is_some_and(|text| hex(text).is_some()))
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

    let commit = {
        let field = field.clone();
        use_callback(move |value: Value| {
            wrong.set(None);
            let mut all = values.peek().as_object().cloned().unwrap_or_default();
            set(
                &mut all,
                &field.path,
                (value != field.default).then_some(value),
            );
            onchange.call(Value::Object(all));
        })
    };
    let put_in = {
        let field = field.clone();
        move |event: FormEvent| match field.read(&event.value()) {
            Ok(value) => commit.call(value),
            Err(why) => wrong.set(Some(why)),
        }
    };
    let id = format!("{form}-{path}");
    let shown = field.shown(&value);
    let color = field
        .is_color()
        .then(|| hex(&shown).unwrap_or_else(|| "#cccccc".into()));
    let undo = {
        let default = field.default.clone();
        move |_| commit.call(default.clone())
    };
    let back = format!("Back to {}", field.default);
    rsx! {
        div { class: "field", class: if changed { "changed" },
            label { r#for: "{id}", "{field.name}" }
            div { class: "inputs",
                if let Some(color) = color {
                    input {
                        r#type: "color",
                        title: "Pick a color",
                        value: "{color}",
                        onchange: move |event| commit.call(json!(event.value())),
                    }
                }
                match &field.kind {
                    Kind::Options(options) => rsx! {
                        select { id: "{id}", value: "{shown}", onchange: put_in,
                            for option in options {
                                option { key: "{option}", value: "{option}", selected: *option == value,
                                    {option.as_str().map_or_else(|| option.to_string(), Into::into)}
                                }
                            }
                        }
                    },
                    Kind::Switch => rsx! {
                        input { id: "{id}", r#type: "checkbox", checked: value == true, onchange: put_in }
                    },
                    Kind::Number { whole, least, most } => rsx! {
                        input {
                            id: "{id}",
                            r#type: "number",
                            step: if *whole { "1" } else { "any" },
                            min: least.map(|x| x.to_string()),
                            max: most.map(|x| x.to_string()),
                            value: "{shown}",
                            onchange: put_in,
                        }
                    },
                    Kind::Text | Kind::Json => rsx! {
                        input { id: "{id}", r#type: "text", spellcheck: false, value: "{shown}", onchange: put_in }
                    },
                }
                button { r#type: "button", class: "undo", title: "{back}", aria_label: "{back}", onclick: undo, "↺" }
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
                "sleeve": {"type": "array", "default": [66.5, 92.0]},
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
        assert_eq!(stack.shown(&stack.default), "40");
        assert_eq!(stack.read("40.0").unwrap(), stack.default);
        let sleeve = field("sleeve");
        assert_eq!(sleeve.shown(&sleeve.default), "[66.5,92]");
        assert_eq!(sleeve.read("[66.5, 92.0]").unwrap(), sleeve.default);
    }

    #[test]
    fn what_can_not_be_is_turned_down() {
        assert!(field("stack").read("11").is_err());
        assert!(field("stack").read("").is_err());
        assert!(field("sleeve").read("[66.5,").is_err());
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
