//! DXF export of a section plane's cut (spec: dxf-export.md, ADR 0011): what the plane cuts and
//! what lies beyond it, drawn flat on layers named as meshar's drawings name them.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};

use crate::mesh::TOLERANCE;
use crate::model::{Model, Placement, UNTAGGED};
use crate::section::{ON_PLANE, SectionPlane};

const CUT: &str = "CUT";
const VISIBLE: &str = "VISIBLE";

/// The drawing's right and up as seen looking along `n`, the way the plane's arrows point: up is
/// the model's up, or Y when looking within a degree of straight up or down (DXFX-002), as at a
/// floor fitted a little off level.
fn view(n: DVec3) -> (DVec3, DVec3) {
    let v = if n.truncate().length() < 1f64.to_radians().sin() { DVec3::Y } else { DVec3::Z };
    let up = (v - n * v.dot(n)).normalize();
    (n.cross(up), up)
}

/// The part of a-b the plane keeps, as the viewport draws it (SCN-007).
fn kept(plane: &SectionPlane, a: DVec3, b: DVec3) -> Option<[DVec3; 2]> {
    let (da, db) = (plane.side(a), plane.side(b));
    match (da < -ON_PLANE, db < -ON_PLANE) {
        (true, true) => None,
        (false, false) => Some([a, b]),
        (away, _) => {
            let p = a + (b - a) * (da / (da - db)).clamp(0.0, 1.0);
            Some(if away { [p, b] } else { [a, p] })
        }
    }
}

/// The lines `segments` cover, each once: a cut crosses a face in one piece per triangle, and
/// edges behind one another draw as one (DXFX-004).
fn merged(segments: &[[DVec2; 2]]) -> Vec<[DVec2; 2]> {
    // The segments along each infinite line, by its direction and distance from the origin.
    let mut lines: BTreeMap<[i64; 3], (DVec2, f64, Vec<_>)> = BTreeMap::new();
    for &[a, b] in segments {
        if a.distance(b) <= TOLERANCE {
            continue;
        }
        let d = (b - a).normalize();
        let d = if d.x < -1e-9 || d.x <= 1e-9 && d.y < 0.0 { -d } else { d };
        let off = d.perp_dot(a);
        let key = [d.x * 1e6, d.y * 1e6, off * 100.0].map(|x| x.round() as i64);
        let (s, t) = (d.dot(a), d.dot(b));
        lines.entry(key).or_insert((d, off, Vec::new())).2.push((s.min(t), s.max(t)));
    }
    let mut out = Vec::new();
    for (d, off, mut spans) in lines.into_values() {
        spans.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut joined: Vec<(f64, f64)> = Vec::new();
        for (s, t) in spans {
            match joined.last_mut() {
                Some(last) if s <= last.1 + TOLERANCE => last.1 = last.1.max(t),
                _ => joined.push((s, t)),
            }
        }
        out.extend(joined.into_iter().map(|(s, t)| [s, t].map(|x| d * x + d.perp() * off)));
    }
    out
}

/// A tag's name as a layer's: without the characters DXF does not allow, or reads as an escape.
fn layer_name(tag: &str) -> String {
    tag.chars().map(|c| if c.is_control() || "<>/\\\":;?*|=,`^".contains(c) { '_' } else { c }).collect()
}

/// The tag of the innermost tagged group on the way to `p`.
fn tag_of<'a>(model: &'a Model, p: &Placement) -> Option<&'a str> {
    let mut d = crate::model::ROOT;
    let mut tag = UNTAGGED;
    for &i in &p.path {
        let inst = &model.defs[d].instances[i];
        if inst.tag != UNTAGGED {
            tag = inst.tag;
        }
        d = inst.def;
    }
    (tag != UNTAGGED).then(|| model.tags[tag].name.as_str())
}

