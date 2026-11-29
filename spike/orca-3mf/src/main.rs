//! Writes the spike's projects to `out/`: one for each step of what the real
//! writer has to cover, and variants of the last that each leave something
//! out, to find what Orca can't do without. `verify.sh` slices them all.

mod orca;

use std::path::Path;

use orca::{Layout, Mesh, Meshes, Object, Part, Plate, Project, Setting, Transform, key, set};

/// The U1's bed.
const BED: [f64; 2] = [270.0, 270.0];

fn part(name: &str, size: [f32; 3], at: Transform, filament: u32) -> Part {
    Part {
        name: name.into(),
        mesh: Mesh::cuboid(size),
        transform: at,
        filament,
        settings: vec![],
    }
}

fn object(name: &str, x: f64, y: f64, parts: Vec<Part>) -> Object {
    Object {
        name: name.into(),
        parts,
        transform: Transform::translate(x, y, 0.0),
        settings: vec![],
    }
}

fn project(settings: Vec<Setting>, plates: Vec<Plate>) -> Project {
    Project {
        bed: BED,
        settings,
        plates,
    }
}

fn plate(name: &str, objects: Vec<Object>) -> Plate {
    Plate {
        name: name.into(),
        objects,
        pauses: vec![],
    }
}

/// A slab on filament 1, a block beside it on 2, and a bar on top on 3,
/// turned a quarter: it's drawn along x, and lies along y.
fn tile(name: &str, x: f64, y: f64) -> Object {
    object(
        name,
        x,
        y,
        vec![
            part("slab", [40.0, 20.0, 4.0], Transform::IDENTITY, 1),
            part(
                "block",
                [10.0, 20.0, 4.0],
                Transform::translate(40.0, 0.0, 0.0),
                2,
            ),
            part(
                "bar",
                [16.0, 4.0, 2.0],
                Transform::quarter_turn(22.0, 2.0, 4.0),
                3,
            ),
        ],
    )
}

/// A tile with settings of its own: the slab's bottom in rings, the block's
/// along y and solid all through, with four walls; and a brim round the lot.
fn tile_with_settings(name: &str, x: f64, y: f64) -> Object {
    let mut tile = tile(name, x, y);
    tile.parts[0].settings = vec![set(key::BOTTOM_SURFACE_PATTERN, "concentric")];
    tile.parts[1].settings = vec![
        set(key::BOTTOM_SURFACE_PATTERN, "monotonic"),
        set(key::SOLID_INFILL_DIRECTION, "90"),
        set(key::WALL_LOOPS, "4"),
        set(key::SPARSE_INFILL_DENSITY, "100%"),
    ];
    tile.settings = vec![
        set(key::BRIM_TYPE, "outer_only"),
        set(key::BRIM_WIDTH, "3"),
        set(key::WALL_GENERATOR, "classic"),
    ];
    tile
}

fn published() -> Vec<Setting> {
    vec![
        set(key::LAYER_HEIGHT, "0.12"),
        set(key::INITIAL_LAYER_PRINT_HEIGHT, "0.24"),
        set(key::INITIAL_LAYER_INFILL_SPEED, "33"),
        set(key::SKIRT_LOOPS, "0"),
    ]
}

