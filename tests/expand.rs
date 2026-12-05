//! Expanding `dpng-ref` placeholders and `image=lib:` values (spec 4.3, 4.4).
mod support;

use d_png_cli::{
    app::{
        diagram::{self, Pixels, WriteRequest},
        libraries::Libraries,
    },
    domain::{
        diagnostic::{Code, Diagnostics},
        library::{self, Origin},
        reference::{LibraryName, fingerprint},
    },
};
use support::{Memory, cell, cli, compress, geometry, library, library_file};

const ICON: &str = r#"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="2" style="shape=image;image=data:image/svg+xml,PHN2Zy8+" vertex="1" parent="1"><mxGeometry width="144" height="72" as="geometry"/></mxCell></root></mxGraphModel>"#;

// A group with a child, a labelled object and an edge between the two vertices.
const GROUP: &str = r#"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="g" value="" style="group" vertex="1" connectable="0" parent="1"><mxGeometry x="10" y="20" width="100" height="40" as="geometry"/></mxCell><mxCell id="c" value="child" style="rounded=1;" vertex="1" parent="g"><mxGeometry x="5" y="5" width="30" height="30" as="geometry"/></mxCell><object id="o" label="object" note="kept"><mxCell style="ellipse;" vertex="1" parent="1"><mxGeometry x="150" y="20" width="40" height="40" as="geometry"/></mxCell></object><mxCell id="e" style="edgeStyle=orthogonalEdgeStyle;" edge="1" parent="1" source="g" target="o"><mxGeometry relative="1" as="geometry"><mxPoint x="12" y="80" as="sourcePoint"/><Array as="points"><mxPoint x="120" y="90"/></Array><mxPoint x="5" y="6" as="offset"/></mxGeometry></mxCell></root></mxGraphModel>"#;

// One top-level group whose children keep their own labels.
const CARD: &str = r#"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="g" value="Group" style="group" vertex="1" connectable="0" parent="1"><mxGeometry width="100" height="40" as="geometry"/></mxCell><mxCell id="a" value="Child A" vertex="1" parent="g"><mxGeometry width="40" height="40" as="geometry"/></mxCell><object id="b" label="Child B"><mxCell vertex="1" parent="g"><mxGeometry x="50" width="40" height="40" as="geometry"/></mxCell></object><mxCell id="c" vertex="1" parent="g"><mxGeometry x="90" width="10" height="10" as="geometry"/></mxCell></root></mxGraphModel>"#;

// A group whose top cell has no label: the heading is on a child, as in draw.io's
// IBM Cloud and GCP groups. The heading is HTML, a child hides its text, a
// child is wrapped, and an invisible child hides the text of its own child.
const FRAME: &str = r#"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="f" value="" style="container=1;html=1;" vertex="1" parent="1"><mxGeometry width="200" height="100" as="geometry"/></mxCell><mxCell id="h" value="&lt;b&gt;VPC &amp;amp; Co&lt;/b&gt;" style="text;html=1;" vertex="1" parent="f"><mxGeometry width="60" height="20" as="geometry"/></mxCell><mxCell id="i" value="Hidden" style="shape=image;noLabel=1;" vertex="1" parent="h"><mxGeometry width="10" height="10" as="geometry"/></mxCell><object id="z" label="Zone"><mxCell vertex="1" parent="f"><mxGeometry y="40" width="60" height="20" as="geometry"/></mxCell></object><mxCell id="k" vertex="1" visible="0" parent="f"><mxGeometry y="60" width="60" height="20" as="geometry"/></mxCell><mxCell id="m" value="Under hidden" vertex="1" parent="k"><mxGeometry width="60" height="20" as="geometry"/></mxCell></root></mxGraphModel>"#;

const PORTS: &str = r#"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="v" vertex="1" parent="1"><mxGeometry width="100" height="40" as="geometry"/></mxCell><mxCell id="p" style="port" vertex="1" parent="v"><mxGeometry x="1" y="0.5" width="4" height="4" relative="1" as="geometry"/></mxCell><mxCell id="w" vertex="1" parent="1"><mxGeometry x="200" width="100" height="40" as="geometry"/></mxCell><mxCell id="q" style="port" vertex="1" parent="w"><mxGeometry y="0.5" width="4" height="4" relative="1" as="geometry"/></mxCell><mxCell id="e" style="sourcePort=p;targetPort=q;endArrow=none;entryX=0;" edge="1" parent="1" source="v" target="w"><mxGeometry relative="1" as="geometry"/></mxCell></root></mxGraphModel>"#;

