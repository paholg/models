//! A diff, of the espresso tray: in brepkit, which cuts no piece from
//! itself changed but roughly.

use std::collections::BTreeMap;

use generator::{Compared, Draw, Kept, Outputs, PROJECTS, Printer, Request, diff, generate, kept};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::{Value, json};

/// The pieces of the tray's two halves, by object.
fn pieces(params: Value) -> BTreeMap<String, Vec<Kept>> {
    let request = Request {
        project: *PROJECTS
            .iter()
            .find(|p| p.name() == "espresso-tray")
            .expect("the espresso tray is a project"),
        params,
        printer: Printer {
            toolheads: 4,
            bed: DVec3::splat(270.0),
            nozzle: 0.4,
            variants: 8,
        },
        // Not the routing template, which changes with the pockets too.
        only: Some(vec!["left".into(), "right".into()]),
        want: Outputs {
            pieces: true,
            ..Outputs::default()
        },
        looks: Vec::new(),
        drawn: BTreeMap::new(),
    };
    let made = generate(&request, Brepkit::new, &|_| {}).unwrap();
    let object = |file: &generator::File| {
        let name = file.name.strip_suffix(".pieces")?;
        Some((name.to_string(), kept(&file.bytes).unwrap()))
    };
    made.files.iter().filter_map(object).collect()
}

#[test]
fn two_pockets_resized_are_cut_from_one_tray() {
    let old = pieces(Value::Null);
    // One wider and one narrower, where they are.
    let resized = json!({
        "tamper": {"diameter": 60.4, "depth": 5.0},
        "wdt_stand": {"diameter": 49.5, "depth": 7.5},
    });
    let mut new = pieces(resized);
    let compared: Vec<Compared> = old
        .into_iter()
        .map(|(name, old)| Compared {
            new: new.remove(&name).unwrap(),
            label: name,
            old,
        })
        .collect();
    let diffs = diff(&compared, &|| Draw::new(Brepkit::rough())).unwrap();
    // Not old and new, each whole: and only the half the pockets are in.
    assert_eq!(diffs.whole, [] as [String; 0]);
    let changed: Vec<_> = diffs
        .changed
        .iter()
        .map(|c| (&*c.label, &c.kinds))
        .collect();
    assert_eq!(changed, [("right", &vec!["added", "removed"])]);
    assert!(diffs.step.is_some());
}
