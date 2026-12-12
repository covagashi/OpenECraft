use super::*;

#[test]
fn an_id_is_a_client_and_a_counter() {
    let id = make(3, 42);
    assert_eq!((client_of(id), counter_of(id)), (3, 42));
    assert_eq!(make(0, 7), 7);
    assert_eq!(client_of(make(u16::MAX, COUNTER_MAX)), u16::MAX);
    assert_eq!(counter_of(make(u16::MAX, COUNTER_MAX)), COUNTER_MAX);
}

#[test]
fn a_guid_keeps_the_object_id_for_its_project_only() {
    let project = "0190c5d2-1111-7000-8000-000000000001";
    for id in [1, 42, make(3, 7), make(u16::MAX, COUNTER_MAX)] {
        let g = guid(project, id);
        assert_eq!((g.len(), &g[14..15]), (36, "8"), "{g}: a UUID of version 8");
        assert!(matches!(&g[19..20], "8" | "9" | "a" | "b"), "{g}: the variant of RFC 9562");
        assert_eq!(object_of_guid(project, &g), Some(id), "{g}");
        assert_eq!(object_of_guid(&g, &g), None, "another project");
    }
    assert_eq!(guid(project, 5), guid(project, 5), "derived, not random");
    assert_ne!(guid(project, 5), guid("", 5));
    assert_eq!(object_of_guid("", &guid("", 5)), None, "the GUIDs of projects without an ID are alike: none is taken for its own");
    for other in ["", "abc", "0190c5d2-1111-7000-8000-00000000000g", "{0190c5d2-1111-7000-8000-000000000001}"] {
        assert_eq!(object_of_guid(project, other), None, "{other}");
    }
}
