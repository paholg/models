//! The card box, from its parameters to its files, in brepkit: held to what
//! python/designs/card_box.py makes of the same box.

use generator::designs::card_box::CardBox;
use generator::{
    Draw, Error, Outputs, PROJECTS, Printer, Progress, Request, SurfacePattern, generate,
};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::{Value, json};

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
fn what_cant_be_a_box_names_the_measure() {
    for (params, field) in [
        (json!({"seam_drop": 0}), "seam_drop"),
        (json!({"lid_back_height": 5}), "lid_back_height"),
        (json!({"sleeve": [40, 92.5]}), "sleeve"),
        (json!({"magnets": {"cover": "thin"}}), "magnets.cover"),
    ] {
        match generate(&request(params, None), Brepkit::new, &|_| {}) {
            Err(Error::Invalid(invalid)) => assert_eq!(invalid.field, field),
            other => panic!("{field}: {:?}", other.map(|made| made.files.len())),
        }
    }
}

/// Each panel's volume, where it lies on the bed, and which way its first
/// layer's lines run: build123d's, for the default box.
#[test]
fn the_default_box_is_build123ds() {
    #[rustfmt::skip]
    let expect: [(&str, f64, Option<f64>, [f64; 6]); 10] = [
        ("front panel", 13086.433, Some(90.0), [0.3, 41.5, 0.0, 72.28, 103.28, 3.4]),
        ("back panel", 19104.793, Some(90.0), [77.88, 0.3, 0.0, 149.86, 87.08, 3.4]),
        ("left panel", 6223.933, Some(122.0054), [19.0, 108.88, 0.0, 103.28, 155.08, 2.04]),
        ("right panel", 6223.933, Some(57.9946), [108.88, 108.88, 0.0, 193.16, 155.08, 2.04]),
        ("floor panel", 6539.237, None, [0.3, 160.68, 0.0, 72.28, 206.88, 2.04]),
        ("lid front panel", 7912.447, Some(90.0), [0.3, 0.3, 0.0, 72.28, 39.0, 3.4]),
        ("lid back panel", 1894.087, Some(90.0), [77.88, 89.58, 0.0, 149.86, 103.28, 3.4]),
        ("lid left panel", 2123.935, Some(122.0054), [0.3, 108.88, 0.0, 39.0, 155.08, 2.04]),
        ("lid right panel", 2123.935, Some(57.9946), [173.16, 108.88, 0.0, 211.86, 155.08, 2.04]),
        ("top panel", 6539.237, Some(0.0), [77.88, 160.68, 0.0, 149.86, 206.88, 2.04]),
    ];
    let pieces = CardBox::default()
        .panels(&Draw::new(Brepkit::new()))
        .unwrap();
    assert_eq!(pieces.len(), expect.len());
    for (piece, (name, volume, lines, bounds)) in pieces.iter().zip(expect) {
        assert_eq!(piece.name, name);
        let printed = piece.solid.placed(&piece.place).unwrap().measure().unwrap();
        assert!(
            (printed.volume - volume).abs() < 1e-3,
            "{name}: {}",
            printed.volume
        );
        let [lo, hi] = printed.bounds;
        let got = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
        for (got, want) in got.iter().zip(bounds) {
            assert!(
                (got - want).abs() < 1e-4,
                "{name}: {got:?} isn't {bounds:?}"
            );
        }
        assert_eq!(piece.settings.solid_infill_direction, lines, "{name}");
        let pattern = if lines.is_some() {
            SurfacePattern::Monotonic
        } else {
            SurfacePattern::Concentric
        };
        assert_eq!(
            piece.settings.bottom_surface_pattern,
            Some(pattern),
            "{name}"
        );
    }
}

#[test]
fn it_generates_a_slicer_project_of_each_object_and_of_the_plates() {
    let mut request = request(Value::Null, None);
    request.want.orca = true;
    let made = generate(&request, Brepkit::new, &|_| {}).unwrap();
    let names: Vec<&str> = made.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        ["panels.step", "panels.3mf", "plates.3mf", "assembly.step"]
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

/// The fit tests' volumes and where they lie: build123d's, for the default
/// box.
#[test]
fn the_fit_tests_are_build123ds() {
    let draw = Draw::new(Brepkit::new());
    let card_box = CardBox::default();
    let seam = card_box.seam_test(&draw).unwrap();
    let magnets = card_box.magnet_test(&draw).unwrap();
    #[rustfmt::skip]
    let expect = [
        (&seam, "seam test", 8435.6465, [0.0, 1.0, 0.0, 130.0, 40.0, 3.4]),
        (&magnets, "magnet test", 1692.3742, [0.0, 0.0, 0.0, 71.4, 13.1, 3.4]),
    ];
    for (pieces, name, volume, bounds) in expect {
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].name, name);
        let drawn = pieces[0].solid.measure().unwrap();
        assert!(
            (drawn.volume - volume).abs() < 1e-3,
            "{name}: {}",
            drawn.volume
        );
        let [lo, hi] = drawn.bounds;
        let got = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
        for (got, want) in got.iter().zip(bounds) {
            assert!(
                (got - want).abs() < 1e-4,
                "{name}: {got:?} isn't {bounds:?}"
            );
        }
    }
}
