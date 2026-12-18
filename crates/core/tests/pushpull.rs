use glam::{DVec3, dvec3};
use sketchy_core::mesh::{Curve, FaceId, Mesh};

/// A closed polygon on the ground.
fn ground(m: &mut Mesh, pts: &[(f64, f64)]) {
    let mut p: Vec<DVec3> = pts.iter().map(|&(x, y)| dvec3(x, y, 0.0)).collect();
    p.push(p[0]);
    m.add_polyline(&p, None);
}

/// The face all of whose vertices `at` holds for.
fn face(m: &Mesh, at: impl Fn(DVec3) -> bool) -> FaceId {
    let f = m.faces().iter().position(|f| f.outer.iter().chain(f.holes.iter().flatten()).all(|h| at(m.pos(h.from))));
    FaceId(f.expect("face"))
}

fn centroid(m: &Mesh, f: FaceId) -> DVec3 {
    let l = &m.faces()[f.0].outer;
    l.iter().map(|h| m.pos(h.from)).sum::<DVec3>() / l.len() as f64
}

/// Every face of a convex volume faces away from `centre`, and every edge joins two faces.
fn closed_and_outward(m: &Mesh, centre: DVec3) -> bool {
    m.edges().iter().all(|e| e.faces.len() == 2)
        && (0..m.faces().len()).map(FaceId).all(|f| (centroid(m, f) - centre).dot(m.faces()[f.0].normal) > 0.0)
}

/// A 2000 x 1000 x `h` box on the ground.
fn boxed(h: f64) -> Mesh {
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0)]);
    assert!(m.push_pull(FaceId(0), h, false));
    m
}

fn top(m: &Mesh) -> FaceId {
    let z = m.bounds().unwrap().1.z;
    face(m, |p| (p.z - z).abs() < 1e-6)
}

// PUSH-004
#[test]
fn push_004_a_lone_rectangle_becomes_a_closed_box() {
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0)]);
    assert_eq!(m.faces()[0].normal, -DVec3::Z, "MESH-009: drawn on the ground it faces down");
    assert_eq!(m.pull_direction(FaceId(0)), DVec3::Z, "a positive distance moves it up");
    assert!(m.push_pull(FaceId(0), 500.0, false));
    assert_eq!((m.faces().len(), m.edges().len()), (6, 12));
    assert_eq!(m.bounds().unwrap(), (DVec3::ZERO, dvec3(2000.0, 1000.0, 500.0)));
    assert!(closed_and_outward(&m, dvec3(1000.0, 500.0, 250.0)));
    assert!(!m.push_pull(FaceId(0), 0.0, false), "no distance, no change");
    // Facing up, it is pulled up too, and the face left behind faces down.
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0)]);
    m.reverse(FaceId(0));
    assert!(m.push_pull(FaceId(0), 500.0, false));
    assert_eq!(m.bounds().unwrap().1.z, 500.0);
    assert!(closed_and_outward(&m, dvec3(1000.0, 500.0, 250.0)));
}

// PUSH-004
#[test]
fn push_004_half_of_a_split_rectangle_becomes_a_closed_box_on_the_other() {
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0)]);
    m.add_edge(dvec3(1000.0, 0.0, 0.0), dvec3(1000.0, 1000.0, 0.0));
    let left = face(&m, |p| p.x <= 1000.0);
    assert_eq!(m.pull_direction(left), DVec3::Z);
    assert!(m.push_pull(left, 500.0, false));
    assert_eq!(m.faces().len(), 7, "the box's six and the other half");
    let shared = m.edges().iter().filter(|e| e.faces.len() == 3).count();
    assert_eq!(shared, 1, "the edge between the halves bounds the box's bottom, its side and the other half");
    let block: Vec<FaceId> = (0..7).map(FaceId).filter(|&f| centroid(&m, f).x <= 1000.0).collect();
    assert_eq!(block.len(), 6);
    assert!(block.iter().all(|&f| (centroid(&m, f) - dvec3(500.0, 500.0, 250.0)).dot(m.faces()[f.0].normal) > 0.0), "faces out");
}

