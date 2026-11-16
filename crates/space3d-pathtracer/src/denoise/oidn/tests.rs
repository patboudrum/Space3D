//! Unit tests of the OIDN binding (they need a library; each skips without one).

use super::*;
use crate::readback::Features;

/// A device that cannot open (no physical device 999) hands over to the next one; alone, it
/// is an error. Skipped without an OIDN library or with one older than 2.2.
#[test]
fn a_failing_device_hands_over_to_the_next() {
    let Ok(oidn) = Oidn::load() else { return };
    if oidn.new_device_by_id.is_none() {
        return;
    }
    let n = 8 * 8;
    let features = Features {
        albedo: vec![[0.5; 3]; n],
        normal: vec![[0.0, 1.0, 0.0]; n],
        variance: None,
    };
    let color = vec![[0.4, 0.4, 0.4, 1.0]; n];
    let input = DenoiseInput {
        size: [8, 8],
        color: &color,
        features: &features,
    };
    let bad = || (Target::Physical(999), None);
    assert!(oidn.run_plan(&input, vec![bad()], true).is_err());
    let (pixels, info) = oidn
        .run_plan(&input, vec![bad(), (Target::Cpu, None)], true)
        .unwrap();
    assert_eq!(pixels.len(), n);
    assert!(!info.gpu);
}
