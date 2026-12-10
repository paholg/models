//! Upright card box for The Fox in the Forest Deluxe: the 61 standard-size
//! cards in sleeves, standing on end, with the score tracker behind them, and
//! a lift-off lid held on by magnets.
//!
//! The box is `designs::card_box`'s, which has how it's made and printed.
//! This file is what goes in it, its colors, and its art: the fox in the
//! body's front, the forest entrance in its back, and the title in the lid's
//! top.
//!
//! "panels" is the whole box, every panel outside down. The view is the box
//! closed. `card_box_fits` has the tests of the key's and the magnets' fits,
//! to try before printing a box.

use std::rc::Rc;

use glam::{DVec2, dvec2};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::designs::card_box::{Art, CardBox, to_print};
use crate::{Design, Invalid, Printer, Profile, Project, SurfacePattern, View, svg};

// "Fox" by Caro Asercion, CC BY 3.0; its file has what was changed.
const FOX: &str = include_str!("../../../../games/fox-in-the-forest/fox.svg");
const FOREST: &str = include_str!("../../../../games/fox-in-the-forest/forest.svg");
// The title traced from the Deluxe box's front.
const LOGO: &str = include_str!("../../../../games/fox-in-the-forest/logo.svg");

/// What goes in the box, its colors, and where its art sits.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// A sleeved card at its largest: width, length.
    pub sleeve: [f64; 2],
    /// The sleeved cards' thickness, as they stand in a printed box.
    pub deck: f64,
    /// The score tracker's thickness, rupees and all.
    pub tracker: f64,
    pub box_color: String,
    pub art_color: String,
    /// The fox's height, in the body's front, below the seam.
    pub fox_height: f64,
    /// Its middle's height on the front.
    pub fox_z: f64,
    /// Its outline's center, right of the front's.
    pub fox_x: f64,
    /// Left clear around the forest, in the body's back: to the back's edges
    /// and the seam. 0 is full bleed.
    pub forest_margin: f64,
    /// The title's width, in the lid's top.
    pub logo_width: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            // Dragon Shield Matte standard sleeve, outside.
            sleeve: [66.5, 92.5],
            // 61 sleeved cards filled a 47 mm cavity, a little loose.
            // (Counted up at ~0.61 mm a card they'd be 37.5.)
            deck: 46.5,
            tracker: 9.2,
            box_color: "forestgreen".into(),
            art_color: "yellow".into(),
            fox_height: 50.0,
            fox_z: 30.0,
            // The fox's weight is ~0.9 mm left of its outline's center, and
            // it looked left of center in print.
            fox_x: 1.0,
            forest_margin: 2.0,
            logo_width: 60.0,
        }
    }
}

/// An SVG centered on the origin, scaled to `width` across and `height`
/// high: given one alone, it keeps its proportions.
fn sized(text: &str, width: Option<f64>, height: Option<f64>) -> Result<Profile, String> {
    let shape = svg(text)?;
    let [lo, hi] = shape.bounds();
    let size = hi - lo;
    let (across, up) = (width.map(|w| w / size.x), height.map(|h| h / size.y));
    let by = match (across, up) {
        (Some(x), Some(y)) => dvec2(x, y),
        (Some(s), None) | (None, Some(s)) => DVec2::splat(s),
        (None, None) => DVec2::ONE,
    };
    Ok(shape.moved(-(lo + hi) / 2.0).scaled(by))
}

pub struct FoxInTheForestBox;

impl Project for FoxInTheForestBox {
    type Params = Params;

    fn name(&self) -> &'static str {
        "fox-in-the-forest-box"
    }

    fn description(&self) -> &'static str {
        "A card box for The Fox in the Forest Deluxe and its score tracker, with the fox, the \
         forest and the title inlaid"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let wrong = |field: &str| {
            let field = field.to_string();
            move |why: String| Invalid { field, why }
        };
        for (field, value) in [
            ("fox_height", params.fox_height),
            ("logo_width", params.logo_width),
        ] {
            if value <= 0.0 {
                return Err(wrong(field)("it must be more than nothing".into()));
            }
        }
        let plain = CardBox {
            sleeve: params.sleeve,
            stack: params.deck + params.tracker,
            color: params.box_color.clone(),
            ..CardBox::default()
        };
        plain.check()?;
        let seam_back = plain.seam()[1];
        let margin = 2.0 * params.forest_margin;
        let room = dvec2(plain.size().x - margin, seam_back - margin);
        if room.min_element() <= 0.0 {
            return Err(wrong("forest_margin")(
                "it leaves the forest no room".into(),
            ));
        }
        let fox = sized(FOX, None, Some(params.fox_height))
            .map_err(wrong("fox_height"))?
            .moved(dvec2(params.fox_x, params.fox_z));
        let forest = sized(FOREST, Some(room.x), Some(room.y))
            .map_err(wrong("forest_margin"))?
            .moved(dvec2(0.0, seam_back / 2.0));
        let logo = sized(LOGO, Some(params.logo_width), None).map_err(wrong("logo_width"))?;
        let art = |name: &str, shape: Profile, pattern: Option<SurfacePattern>| {
            Art::builder()
                .name(name)
                .color(&params.art_color)
                .shape(shape)
                .maybe_pattern(pattern)
                .build()
        };
        let card_box = Rc::new(CardBox {
            front: vec![art("fox", fox, Some(SurfacePattern::OctagramSpiral))],
            back: vec![art(
                "forest",
                forest,
                Some(SurfacePattern::ArchimedeanChords),
            )],
            top: vec![art("logo", logo, None)],
            ..plain
        });
        let (panels, closed) = (card_box.clone(), card_box);
        Ok(Design {
            objects: vec![to_print(
                "panels",
                "Every panel outside down, and the art",
                Box::new(move |draw| panels.panels(draw)),
            )],
            views: vec![View {
                name: "assembly".into(),
                description: "Closed".into(),
                uses: vec!["panels".into()],
                arrange: Box::new(move |draw, objects| closed.closed(draw, &objects["panels"])),
            }],
            plates: vec![vec!["panels".into()]],
            ..Design::default()
        })
    }
}
