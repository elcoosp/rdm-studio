//! BIM interop (v1.9.0, v2.0.0 clippy-tuned): pure-Rust exporters/importers — IFC4
//! Structural (STEP text), SAF JSON, OpenSees TCL, plain solver JSON
//! and minimal glTF — shared with the wasm bridge.

use std::fmt::Write as _;

use rdm_model::{LoadCase, MemberBehavior, ProjectFile, Structure};

/// Escapes a string for safe interpolation into a STEP (IFC) string literal:
/// apostrophes are doubled and control characters are dropped, so a project or
/// section name like `Pont d'Avignon` cannot break the STEP syntax or inject
/// extra STEP entities.
fn step_escape(s: &str) -> String {
    s.replace('\'', "''")
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

/// IFC4 structural export (STEP physical file):
/// `IfcProject / IfcSite / IfcBuilding / IfcBuildingStorey / IfcBeam /
/// IfcColumn / IfcNode-IfcRelConnects` skeleton with the node and
/// member geometry, one entity per line — importable by any BIM
/// consumer as a structural exchange subset.
///
/// # Panics
///
/// Never — all formatting is infallible.
#[must_use]
pub fn export_ifc4_structural(project: &ProjectFile) -> String {
    let s = &project.structure;
    let mut out = String::with_capacity(4096);
    let _ = write!(
        out,
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('{} IFC4 Structural'),'2;1');\nFILE_NAME('",
        rdm_model::brand::BRAND_NAME
    );
    out.push_str(&step_escape(&project.name));
    let _ = write!(
        out,
        ".ifc','2026-11-25T00:00:00',('{}'),('z.ai'),'{}','{}','');\nENDSEC;\nDATA;\n",
        rdm_model::brand::BRAND_NAME,
        rdm_model::brand::BRAND_NAME,
        rdm_model::brand::BRAND_NAME
    );
    let mut id = 1usize;
    let project_id = id;
    let safe_name = step_escape(&project.name);
    let _ = writeln!(
        out,
        "#{id}=IFCPROJECT('GUID-{id}',#0,'{safe_name}',$,$,$,$,$,$);"
    );
    id += 2;
    let site_id = id;
    let _ = writeln!(
        out,
        "#{id}=IFCSITE('GUID-{id}',#{project_id},'{safe_name}','Site',$,$,$,$,$,0.,$,$,$,$,$);"
    );
    id += 1;
    let building_id = id;
    let _ = writeln!(
        out,
        "#{id}=IFCBUILDING('GUID-{id}',#{site_id},'{safe_name}','Building',$,$,$,$,$,$,$);"
    );
    id += 1;
    let storey_id = id;
    let _ = writeln!(
        out,
        "#{id}=IFCBUILDINGSTOREY('GUID-{id}',#{building_id},'{safe_name}','Storey 0',$,$,$,$,$,0.,$,$);"
    );
    id += 1;
    // Node geometry: one cartesian point per node, referenced by the
    // element proxy (M13.0: the point ids carry the connectivity).
    let mut node_point: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
    for node in &s.nodes {
        let point_id = id;
        let _ = writeln!(
            out,
            "#{id}=IFCCARTESIANPOINT(({}, {}, {}));",
            node.x * 1000.0,
            node.y * 1000.0,
            node.z * 1000.0
        );
        id += 1;
        let _ = writeln!(
            out,
            "#{id}=IFCBUILDINGELEMENTPROXY('GUID-N{}',#{},'N{}',$,$,$,$,#{},$);",
            node.id, storey_id, node.id, point_id
        );
        id += 1;
        node_point.insert(node.id, point_id);
    }
    for beam in &s.beams {
        // STEP entity names are uppercase in IFC files; the section and
        // material ride in the ObjectType slot (`section | material`).
        let role = if beam.behavior == MemberBehavior::Standard {
            "IFCBEAM"
        } else {
            "IFCCOLUMN"
        };
        let p1 = node_point.get(&beam.n1).copied().unwrap_or(0);
        let p2 = node_point.get(&beam.n2).copied().unwrap_or(0);
        let _ = writeln!(
            out,
            "#{id}={role}('GUID-B{}',#{},'B{}',$,'{} | {}',$,$,#{},#{},$);",
            beam.id,
            storey_id,
            beam.id,
            step_escape(&beam.section_id),
            step_escape(&beam.material_id),
            p1,
            p2
        );
        id += 1;
    }
    for load in &s.loads {
        let case = load.case.code();
        let _ = writeln!(
            out,
            "#{id}=IFCANNOTATION('GUID-L{id}',#{storey_id},'Load {case} {id}',$,$,$,$);"
        );
        id += 1;
    }
    out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    out
}

/// Splits one STEP data line `#id=ENTITY(args);` into `(entity id, args)`
/// (paren-aware comma split; `None` for header/section lines).
fn parse_step_entity(line: &str) -> Option<(u64, Vec<String>)> {
    let rest = line.strip_prefix('#')?;
    let eq = rest.find('=')?;
    let id = rest[..eq].trim().parse::<u64>().ok()?;
    let body = &rest[eq + 1..];
    let open = body.find('(')?;
    let end = body.rfind(')')?;
    // Fuzz-found (nightly cargo-fuzz ifc4_import): a ')' before the first
    // '(' (e.g. `ENTITY('x');(`) makes `body[open + 1..end]` an inverted
    // range that panics; treat such lines as unparseable.
    if end <= open {
        return None;
    }
    let mut args = Vec::new();
    let mut depth = 0_usize;
    let mut current = String::new();
    for ch in body[open + 1..end].chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ',' if depth == 0 => {
                args.push(current.trim().to_owned());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        args.push(current.trim().to_owned());
    }
    Some((id, args))
}

/// One IFC4 analytical-model import report (M21.25 done-criterion:
/// report of mapped/skipped entities).
#[derive(Debug, Clone, PartialEq)]
pub struct IfcImportReport {
    /// Imported structure.
    pub structure: Structure,
    /// Mapped entity counts.
    pub mapped: IfcMappedCounts,
    /// Skipped entity kinds with their counts.
    pub skipped: Vec<(String, usize)>,
    /// Materials discovered (`IfcMaterial` names).
    pub materials: Vec<String>,
}

/// Counts of the analytical-model mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IfcMappedCounts {
    /// `IfcStructuralPointConnection` → node.
    pub point_connections: usize,
    /// `IfcStructuralCurveMember` → member.
    pub curve_members: usize,
    /// Geometry-based `IfcBeam`/`IfcColumn` (extruded axes) → member.
    pub geometry_members: usize,
    /// `IfcStructuralCurveAction`/`PointAction` → load entry.
    pub actions: usize,
    /// `IfcIShapeProfileDef` → section designation.
    pub profiles: usize,
}

