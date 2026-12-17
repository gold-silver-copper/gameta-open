use super::*;
use voxphys_matter::{Material, Voxel};

fn scene() -> (Physics<Owner>, Voxel) {
    let mut materials = Materials::default();
    let row = materials.add(Material::solid("wood", 500.0)).unwrap();
    let physics = Physics::new(
        materials,
        Surfaces::default(),
        (Owner::Still, Object::new(1.0)),
    );
    (physics, Voxel::new(row, 2))
}

#[test]
fn restore_preserves_pending_edits_and_deferred_slot_reuse() {
    fn checkpoint<T: serde::Serialize + serde::de::DeserializeOwned>() {}
    checkpoint::<Physics<Owner>>();

    let (mut p, voxel) = scene();
    let mut object = Object::new(1.0);
    object.set(IVec3::ZERO, Some(voxel));
    let removed = p.add(object.clone(), Pose::IDENTITY, Kind::Dynamic);
    p.remove(removed);
    let id = p.add(object, Pose::IDENTITY, Kind::Dynamic);
    let key = Owner::Body(id);
    let before = p.body(id).unwrap().mass().kg;
    p.object_mut(key).unwrap().set(IVec3::X, Some(voxel));
    let stamp = p.scene().object(key).unwrap().stamp();
    // As on decode, the reverse index and shape slots are absent.
    p.ids.clear();
    p.shapes.clear();
    p.after_load().unwrap();
    assert_eq!(p.owner(key), Some(key));
    assert_eq!(p.scene().at(Vec3::splat(0.5), |_| true), Some((key, voxel)));
    assert_eq!(p.scene().object(key).unwrap().stamp(), stamp);
    assert_eq!(p.body(id).unwrap().mass().kg, before);
    assert_ne!(p.next_id(), removed);
    p.step(1.0 / 60.0);
    assert_eq!(p.next_id(), removed);
    assert_eq!(p.body(id).unwrap().mass().kg, 2.0 * before);
}

#[test]
fn restore_rejects_a_body_slot_claimed_twice() {
    let (mut p, _) = scene();
    let id = p.add(Object::new(1.0), Pose::IDENTITY, Kind::Static);
    p.remove(id);
    p.free.push(id.0);
    assert!(p.after_load().is_err());
}
