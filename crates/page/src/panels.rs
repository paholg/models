//! The panels around a studio's view.

use dioxus::prelude::*;
use glam::DVec3;
use viewer::{ISO, Section, Tool, mm};
use wire::Tuning;

use crate::engine::Engine;
use crate::js;
use crate::module::Trouble;
use crate::studio::{Against, Desk, Said};

/// What the design needs set by hand.
#[component]
pub fn TuningList() -> Element {
    let desk = use_context::<Desk>();
    let Some(session) = desk.session() else {
        return rsx! {};
    };
    let own = session
        .plan
        .objects
        .iter()
        .flat_map(|object| &object.tuning);
    let mut all: Vec<Tuning> = Vec::new();
    for one in session.plan.tuning.iter().chain(own) {
        if !all.contains(one) {
            all.push(one.clone());
        }
    }
    if all.is_empty() {
        return rsx! {};
    }
    rsx! {
        section { id: "tuning",
            h2 { "Set by hand before printing" }
            dl {
                for Tuning { name , value , why } in all {
                    dt { "{name} = {value}" }
                    dd { "{why}" }
                }
            }
        }
    }
}

/// What the pointer does, and where the pieces are seen from.
#[component]
pub fn Tools() -> Element {
    let desk = use_context::<Desk>();
    let mut viewer = desk.viewer;
    let tool = use_memo(move || viewer.read().tool());
    let exploded = use_memo(move || viewer.read().exploded());
    let tools = [
        (Tool::Select, "Select", "Pick pieces (S)"),
        (Tool::Move, "Move", "Move the picked pieces (G)"),
        (Tool::Turn, "Turn", "Turn the picked pieces (R)"),
        (
            Tool::Measure,
            "Measure",
            "Measure corners, edges and faces (M)",
        ),
    ];
    // Straight up or down, the view would have no way that is up.
    let sides = [
        ("Iso", ISO),
        ("Top", DVec3::new(0.0, -1e-4, 1.0)),
        ("Front", DVec3::NEG_Y),
        ("Right", DVec3::X),
        ("Bottom", DVec3::new(0.0, 1e-4, -1.0)),
    ];
    rsx! {
        div { id: "tools", role: "toolbar", aria_label: "View",
            span { role: "group", aria_label: "Tool",
                for (one , label , title) in tools {
                    button {
                        key: "{label}",
                        title,
                        aria_pressed: tool() == one,
                        onclick: move |_| viewer.write().use_tool(one),
                        "{label}"
                    }
                }
            }
            span { role: "group", aria_label: "View from",
                button { title: "Fit in view (F)", onclick: move |_| viewer.write().fit(None, false), "Fit" }
                for (label , from) in sides {
                    button { key: "{label}", onclick: move |_| viewer.write().fit(Some(from), false), "{label}" }
                }
            }
            label {
                "Explode"
                input {
                    id: "explode",
                    r#type: "range",
                    min: "0",
                    max: "1.5",
                    step: "0.01",
                    value: "{exploded}",
                    oninput: move |event| {
                        if let Ok(by) = event.value().parse() {
                            viewer.write().explode(by);
                        }
                    },
                }
            }
        }
    }
}

/// What is done with a file that is made.
#[derive(Debug, Clone, Copy, PartialEq)]
enum To {
    Orca,
    Disk,
    SolidCraft,
}