// PUSH-004, PUSH-005
#[test]
fn push_004_pulling_up_ground_faces_beside_a_box_extends_it() {
    // Both halves of a split rectangle pulled up make one box.
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0)]);
    m.add_edge(dvec3(1000.0, 0.0, 0.0), dvec3(1000.0, 1000.0, 0.0));
    assert!(m.push_pull(face(&m, |p| p.x <= 1000.0), 500.0, false));
    let right = face(&m, |p| p.x >= 1000.0 && p.z == 0.0);
    assert_eq!(m.pull_direction(right), DVec3::Z);
    assert!(m.push_pull(right, 500.0, false));
    assert_eq!((m.faces().len(), m.edges().len()), (6, 12));
    assert!(closed_and_outward(&m, dvec3(1000.0, 500.0, 250.0)));
    // A rectangle drawn against a box's foot, pulled up lower than it, steps its side.
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]);
    assert!(m.push_pull(FaceId(0), 1000.0, false));
    ground(&mut m, &[(1000.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (1000.0, 1000.0)]);
    assert!(m.push_pull(face(&m, |p| p.x >= 1000.0 && p.z == 0.0), 300.0, false));
    assert!(m.edges().iter().all(|e| e.faces.len() == 2), "closed");
    let normal = |at: &dyn Fn(DVec3) -> bool| m.faces()[face(&m, at).0].normal;
    assert_eq!(normal(&|p| p.x >= 1000.0 && p.z == 300.0), DVec3::Z);
    assert_eq!(normal(&|p| p.x == 2000.0), DVec3::X);
    assert_eq!(normal(&|p| p.x == 1000.0 && p.z >= 300.0), DVec3::X, "the box's side above the step");
    assert!(m.faces().iter().all(|f| f.normal != -DVec3::X || m.pos(f.outer[0].from).x == 0.0), "no wall left inside");
}

// PUSH-004
#[test]
fn push_004_pulling_a_box_top_makes_it_taller_without_a_seam() {
    let mut m = boxed(500.0);
    let t = top(&m);
    assert_eq!(m.pull_direction(t), DVec3::Z);
    assert!(m.push_pull(t, 300.0, false));
    assert_eq!((m.faces().len(), m.edges().len()), (6, 12));
    assert_eq!(m.bounds().unwrap().1.z, 800.0);
    assert!(closed_and_outward(&m, dvec3(1000.0, 500.0, 400.0)));
}

// PUSH-004
#[test]
fn push_004_the_sides_of_a_hole_face_into_it() {
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]);
    ground(&mut m, &[(400.0, 400.0), (600.0, 400.0), (600.0, 600.0), (400.0, 600.0)]);
    let inner = face(&m, |p| p.x >= 400.0 && p.x <= 600.0 && p.y >= 400.0 && p.y <= 600.0);
    m.erase(&[], &[inner]);
    assert!(m.push_pull(FaceId(0), 300.0, false));
    assert_eq!((m.faces().len(), m.edges().len()), (10, 24));
    let wall = face(&m, |p| p.x == 400.0);
    assert_eq!(m.faces()[wall.0].normal, DVec3::X);
    let wall = face(&m, |p| p.x == 0.0);
    assert_eq!(m.faces()[wall.0].normal, -DVec3::X);
}

// PUSH-004
#[test]
fn push_004_a_rectangle_on_a_box_top_pulls_into_a_block_and_pushes_into_a_pocket() {
    let on_top = |m: &mut Mesh| {
        let r = [(500.0, 250.0), (1500.0, 250.0), (1500.0, 750.0), (500.0, 750.0), (500.0, 250.0)];
        m.add_polyline(&r.map(|(x, y)| dvec3(x, y, 500.0)), None);
        face(m, |p| p.z == 500.0 && p.x >= 500.0 && p.x <= 1500.0 && p.y >= 250.0 && p.y <= 750.0)
    };
    let mut m = boxed(500.0);
    let r = on_top(&mut m);
    assert!(m.push_pull(r, 300.0, false));
    assert_eq!(m.faces().len(), 11);
    assert_eq!(m.faces().iter().filter(|f| f.normal == DVec3::Z).count(), 2, "the frame and the block's top; none left under it");
    assert!(m.edges().iter().all(|e| e.faces.len() == 2));
    let mut m = boxed(500.0);
    let r = on_top(&mut m);
    assert!(m.push_pull(r, -200.0, false));
    assert_eq!(m.faces().len(), 11);
    let floor = face(&m, |p| p.z == 300.0);
    assert_eq!(m.faces()[floor.0].normal, DVec3::Z);
    let wall = face(&m, |p| p.x == 500.0);
    assert_eq!(m.faces()[wall.0].normal, DVec3::X, "the pocket's walls face into it");
}

// PUSH-005
#[test]
fn push_005_pushing_a_box_top_down_makes_it_lower() {
    let mut m = boxed(500.0);
    assert!(m.push_pull(top(&m), -200.0, false));
    assert_eq!((m.faces().len(), m.edges().len()), (6, 12));
    assert_eq!(m.bounds().unwrap().1.z, 300.0);
    assert!(closed_and_outward(&m, dvec3(1000.0, 500.0, 150.0)));
    // Down onto the bottom, nothing is left.
    assert!(m.push_pull(top(&m), -300.0, false));
    assert_eq!((m.faces().len(), m.edges().len(), m.vertices().len()), (0, 0, 0));
}

