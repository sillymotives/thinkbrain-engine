use thinkbrain_core::{Event, Session, StepOutcome};
use thinkbrain_package::*;
fn load(bytes: &[u8]) -> LoadedPackage {
    let mut policy = LoadPolicy::signed_only(TrustedKeyRegistry::empty());
    policy.allow_unsigned = true;
    load_package(bytes, &policy).unwrap()
}
fn round_trip(a: &[u8], b: &[u8]) {
    let a = load(a);
    let b = load(b);
    assert_eq!(a.world_bytes, b.world_bytes);
    assert_eq!(a.grammar_bytes, b.grammar_bytes);
    assert_ne!(a.presentation_bytes, b.presentation_bytes);
    let mut original = Session::new(a.compile().unwrap().world, 42);
    let action = original.observe().unwrap().affordances.remove(0);
    assert!(matches!(
        original.step(Event::PlayerAction {
            action_id: action.action_id,
            bindings: action.bindings
        }),
        StepOutcome::Committed { .. }
    ));
    let save = original.export_snapshot_json().unwrap();
    let mut updated = Session::new(b.compile().unwrap().world, 42);
    updated.restore_snapshot_bytes(save.as_bytes()).unwrap();
    assert_eq!(updated.step_count(), 1);
    assert_eq!(updated.export_snapshot_json().unwrap(), save);
}
#[test]
fn studio_art_preserves_progress() {
    round_trip(
        include_bytes!("fixtures/studio/great.tbp"),
        include_bytes!("fixtures/studio/tavern.tbp"),
    );
    round_trip(
        include_bytes!("fixtures/studio/legacy.tbp"),
        include_bytes!("fixtures/studio/override.tbp"),
    );
}