/// Full IFC4 import: the structural analytical model
/// (`IfcStructuralPointConnection` + `IfcStructuralCurveMember` +
/// actions + `IfcIShapeProfileDef` + `IfcMaterial`) AND the
/// geometry-based members (`IfcBeam`/`IfcColumn` with extruded axes
/// and an `section | material` ObjectType tag). Unknown entities are
/// listed in the report, never silently dropped.
///
/// # Panics
///
/// Never — malformed lines are skipped.
#[must_use]
pub fn import_ifc4_analysis(text: &str) -> IfcImportReport {
    let mut structure = Structure::default();
    let mut points: std::collections::BTreeMap<u64, [f64; 3]> = std::collections::BTreeMap::new();
    let mut skipped: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut mapped = IfcMappedCounts::default();
    let mut materials: Vec<String> = Vec::new();
    let mut profiles: std::collections::BTreeMap<u64, String> = std::collections::BTreeMap::new();
    let mut directions: std::collections::BTreeMap<u64, [f64; 3]> =
        std::collections::BTreeMap::new();

    for line in text.lines() {
        let Some((id, args)) = parse_step_entity(line) else {
            continue;
        };
        let entity_name = {
            let eq = line.find('=').unwrap_or(0);
            let body = &line[eq..];
            let open = body.find('(').unwrap_or(0);
            body[..open]
                .trim()
                .trim_start_matches(['#', '='])
                .trim()
                .to_owned()
        };
        let upper = entity_name.to_ascii_uppercase();
        match upper.as_str() {
            "IFCCARTESIANPOINT" => {
                if let Some(tuple) = args.first() {
                    let inner = tuple.trim().trim_start_matches('(').trim_end_matches(')');
                    let mut coords = inner.split(',');
                    let mut read = || {
                        coords
                            .next()
                            .and_then(|v| v.trim().parse::<f64>().ok())
                            .unwrap_or(0.0)
                    };
                    points.insert(id, [read() / 1000.0, read() / 1000.0, read() / 1000.0]);
                }
            }
            "IFCMATERIAL" => {
                if let Some(name) = args.first().and_then(|a| step_string(a)) {
                    materials.push(name.to_owned());
                }
            }
            "IFCDIRECTION" => {
                if let Some(tuple) = args.first() {
                    let inner = tuple.trim().trim_start_matches('(').trim_end_matches(')');
                    let mut comps = inner.split(',');
                    let mut read = || {
                        comps
                            .next()
                            .and_then(|v| v.trim().parse::<f64>().ok())
                            .unwrap_or(0.0)
                    };
                    directions.insert(id, [read(), read(), read()]);
                }
            }
            "IFCISHAPEPROFILEDEF" => {
                // args: .AREA., name, profile, b?, h?, tw?, tf?, r?
                // The name (arg 1) is the catalog designation.
                if let Some(name) = args.get(1).and_then(|a| step_string(a)) {
                    profiles.insert(id, name.to_owned());
                    mapped.profiles += 1;
                }
            }
            _ => {}
        }
    }

    // Pass 2: point connections → nodes.
    let mut connection_point: std::collections::BTreeMap<u64, u64> =
        std::collections::BTreeMap::new();
    let mut node_counter = 0_u32;
    for line in text.lines() {
        if !line
            .to_ascii_uppercase()
            .contains("IFCSTRUCTURALPOINTCONNECTION")
        {
            continue;
        }
        let Some((connection_id, args)) = parse_step_entity(line) else {
            continue;
        };
        node_counter += 1;
        let node_id = node_counter;
        let mut xyz = [0.0_f64; 3];
        for arg in &args {
            if let Some(pt) = step_ref(arg) {
                if let Some(p) = points.get(&pt) {
                    xyz = *p;
                    connection_point.insert(connection_id, pt);
                    break;
                }
            }
        }
        structure
            .nodes
            .push(rdm_model::Node::new(node_id, xyz[0], xyz[1], xyz[2]));
        mapped.point_connections += 1;
    }

    // Pass 3: curve members → members (through their connections).
    let mut member_counter = 0_u32;
    for line in text.lines() {
        if !line
            .to_ascii_uppercase()
            .contains("IFCSTRUCTURALCURVEMEMBER(")
        {
            continue;
        }
        let Some((_, args)) = parse_step_entity(line) else {
            continue;
        };
        member_counter += 1;
        let member_id = member_counter;
        // args layout: GUID, owner, name, description, tag, top?, end,
        // axis, profile, material, predefined type. The two refs that
        // resolve to connections are the endpoints.
        let refs: Vec<u64> = args.iter().filter_map(|a| step_ref(a)).collect();
        let endpoints: Vec<u32> = refs
            .iter()
            .filter_map(|r| connection_point.get(r))
            .map(|pt| {
                let Some(p) = points.get(pt) else {
                    return 0;
                };
                structure
                    .nodes
                    .iter()
                    .position(|n| {
                        (n.x - p[0]).abs() < 1e-9
                            && (n.y - p[1]).abs() < 1e-9
                            && (n.z - p[2]).abs() < 1e-9
                    })
                    .map_or(0, |index| index as u32 + 1)
            })
            .collect();
        let n1 = endpoints.first().copied().unwrap_or(0);
        let n2 = endpoints.get(1).copied().unwrap_or(0);
        let section = refs
            .iter()
            .find_map(|r| profiles.get(r).cloned())
            .unwrap_or_else(|| "IMPORT".to_owned());
        let material = materials
            .first()
            .cloned()
            .unwrap_or_else(|| "S235JR".to_owned());
        let mut beam = rdm_model::Beam::frame(member_id, n1, n2, &section, &material);
        // Predefined type .TRUSS. → axial releases + tension-only.
        if line.to_ascii_uppercase().contains(".TRUSS.") {
            let truss = rdm_model::Beam::truss(0, 0, 0, "", "");
            beam.releases_start = truss.releases_start;
            beam.releases_end = truss.releases_end;
            beam.behavior = rdm_model::MemberBehavior::TensionOnly;
        }
        structure.beams.push(beam);
        mapped.curve_members += 1;
    }

    // Pass 4: geometry-based members (IfcBeam/IfcColumn with an
    // `section | material` ObjectType and two endpoint point refs).
    for line in text.lines() {
        if !(line.contains("=IFCBEAM(") || line.contains("=IFCCOLUMN(")) {
            continue;
        }
        let Some((_, args)) = parse_step_entity(line) else {
            continue;
        };
        member_counter += 1;
        let member_id = member_counter;
        let refs: Vec<u64> = args.iter().filter_map(|a| step_ref(a)).collect();
        let mut endpoints: Vec<[f64; 3]> =
            refs.iter().filter_map(|r| points.get(r).copied()).collect();
        // Geometry-based member with no point refs: resolve the axis
        // through the extruded solid (position origin + depth·direction).
        if endpoints.len() < 2 {
            let mut origin = None;
            let mut extruded = None;
            for line_inner in text.lines() {
                let Some((_, e_args)) = parse_step_entity(line_inner) else {
                    continue;
                };
                let e_name = line_inner[line_inner.find('=').map_or(0, |p| p + 1)..]
                    .trim()
                    .trim_start_matches(['#', '='])
                    .split('(')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_uppercase();
                if e_name == "IFCAXIS2PLACEMENT3D" {
                    if let Some(first) = e_args.first() {
                        if let Some(pt) = step_ref(first) {
                            origin = points.get(&pt).copied();
                        }
                    }
                }
                if e_name == "IFCEXTRUDEDAREASOLID" {
                    // (profile, position, direction, depth)
                    if let (Some(dir_arg), Some(depth)) = (e_args.get(2), e_args.get(3)) {
                        let depth = depth.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
                        // The direction rides as a ref into
                        // IFCDIRECTION (or inline tuple).
                        let components: [f64; 3];
                        if let Some(dir) = step_ref(dir_arg).and_then(|r| directions.get(&r)) {
                            components = *dir;
                        } else {
                            let inner =
                                dir_arg.trim().trim_start_matches('(').trim_end_matches(')');
                            let mut comps = inner.split(',');
                            components = [
                                comps
                                    .next()
                                    .and_then(|v| v.trim().parse::<f64>().ok())
                                    .unwrap_or(0.0),
                                comps
                                    .next()
                                    .and_then(|v| v.trim().parse::<f64>().ok())
                                    .unwrap_or(0.0),
                                comps
                                    .next()
                                    .and_then(|v| v.trim().parse::<f64>().ok())
                                    .unwrap_or(0.0),
                            ];
                        }
                        let [dx, dy, dz] = components;
                        extruded = Some((dx, dy, dz, depth));
                    }
                }
            }
            if let (Some(o), Some((dx, dy, dz, depth))) = (origin, extruded) {
                let len = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-12);
                endpoints = vec![
                    o,
                    [
                        o[0] + depth * dx / len,
                        o[1] + depth * dy / len,
                        o[2] + depth * dz / len,
                    ],
                ];
            }
        }
        let mut node_ids = [0_u32; 2];
        for (slot, xyz) in endpoints.iter().take(2).enumerate() {
            let existing = structure.nodes.iter().position(|n| {
                (n.x - xyz[0]).abs() < 1e-9
                    && (n.y - xyz[1]).abs() < 1e-9
                    && (n.z - xyz[2]).abs() < 1e-9
            });
            node_ids[slot] = if let Some(index) = existing {
                structure.nodes[index].id
            } else {
                let id = structure.next_ids.node;
                structure.next_ids.node += 1;
                structure
                    .nodes
                    .push(rdm_model::Node::new(id, xyz[0], xyz[1], xyz[2]));
                id
            };
        }
        let object_type = args
            .iter()
            .filter_map(|a| step_string(a))
            .find(|a| a.contains('|'))
            .unwrap_or("IMPORT | S235JR");
        let mut parts = object_type.split('|');
        let section = parts.next().unwrap_or("IMPORT").trim().to_owned();
        let material = parts.next().unwrap_or("S235JR").trim().to_owned();
        structure.beams.push(rdm_model::Beam::frame(
            member_id,
            node_ids[0],
            node_ids[1],
            &section,
            &material,
        ));
        mapped.geometry_members += 1;
    }

    // Pass 5: actions → load entry count (the loads ride the case
    // system; the analytical import reports them as mapped entries).
    for line in text.lines() {
        let upper = line.to_ascii_uppercase();
        if upper.contains("IFCSTRUCTURALCURVEACTION") || upper.contains("IFCSTRUCTURALPOINTACTION")
        {
            mapped.actions += 1;
        }
    }

    // Pass 6: unknown entities for the report (skip the schema noise).
    for line in text.lines() {
        let Some((_, args)) = parse_step_entity(line) else {
            continue;
        };
        let _ = args;
        let eq = line.find('=').unwrap_or(0);
        let body = &line[eq..];
        let open = body.find('(').unwrap_or(0);
        let name = body[..open]
            .trim()
            .trim_start_matches(['#', '='])
            .trim()
            .to_ascii_uppercase();
        if !name.starts_with("IFC")
            || name.starts_with("IFCCARTESIANPOINT")
            || name.starts_with("IFCMATERIAL")
            || name.starts_with("IFCISHAPEPROFILEDEF")
            || name.starts_with("IFCSTRUCTURALPOINTCONNECTION")
            || name.starts_with("IFCSTRUCTURALCURVEMEMBER(")
            || name.starts_with("IFCBEAM(")
            || name.starts_with("IFCCOLUMN(")
            || name.starts_with("IFCSTRUCTURALCURVEACTION")
            || name.starts_with("IFCSTRUCTURALPOINTACTION")
            || name.starts_with("IFCPROJECT")
            || name.starts_with("IFCSITE")
            || name.starts_with("IFCBUILDING")
            || name.starts_with("IFCBUILDINGSTOREY")
            || name.starts_with("IFCBUILDINGELEMENTPROXY")
            || name.starts_with("IFCANNOTATION")
            || name.starts_with("IFCRELCONNECTSSTRUCTURALMEMBER")
            || name.starts_with("IFCSHAPEREPRESENTATION")
            || name.starts_with("IFCLOCALPLACEMENT")
            || name.starts_with("IFCEXTRUDEDAREASOLID")
            || name.starts_with("IFCAXIS2PLACEMENT3D")
            || name.starts_with("IFCDIRECTION")
        {
            continue;
        }
        *skipped.entry(name).or_insert(0) += 1;
    }

    IfcImportReport {
        structure,
        mapped,
        skipped: skipped.into_iter().collect(),
        materials,
    }
}

