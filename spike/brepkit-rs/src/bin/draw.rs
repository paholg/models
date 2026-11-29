//! Draws the default box, and writes its panels to out/panels.step: what a
//! change is rebuilt and run for.
//!
//!     cargo run --bin draw

use std::time::Instant;

use cardbox::{Args, CardBox, PANELS};

fn main() -> cardbox::Result<()> {
    let start = Instant::now();
    let mut b = CardBox::new(Args::default())?;
    let solids = PANELS.iter().map(|p| b.shell(p)).collect::<cardbox::Result<Vec<_>>>()?;
    let drawn = start.elapsed();
    let step = brepkit_io::step::write_step(&b.topo, &solids)?;
    std::fs::create_dir_all("out")?;
    std::fs::write("out/panels.step", step)?;
    println!("drawn in {drawn:.0?}, written in {:.0?}", start.elapsed() - drawn);
    Ok(())
}