#[component]
pub fn Exports() -> Element {
    let desk = use_context::<Desk>();
    let mut said = use_signal(Said::default);
    let project = desk.design.generator;
    let start = use_callback(move |(file, to): (String, To)| {
        let Some(session) = desk.session() else {
            return;
        };
        // A window has to be opened at the click itself, before there is
        // anything to show in it.
        let tab = match to {
            To::SolidCraft => js::window().open_with_url("about:blank").ok().flatten(),
            _ => None,
        };
        said.set(Said::good(format!("Making {file}…")));
        spawn(async move {
            let making = async {
                let made = session.export(&file).await?;
                let bytes = &made.bytes;
                let done = match to {
                    To::Disk => {
                        js::download(&format!("{}-{file}", project.replace('/', "-")), bytes)?;
                        format!("Downloaded {file}.")
                    }
                    To::Orca => {
                        let path = Engine::save(project, &file, bytes, true).await?;
                        format!("Opened {path} in OrcaSlicer.")
                    }
                    To::SolidCraft => {
                        let path = Engine::save(project, &file, bytes, false).await?;
                        let tab = tab
                            .as_ref()
                            .ok_or_else(|| "The browser blocked its tab.".to_string())?;
                        let url = format!("solidcraft/?open={}", js::encoded(&format!("/{path}")));
                        // An address is relative to the tab's own page, which
                        // is blank.
                        let base = js::window().location().href().map_err(|e| js::said(&e))?;
                        let url =
                            web_sys::Url::new_with_base(&url, &base).map_err(|e| js::said(&e))?;
                        tab.location()
                            .set_href(&url.href())
                            .map_err(|e| js::said(&e))?;
                        format!("Opened {path} in SolidCraft.")
                    }
                };
                let lines = std::iter::once(done).chain(made.warnings);
                Ok::<_, Trouble>(lines.collect::<Vec<_>>().join("\n"))
            };
            match making.await {
                Ok(done) => said.set(Said::good(done)),
                Err(trouble) => {
                    if let Some(tab) = &tab {
                        let _ = tab.close();
                    }
                    said.set(Said::of(&trouble).unwrap_or_default());
                }
            }
        });
    });

    let shown = desk.shown.read();
    let session = desk.session();
    let (server, solidcraft) = match *desk.engine.server.read() {
        Some(server) => (true, server.solidcraft),
        None => (false, false),
    };
    let mut buttons: Vec<(String, String, String, To)> = Vec::new();
    if let (Some(session), Some(shown)) = (&session, &*shown) {
        let name = &shown.name;
        let mut files = Vec::new();
        if !session.plan.plates.is_empty() {
            files.push(("Plates".to_string(), "all.3mf".to_string()));
        }
        // A view isn't printed, but what it shows is.
        if !shown.is_view || files.is_empty() {
            let uses = session.uses(name).into_iter();
            files.extend(uses.map(|name| (name.clone(), format!("{name}.3mf"))));
        }
        if server {
            buttons.extend(files.iter().map(|(label, file)| {
                let title = format!("Write gen/{project}/{file} and open it");
                (
                    format!("Open {label} in Orca"),
                    title,
                    file.clone(),
                    To::Orca,
                )
            }));
        }
        buttons.extend(files.into_iter().map(|(label, file)| {
            let title = "Download an OrcaSlicer project".into();
            (format!("{label} 3MF"), title, file, To::Disk)
        }));
        if !shown.is_view {
            let title = "Download it as it prints, for any slicer".into();
            buttons.push((
                format!("{name} STL"),
                title,
                format!("{name}.stl"),
                To::Disk,
            ));
        }
        let step = format!("{name}.step");
        buttons.push((
            format!("{name} STEP"),
            "Download a STEP file".into(),
            step.clone(),
            To::Disk,
        ));
        if solidcraft {
            let title = "Open its STEP file in a tab of its own".into();
            buttons.push((format!("{name} in SolidCraft"), title, step, To::SolidCraft));
        }
    }
    let said = said.read();
    rsx! {
        section {
            h2 { "Export" }
            div { id: "exports",
                for (label , title , file , to) in buttons {
                    button {
                        key: "{label}",
                        title: "{title}",
                        onclick: move |_| start.call((file.clone(), to)),
                        "{label}"
                    }
                }
            }
            p {
                id: "exported",
                role: "status",
                class: if said.bad { "problem" } else { "quiet" },
                "{said.what}"
            }
        }
    }
}

