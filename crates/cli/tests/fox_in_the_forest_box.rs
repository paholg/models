//! The Fox in the Forest box, in brepkit: held to what
//! games/fox-in-the-forest/box.py makes.

use generator::{Design, Draw, OrcaSettings, PROJECTS, Printer, SurfacePattern};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::Value;

/// How near the meshes the pieces are measured by keep to them.
const MESHED_WITHIN: f64 = 1e-4;

/// A piece's name, volume, bottom pattern and lines, and bounds on the bed.
type Piece = (&'static str, f64, SurfacePattern, Option<f64>, [f64; 6]);

fn design() -> Design {
    let project = PROJECTS
        .iter()
        .find(|p| p.name() == "fox-in-the-forest-box")
        .expect("it's a project");
    let printer = Printer {
        toolheads: 4,
        bed: DVec3::splat(270.0),
        nozzle: 0.4,
        variants: 8,
    };
    project.design(&Value::Null, &printer).unwrap()
}

/// Each piece's volume, its bottom's pattern and lines, and where it lies on
/// the bed: build123d's.
#[test]
fn the_box_is_build123ds() {
    use SurfacePattern::{ArchimedeanChords, Concentric, Monotonic, OctagramSpiral};
    #[rustfmt::skip]
    let expect: [Piece; 13] = [
        ("front panel", 12569.141, Monotonic, Some(90.0), [0.3, 41.5, 0.0, 72.28, 103.28, 3.4]),
        ("back panel", 17915.668, Monotonic, Some(90.0), [77.88, 0.3, 0.0, 149.86, 87.08, 3.4]),
        ("left panel", 8488.277, Monotonic, Some(114.1721), [19.0, 108.88, 0.0, 103.28, 170.78, 2.04]),
        ("right panel", 8488.277, Monotonic, Some(65.8279), [108.88, 108.88, 0.0, 193.16, 170.78, 2.04]),
        ("floor panel", 8811.743, Concentric, None, [0.3, 176.38, 0.0, 72.28, 238.28, 2.04]),
        ("fox", 517.261, OctagramSpiral, None, [15.9376, 48.58, 0.0, 58.6424, 98.58, 0.6]),
        ("forest", 1189.125, ArchimedeanChords, None, [79.58, 2.0, 0.0, 148.16, 82.58, 0.6]),
        ("lid front panel", 7912.447, Monotonic, Some(90.0), [0.3, 0.3, 0.0, 72.28, 39.0, 3.4]),
        ("lid back panel", 1894.087, Monotonic, Some(90.0), [77.88, 89.58, 0.0, 149.86, 103.28, 3.4]),
        ("lid left panel", 2928.442, Monotonic, Some(114.1721), [0.3, 108.88, 0.0, 39.0, 170.78, 2.04]),
        ("lid right panel", 2928.442, Monotonic, Some(65.8279), [173.16, 108.88, 0.0, 211.86, 170.78, 2.04]),
        ("top panel", 8593.277, Monotonic, Some(0.0), [77.88, 176.38, 0.0, 149.86, 238.28, 2.04]),
        ("logo", 218.328, Monotonic, Some(0.0), [83.87, 195.7268, 0.0, 143.87, 218.9332, 0.6]),
    ];
    let design = design();
    let pieces = (design.objects[0].draw)(&Draw::new(Brepkit::new())).unwrap();
    assert_eq!(pieces.len(), expect.len());
    let mut volumes = Vec::new();
    for (piece, (name, volume, pattern, lines, bounds)) in pieces.iter().zip(expect) {
        assert_eq!(piece.name, name);
        // By its mesh: brepkit takes minutes over the logo's exact volume.
        let placed = piece.solid.placed(&piece.place).unwrap();
        let printed = placed.mesh(MESHED_WITHIN).unwrap();
        // build123d's cuts lose a little of the front and the top to their
        // art: up to 0.14 mm³ of what was the panel is in neither.
        assert!(
            (printed.volume() - volume).abs() < 0.2,
            "{name}: {}",
            printed.volume()
        );
        volumes.push(printed.volume());
        let [lo, hi] = printed.bounds();
        let got = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
        for (got, want) in got.iter().zip(bounds) {
            assert!(
                (got - want).abs() < 1e-3,
                "{name}: {got:?} isn't {bounds:?}"
            );
        }
        let settings = OrcaSettings::builder()
            .bottom_surface_pattern(pattern)
            .maybe_solid_infill_direction(lines)
            .build();
        assert_eq!(piece.settings, settings, "{name}");
    }
    // Nothing of a panel is lost to its art: with it, it's the panel that
    // build123d draws before it cuts.
    for (panel, art, whole) in [(0, 5, 13086.433), (1, 6, 19104.793), (11, 12, 8811.7428)] {
        let both = volumes[panel] + volumes[art];
        assert!((both - whole).abs() < 0.02, "{}: {both}", expect[panel].0);
    }
    // The art is its panel's part in the slicer, and in its group.
    let of = |name: &str| pieces.iter().find(|p| p.name == name).unwrap();
    assert_eq!(of("fox").orca_object, "front");
    assert_eq!(of("logo").parent, "lid/top");
    assert_eq!(of("top panel").parent, "lid/top");
}