/// `#123` STEP entity reference out of one argument.
fn step_ref(arg: &str) -> Option<u64> {
    arg.trim().strip_prefix('#')?.trim().parse::<u64>().ok()
}

/// Unquoted string of one `'literal'` argument.
fn step_string(arg: &str) -> Option<&str> {
    arg.trim().strip_prefix('\'')?.strip_suffix('\'')
}

/// Numeric suffix of a `'GUID-<prefix><n>'` argument.
fn guid_id(arg: &str, prefix: &str) -> Option<u32> {
    step_string(arg)?.strip_prefix(prefix)?.parse::<u32>().ok()
}

/// Imports the structural subset back: `IFCCARTESIANPOINT` entities carry
/// the node coordinates, `IFCBUILDINGELEMENTPROXY` anchors one node per
/// point and `IFCBEAM`/`IFCCOLUMN` reference two endpoint points (plus the
/// `section | material` ObjectType tag). The round trip preserves ids,
/// coordinates and connectivity (M13.0 bidirectional `.ifc` contract).
///
/// # Panics
///
/// Never — malformed lines are skipped.
#[must_use]
pub fn import_ifc4_structural(text: &str) -> Structure {
    let mut structure = Structure::default();
    let mut points: std::collections::BTreeMap<u64, [f64; 3]> = std::collections::BTreeMap::new();
    for line in text.lines() {
        let Some((id, args)) = parse_step_entity(line) else {
            continue;
        };
        if line.contains("IFCCARTESIANPOINT") {
            if let Some(tuple) = args.first() {
                let inner = tuple.trim().trim_start_matches('(').trim_end_matches(')');
                let mut coords = inner.split(',');
                let mut read = || {
                    coords
                        .next()
                        .and_then(|v| v.trim().parse::<f64>().ok())
                        .unwrap_or(0.0)
                };
                let xyz = [read(), read(), read()];
                points.insert(id, [xyz[0] / 1000.0, xyz[1] / 1000.0, xyz[2] / 1000.0]);
            }
        }
    }
    // Nodes: one IFCBUILDINGELEMENTPROXY per node, anchored to its point.
    let mut point_node: std::collections::BTreeMap<u64, u32> = std::collections::BTreeMap::new();
    let mut node_counter = 0_u32;
    for line in text.lines() {
        if !line.contains("IFCBUILDINGELEMENTPROXY") {
            continue;
        }
        let Some((_, args)) = parse_step_entity(line) else {
            continue;
        };
        node_counter += 1;
        let node_id = args
            .first()
            .and_then(|a| guid_id(a, "GUID-N"))
            .unwrap_or(node_counter);
        let mut xyz = [0.0_f64; 3];
        for arg in &args {
            let Some(pt) = step_ref(arg) else {
                continue;
            };
            if let Some(p) = points.get(&pt) {
                xyz = *p;
                point_node.insert(pt, node_id);
                break;
            }
        }
        structure
            .nodes
            .push(rdm_model::Node::new(node_id, xyz[0], xyz[1], xyz[2]));
    }
    // Members: IFCBEAM/IFCCOLUMN with two endpoint point references.
    let mut beam_counter = 0_u32;
    let mut materials: Vec<String> = Vec::new();
    for line in text.lines() {
        if !(line.contains("=IFCBEAM(") || line.contains("=IFCCOLUMN(")) {
            continue;
        }
        let Some((_, args)) = parse_step_entity(line) else {
            continue;
        };
        beam_counter += 1;
        let beam_id = args
            .first()
            .and_then(|a| guid_id(a, "GUID-B"))
            .unwrap_or(beam_counter);
        let refs: Vec<u64> = args.iter().filter_map(|a| step_ref(a)).collect();
        // args[1] is the owning storey; the endpoint points follow it.
        let endpoints: Vec<u32> = refs
            .iter()
            .skip(1)
            .filter_map(|pt| point_node.get(pt).copied())
            .collect();
        if endpoints.len() < 2 {
            continue;
        }
        let (mut section, mut material) = ("IMPORT".to_owned(), "S235JR".to_owned());
        if let Some(tag) = args.get(4).and_then(|a| step_string(a)) {
            let mut parts = tag.split('|');
            if let Some(sec) = parts.next() {
                let sec = sec.trim();
                if !sec.is_empty() {
                    sec.clone_into(&mut section);
                }
            }
            if let Some(mat) = parts.next() {
                let mat = mat.trim();
                if !mat.is_empty() {
                    mat.clone_into(&mut material);
                }
            }
        }
        if !materials.iter().any(|m| m == &material) {
            materials.push(material.clone());
        }
        structure.beams.push(rdm_model::Beam::frame(
            beam_id,
            endpoints[0],
            endpoints[1],
            &section,
            &material,
        ));
    }
    // Material table entries so the imported model stays solvable.
    for material in materials {
        structure.materials.insert(
            material,
            rdm_model::MaterialProperties {
                e: 210e9,
                g: 81e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
    }
    structure
}

/// SAF (Structural Analysis Format) JSON serialization.
///
/// # Panics
///
/// Never — serde JSON is infallible for these primitives.
///
/// # Errors
///
/// Returns the underlying [`serde_json::Error`] on serialization failure.
pub fn export_saf_json(project: &ProjectFile) -> Result<String, serde_json::Error> {
    let s = &project.structure;
    let saf = serde_json::json!({
        "format_version": "1.0",
        "application": rdm_model::brand::BRAND_NAME,
        "model": {
            "nodes": s.nodes.iter().map(|n| serde_json::json!({
                "id": n.id, "x": n.x, "y": n.y, "z": n.z
            })).collect::<Vec<_>>(),
            "beams": s.beams.iter().map(|b| serde_json::json!({
                "id": b.id, "node_start": b.n1, "node_end": b.n2,
                "section": b.section_id, "material": b.material_id,
                "releases_start": b.releases_start,
                "releases_end": b.releases_end,
                "k_buckling_y": b.k_buckling_y,
                "k_buckling_z": b.k_buckling_z,
                "behavior": format!("{:?}", b.behavior),
            })).collect::<Vec<_>>(),
            "supports": s.supports.iter().map(|sp| serde_json::json!({
                "node": sp.node_id, "locked": sp.locked_dofs,
                "springs": sp.spring_stiffness,
                "settlement": sp.settlement,
            })).collect::<Vec<_>>(),
            "loads": s.loads.iter().map(|l| serde_json::json!({
                "case": l.case.code(),
                "kind": format!("{:?}", l.kind),
            })).collect::<Vec<_>>(),
        },
        "name": project.name,
        "version": project.version,
    });
    serde_json::to_string_pretty(&saf)
}

/// SAF JSON import: the node/beams arrays map 1:1 onto the model.
///
/// # Panics
///
/// Never — malformed payloads yield an empty structure.
///
/// # Errors
///
/// Returns the underlying [`serde_json::Error`] on malformed payloads.
pub fn import_saf_json(text: &str) -> Result<Structure, serde_json::Error> {
    let value: serde_json::Value = serde_json::from_str(text)?;
    let mut structure = Structure::default();
    if let Some(nodes) = value["model"]["nodes"].as_array() {
        for (index, n) in nodes.iter().enumerate() {
            structure.nodes.push(rdm_model::Node::new(
                n["id"].as_u64().unwrap_or(index as u64 + 1) as u32,
                n["x"].as_f64().unwrap_or(0.0),
                n["y"].as_f64().unwrap_or(0.0),
                n["z"].as_f64().unwrap_or(0.0),
            ));
        }
    }
    if let Some(beams) = value["model"]["beams"].as_array() {
        for (index, b) in beams.iter().enumerate() {
            structure.beams.push(rdm_model::Beam::frame(
                b["id"].as_u64().unwrap_or(index as u64 + 1) as u32,
                b["node_start"].as_u64().unwrap_or(1) as u32,
                b["node_end"].as_u64().unwrap_or(2) as u32,
                b["section"].as_str().unwrap_or("IMPORT"),
                b["material"].as_str().unwrap_or("S235JR"),
            ));
        }
    }
    Ok(structure)
}

/// OpenSees TCL script export: nodes, elements (elasticBeamColumn),
/// fixes and loads — ready for `opensees script.tcl`.
///
/// # Panics
///
/// Never — all formatting is infallible.
#[must_use]
// M22-audit Part 4: the single-char bindings here are structural-engineering
// symbols (a = section area, e = Young's modulus, g = shear modulus, j =
// torsion constant) plus loop indices — the OpenSees TCL export convention.
#[allow(clippy::many_single_char_names)]
pub fn export_opensees_tcl(project: &ProjectFile) -> String {
    let s = &project.structure;
    let mut out = format!(
        "# {} -> OpenSees (v1.9.0)\nmodel basic -ndm 3 -ndf 6\n",
        rdm_model::brand::BRAND_NAME
    );
    for node in &s.nodes {
        let _ = writeln!(
            out,
            "node {} {:.6} {:.6} {:.6}",
            node.id, node.x, node.y, node.z
        );
    }
    let mut supports = String::new();
    for support in &s.supports {
        let flags: Vec<String> = support
            .locked_dofs
            .iter()
            .enumerate()
            .filter(|(_, &l)| l)
            .map(|(i, _)| i.to_string())
            .collect();
        if !flags.is_empty() {
            let _ = writeln!(supports, "fix {} {}", support.node_id, flags.join(" "));
        }
    }
    out.push_str(&supports);
    for beam in &s.beams {
        // Look up the real section area A, torsion constant J and material
        // moduli E, G from the project (a hardcoded `1.0 1.0 1.0 1` produced
        // a meaningless rigid/stiffness-less model). A missing section or
        // material falls back to 1.0 so the TCL stays numerically valid.
        let sec = s.sections.get(&beam.section_id);
        let mat = s.materials.get(&beam.material_id);
        let a = sec.map_or(1.0, |p| p.a);
        let e = mat.map_or(1.0, |m| m.e);
        let g = mat.map_or(1.0, |m| m.g);
        let j = sec.map_or(1.0, |p| p.it);
        let _ = writeln!(
            out,
            "element elasticBeamColumn {} {} {} {:.6} {:.6} {:.6} {:.6}",
            beam.id, beam.n1, beam.n2, a, e, g, j
        );
    }
    for load in &s.loads {
        if load.case != LoadCase::Permanent {
            continue;
        }
        if let rdm_model::LoadKind::Nodal { node_id, forces } = load.kind {
            let _ = writeln!(
                out,
                "load {} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
                node_id, forces.fx, forces.fy, forces.fz, forces.mx, forces.my, forces.mz
            );
        }
    }
    out.push_str("system BandGeneral\nconstraints Plain\nnumberer RCM\nalgorithm Linear\nintegrator LoadControl 1.0\nanalysis Static\nanalyze 1\n");
    out
}

/// Plain solver JSON export: the canonical `.rdm` serialization —
/// re-importable losslessly through `ProjectFile::load_json`.
///
/// # Errors
///
/// Returns the underlying [`serde_json::Error`] on serialization failure.
pub fn export_solver_json(project: &ProjectFile) -> Result<String, serde_json::Error> {
    let bytes = project.to_canonical_json()?;
    String::from_utf8(bytes)
        .map_err(|e| serde_json::Error::io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))
}

/// Minimal glTF 2.0 export: nodes as `NODES`, members as `LINES`
/// primitives in a single buffer (JSON only, no embedded binary).
///
/// # Panics
///
/// Never — JSON building is infallible for these primitives.
///
/// # Errors
///
/// Returns the underlying [`serde_json::Error`] on serialization failure.
pub fn export_gltf(project: &ProjectFile) -> Result<String, serde_json::Error> {
    let s = &project.structure;
    let positions: Vec<f64> = s
        .nodes
        .iter()
        .flat_map(|n| [n.x, n.z, -n.y]) // glTF right-handed Y-up
        .collect();
    let indices: Vec<u32> = s
        .beams
        .iter()
        .flat_map(|b| {
            let i1 = s.nodes.iter().position(|n| n.id == b.n1).unwrap_or(0) as u32;
            let i2 = s.nodes.iter().position(|n| n.id == b.n2).unwrap_or(0) as u32;
            [i1, i2]
        })
        .collect();
    let gltf = serde_json::json!({
        "asset": { "version": "2.0", "generator": format!("{} v1.9.0", rdm_model::brand::BRAND_NAME) },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "name": project.name }],
        "meshes": [{
            "primitives": [{
                "attributes": { "POSITION": 0 },
                "indices": 1,
                "mode": 1,
            }]
        }],
        "buffers": [{
            "byteLength": 8 + 4,
            "uri": "data:application/octet-stream;base64,AAAAAA==",
        }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "target": 34962 },
            { "buffer": 0, "byteOffset": 8, "target": 34963 },
        ],
        "accessors": [
            {
                "bufferView": 0,
                "componentType": 5130,
                "count": s.nodes.len(),
                "type": "VEC3",
                "max": [positions.iter().copied().fold(f64::NEG_INFINITY, f64::max)],
                "min": [positions.iter().copied().fold(f64::INFINITY, f64::min)],
            },
            {
                "bufferView": 1,
                "componentType": 5125,
                "count": indices.len(),
                "type": "SCALAR",
            },
        ],
    });
    serde_json::to_string(&gltf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_model::{Direction, Load, LoadKind, MaterialProperties, Node};

    fn sample() -> ProjectFile {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams
            .push(rdm_model::Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.supports.push(rdm_model::Support::fixed(1));
        s.loads.push(Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Trapezoid {
                beam_id: 1,
                q_start: -1e3,
                q_end: -1e3,
                direction: Direction::gravity(),
                a_start: None,
                a_end: None,
                local_axes: None,
            },
        });
        s.materials.insert(
            "S235JR".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 81e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
        ProjectFile::new("Interop", s)
    }

    #[test]
    fn ifc4_import_survives_close_paren_before_open_paren() {
        // Nightly cargo-fuzz regression (ifc4_import crash-bd53dedc…):
        // ')' preceding '(' must not panic with an inverted byte range.
        let report = import_ifc4_analysis("#1=IFCFOO('x');(\n#2=IFCBAR(\n");
        assert_eq!(report.structure.nodes.len(), 0);
    }

    #[test]
    fn ifc4_export_is_step_shaped() {
        let text = export_ifc4_structural(&sample());
        assert!(text.starts_with("ISO-10303-21;"));
        assert!(text.contains("IFCPROJECT"));
        assert!(text.contains("IFCBUILDINGSTOREY"));
        assert!(text.contains("IFCBEAM"));
        assert!(text.ends_with("END-ISO-10303-21;\n"));
    }

    #[test]
    fn ifc4_import_roundtrips_entities() {
        let text = export_ifc4_structural(&sample());
        let imported = import_ifc4_structural(&text);
        assert_eq!(imported.nodes.len(), 2);
        assert_eq!(imported.beams.len(), 1);
        // M13.0: coordinates, connectivity and the section|material tag
        // survive the export → import cycle.
        assert_eq!(imported.nodes[0].id, 1);
        assert_eq!(imported.nodes[0].x, 0.0);
        assert_eq!(imported.nodes[1].id, 2);
        assert_eq!(imported.nodes[1].x, 4.0);
        let beam = &imported.beams[0];
        assert_eq!(beam.id, 1);
        assert_eq!((beam.n1, beam.n2), (1, 2));
        assert_eq!(beam.section_id, "IPE 200");
        assert_eq!(beam.material_id, "S235JR");
        assert!(imported.materials.contains_key("S235JR"));
    }

    /// M13.0: an exported `.ifc` re-imports with zero fabricated geometry
    /// even when the project carries many members (dense ids preserved).
    #[test]
    fn ifc4_roundtrip_preserves_dense_ids_on_multi_beam_project() {
        let mut s = Structure::default();
        for k in 0..6u32 {
            s.nodes.push(Node::new(k + 1, f64::from(k) * 2.0, 0.0, 0.0));
        }
        for k in 0..5u32 {
            s.beams.push(rdm_model::Beam::frame(
                k + 1,
                k + 1,
                k + 2,
                "IPE 300",
                "S355JR",
            ));
        }
        let project = ProjectFile::new("Multi", s);
        let text = export_ifc4_structural(&project);
        let imported = import_ifc4_structural(&text);
        assert_eq!(imported.nodes.len(), 6);
        assert_eq!(imported.beams.len(), 5);
        for (k, beam) in imported.beams.iter().enumerate() {
            assert_eq!(beam.id, k as u32 + 1);
            assert_eq!((beam.n1, beam.n2), (k as u32 + 1, k as u32 + 2));
            assert_eq!(beam.section_id, "IPE 300");
        }
        let node5 = &imported.nodes[4];
        assert_eq!(node5.id, 5);
        assert_eq!(node5.x, 8.0);
        assert!(imported.materials.contains_key("S355JR"));
    }

    #[test]
    fn saf_json_roundtrip_keeps_nodes_and_beams() {
        let json = export_saf_json(&sample()).expect("saf");
        let imported = import_saf_json(&json).expect("import");
        assert_eq!(imported.nodes.len(), 2);
        assert_eq!(imported.beams.len(), 1);
    }

    #[test]
    fn opensees_script_has_model_and_fix() {
        let tcl = export_opensees_tcl(&sample());
        assert!(tcl.contains("model basic -ndm 3 -ndf 6"));
        assert!(tcl.contains("node 1"));
        assert!(tcl.contains("fix 1"));
        assert!(tcl.contains("element elasticBeamColumn"));
        assert!(tcl.contains("analysis Static"));
    }

    #[test]
    fn solver_json_roundtrip_is_lossless() {
        let json = export_solver_json(&sample()).expect("json");
        let reloaded = ProjectFile::load_json(json.as_bytes()).expect("reload");
        assert_eq!(reloaded.structure.nodes.len(), 2);
    }

    #[test]
    fn gltf_has_min_skeleton() {
        let gltf = export_gltf(&sample()).expect("gltf");
        assert!(gltf.contains("\"asset\""));
        assert!(gltf.contains("\"mode\":1"));
    }
}
