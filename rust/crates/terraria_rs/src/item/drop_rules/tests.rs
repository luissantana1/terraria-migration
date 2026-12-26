//! Tests for the drop database (ABI 40 unit 53). The end-to-end references follow pristine's ItemDropResolver and
//! CommonCode call order line by line: each draw below is the `Main.rand` call pristine makes at that point.

use super::*;

// ----------------------------------------------------------------- builtin data

// ----------------------------------------------------------------- rule classes

// ----------------------------------------------------------------- conditions

// ----------------------------------------------------------------- end to end

#[test]
fn removed_type_rule_is_not_in_the_variant_list() {
    // `RemoveFromMultipleNPCs(Gel(1, 1, 2), -6, -7, -8, -9, -4)`: the variant's copy of the type-1 rule is gone, so the
    // variant (type 1 here) gets the registrations that are left and no more.
    let db = DropDatabase::builtin();
    assert!(!db.excluded.is_empty(), "the generated table records the removals");
    let &(net, rule) = db.excluded.iter().find(|(n, _)| *n == -9).expect("a removal for -9");
    let with_type = db.rules_for_net_id(-9, &[(-9, 1)]);
    assert!(!with_type.contains(&rule));
    assert_eq!(net, -9);
}
