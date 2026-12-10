//! What a project is, to a front-end and to whoever writes one.

use schemars::{JsonSchema, Schema, schema_for};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{Design, Printer};

/// A parameter that can't be what it was given, or a set of them that can't
/// make the thing.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{field}: {why}")]
pub struct Invalid {
    /// Its path among the parameters, `magnets.cover` say, or none where no
    /// one parameter is at fault.
    pub field: String,
    pub why: String,
}

impl Invalid {
    /// Of no one parameter: they don't fit each other.
    pub fn together(why: impl Into<String>) -> Self {
        Self {
            field: String::new(),
            why: why.into(),
        }
    }
}

/// A project, as front-ends hold it: one list holds them all.
pub trait DynProject: Sync {
    /// What it's asked for by: `set/box`.
    fn name(&self) -> &'static str;

    /// Shown beside its name.
    fn description(&self) -> &'static str;

    /// Its parameters, as JSON Schema: names, kinds, ranges, defaults and
    /// descriptions, for a form or a `--help`.
    fn params(&self) -> Schema;

    /// What it makes of these parameters, for this printer, without drawing
    /// any of it: fast, so that a front-end can list a project's objects, or
    /// turn a form down, at once.
    fn design(&self, params: &Value, printer: &Printer) -> Result<Design, Invalid>;
}

/// A project, as it's written: with parameters of a type of its own. Each is
/// a [`DynProject`] by that.
pub trait Project: Sync {
    /// `#[serde(default, deny_unknown_fields)]`, so that a parameter left out
    /// is its default and one misspelt is an error. Their doc comments are
    /// what a front-end shows.
    type Params: Default + DeserializeOwned + JsonSchema;

    fn name(&self) -> &'static str;

    fn description(&self) -> &'static str;

    /// See [`DynProject::design`]. What the parameters' own ranges can't say,
    /// one not fitting another, is checked here.
    fn design(&self, params: &Self::Params, printer: &Printer) -> Result<Design, Invalid>;
}

impl<T: Project> DynProject for T {
    fn name(&self) -> &'static str {
        Project::name(self)
    }

    fn description(&self) -> &'static str {
        Project::description(self)
    }

    fn params(&self) -> Schema {
        schema_for!(T::Params)
    }

    fn design(&self, params: &Value, printer: &Printer) -> Result<Design, Invalid> {
        // No parameters at all is every default.
        let params = if params.is_null() {
            T::Params::default()
        } else {
            serde_path_to_error::deserialize(params).map_err(|e| Invalid {
                field: e.path().to_string(),
                why: e.inner().to_string(),
            })?
        };
        Project::design(self, &params, printer)
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use serde::Deserialize;
    use serde_json::json;

    use super::*;

    #[derive(Deserialize, JsonSchema)]
    #[serde(default, deny_unknown_fields)]
    struct Lid {
        /// How far it overlaps the box.
        overlap: f64,
    }

    impl Default for Lid {
        fn default() -> Self {
            Self { overlap: 3.0 }
        }
    }

    /// A box's parameters, one of them a struct of its own.
    #[derive(Deserialize, JsonSchema)]
    #[serde(default, deny_unknown_fields)]
    struct Params {
        /// The cards' thickness, together.
        #[schemars(range(min = 12.0, max = 110.0))]
        stack: f64,
        lid: Lid,
    }

    impl Default for Params {
        fn default() -> Self {
            Self {
                stack: 40.0,
                lid: Lid::default(),
            }
        }
    }

    struct Box;

    impl Project for Box {
        type Params = Params;

        fn name(&self) -> &'static str {
            "test/box"
        }

        fn description(&self) -> &'static str {
            "A box"
        }

        fn design(&self, params: &Params, _: &Printer) -> Result<Design, Invalid> {
            if params.lid.overlap > params.stack {
                return Err(Invalid::together("the lid overlaps more than the box"));
            }
            Ok(Design {
                plates: vec![vec![format!("{} {}", params.stack, params.lid.overlap)]],
                ..Design::default()
            })
        }
    }

    fn printer() -> Printer {
        Printer {
            toolheads: 4,
            bed: DVec3::new(270.0, 270.0, 270.0),
            nozzle: 0.4,
            variants: 8,
        }
    }

    /// What the box made of these, as it said in its plates.
    fn made(params: Value) -> Result<String, Invalid> {
        let project: &dyn DynProject = &Box;
        Ok(project.design(&params, &printer())?.plates[0][0].clone())
    }

    #[test]
    fn what_is_left_out_is_its_default() {
        assert_eq!(made(Value::Null).unwrap(), "40 3");
        assert_eq!(made(json!({})).unwrap(), "40 3");
        assert_eq!(made(json!({"stack": 20})).unwrap(), "20 3");
        assert_eq!(made(json!({"lid": {"overlap": 5}})).unwrap(), "40 5");
    }

    #[test]
    fn a_wrong_value_names_its_field() {
        let wrong = made(json!({"lid": {"overlap": "deep"}})).unwrap_err();
        assert_eq!(wrong.field, "lid.overlap");
        assert!(wrong.why.contains("expected f64"), "{}", wrong.why);
    }

    #[test]
    fn a_misspelt_parameter_is_an_error() {
        let wrong = made(json!({"lid": {"overlop": 5}})).unwrap_err();
        assert_eq!(wrong.field, "lid.overlop");
        assert!(
            wrong.why.contains("unknown field `overlop`"),
            "{}",
            wrong.why
        );
    }

    #[test]
    fn parameters_that_do_not_fit_each_other_name_none() {
        let wrong = made(json!({"stack": 12, "lid": {"overlap": 20}})).unwrap_err();
        assert_eq!(wrong.field, "");
    }

    #[test]
    fn the_schema_has_descriptions_defaults_and_ranges() {
        let schema = serde_json::to_value(DynProject::params(&Box)).unwrap();
        let stack = &schema["properties"]["stack"];
        assert_eq!(stack["description"], "The cards' thickness, together.");
        assert_eq!(stack["default"], 40.0);
        assert_eq!(stack["minimum"], 12.0);
        assert_eq!(stack["maximum"], 110.0);
        assert_eq!(schema["additionalProperties"], false);
    }
}
