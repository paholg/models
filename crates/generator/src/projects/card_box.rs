//! A plain card box, to any deck's measure: `designs::card_box` has how it's
//! made and printed.

use std::rc::Rc;

use crate::designs::card_box::{CardBox as Params, to_print};
use crate::{Design, Invalid, Printer, Project, View};

pub struct CardBox;

impl Project for CardBox {
    type Params = Params;

    fn name(&self) -> &'static str {
        "card-box"
    }

    fn description(&self) -> &'static str {
        "An upright box for a deck of cards standing on end, with a lift-off lid held on by \
         magnets"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        params.check()?;
        let card_box = Rc::new(params.clone());
        let (panels, closed) = (card_box.clone(), card_box);
        Ok(Design {
            objects: vec![to_print(
                "panels",
                "Every panel, outside down",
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_cant_be_a_box_names_the_measure() {
        for (params, field) in [
            (json!({"seam_drop": 0}), "seam_drop"),
            (json!({"lid_back_height": 5}), "lid_back_height"),
            (json!({"sleeve": [40, 92.5]}), "sleeve"),
            (json!({"magnets": {"cover": "thin"}}), "magnets.cover"),
        ] {
            let wrong = crate::DynProject::design(&CardBox, &params, &Printer::u1());
            assert_eq!(wrong.err().unwrap().field, field);
        }
    }
}