// PUSH-005
#[test]
fn push_005_pushing_a_rectangle_through_a_wall_cuts_a_hole() {
    // A wall 2000 long, 200 thick and 2000 high, with a rectangle on its front face.
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 200.0), (0.0, 200.0)]);
    assert!(m.push_pull(FaceId(0), 2000.0, false));
    let window = [(500.0, 500.0), (1500.0, 500.0), (1500.0, 1500.0), (500.0, 1500.0), (500.0, 500.0)];
    m.add_polyline(&window.map(|(x, z)| dvec3(x, 0.0, z)), None);
    let r = face(&m, |p| p.y == 0.0 && p.x >= 500.0 && p.x <= 1500.0 && p.z >= 500.0 && p.z <= 1500.0);
    assert_eq!(m.faces()[r.0].normal, -DVec3::Y);
    assert!(m.push_pull(r, -200.0, false));
    assert_eq!(m.faces().len(), 10);
    let back = face(&m, |p| p.y == 200.0);
    assert_eq!((m.faces()[back.0].normal, m.faces()[back.0].holes.len()), (DVec3::Y, 1));
    let front = face(&m, |p| p.y == 0.0);
    assert_eq!(m.faces()[front.0].holes.len(), 1);
    // The hole's lining faces into it.
    let lining = face(&m, |p| p.x == 500.0);
    assert_eq!(m.faces()[lining.0].normal, DVec3::X);
    assert!(m.edges().iter().all(|e| e.faces.len() == 2), "still closed");
}

// PUSH-006
#[test]
fn push_006_a_copy_leaves_the_face_in_place() {
    let mut m = boxed(500.0);
    assert!(m.push_pull(top(&m), 300.0, true));
    assert_eq!((m.faces().len(), m.edges().len()), (11, 20));
    assert!(m.faces().iter().filter(|f| f.normal == DVec3::Z).count() == 2);
    // Pushed in, the box keeps its sides and gains a face inside.
    let mut m = boxed(500.0);
    assert!(m.push_pull(top(&m), -200.0, true));
    assert_eq!(m.faces().len(), 11);
    assert_eq!(m.bounds().unwrap().1.z, 500.0);
}

// PUSH-007
#[test]
fn push_007_only_joins_within_an_arc_are_soft() {
    let mut m = Mesh::new();
    let arc = Curve { centre: dvec3(500.0, 0.0, 0.0), normal: DVec3::Z, start: dvec3(500.0, 0.0, 0.0), sweep: std::f64::consts::PI, segments: 12, polygon: false };
    let pts = arc.points();
    m.add_polyline(&pts, Some(arc));
    m.add_edge(pts[12], pts[0]);
    assert_eq!(m.faces().len(), 1);
    assert!(m.push_pull(FaceId(0), 300.0, false));
    assert_eq!(m.edges().iter().filter(|e| e.soft).count(), 11);
    assert_eq!(m.curves().len(), 2);
}

// PUSH-007, MESH-015
#[test]
fn push_007_a_pulled_circle_is_a_smooth_cylinder() {
    let mut m = Mesh::new();
    let c = Curve { centre: DVec3::ZERO, normal: DVec3::Z, start: dvec3(500.0, 0.0, 0.0), sweep: std::f64::consts::TAU, segments: 24, polygon: false };
    m.add_polyline(&c.points(), Some(c));
    assert!(m.push_pull(FaceId(0), 1000.0, false));
    assert_eq!((m.faces().len(), m.edges().len()), (26, 72));
    assert_eq!(m.edges().iter().filter(|e| e.soft).count(), 24);
    assert_eq!(m.curves().len(), 2);
    assert_eq!(m.curves()[1].centre, dvec3(0.0, 0.0, 1000.0));
    assert!(m.edges().iter().filter(|e| m.pos(e.ends[0]).z == 1000.0 && m.pos(e.ends[1]).z == 1000.0).all(|e| e.curve == Some(sketchy_core::mesh::CurveId(1))));
    assert!(closed_and_outward(&m, dvec3(0.0, 0.0, 500.0)));
    // Pulled again, the sides stretch and their soft edges heal into one each.
    let t = top(&m);
    assert!(m.push_pull(t, 500.0, false));
    assert_eq!((m.faces().len(), m.edges().len()), (26, 72));
    assert_eq!(m.edges().iter().filter(|e| e.soft).count(), 24);
}
