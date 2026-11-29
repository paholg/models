//! Draws the card box at each of a reference file's cases, and checks each
//! panel against build123d's.
//!
//!     cargo run --release --bin compare [../brepkit/out/reference-cases.json]

use std::time::Instant;

use brepkit_operations::boolean::mesh_fallback_count;
use brepkit_operations::measure::solid_volume;
use brepkit_operations::validate::validate_solid;
use cardbox::{Args, CardBox, PANELS};

fn main() -> cardbox::Result<()> {
    let path = std::env::args().nth(1).unwrap_or("../brepkit/out/reference.json".into());
    let reference: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let (mut bad, mut panels, mut boxes, mut seconds, mut theirs) = (0, 0, 0, 0.0, 0.0);
    for (name, case) in reference.as_object().ok_or("not an object")? {
        let args: Args = serde_json::from_value(case["args"].clone())?;
        if let Some(error) = case.get("error") {
            let ours = CardBox::new(args).err().unwrap_or("draws it");
            println!("{name}: build123d fails ({error}); here: {ours}");
            continue;
        }
        let start = Instant::now();
        let before = mesh_fallback_count();
        let mut b = CardBox::new(args)?;
        for panel in PANELS {
            panels += 1;
            let want = case["panels"][panel]["volume"].as_f64().ok_or("no volume")?;
            let said = match b.shell(panel) {
                Ok(solid) => {
                    let volume = solid_volume(&b.topo, solid, 0.01)?;
                    let valid = validate_solid(&b.topo, solid)?.is_valid();
                    if valid && ((volume - want) / want).abs() < 1e-6 {
                        continue;
                    }
                    format!("volume {volume:.3}, build123d {want:.3}, valid {valid}")
                }
                Err(e) => format!("{e}"),
            };
            bad += 1;
            println!("{name} {panel}: {said}");
        }
        if mesh_fallback_count() != before {
            bad += 1;
            println!("{name}: {} mesh fallbacks", mesh_fallback_count() - before);
        }
        boxes += 1;
        seconds += start.elapsed().as_secs_f64();
        theirs += case["seconds"].as_f64().unwrap_or(0.0);
    }
    let n = f64::from(boxes);
    println!(
        "{bad} of {panels} panels wrong, failed or approximated; {:.3} s a box, build123d {:.2} s",
        seconds / n,
        theirs / n
    );
    Ok(())
}
