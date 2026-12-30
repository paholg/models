//! How a person finds the generator's projects: in categories, by the thing
//! that each is for.
//!
//! What the generator calls a project is one design here, because several can
//! be for one thing: a card game's box and its score tracker, say. This crate
//! depends on nothing, so that a page can list the designs before it has
//! loaded what draws them.

/// A kind of thing, with a page of its own.
#[derive(Debug, PartialEq)]
pub struct Category {
    /// Its part of an address.
    pub slug: &'static str,
    pub name: &'static str,
    pub projects: &'static [Project],
}

/// A thing that designs are for: a game, or a device.
#[derive(Debug, PartialEq)]
pub struct Project {
    pub slug: &'static str,
    pub name: &'static str,
    pub designs: &'static [Design],
}

/// One of the generator's projects.
#[derive(Debug, PartialEq)]
pub struct Design {
    pub slug: &'static str,
    pub name: &'static str,
    /// What the generator knows it by.
    pub generator: &'static str,
}

impl Category {
    pub fn find(slug: &str) -> Option<&'static Self> {
        CATEGORIES.iter().find(|category| category.slug == slug)
    }

    pub fn project(&self, slug: &str) -> Option<&'static Project> {
        self.projects.iter().find(|project| project.slug == slug)
    }
}

impl Project {
    pub fn design(&self, slug: &str) -> Option<&'static Design> {
        self.designs.iter().find(|design| design.slug == slug)
    }

    /// The design of a project that has no other: there is nothing to pick.
    pub fn only(&self) -> Option<&'static Design> {
        match self.designs {
            [only] => Some(only),
            _ => None,
        }
    }
}

const fn project(slug: &'static str, name: &'static str, designs: &'static [Design]) -> Project {
    Project {
        slug,
        name,
        designs,
    }
}

const fn design(slug: &'static str, name: &'static str, generator: &'static str) -> Design {
    Design {
        slug,
        name,
        generator,
    }
}

/// In the order they are listed in.
pub const CATEGORIES: &[Category] = &[
    Category {
        slug: "board-games",
        name: "Board Games",
        projects: &[
            project(
                "blood-on-the-clocktower",
                "Blood on the Clocktower",
                &[design("ghost", "Ghost", "blood-on-the-clocktower-ghost")],
            ),
            project(
                "card-box",
                "Card Box",
                &[
                    design("box", "Box", "card-box"),
                    design("fits", "Fit tests", "card-box-fits"),
                ],
            ),
            project(
                "feast-for-odin",
                "A Feast for Odin",
                &[design("insert", "Insert", "feast-for-odin")],
            ),
            project(
                "fox-in-the-forest",
                "Fox in the Forest",
                &[
                    design("box", "Card box", "fox-in-the-forest-box"),
                    design("score", "Score tracker", "fox-in-the-forest-score"),
                ],
            ),
            project("jenga", "Jenga", &[design("box", "Box", "jenga-box")]),
            project(
                "magic-octagon",
                "The Magic Octagon",
                &[
                    design("coin", "Coin", "magic-octagon-coin"),
                    design("coin-120", "Coin, in thirds", "magic-octagon-coin-120"),
                    design("gold", "Gold coin", "magic-octagon-gold"),
                    design("rotating", "Rotating coin", "magic-octagon-rotating"),
                ],
            ),
            project("set", "SET", &[design("box", "Card box", "set-box")]),
            project(
                "the-crew",
                "The Crew",
                &[
                    design("deep-sea", "Mission Deep Sea", "the-crew-deep-sea"),
                    design(
                        "journey",
                        "Journey to the Ends of the Earth",
                        "the-crew-journey",
                    ),
                ],
            ),
        ],
    },
    Category {
        slug: "home-devices",
        name: "Home Devices",
        projects: &[
            project(
                "dining-light",
                "Dining Light",
                &[design("louver", "Louver", "dining-light-louver")],
            ),
            project(
                "espresso",
                "Espresso Tools",
                &[design("tray", "Tray", "espresso-tray")],
            ),
            project(
                "paper-s3",
                "PaperS3",
                &[design("wallplate", "Wall plate", "paper-s3-wallplate")],
            ),
            project(
                "party-sign",
                "Party Sign",
                &[design("sign", "Sign", "party-sign")],
            ),
            project(
                "sendspin-audio",
                "Sendspin Audio",
                &[design("case", "Case", "sendspin-audio")],
            ),
            project(
                "sunlight-lamp",
                "Sunlight Lamp",
                &[design("mount", "Wall mount", "sunlight-lamp-mount")],
            ),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn unique(mut slugs: Vec<&str>) -> bool {
        let count = slugs.len();
        slugs.sort_unstable();
        slugs.dedup();
        slugs.len() == count
    }

    #[test]
    fn each_address_is_of_one_thing() {
        assert!(unique(CATEGORIES.iter().map(|c| c.slug).collect()));
        for category in CATEGORIES {
            assert!(unique(category.projects.iter().map(|p| p.slug).collect()));
            for project in category.projects {
                assert!(!project.designs.is_empty(), "{}", project.name);
                assert!(unique(project.designs.iter().map(|d| d.slug).collect()));
            }
        }
    }
}
