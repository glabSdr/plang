//! Tests: ordering of register moves.

use super::*;

#[test]
fn reorder_no_conflict() {
    let mut assigns = vec![
        ("r0".to_string(), "1".to_string()),
        ("r1".to_string(), "2".to_string()),
    ];
    reorder_assignments(&mut assigns);
    assert_eq!(assigns[0].0, "r0");
    assert_eq!(assigns[1].0, "r1");
}

#[test]
fn reorder_with_conflict() {
    // r1 = [r1 + 8], ret1 = [r1] → ret1 must come first.
    let mut assigns = vec![
        ("r1".to_string(), "[r1 + 8]".to_string()),
        ("ret1".to_string(), "[r1]".to_string()),
    ];
    reorder_assignments(&mut assigns);
    assert_eq!(assigns[0].0, "ret1");
    assert_eq!(assigns[1].0, "r1");
}
