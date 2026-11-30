//! Profiles from SVG: what its paths fill, by each one's fill rule.

use kurbo::{BezPath, Point};
use usvg::tiny_skia_path::PathSegment;
use usvg::{FillRule, Group, Node, Options, Tree};

use crate::Profile;
use crate::fill::{Rule, filled};

/// What an SVG's paths fill, as it reads: x to the right and y up, in its own
/// units.
///
/// A path's subpaths are taken not to cross each other. Strokes, clips and
/// text aren't read.
pub fn svg(text: &str) -> Result<Profile, String> {
    drawn(text, None)
}

/// The same, of the one path with this id.
pub fn svg_path(text: &str, id: &str) -> Result<Profile, String> {
    drawn(text, Some(id))
}

fn drawn(text: &str, id: Option<&str>) -> Result<Profile, String> {
    let tree = Tree::from_str(text, &Options::default()).map_err(|e| e.to_string())?;
    let mut paths = Vec::new();
    gather(tree.root(), id, &mut paths);
    filled(&paths)?.ok_or_else(|| "it has no filled paths".into())
}

/// Every filled path, or the one with this id, y up, and its rule.
fn gather(group: &Group, id: Option<&str>, paths: &mut Vec<(BezPath, Rule)>) {
    for node in group.children() {
        match node {
            Node::Group(inner) => gather(inner, id, paths),
            Node::Path(path) => {
                let Some(fill) = path.fill() else { continue };
                if !path.is_visible() || id.is_some_and(|id| path.id() != id) {
                    continue;
                }
                let by = path.abs_transform();
                let at = |p: usvg::tiny_skia_path::Point| {
                    let (x, y) = (f64::from(p.x), f64::from(p.y));
                    let (sx, kx, tx) = (f64::from(by.sx), f64::from(by.kx), f64::from(by.tx));
                    let (ky, sy, ty) = (f64::from(by.ky), f64::from(by.sy), f64::from(by.ty));
                    Point::new(sx * x + kx * y + tx, -(ky * x + sy * y + ty))
                };
                let mut whole = BezPath::new();
                for segment in path.data().segments() {
                    match segment {
                        PathSegment::MoveTo(p) => whole.move_to(at(p)),
                        PathSegment::LineTo(p) => whole.line_to(at(p)),
                        PathSegment::QuadTo(c, p) => whole.quad_to(at(c), at(p)),
                        PathSegment::CubicTo(a, b, p) => whole.curve_to(at(a), at(b), at(p)),
                        PathSegment::Close => whole.close_path(),
                    }
                }
                let rule = match fill.rule() {
                    FillRule::NonZero => Rule::NonZero,
                    FillRule::EvenOdd => Rule::EvenOdd,
                };
                paths.push((whole, rule));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::dvec2;

    use super::*;

    fn wrap(body: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">{body}</svg>"#)
    }

    #[test]
    fn a_square_with_a_hole_is_one_region() {
        // The hole wound the same way, which only even-odd leaves open.
        let d = "M0 0H10V10H0Z M2 2H8V8H2Z";
        let both = svg(&wrap(&format!(r#"<path fill-rule="evenodd" d="{d}"/>"#))).unwrap();
        assert_eq!(both.regions.len(), 1);
        assert_eq!(both.regions[0].holes.len(), 1);
        assert!((both.area().unwrap() - 64.0).abs() < 1e-9);
        let solid = svg(&wrap(&format!(r#"<path d="{d}"/>"#))).unwrap();
        assert_eq!(solid.regions[0].holes.len(), 0);
        assert!((solid.area().unwrap() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn it_reads_y_up_through_transforms() {
        let body = r#"<g transform="translate(10 20)"><path d="M0 0h4v2h-4z"/></g>"#;
        let [lo, hi] = svg(&wrap(body)).unwrap().bounds();
        assert_eq!((lo, hi), (dvec2(10.0, -22.0), dvec2(14.0, -20.0)));
    }

    #[test]
    fn an_island_in_a_hole_is_a_region_of_its_own() {
        let d = "M0 0H10V10H0Z M2 2V8H8V2Z M4 4H6V6H4Z";
        let got = svg(&wrap(&format!(r#"<path d="{d}"/>"#))).unwrap();
        assert_eq!(got.regions.len(), 2);
        assert!((got.area().unwrap() - 68.0).abs() < 1e-9);
    }

    #[test]
    fn what_fills_nothing_fails() {
        assert!(svg(&wrap(r#"<path fill="none" d="M0 0h4v2h-4z"/>"#)).is_err());
    }

    #[test]
    fn paths_over_each_other_are_made_one() {
        let over = r#"<path d="M0 0h4v4h-4z"/><path d="M1 1h4v4h-4z"/>"#;
        let got = svg(&wrap(over)).unwrap();
        assert_eq!(got.regions.len(), 1);
        assert!((got.area().unwrap() - 23.0).abs() < 1e-6);
        let apart = r#"<path d="M0 0h4v4h-4z"/><path d="M4 0h4v4h-4z"/>"#;
        assert_eq!(svg(&wrap(apart)).unwrap().regions.len(), 2);
    }
}