const LINE: &str = r#"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="e" value="" style="endArrow=classic;" edge="1" parent="1"><mxGeometry width="50" height="50" relative="1" as="geometry"><mxPoint x="10" y="60" as="sourcePoint"/><mxPoint x="60" y="10" as="targetPoint"/></mxGeometry></mxCell></root></mxGraphModel>"#;

const OBJECT: &str = r#"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><object id="2" label="Service" owner="library" note="keep"><mxCell style="rounded=1;" vertex="1" parent="1"><mxGeometry width="120" height="60" as="geometry"/></mxCell></object></root></mxGraphModel>"#;

fn project() -> Memory {
    Memory {
        origin: Origin::Project,
        libraries: vec![library(
            "lib",
            serde_json::json!([
                {"id": "icon", "xml": compress(ICON), "w": 144, "h": 72, "title": "Icon A"},
                {"id": "group", "xml": GROUP, "w": 200, "h": 80, "title": "Group\nB"},
                {"id": "raw", "data": "data:image/png;base64,iVBORw0KGgo=", "w": 16, "h": 8, "title": "Raw", "aspect": "fixed"},
                {"id": "linked", "data": "https://example.com/icon.svg", "w": 32, "h": 32, "title": "Linked"},
                {"id": "card", "xml": CARD, "w": 100, "h": 40, "title": "Card"},
                {"id": "frame", "xml": FRAME, "w": 200, "h": 100, "title": "Frame"},
                {"id": "ports", "xml": PORTS, "w": 300, "h": 40, "title": "Ports"},
                {"id": "line", "xml": LINE, "w": 50, "h": 50, "title": "Line"},
                {"id": "object", "xml": OBJECT, "w": 120, "h": 60, "title": "Object"},
                {"id": "broken", "xml": "not base64!", "title": "Broken"},
            ]),
        )],
    }
}

fn page(cells: &str) -> String {
    format!(
        r#"<mxfile><diagram name="P" id="p"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>{cells}</root></mxGraphModel></diagram></mxfile>"#
    )
}

fn expand(cells: &str) -> Result<String, Diagnostics> {
    let project = project();
    let libraries = Libraries::new(vec![&project]);
    diagram::expand(page(cells).as_bytes(), None, &libraries)
        .map(|e| e.xml)
        .map_err(|failed| failed.errors)
}

#[track_caller]
fn codes(cells: &str) -> Vec<Code> {
    expand(cells)
        .expect_err("expected problems")
        .0
        .iter()
        .map(|d| d.code)
        .collect()
}

