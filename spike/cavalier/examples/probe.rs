//! What cavalier_contours itself returns for outlines that share an edge,
//! with nothing of ours around it.
//!
//!     cargo run --release --example probe

use cavalier_contours::pline_closed;
use cavalier_contours::polyline::*;

fn show(name: &str, a: &Polyline<f64>, b: &Polyline<f64>, op: BooleanOp) {
    let r = a.boolean(b, op);
    println!("{name}: {:?} {:?}", op, r.result_info);
    for (sign, list) in [("+", &r.pos_plines), ("-", &r.neg_plines)] {
        for p in list {
            let v: Vec<String> = p
                .pline
                .iter_vertexes()
                .map(|v| format!("({}, {}, {:.4})", v.x, v.y, v.bulge))
                .collect();
            println!("  {sign} area {} [{}]", p.pline.area(), v.join(", "));
        }
    }
}

fn main() {
    let a = pline_closed![
        (0.0, 0.0, 0.0),
        (10.0, 0.0, 0.0),
        (10.0, 10.0, 0.0),
        (0.0, 10.0, 0.0)
    ];
    let b = pline_closed![
        (10.0, 0.0, 0.0),
        (20.0, 0.0, 0.0),
        (20.0, 10.0, 0.0),
        (10.0, 10.0, 0.0)
    ];
    let c = pline_closed![
        (10.0, 5.0, 0.0),
        (20.0, 5.0, 0.0),
        (20.0, 15.0, 0.0),
        (10.0, 15.0, 0.0)
    ];
    let d = pline_closed![
        (10.0, 2.0, 0.0),
        (20.0, 2.0, 0.0),
        (20.0, 8.0, 0.0),
        (10.0, 8.0, 0.0)
    ];
    for op in [BooleanOp::Or, BooleanOp::And, BooleanOp::Not] {
        show("squares side by side", &a, &b, op);
        show("squares side by side, shifted", &a, &c, op);
        show("square and a smaller on its side", &a, &d, op);
    }
}
