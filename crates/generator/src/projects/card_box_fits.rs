//! The fits of `designs::card_box`'s boxes, to try before printing one:
//! "seam" is the front wall across the seam, for the key's fit, and "magnets"
//! a strip of magnet pockets, each at three fits. Both print on one plate.
//!
//! They're a box's as it comes, so they hold for any box that leaves its
//! walls, key and magnets alone.

use std::rc::Rc;

use crate::designs::card_box::{BED_GAP, CardBox, to_print};
use crate::{Design, Invalid, Printer, Project};

pub struct CardBoxFits;

impl Project for CardBoxFits {
    type Params = CardBox;

    fn name(&self) -> &'static str {
        "card-box-fits"
    }

    fn description(&self) -> &'static str {
        "Tests of a card box's fits, to try before printing one: its seam's key, and its \
         magnets' pockets"
    }

    fn design(&self, params: &CardBox, _printer: &Printer) -> Result<Design, Invalid> {
        params.check()?;
        let card_box = Rc::new(params.clone());
        let (seam, magnets) = (card_box.clone(), card_box);
        Ok(Design {
            objects: vec![
                to_print(
                    "seam",
                    "The front wall across the seam, at three fits",
                    Box::new(move |draw| seam.seam_test(draw)),
                ),
                to_print(
                    "magnets",
                    "Magnet pockets at three crushes",
                    Box::new(move |draw| magnets.magnet_test(draw)),
                ),
            ],
            plates: vec![vec!["seam".into(), "magnets".into()]],
            // Room for their ears.
            plate_gap: BED_GAP,
            ..Design::default()
        })
    }
}
