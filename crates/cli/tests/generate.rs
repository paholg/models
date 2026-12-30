//! Generating, of the card box: from a request to its files, in brepkit.

use std::collections::BTreeMap;

use generator::{Error, Outputs, PROJECTS, Printer, Progress, Request, generate};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::Value;

fn request(params: Value, only: Option<&[&str]>) -> Request<'static> {
    Request {
        project: *PROJECTS
            .iter()
            .find(|p| p.name() == "card-box")
            .expect("the card box is a project"),
        params,
        printer: Printer {
            toolheads: 4,
            bed: DVec3::splat(270.0),
            nozzle: 0.4,
            variants: 8,
        },
        only: only.map(|names| names.iter().map(|n| n.to_string()).collect()),
        want: Outputs {
            step: true,
            ..Outputs::default()
        },
        looks: Vec::new(),
        drawn: BTreeMap::new(),
    }
}

#[test]
fn it_generates_a_step_file_of_each() {
    let heard = std::sync::Mutex::new(Vec::new());
    let progress = |p| heard.lock().unwrap().push(p);
    let made = generate(&request(Value::Null, None), Brepkit::new, &progress).unwrap();
    let names: Vec<&str> = made.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["panels.step", "assembly.step"]);
    for file in &made.files {
        assert!(file.bytes.starts_with(b"ISO-10303-21"), "{}", file.name);
    }
    assert_eq!(made.tuning.len(), 4);
    let drawn = |name: &str| Progress::Drawn { name: name.into() };
    let heard = heard.into_inner().unwrap();
    assert!(heard.contains(&drawn("panels")));
    assert_eq!(heard.last(), Some(&drawn("assembly")));
}

#[test]
fn a_view_takes_its_objects_and_an_object_goes_alone() {
    let quiet = |_| {};
    let made = generate(
        &request(Value::Null, Some(&["panels"])),
        Brepkit::new,
        &quiet,
    );
    assert_eq!(made.unwrap().files.len(), 1);
    let made = generate(
        &request(Value::Null, Some(&["assembly"])),
        Brepkit::new,
        &quiet,
    );
    assert_eq!(made.unwrap().files.len(), 2);
    let made = generate(&request(Value::Null, Some(&["lid"])), Brepkit::new, &quiet);
    assert!(matches!(made, Err(Error::Unknown(name)) if name == "lid"));
}

#[test]
fn it_generates_a_slicer_project_of_each_object_and_of_the_plates() {
    let mut request = request(Value::Null, None);
    request.want.orca = true;
    let made = generate(&request, Brepkit::new, &|_| {}).unwrap();
    let names: Vec<&str> = made.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        ["panels.step", "panels.3mf", "all.3mf", "assembly.step"]
    );
    assert!(made.files[1].bytes.starts_with(b"PK"));
    assert!(made.warnings.is_empty(), "{:?}", made.warnings);
    // Without all that goes on them, no plates.
    request.only = Some(vec!["panels".into()]);
    assert_eq!(
        generate(&request, Brepkit::new, &|_| {})
            .unwrap()
            .files
            .len(),
        3
    );
}