/// Everything at once: three plates, the first with two objects and pauses.
fn everything() -> Project {
    let mut first = plate(
        "tiles & <pauses>",
        vec![
            tile_with_settings("tile with settings", 30.0, 30.0),
            tile("plain \"tile\" & <co>", 120.0, 150.0),
        ],
    );
    first.pauses = vec![1.2, 3.0];
    let mut block = object(
        "block",
        100.0,
        100.0,
        vec![part("block", [30.0, 30.0, 10.0], Transform::IDENTITY, 2)],
    );
    block.settings = vec![set(key::LAYER_HEIGHT, "0.28")];
    project(
        published(),
        vec![
            first,
            plate("second: block", vec![block]),
            plate("third: tile", vec![tile("third tile", 200.0, 40.0)]),
        ],
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("out");
    std::fs::create_dir_all(&out)?;
    let save = |name: &str, project: &Project, layout: &Layout| {
        let bytes = orca::write(project, layout)?;
        println!("{name}.3mf: {} bytes", bytes.len());
        std::fs::write(out.join(format!("{name}.3mf")), bytes)?;
        Ok::<(), Box<dyn std::error::Error>>(())
    };
    let default = Layout::default();
    let bare = Layout {
        published: false,
        ..Layout::default()
    };

    // The steps.
    let one = object(
        "box",
        125.0,
        125.0,
        vec![part("box", [20.0, 20.0, 5.0], Transform::IDENTITY, 1)],
    );
    save(
        "1-one-part",
        &project(vec![], vec![plate("", vec![one.clone()])]),
        &bare,
    )?;
    save(
        "2-parts",
        &project(vec![], vec![plate("", vec![tile("tile", 100.0, 100.0)])]),
        &bare,
    )?;
    save(
        "3-own-settings",
        &project(
            vec![],
            vec![plate("", vec![tile_with_settings("tile", 100.0, 100.0)])],
        ),
        &bare,
    )?;
    save(
        "4-published",
        &project(published(), vec![plate("", vec![one.clone()])]),
        &default,
    )?;
    let several = vec![
        tile("tile", 30.0, 30.0),
        tile("another tile", 120.0, 150.0),
        one.clone(),
    ];
    save(
        "5-named-plate",
        &project(published(), vec![plate("a named plate", several.clone())]),
        &default,
    )?;
    let mut paused = plate("paused", several);
    paused.pauses = vec![1.2, 3.0];
    save("6-pauses", &project(published(), vec![paused]), &default)?;
    save("7-plates", &everything(), &default)?;

    // What Orca makes of a mesh that's inside out.
    let mut inside_out = one.clone();
    inside_out.parts[0].mesh = inside_out.parts[0].mesh.clone().inside_out();
    save(
        "x-inside-out",
        &project(vec![], vec![plate("", vec![inside_out])]),
        &bare,
    )?;
    // And of a published project with no settings.
    save(
        "x-published-nothing",
        &project(vec![], vec![plate("named", vec![one.clone()])]),
        &default,
    )?;

    // And of one plate with nothing to say it's Orca's.
    save(
        "x-no-tags-one-plate",
        &project(
            published(),
            vec![plate(
                "a named plate",
                vec![
                    tile("tile", 30.0, 30.0),
                    tile("another tile", 120.0, 150.0),
                    one.clone(),
                ],
            )],
        ),
        &Layout {
            application: None,
            orca_version: None,
            version_3mf: false,
            ..default.clone()
        },
    )?;

    // Everything, each time with one thing different.
    let variants: Vec<(&str, Layout)> = vec![
        (
            "unshared",
            Layout {
                share_meshes: false,
                ..default.clone()
            },
        ),
        (
            "shared-uncentered",
            Layout {
                center_meshes: false,
                ..default.clone()
            },
        ),
        (
            "unshared-uncentered",
            Layout {
                center_meshes: false,
                share_meshes: false,
                ..default.clone()
            },
        ),
        (
            "split-unshared",
            Layout {
                meshes: Meshes::Split,
                share_meshes: false,
                ..default.clone()
            },
        ),
        (
            "split-restart-ids",
            Layout {
                meshes: Meshes::Split,
                share_meshes: false,
                restart_ids: true,
                ..default.clone()
            },
        ),
        (
            "split",
            Layout {
                meshes: Meshes::Split,
                ..default.clone()
            },
        ),
        (
            "as-orca",
            Layout {
                meshes: Meshes::Split,
                uuids: true,
                slice_info: true,
                filament_sequence: true,
                part_matrix: true,
                mesh_stat: true,
                ..default.clone()
            },
        ),
        (
            "no-application",
            Layout {
                application: None,
                ..default.clone()
            },
        ),
        (
            "no-orca-version",
            Layout {
                orca_version: None,
                ..default.clone()
            },
        ),
        (
            "application-orca",
            Layout {
                application: Some("OrcaSlicer-2.6.0-dev".into()),
                orca_version: None,
                ..default.clone()
            },
        ),
        (
            "no-tags",
            Layout {
                application: None,
                orca_version: None,
                version_3mf: false,
                ..default.clone()
            },
        ),
        (
            "no-tags-unpublished",
            Layout {
                application: None,
                orca_version: None,
                version_3mf: false,
                published: false,
                ..default.clone()
            },
        ),
        (
            "old-version",
            Layout {
                orca_version: Some("2.1.0".into()),
                ..default.clone()
            },
        ),
        (
            "new-version",
            Layout {
                orca_version: Some("9.9.0".into()),
                ..default.clone()
            },
        ),
        (
            "no-3mf-version",
            Layout {
                version_3mf: false,
                ..default.clone()
            },
        ),
        (
            "no-content-types",
            Layout {
                content_types: false,
                ..default.clone()
            },
        ),
        (
            "no-auto-drop",
            Layout {
                auto_drop: false,
                ..default.clone()
            },
        ),
        (
            "no-plates",
            Layout {
                plates: false,
                ..default.clone()
            },
        ),
        (
            "no-model-settings",
            Layout {
                model_settings: false,
                ..default.clone()
            },
        ),
        (
            "unpublished",
            Layout {
                published: false,
                ..default.clone()
            },
        ),
    ];
    for (name, layout) in variants {
        save(&format!("v-{name}"), &everything(), &layout)?;
    }
    Ok(())
}