/// The DXF file's bytes for the cut of `plane`, in model coordinates, through what `placements`
/// draw (DXFX-002, DXFX-003), or why there is none.
/// Edges behind faces are drawn too (DXFX-003).
pub fn export(model: &Model, placements: &[Placement], plane: &SectionPlane) -> Result<Vec<u8>, String> {
    let (right, up) = view(plane.normal);
    let flat = |s: [DVec3; 2]| s.map(|p| DVec2::new(p.dot(right), p.dot(up)));
    let mut cut = Vec::new();
    // DXF takes layer names in upper and lower case for the same, so the key is in lower case.
    let mut beyond: BTreeMap<String, (String, Vec<[DVec2; 2]>)> = BTreeMap::new();
    for p in placements {
        let mesh = &model.defs[p.def].mesh;
        cut.extend(plane.cut(mesh, &p.transform).into_iter().map(flat));
        let edges = mesh.edges().iter().filter(|e| !e.hidden && !e.soft).filter_map(|e| {
            let [a, b] = e.ends.map(|v| p.transform.transform_point3(mesh.pos(v)));
            kept(plane, a, b).map(flat)
        });
        let name = tag_of(model, p).map(layer_name).filter(|n| !n.trim().is_empty()).unwrap_or(VISIBLE.into());
        beyond.entry(name.to_lowercase()).or_insert((name, Vec::new())).1.extend(edges);
    }
    let mut layers = vec![(CUT.to_owned(), merged(&cut)), (VISIBLE.to_owned(), Vec::new())];
    for (name, segments) in beyond.into_values() {
        let lines = merged(&segments);
        match layers.iter_mut().find(|l| l.0.eq_ignore_ascii_case(&name)) {
            Some(l) => l.1.extend(lines),
            None if lines.is_empty() => {}
            None => layers.push((name, lines)),
        }
    }
    if layers.iter().all(|l| l.1.is_empty()) {
        return Err("the section plane leaves nothing to draw".into());
    }

    Ok(write(&layers).into_bytes())
}