#[component]
pub fn SectionPanel() -> Element {
    let desk = use_context::<Desk>();
    let mut viewer = desk.viewer;
    let section = use_memo(move || viewer.read().section());
    let at = use_memo(move || viewer.read().section_at());
    let set = use_callback(move |section| viewer.write().set_section(section));
    let Section { on, axis, flip, .. } = section();
    rsx! {
        section {
            h2 {
                label { class: "check",
                    input {
                        id: "section",
                        r#type: "checkbox",
                        checked: on,
                        onchange: move |event| set.call(Section { on: event.checked(), ..section() }),
                    }
                    "Section"
                }
            }
            if on {
                div { id: "section-tools",
                    span { role: "group", aria_label: "Section’s axis",
                        for (one , label) in ["X", "Y", "Z"].into_iter().enumerate() {
                            button {
                                key: "{label}",
                                aria_pressed: axis == one,
                                onclick: move |_| set.call(Section { axis: one, ..section() }),
                                "{label}"
                            }
                        }
                        button { id: "flip", onclick: move |_| set.call(Section { flip: !flip, ..section() }), "Flip" }
                    }
                    input {
                        id: "section-at",
                        r#type: "range",
                        min: "0",
                        max: "1",
                        step: "0.001",
                        aria_label: "Section’s place",
                        value: "{section().at}",
                        oninput: move |event| {
                            if let Ok(at) = event.value().parse() {
                                set.call(Section { at, ..section() });
                            }
                        },
                    }
                    label {
                        "At "
                        input {
                            id: "section-mm",
                            r#type: "number",
                            step: "0.1",
                            value: "{at():.2}",
                            onchange: move |event| {
                                let [low, high] = viewer.peek().section_range();
                                if let Ok(mm) = event.value().parse::<f64>()
                                    && high > low
                                {
                                    let at = ((mm - low) / (high - low)).clamp(0.0, 1.0);
                                    set.call(Section { at, ..section() });
                                }
                            },
                        }
                        " mm"
                    }
                }
            }
        }
    }
}

#[component]
pub fn Measured() -> Element {
    let desk = use_context::<Desk>();
    let viewer = desk.viewer;
    let measuring = use_memo(move || viewer.read().tool() == Tool::Measure);
    let rows = use_memo(move || viewer.read().measured());
    if !measuring() {
        return rsx! {};
    }
    rsx! {
        section { id: "measured",
            h2 { "Measured" }
            p { class: "quiet", "Click a corner, an edge or a face, and then another." }
            dl { id: "measure-rows",
                for (name , value) in rows() {
                    dt { "{name}" }
                    dd { "{value}" }
                }
            }
        }
    }
}