#[test]
fn a_single_cell_is_placed_resized_and_relabelled() {
    let xml = expand(
        r#"<mxCell id="before" vertex="1" parent="1"/><mxCell id="icon" value="Label &amp; &lt;b&gt;" parent="1" dpng-ref="lib/icon"><mxGeometry x="200" y="30" width="48" as="geometry"/></mxCell>"#,
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let icon = cell(&doc, "icon");
    assert_eq!(icon.attribute("value"), Some("Label & <b>"));
    assert_eq!(icon.attribute("parent"), Some("1"));
    assert_eq!(icon.attribute("vertex"), Some("1"));
    assert_eq!(icon.attribute("dpng-ref"), None);
    assert!(
        icon.attribute("style")
            .unwrap()
            .contains("image=data:image/svg+xml,PHN2Zy8+")
    );
    // The aspect ratio is kept when only the width is given.
    let g = geometry(icon);
    let size = |n: &str| g.attribute(n).unwrap();
    assert_eq!(
        (size("x"), size("y"), size("width"), size("height")),
        ("200", "30", "48", "24")
    );
    // Other cells are untouched.
    assert!(xml.contains(r#"<mxCell id="before" vertex="1" parent="1"/>"#));
    // Negative positions work.
    let xml = expand(
        r#"<mxCell id="neg" parent="1" dpng-ref="lib/icon"><mxGeometry x="-10" y="-20.5" as="geometry"/></mxCell>"#,
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let g = geometry(cell(&doc, "neg"));
    assert_eq!(
        (g.attribute("x"), g.attribute("y")),
        (Some("-10"), Some("-20.5"))
    );
}

#[test]
fn a_set_gets_numbered_ids_with_parents_and_edges_remapped() {
    let project = project();
    let libraries = Libraries::new(vec![&project]);
    let expanded = diagram::expand(
        page(r#"<mxCell id="grp" parent="1" dpng-ref="lib/group"><mxGeometry x="100" y="200" as="geometry"/></mxCell>"#)
            .as_bytes(),
        None,
        &libraries,
    )
    .unwrap();
    // Top-level cells first: the group, the object and the edge.
    match &expanded.expanded[0].result {
        d_png_cli::domain::expand::Expanded::Cells(ids) => {
            assert_eq!(ids, &["grp-1", "grp-3", "grp-4", "grp-2"])
        }
        other => panic!("{other:?}"),
    }
    let doc = roxmltree::Document::parse(&expanded.xml).unwrap();
    assert!(doc.descendants().all(|n| n.attribute("id") != Some("grp")));
    let group = cell(&doc, "grp-1");
    let child = cell(&doc, "grp-2");
    let object = cell(&doc, "grp-3");
    let edge = cell(&doc, "grp-4");
    assert_eq!(child.attribute("parent"), Some("grp-1"));
    assert_eq!(group.attribute("parent"), Some("1"));
    assert_eq!(object.attribute("label"), Some("object"));
    assert_eq!(object.attribute("note"), Some("kept"));
    assert_eq!(
        geometry(object).parent().unwrap().attribute("parent"),
        Some("1")
    );
    assert_eq!(edge.attribute("source"), Some("grp-1"));
    assert_eq!(edge.attribute("target"), Some("grp-3"));
    // The entry's top-left corner (10, 20) moves to (100, 200); child
    // coordinates are relative to the group and stay.
    let xy = |n: roxmltree::Node<'_, '_>| {
        (
            n.attribute("x").unwrap().to_owned(),
            n.attribute("y").unwrap().to_owned(),
        )
    };
    assert_eq!(xy(geometry(group)), ("100".into(), "200".into()));
    assert_eq!(xy(geometry(object)), ("240".into(), "200".into()));
    assert_eq!(xy(geometry(child)), ("5".into(), "5".into()));
    let points: Vec<_> = geometry(edge)
        .descendants()
        .filter(|n| n.has_tag_name("mxPoint"))
        .map(xy)
        .collect();
    assert_eq!(
        points,
        [
            ("102".into(), "260".into()),
            ("210".into(), "270".into()),
            ("5".into(), "6".into()) // the label offset is relative
        ]
    );
    // A set takes no label, style, custom data or size.
    for placeholder in [
        r#"<mxCell id="s" value="x" parent="1" dpng-ref="lib/group"/>"#,
        r#"<mxCell id="s" style="fillColor=red;" parent="1" dpng-ref="lib/group"/>"#,
        r#"<object id="s" owner="me" dpng-ref="lib/group"><mxCell parent="1"/></object>"#,
        r#"<mxCell id="s" parent="1" dpng-ref="lib/group"><mxGeometry width="10" as="geometry"/></mxCell>"#,
    ] {
        assert!(
            codes(placeholder).contains(&Code::RefOverride),
            "{placeholder}"
        );
    }
    let problems = expand(
        r#"<mxCell id="s" value="x" style="fillColor=red;" parent="1" dpng-ref="lib/group"/>"#,
    )
    .unwrap_err();
    let messages: Vec<_> = problems.0.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "a set has several top-level cells and takes no label",
            "a set has several top-level cells and takes no style"
        ]
    );
}

#[test]
fn expansion_ids_never_collide() {
    // A generated ID already on the page.
    assert_eq!(
        codes(
            r#"<mxCell id="card-1" vertex="1" parent="1"/><mxCell id="card" parent="1" dpng-ref="lib/card"/>"#
        ),
        [Code::RefIdConflict]
    );
    // A set loses its placeholder ID, so nothing may refer to it.
    assert_eq!(
        codes(
            r#"<mxCell id="grp" parent="1" dpng-ref="lib/group"/><mxCell id="x" edge="1" parent="1" source="grp"/>"#
        ),
        [Code::RefIdConflict]
    );
    // The same entry twice gets distinct IDs from distinct placeholders.
    let xml = expand(
        r#"<mxCell id="one" parent="1" dpng-ref="lib/card"/><mxCell id="two" parent="1" dpng-ref="lib/card"><mxGeometry x="200" as="geometry"/></mxCell>"#,
    )
    .unwrap();
    for id in ["one", "one-1", "one-3", "two", "two-1", "two-3"] {
        assert!(xml.contains(&format!("id=\"{id}\"")), "{id}");
    }
    // Generated IDs can be connected to.
    expand(
        r#"<mxCell id="card" parent="1" dpng-ref="lib/card"/><mxCell id="e" edge="1" parent="1" source="card-1" target="card"><mxGeometry relative="1" as="geometry"/></mxCell>"#,
    )
    .unwrap();
}

#[test]
fn a_label_changes_only_the_top_level_cell() {
    let xml =
        expand(r#"<mxCell id="new" value="New Group" parent="1" dpng-ref="lib/card"/>"#).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(cell(&doc, "new").attribute("value"), Some("New Group"));
    assert_eq!(cell(&doc, "new-1").attribute("value"), Some("Child A"));
    assert_eq!(cell(&doc, "new-2").attribute("label"), Some("Child B"));
    // A child without a label does not get one.
    assert_eq!(cell(&doc, "new-3").attribute("value"), None);
}

#[test]
fn a_label_beside_a_group_heading_on_a_child_is_a_warning() {
    let project = project();
    let libraries = Libraries::new(vec![&project]);
    let warnings = |cells: &str| {
        diagram::expand(page(cells).as_bytes(), None, &libraries)
            .unwrap()
            .warnings
    };
    // The label goes on the top cell and the heading on the child stays.
    let found = warnings(r#"<mxCell id="v" value="My VPC" parent="1" dpng-ref="lib/frame"/>"#);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].code, Code::RefGroupLabel);
    assert_eq!(found[0].location.cell.as_deref(), Some("v"));
    assert_eq!(found[0].location.page_name.as_deref(), Some("P"));
    assert_eq!(found[0].reference.as_deref(), Some("lib/frame"));
    // The children that show text are named by their new IDs, with the text
    // an HTML label shows.
    assert!(
        found[0].message.contains(r#"(v-1 "VPC & Co", v-3 "Zone")"#),
        "{}",
        found[0].message
    );
    // A wrapper's label is the label too.
    assert_eq!(
        warnings(
            r#"<object id="v" label="My VPC" dpng-ref="lib/frame"><mxCell parent="1"/></object>"#
        )
        .len(),
        1
    );
    // A label that is not HTML shows as written, markup and all.
    assert_eq!(
        warnings(
            r#"<mxCell id="v" value="&lt;T&gt;" style="html=0;" parent="1" dpng-ref="lib/frame"/>"#
        )
        .len(),
        1
    );
    // No label, a label that shows no text, a hidden label, a collapsed group
    // that hides its children, or a group whose top cell has a label.
    for cells in [
        r#"<mxCell id="v" parent="1" dpng-ref="lib/frame"/>"#,
        r#"<mxCell id="v" value="&lt;br&gt;" parent="1" dpng-ref="lib/frame"/>"#,
        r#"<mxCell id="v" value="&amp;#160;" parent="1" dpng-ref="lib/frame"/>"#,
        r#"<mxCell id="v" value="&amp;emsp;" parent="1" dpng-ref="lib/frame"/>"#,
        r#"<mxCell id="v" value="&lt;span title=&quot;a&gt;b&quot;&gt;&lt;/span&gt;" parent="1" dpng-ref="lib/frame"/>"#,
        r#"<mxCell id="v" value="My VPC" collapsed="1" parent="1" dpng-ref="lib/frame"/>"#,
        r#"<mxCell id="v" value="My VPC" style="noLabel=1;" parent="1" dpng-ref="lib/frame"/>"#,
        r#"<mxCell id="v" value="My VPC" visible="0" parent="1" dpng-ref="lib/frame"/>"#,
        r#"<mxCell id="v" value="New Group" parent="1" dpng-ref="lib/card"/>"#,
    ] {
        assert!(warnings(cells).is_empty(), "{cells}");
    }
    // A placeholder the page does not draw: in a collapsed or invisible
    // container, at any depth, or on an invisible layer.
    let in_box = |boxes: &str| {
        warnings(&format!(
            r#"{boxes}<mxCell id="v" value="My VPC" parent="box" dpng-ref="lib/frame"/>"#
        ))
        .len()
    };
    assert_eq!(in_box(r#"<mxCell id="box" vertex="1" parent="1"/>"#), 1);
    for boxes in [
        r#"<mxCell id="box" vertex="1" collapsed="1" parent="1"/>"#,
        r#"<mxCell id="box" vertex="1" visible="0" parent="1"/>"#,
        r#"<mxCell id="out" vertex="1" collapsed="1" parent="1"/><mxCell id="box" vertex="1" parent="out"/>"#,
        r#"<mxCell id="box" visible="0" parent="0"/>"#,
    ] {
        assert_eq!(in_box(boxes), 0, "{boxes}");
    }
    // validate reports it as well.
    let validation = diagram::validate(
        page(r#"<mxCell id="v" value="My VPC" parent="1" dpng-ref="lib/frame"/>"#).as_bytes(),
        &libraries,
    )
    .unwrap();
    assert_eq!(validation.warnings[0].code, Code::RefGroupLabel);
    // Errors elsewhere, found while expanding or checking, keep the warning.
    for (other, code) in [
        (
            r#"<mxCell id="s" value="x" parent="1" dpng-ref="lib/group"/>"#,
            Code::RefOverride,
        ),
        (
            r#"<mxCell id="d" vertex="1" parent="nope"/>"#,
            Code::IdDangling,
        ),
    ] {
        let cells =
            format!(r#"<mxCell id="v" value="My VPC" parent="1" dpng-ref="lib/frame"/>{other}"#);
        let failed = diagram::validate(page(&cells).as_bytes(), &libraries).unwrap_err();
        assert_eq!(failed.errors.0[0].code, code, "{other}");
        assert_eq!(failed.warnings.len(), 1, "{other}");
        assert_eq!(failed.warnings[0].code, Code::RefGroupLabel, "{other}");
    }
    // As many warnings as errors are reported at most.
    let many: String = (0..=Diagnostics::LIMIT)
        .map(|i| format!(r#"<mxCell id="v{i}" value="My VPC" parent="1" dpng-ref="lib/frame"/>"#))
        .collect();
    assert_eq!(warnings(&many).len(), Diagnostics::LIMIT);
    // METADATA_ONLY keeps its place within the limit.
    let written = diagram::write(
        WriteRequest {
            input: page(&many).as_bytes(),
            page: 1,
            fonts: None,
            pixels: Pixels::Keep(None),
        },
        &libraries,
    )
    .unwrap();
    let all = written.warnings();
    assert_eq!(all.len(), Diagnostics::LIMIT);
    assert_eq!(all.last().unwrap().code, Code::MetadataOnly);
    // Saving can still fail: the expansion's warnings are kept whole for it.
    assert_eq!(written.expansion_warnings.len(), Diagnostics::LIMIT);
}

#[test]
fn commands_print_expansion_warnings_with_or_without_errors() {
    let dir = tempfile::tempdir().unwrap();
    cli().arg("init").arg(dir.path()).assert().success();
    let source = dir.path().join("lib.xml");
    std::fs::write(
        &source,
        library_file(
            serde_json::json!([{"id": "frame", "xml": FRAME, "w": 200, "h": 100, "title": "Frame"}]),
        ),
    )
    .unwrap();
    cli()
        .current_dir(dir.path())
        .args(["library", "add"])
        .arg(&source)
        .assert()
        .success();
    let xml = page(r#"<mxCell id="v" value="My VPC" parent="1" dpng-ref="lib/frame"/>"#);
    let run = |args: &[&str]| {
        let output = cli()
            .current_dir(dir.path())
            .args(args)
            .write_stdin(xml.clone())
            .assert()
            .success()
            .get_output()
            .clone();
        (
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    // As text on standard error.
    for command in ["validate", "expand"] {
        let (_, stderr) = run(&[command]);
        assert!(
            stderr.starts_with(r#"warning[REF_GROUP_LABEL] page 1 "P", cell "v": "#),
            "{command}: {stderr}"
        );
    }
    // In the JSON results.
    let json = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
    let out = dir.path().join("out.xml");
    let png = dir.path().join("out.drawio.png");
    for args in [
        vec!["validate", "--json"],
        vec!["expand", "--json", "-o", out.to_str().unwrap()],
        vec![
            "write",
            "--json",
            "--metadata-only",
            "-o",
            png.to_str().unwrap(),
        ],
    ] {
        let (stdout, _) = run(&args);
        let result = json(&stdout);
        assert_eq!(result["warnings"][0]["code"], "REF_GROUP_LABEL", "{args:?}");
        assert_eq!(result["warnings"][0]["ref"], "lib/frame", "{args:?}");
    }
    // With an error, beside the errors.
    let broken = page(
        r#"<mxCell id="v" value="My VPC" parent="1" dpng-ref="lib/frame"/><mxCell id="d" vertex="1" parent="nope"/>"#,
    );
    let failed = |args: &[&str]| {
        let output = cli()
            .current_dir(dir.path())
            .args(args)
            .write_stdin(broken.clone())
            .assert()
            .code(1)
            .get_output()
            .clone();
        String::from_utf8(output.stderr).unwrap()
    };
    let stderr = failed(&["validate"]);
    assert!(
        stderr.starts_with("error[ID_DANGLING]") && stderr.contains("\nwarning[REF_GROUP_LABEL]"),
        "{stderr}"
    );
    for args in [
        vec!["validate", "--json"],
        vec![
            "write",
            "--json",
            "--metadata-only",
            "-o",
            png.to_str().unwrap(),
        ],
    ] {
        let result = json(&failed(&args));
        assert_eq!(result["errors"][0]["code"], "ID_DANGLING", "{args:?}");
        assert_eq!(result["warnings"][0]["code"], "REF_GROUP_LABEL", "{args:?}");
    }
    // With an error saving the output, beside it: nothing was written, so
    // without METADATA_ONLY.
    let missing = dir.path().join("missing");
    let (xml_out, png_out) = (missing.join("out.xml"), missing.join("out.drawio.png"));
    for args in [
        vec!["expand", "--json", "-o", xml_out.to_str().unwrap()],
        vec![
            "write",
            "--json",
            "--metadata-only",
            "-o",
            png_out.to_str().unwrap(),
        ],
    ] {
        let output = cli()
            .current_dir(dir.path())
            .args(&args)
            .write_stdin(xml.clone())
            .assert()
            .code(1)
            .get_output()
            .clone();
        let result = json(&String::from_utf8(output.stderr).unwrap());
        assert_eq!(result["errors"][0]["code"], "OUTPUT_WRITE", "{args:?}");
        let codes: Vec<_> = result["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["code"].as_str().unwrap())
            .collect();
        assert_eq!(codes, ["REF_GROUP_LABEL"], "{args:?}");
    }
    // With an error writing the JSON result, beside it.
    #[cfg(target_os = "linux")]
    for args in [
        vec!["validate", "--json"],
        vec!["expand", "--json", "-o", out.to_str().unwrap()],
    ] {
        use std::io::Write;
        let mut child = support::std_cli()
            .current_dir(dir.path())
            .args(&args)
            .stdin(std::process::Stdio::piped())
            .stdout(
                std::fs::File::options()
                    .write(true)
                    .open("/dev/full")
                    .unwrap(),
            )
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(xml.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let result = json(&String::from_utf8(output.stderr).unwrap());
        assert_eq!(result["errors"][0]["code"], "OUTPUT_WRITE", "{args:?}");
        assert_eq!(result["warnings"][0]["code"], "REF_GROUP_LABEL", "{args:?}");
    }
}

#[test]
fn image_entries_become_image_cells() {
    let xml = expand(
        r#"<mxCell id="raw" parent="1" dpng-ref="lib/raw"><mxGeometry x="1" y="2" as="geometry"/></mxCell><mxCell id="linked" parent="1" dpng-ref="lib/linked"/>"#,
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    // A style value cannot contain ';', so ";base64" is dropped like draw.io does.
    let style = cell(&doc, "raw").attribute("style").unwrap();
    assert!(
        style.contains("image=data:image/png,iVBORw0KGgo="),
        "{style}"
    );
    assert!(style.contains("aspect=fixed"));
    let g = geometry(cell(&doc, "raw"));
    assert_eq!(
        (g.attribute("width"), g.attribute("height")),
        (Some("16"), Some("8"))
    );
    // Linked images are kept as URLs; rendering them needs --allow-network.
    let style = cell(&doc, "linked").attribute("style").unwrap();
    assert!(
        style.contains("image=https://example.com/icon.svg"),
        "{style}"
    );
}

#[test]
fn image_references_replace_only_the_image() {
    let xml = expand(
        r#"<mxCell id="a" value="A" style="shape=image;image=lib:lib/raw;aspect=fixed;" vertex="1" parent="1"><mxGeometry width="20" height="10" as="geometry"/></mxCell>"#,
    )
    .unwrap();
    assert!(
        xml.contains(r#"style="shape=image;image=data:image/png,iVBORw0KGgo=;aspect=fixed;""#),
        "{xml}"
    );
    // A fingerprint finds the image even under another ID; a changed image is reported.
    let print = fingerprint("data:image/png,iVBORw0KGgo=");
    expand(&format!(
        r#"<mxCell id="a" style="image=lib:lib/renamed@{print};" vertex="1" parent="1"/>"#
    ))
    .unwrap();
    assert_eq!(
        codes(r#"<mxCell id="a" style="image=lib:lib/raw@000000000000;" vertex="1" parent="1"/>"#),
        [Code::ImageChanged]
    );
    // Only image entries hold images.
    assert_eq!(
        codes(r#"<mxCell id="a" style="image=lib:lib/card;" vertex="1" parent="1"/>"#),
        [Code::RefKind]
    );
}

#[test]
fn edge_ports_follow_the_new_cell_ids() {
    let xml = expand(r#"<mxCell id="pp" parent="1" dpng-ref="lib/ports"/>"#).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    // v, p, w, q, e in document order.
    let edge = cell(&doc, "pp-5");
    assert_eq!(
        edge.attribute("style"),
        Some("sourcePort=pp-2;targetPort=pp-4;endArrow=none;entryX=0;")
    );
    assert_eq!(edge.attribute("source"), Some("pp-1"));
    assert_eq!(edge.attribute("target"), Some("pp-3"));
}

#[test]
fn edges_connect_to_the_placeholder_ends() {
    // Both ends: the placeholder geometry replaces the entry's points.
    let xml = expand(
        r#"<mxCell id="a" vertex="1" parent="1"/><mxCell id="b" vertex="1" parent="1"/><mxCell id="l" value="uses" parent="1" source="a" target="b" dpng-ref="lib/line"><mxGeometry relative="1" as="geometry"><Array as="points"><mxPoint x="5" y="5"/></Array></mxGeometry></mxCell>"#,
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let line = cell(&doc, "l");
    assert_eq!(
        (
            line.attribute("source"),
            line.attribute("target"),
            line.attribute("value")
        ),
        (Some("a"), Some("b"), Some("uses"))
    );
    let points: Vec<_> = geometry(line)
        .descendants()
        .filter(|n| n.has_tag_name("mxPoint"))
        .map(|n| n.attribute("as"))
        .collect();
    assert_eq!(points, [None]);
    // One end: the other end keeps the entry's point, moved into place.
    let xml = expand(
        r#"<mxCell id="a" vertex="1" parent="1"/><mxCell id="l" parent="1" source="a" dpng-ref="lib/line"><mxGeometry x="100" y="100" as="geometry"/></mxCell>"#,
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let ends: Vec<_> = geometry(cell(&doc, "l"))
        .children()
        .filter(|n| n.has_tag_name("mxPoint"))
        .map(|n| (n.attribute("as").unwrap(), n.attribute("x").unwrap()))
        .collect();
    assert_eq!(ends, [("targetPoint", "150")]);
    // Ends need an edge entry.
    assert_eq!(
        codes(
            r#"<mxCell id="a" vertex="1" parent="1"/><mxCell id="x" parent="1" source="a" dpng-ref="lib/card"/>"#
        ),
        [Code::RefOverride]
    );
}

#[test]
fn wrappers_and_custom_data_merge() {
    // The placeholder's custom data wins; the entry's stays; no double wrapper.
    let xml = expand(
        r#"<object id="s" label="Payments" owner="payments" dpng-ref="lib/object"><mxCell style="fillColor=#dae8fc;" parent="1"><mxGeometry x="200" y="40" as="geometry"/></mxCell></object>"#,
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let object = cell(&doc, "s");
    assert_eq!(object.tag_name().name(), "object");
    assert_eq!(object.attribute("label"), Some("Payments"));
    assert_eq!(object.attribute("owner"), Some("payments"));
    assert_eq!(object.attribute("note"), Some("keep"));
    assert_eq!(
        object
            .descendants()
            .filter(|n| n.has_tag_name("object"))
            .count(),
        1
    );
    let inner = object.first_element_child().unwrap();
    assert_eq!(
        inner.attribute("style"),
        Some("rounded=1;fillColor=#dae8fc;")
    );
    assert_eq!(inner.attribute("id"), None);
    // A plain placeholder relabels the entry's wrapper.
    let xml =
        expand(r#"<mxCell id="s" value="Renamed" parent="1" dpng-ref="lib/object"/>"#).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(cell(&doc, "s").attribute("label"), Some("Renamed"));
    // A wrapper around a plain entry carries its label.
    let xml = expand(r#"<UserObject id="u" label="Tagged" tag="x" dpng-ref="lib/icon"><mxCell parent="1"/></UserObject>"#)
        .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let wrapper = cell(&doc, "u");
    assert_eq!(wrapper.tag_name().name(), "UserObject");
    assert_eq!(wrapper.attribute("label"), Some("Tagged"));
    assert_eq!(wrapper.attribute("tag"), Some("x"));
    assert_eq!(
        wrapper.first_element_child().unwrap().attribute("value"),
        None
    );
}

#[test]
fn misuse_of_an_entry_is_reported_with_codes() {
    assert_eq!(
        codes(r#"<mxCell id="x" vertex="1" parent="1" dpng-ref="lib/line"/>"#),
        [Code::RefKind]
    );
    assert_eq!(
        codes(r#"<mxCell id="x" edge="1" parent="1" dpng-ref="lib/icon"/>"#),
        [Code::RefKind]
    );
    assert_eq!(
        codes(
            r#"<mxCell id="x" parent="1" dpng-ref="lib/card"><mxGeometry width="10" as="geometry"/></mxCell>"#
        ),
        [Code::RefOverride]
    );
    assert_eq!(
        codes(r#"<mxCell id="x" style="ellipse" parent="1" dpng-ref="lib/icon"/>"#),
        [Code::RefOverride]
    );
    assert_eq!(
        codes(r#"<mxCell id="x" parent="1" dpng-ref="lib/icon"><mxPoint as="extra"/></mxCell>"#),
        [Code::RefOverride]
    );
    assert_eq!(
        codes(r#"<mxCell id="x" parent="1" dpng-ref="lib/broken"/>"#),
        [Code::RefKind]
    );
    assert_eq!(
        codes(r#"<mxCell id="x" parent="1" dpng-ref="Lib/icon"/>"#),
        [Code::RefSyntax]
    );
    // Every missing reference is reported at once, with where it is.
    let problems = expand(
        r#"<mxCell id="x" parent="1" dpng-ref="lib/missing"/><mxCell id="y" parent="1" dpng-ref="other/thing"/>"#,
    )
    .unwrap_err();
    assert_eq!(problems.0.len(), 2);
    assert!(problems.0.iter().all(|d| d.code == Code::RefNotFound));
    assert_eq!(problems.0[0].location.cell.as_deref(), Some("x"));
    assert_eq!(problems.0[0].location.page_name.as_deref(), Some("P"));
}

#[test]
fn placeholders_on_any_page_expand_there() {
    let two = r#"<mxfile><diagram name="A"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/></root></mxGraphModel></diagram><diagram name="B"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="i" parent="1" dpng-ref="lib/icon"/></root></mxGraphModel></diagram></mxfile>"#;
    let project = project();
    let libraries = Libraries::new(vec![&project]);
    let expanded = diagram::expand(two.as_bytes(), None, &libraries).unwrap();
    assert_eq!(expanded.pages, 2);
    assert_eq!(expanded.expanded[0].location.page, Some(2));
    let doc = roxmltree::Document::parse(&expanded.xml).unwrap();
    let pages: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("diagram"))
        .collect();
    assert!(
        !pages[0]
            .descendants()
            .any(|n| n.attribute("id") == Some("i"))
    );
    assert!(
        pages[1]
            .descendants()
            .any(|n| n.attribute("id") == Some("i"))
    );
}

#[test]
fn libraries_parse_in_every_form_draw_io_writes() {
    let name = || LibraryName::parse("lib").unwrap();
    for text in [
        "<mxlibrary>not json</mxlibrary>",
        "<other>[]</other>",
        r#"<mxlibrary>[{"title":"no content"}]</mxlibrary>"#,
    ] {
        assert!(library::parse(name(), text.as_bytes()).is_err(), "{text}");
    }
    let json = r#"[{"title":"A","xml":"<mxGraphModel/>"}]"#;
    for text in [
        format!("<mxlibrary><![CDATA[{json}]]></mxlibrary>"),
        format!(
            "<mxlibrary>{}</mxlibrary>",
            json.replace('<', "&lt;").replace('>', "&gt;")
        ),
        format!(
            "<mxlibrary>{}</mxlibrary>",
            json.replace('<', r"\u003c").replace('>', r"\u003e")
        ),
    ] {
        let parsed = library::parse(name(), text.as_bytes()).unwrap();
        assert_eq!(parsed.entries[0].id.as_str(), "a", "{text}");
        assert!(parsed.entries[0].graph_model().unwrap().starts_with('<'));
    }
}