/// The text of a DXF R2010 file in metres with `layers` of lines, in mm (ADR 0011). Beyond the
/// lines it holds what readers of R2000 and later expect in every file: the nine tables, the
/// model and paper space blocks and the root dictionary, each with its handle and owner.
fn write(layers: &[(String, Vec<[DVec2; 2]>)]) -> String {
    // The handles of what others refer to; the rest count up from 100, in hex.
    let [vport, ltype, layer, style, view_table, ucs, appid, dimstyle, blocks] = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    let [text_style, model, paper_space, root, groups] = [16, 17, 18, 19, 20];
    let mut next = 0xff;
    let mut new = || {
        next += 1;
        next
    };
    // Metres, to a millionth of a millimetre; + 0.0 makes -0 a 0.
    let m = |x: f64| (x * 1e6).round() / 1e9 + 0.0;
    let points = || layers.iter().flat_map(|l| l.1.iter().flatten());
    let lo = points().copied().reduce(DVec2::min).unwrap_or_default();
    let hi = points().copied().reduce(DVec2::max).unwrap_or_default();
    let (mid, size) = ((lo + hi) / 2.0, (hi - lo).max(DVec2::ONE));

    let mut body = String::new();
    let table = |name: &str, handle: u32, count: usize| {
        let more = if name == "DIMSTYLE" { "100\nAcDbDimStyleTable\n" } else { "" };
        format!("0\nTABLE\n2\n{name}\n5\n{handle:X}\n330\n0\n100\nAcDbSymbolTable\n70\n{count}\n{more}")
    };
    // A table's entry; a dimension style's handle has a group code of its own.
    let record = |kind: &str, class: &str, handle: u32, owner: u32, name: &str, rest: &str| {
        let code = if kind == "DIMSTYLE" { 105 } else { 5 };
        format!("0\n{kind}\n{code}\n{handle:X}\n330\n{owner:X}\n100\nAcDbSymbolTableRecord\n100\nAcDb{class}TableRecord\n2\n{name}\n{rest}")
    };
    const END: &str = "0\nENDTAB\n";

    body += "0\nSECTION\n2\nCLASSES\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n";
    // The view a program opens the drawing at: all of it, with a margin.
    body += &table("VPORT", vport, 1);
    let view = format!(
        "70\n0\n10\n0\n20\n0\n11\n1\n21\n1\n12\n{}\n22\n{}\n13\n0\n23\n0\n14\n1\n24\n1\n15\n1\n25\n1\n16\n0\n26\n0\n36\n1\n17\n0\n27\n0\n37\n0\n40\n{}\n41\n1.5\n42\n50\n43\n0\n44\n0\n50\n0\n51\n0\n71\n0\n72\n1000\n73\n1\n74\n3\n75\n0\n76\n0\n77\n0\n78\n0\n",
        m(mid.x),
        m(mid.y),
        m(size.y.max(size.x / 1.5) * 1.1)
    );
    body += &(record("VPORT", "Viewport", new(), vport, "*Active", &view) + END);
    body += &table("LTYPE", ltype, 3);
    for name in ["ByBlock", "ByLayer", "Continuous"] {
        body += &record("LTYPE", "Linetype", new(), ltype, name, "70\n0\n3\n\n72\n65\n73\n0\n40\n0\n");
    }
    body += END;
    let names: Vec<&str> = ["0"].into_iter().chain(layers.iter().map(|l| l.0.as_str()).filter(|n| *n != "0")).collect();
    body += &table("LAYER", layer, names.len());
    for name in names {
        body += &record("LAYER", "Layer", new(), layer, name, "70\n0\n62\n7\n6\nContinuous\n");
    }
    body += END;
    body += &table("STYLE", style, 1);
    body += &(record("STYLE", "TextStyle", text_style, style, "Standard", "70\n0\n40\n0\n41\n1\n50\n0\n71\n0\n42\n1\n3\ntxt\n4\n\n") + END);
    body += &(table("VIEW", view_table, 0) + END + &table("UCS", ucs, 0) + END);
    body += &(table("APPID", appid, 1) + &record("APPID", "RegApp", new(), appid, "ACAD", "70\n0\n") + END);
    body += &table("DIMSTYLE", dimstyle, 1);
    body += &(record("DIMSTYLE", "DimStyle", new(), dimstyle, "Standard", &format!("70\n0\n340\n{text_style:X}\n")) + END);
    body += &table("BLOCK_RECORD", blocks, 2);
    let spaces = [("*Model_Space", model, ""), ("*Paper_Space", paper_space, "67\n1\n")];
    for (name, handle, _) in spaces {
        body += &record("BLOCK_RECORD", "Block", handle, blocks, name, "");
    }
    body += END;
    body += "0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n";
    for (name, owner, paper) in spaces {
        body += &format!("0\nBLOCK\n5\n{:X}\n330\n{owner:X}\n100\nAcDbEntity\n{paper}8\n0\n100\nAcDbBlockBegin\n2\n{name}\n70\n0\n10\n0\n20\n0\n30\n0\n3\n{name}\n1\n\n", new());
        body += &format!("0\nENDBLK\n5\n{:X}\n330\n{owner:X}\n100\nAcDbEntity\n{paper}8\n0\n100\nAcDbBlockEnd\n", new());
    }
    body += "0\nENDSEC\n0\nSECTION\n2\nENTITIES\n";
    for (name, lines) in layers {
        for [a, b] in lines {
            body += &format!(
                "0\nLINE\n5\n{:X}\n330\n{model:X}\n100\nAcDbEntity\n8\n{name}\n100\nAcDbLine\n10\n{}\n20\n{}\n30\n0\n11\n{}\n21\n{}\n31\n0\n",
                new(), m(a.x), m(a.y), m(b.x), m(b.y)
            );
        }
    }
    body += "0\nENDSEC\n0\nSECTION\n2\nOBJECTS\n";
    body += &format!("0\nDICTIONARY\n5\n{root:X}\n330\n0\n100\nAcDbDictionary\n281\n1\n3\nACAD_GROUP\n350\n{groups:X}\n");
    body += &format!("0\nDICTIONARY\n5\n{groups:X}\n330\n{root:X}\n100\nAcDbDictionary\n281\n1\n");
    body += "0\nENDSEC\n0\nEOF\n";

    // R2010, metres, metric, and the first handle free.
    let header = format!(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1024\n9\n$HANDSEED\n5\n{:X}\n9\n$INSUNITS\n70\n6\n9\n$MEASUREMENT\n70\n1\n9\n$EXTMIN\n10\n{}\n20\n{}\n30\n0\n9\n$EXTMAX\n10\n{}\n20\n{}\n30\n0\n0\nENDSEC\n",
        new(), m(lo.x), m(lo.y), m(hi.x), m(hi.y)
    );
    (header + &body).replace('\n', "\r\n")
}