#[component]
pub fn Changes() -> Element {
    let desk = use_context::<Desk>();
    let ready = desk.session().is_some();
    let server = desk.engine.server.read().is_some();
    let last = desk.engine.last.read().is_some();
    let pinned = desk.pinned.read().is_some();
    let changes = desk.changes.read();
    let mut viewer = desk.viewer;
    let commit = move |_| {
        let asked = js::window().prompt_with_message_and_default("Which commit?", "HEAD~1");
        if let Ok(Some(commit)) = asked
            && !commit.is_empty()
        {
            desk.compare(Against::Commit(commit));
        }
    };
    let mut pick = move |object: &str, piece: &str| {
        let own = format!("{piece} ");
        let mut viewer = viewer.write();
        let pieces = viewer.pieces().iter().enumerate();
        let differs: Vec<usize> = pieces
            .filter(|(_, one)| {
                let kind = one.shape.name.strip_prefix(&own);
                one.shape.parent == object && kind.is_some_and(|kind| kind != "common")
            })
            .map(|(i, _)| i)
            .collect();
        viewer.select(&differs, false);
        viewer.fit(None, true);
    };
    rsx! {
        section {
            h2 { "Changes" }
            div { id: "compare",
                if server {
                    button {
                        disabled: !ready,
                        title: "What the changes since the last commit do",
                        onclick: move |_| desk.compare(Against::Commit("HEAD".into())),
                        "vs HEAD"
                    }
                    button { disabled: !ready, title: "What the changes since another commit do", onclick: commit, "vs commit…" }
                }
                if last {
                    button {
                        disabled: !ready,
                        title: "What the last change to the code did",
                        onclick: move |_| desk.compare(Against::Last),
                        "vs last build"
                    }
                }
                button {
                    disabled: !ready,
                    title: "Keep this to compare with, and then change the parameters",
                    onclick: move |_| desk.pin(),
                    "Pin"
                }
                if pinned {
                    button {
                        disabled: !ready,
                        title: "What changed since it was pinned",
                        onclick: move |_| desk.compare(Against::Pin),
                        "vs pin"
                    }
                }
                if changes.is_some() {
                    button { disabled: !ready, title: "Back to the design", onclick: move |_| desk.refresh(), "Back" }
                }
            }
            ul { id: "changes",
                for change in changes.iter().flatten().cloned() {
                    li { key: "{change.object}/{change.piece}",
                        button {
                            title: change.why.clone(),
                            onclick: {
                                let change = change.clone();
                                move |_| pick(&change.object, &change.piece)
                            },
                            "{change.object} / {change.piece}: "
                            for (i , kind) in change.kinds.iter().enumerate() {
                                if i > 0 {
                                    ", "
                                }
                                span { class: if matches!(kind.as_str(), "added" | "new") { "added" } else { "removed" }, "{kind}" }
                            }
                            if change.why.is_some() {
                                " (whole: they couldn’t be cut from each other)"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A line of what was checked, and the point it is about.
#[derive(Debug, Clone, PartialEq)]
struct Finding {
    said: String,
    at: Option<DVec3>,
}

#[component]
pub fn Checks() -> Element {
    let desk = use_context::<Desk>();
    let mut said = use_signal(Said::default);
    let mut findings = use_signal(Vec::<Finding>::new);
    // Goes up with each design that is shown, whose checks these are.
    let mut turn = use_hook(|| CopyValue::new(0_u32));
    use_effect(move || {
        let _ = (desk.session(), desk.shown.read());
        *turn.write() += 1;
        said.set(Said::default());
        findings.set(Vec::new());
    });
    let check = move |_| {
        let shown = desk.shown.peek().clone();
        let (Some(session), Some(shown)) = (desk.session(), shown) else {
            return;
        };
        said.set(Said::good("Checking…"));
        findings.set(Vec::new());
        let mine = *turn.read();
        spawn(async move {
            let checked = session.check(&shown.name).await;
            if mine != *turn.read() {
                return;
            }
            let report = match checked {
                Ok(report) => report,
                Err(trouble) => {
                    said.set(Said::of(&trouble).unwrap_or_default());
                    return;
                }
            };
            let at = |at: [f64; 3]| Some(DVec3::from_array(at));
            let spots = report.spots.iter().map(|spot| Finding {
                said: spot.said.clone(),
                at: at(spot.at),
            });
            let fits = report.fits.iter().map(|fit| {
                let gap = match fit.overlap {
                    true => "overlap".into(),
                    false => format!("{} apart", mm(fit.gap)),
                };
                Finding {
                    said: format!("{}: {gap}", fit.pieces.join(" / ")),
                    at: at(fit.at),
                }
            });
            let printed = report.printed.iter().map(|one| Finding {
                said: format!(
                    "{}: {:.0} mm² on the bed, {:.1} mm² overhanging",
                    one.piece, one.bed, one.overhang
                ),
                at: None,
            });
            let all: Vec<Finding> = spots.chain(fits).chain(printed).collect();
            said.set(Said::good(match (shown.is_view, all.is_empty()) {
                (false, _) => format!(
                    "{} sharp edges or slivers, {} skipped on purpose",
                    report.spots.len(),
                    report.skipped
                ),
                (true, true) => "Nothing to report.".into(),
                (true, false) => String::new(),
            }));
            findings.set(all);
        });
    };
    let ready = desk.session().is_some();
    let said = said.read();
    rsx! {
        section {
            h2 {
                "Checks"
                button { id: "check", class: "small", disabled: !ready, onclick: check, "Run" }
            }
            div { id: "checks",
                if !said.what.is_empty() {
                    p { role: "status", class: if said.bad { "problem" } else { "quiet" }, "{said.what}" }
                }
                ul {
                    for (i , finding) in findings().into_iter().enumerate() {
                        li { key: "{i}",
                            if let Some(at) = finding.at {
                                button { onclick: move |_| desk.look(at), "{finding.said}" }
                            } else {
                                "{finding.said}"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A piece, as the list has it.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    piece: usize,
    name: String,
    parent: String,
    color: [f64; 3],
    hidden: bool,
    selected: bool,
}

#[component]
pub fn PieceList() -> Element {
    let desk = use_context::<Desk>();
    let mut viewer = desk.viewer;
    let groups = use_memo(move || {
        let viewer = viewer.read();
        let mut groups: Vec<(String, Vec<Row>)> = Vec::new();
        for (i, piece) in viewer.pieces().iter().enumerate() {
            let row = Row {
                piece: i,
                name: piece.shape.name.clone(),
                parent: piece.shape.parent.clone(),
                color: piece.color,
                hidden: piece.hidden,
                selected: viewer.is_selected(i),
            };
            match groups.iter_mut().find(|(parent, _)| *parent == row.parent) {
                Some((_, rows)) => rows.push(row),
                None => groups.push((row.parent.clone(), vec![row])),
            }
        }
        groups
    });
    let away = use_memo(move || viewer.read().pieces().iter().any(|piece| !piece.is_home()));
    let moved = use_memo(move || {
        let viewer = viewer.read();
        let (name, by, turned) = viewer.moved()?;
        let mut said = format!("{name}: moved {:.2}, {:.2}, {:.2} mm", by.x, by.y, by.z);
        if turned.abs() > 1e-3 {
            said += &format!(", turned {turned:.1}°");
        }
        Some(said)
    });
    rsx! {
        section {
            h2 {
                "Pieces"
                button { id: "all", class: "small", onclick: move |_| viewer.write().show_all(), "Show all" }
                if away() {
                    button { id: "home", class: "small", onclick: move |_| viewer.write().reset(), "Put back" }
                }
            }
            if let Some(moved) = moved() {
                p { id: "moved", class: "quiet", "{moved}" }
            }
            div { id: "pieces",
                for (parent , rows) in groups() {
                    if parent.is_empty() {
                        for row in rows {
                            PieceRow { key: "{row.piece}", name: row.name.clone(), color: row.color, rows: vec![row] }
                        }
                    } else {
                        div { key: "{parent}", class: "group",
                            PieceRow { name: parent.clone(), rows: rows.clone() }
                            div {
                                for row in rows {
                                    PieceRow { key: "{row.piece}", name: row.name.clone(), color: row.color, rows: vec![row] }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A piece in the list, or a group of them.
#[component]
fn PieceRow(name: String, color: Option<[f64; 3]>, rows: Vec<Row>) -> Element {
    let desk = use_context::<Desk>();
    let mut viewer = desk.viewer;
    let shown = rows.iter().any(|row| !row.hidden);
    let selected = rows.iter().all(|row| row.selected);
    let pieces: Vec<usize> = rows.iter().map(|row| row.piece).collect();
    let color = color.map(|color| color.map(|part| (part * 255.0).round()));
    rsx! {
        div { class: "piece",
            input {
                r#type: "checkbox",
                aria_label: "Show {name}",
                checked: shown,
                onchange: {
                    let pieces = pieces.clone();
                    move |event: FormEvent| viewer.write().hide(&pieces, !event.checked())
                },
            }
            if let Some([r, g, b]) = color {
                i { background: "rgb({r} {g} {b})" }
            }
            button {
                title: "{name}\nDouble-click shows it alone",
                aria_pressed: selected,
                onclick: {
                    let pieces = pieces.clone();
                    move |event: MouseEvent| {
                        let keys = event.modifiers();
                        let add = keys.shift() || keys.ctrl() || keys.meta();
                        viewer.write().select(&pieces, add);
                    }
                },
                ondoubleclick: move |_| viewer.write().alone(&pieces),
                "{name}"
            }
        }
    }
}
