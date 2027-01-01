use super::*;
fn binding() -> Binding {
    Binding {
        input: 0,
        producer: 0,
        output: 0,
    }
}
fn ports() -> Vec<Ports> {
    vec![
        Ports {
            writable: true,
            inputs: vec![],
            outputs: vec!["passage".into()],
        },
        Ports {
            writable: true,
            inputs: vec!["passage".into()],
            outputs: vec![],
        },
        Ports {
            writable: true,
            ..Default::default()
        },
        Ports::default(),
    ]
}
fn steps() -> Vec<Step> {
    vec![
        Step {
            slot: 1,
            requires: vec![0],
            bindings: vec![binding()],
        },
        Step {
            slot: 0,
            requires: vec![],
            bindings: vec![],
        },
        Step {
            slot: 2,
            requires: vec![],
            bindings: vec![],
        },
    ]
}
fn plan() -> Plan {
    Plan::new(&ports(), steps()).unwrap()
}

#[derive(Default)]
struct Owners {
    calls: Vec<u32>,
    stale: Option<u32>,
    pending: bool,
    missing: bool,
    revoke: bool,
}

impl JointOwner for Owners {
    type Receipt = u32;
    type Value = u64;
    fn check(&self, step: &Step) -> Result<(), Rejection<String>> {
        if self.stale == Some(step.slot) || (self.revoke && !self.calls.is_empty()) {
            return Err(Rejection::Stale);
        }
        Ok(())
    }
    fn resolve(&self, step: &Step, receipt: &u32, output: u32) -> Option<Output<u64>> {
        assert_eq!((*receipt, step.slot, output), (32, 0, 0));
        (!self.missing).then_some(Output {
            kind: "passage".into(),
            value: 408,
        })
    }
    fn submit(&mut self, step: &Step, inputs: &[u64]) -> Outcome<u32, String> {
        self.calls.push(step.slot);
        if step.slot == 1 {
            assert_eq!(inputs, &[408])
        } else {
            assert!(inputs.is_empty())
        }
        if self.pending {
            Outcome::Submitted
        } else {
            Outcome::Durable(step.slot + 32)
        }
    }
}
#[test]
fn selection_orders_only_closed_sets_and_binds_confirmed_values() {
    let mut owner = Owners::default();
    for s in [&[1][..], &[1, 1], &[99]] {
        assert!(plan().selection(s).is_err())
    }
    let reports = plan().run(&[1, 0], &mut owner).unwrap();
    assert_eq!(owner.calls, [0, 1]);
    assert_eq!(reports[0].outcome, Outcome::Durable(33));
    assert!(!reports[2].selected);
    owner.calls.clear();
    plan().run(&[2], &mut owner).unwrap();
    assert_eq!(owner.calls, [2]);
}
#[test]
fn reject_missing_cycle_duplicate_tag_escalation_and_type_confusion() {
    let rejected = |s: Vec<Step>| {
        assert!(Plan::new(&ports(), s).is_err());
    };
    let mut s = steps();
    s[1].requires.push(1);
    rejected(s);
    let mut s = steps();
    s.remove(1);
    rejected(s);
    let mut s = steps();
    s[2].slot = 0;
    rejected(s);
    let mut s = steps();
    s[2].slot = 3;
    rejected(s);
    let mut s = steps();
    s[0].bindings.clear();
    rejected(s);
    let mut p = ports();
    p[1].inputs[0] = "page".into();
    assert!(Plan::new(&p, steps()).is_err());
}
#[test]
fn preflight_and_recheck_prevent_partial_unselected_or_stale_writes() {
    let mut owner = Owners {
        stale: Some(1),
        ..Default::default()
    };
    let result = plan().run(&[0, 1, 2], &mut owner).unwrap();
    assert!(owner.calls.is_empty());
    assert_eq!(result[0].outcome, Outcome::Stale);
    owner.stale = None;
    owner.revoke = true;
    let result = plan().run(&[0, 1, 2], &mut owner).unwrap();
    assert_eq!(owner.calls, [0]);
    assert_eq!(result[0].outcome, Outcome::Stale);
    assert_eq!(result[2].outcome, Outcome::Unattempted);
}
#[test]
fn stop_immediately_on_missing_evidence_or_uncertainty() {
    for pending in [false, true] {
        let mut owner = Owners {
            pending,
            missing: true,
            ..Default::default()
        };
        let result = plan().run(&[0, 1, 2], &mut owner).unwrap();
        assert_eq!(owner.calls, [0]);
        assert_eq!(result[1].issue.is_some(), !pending);
        assert_eq!(
            result[1].outcome,
            if pending {
                Outcome::Submitted
            } else {
                Outcome::Durable(32)
            }
        );
        assert_eq!(result[0].outcome, Outcome::Unattempted);
        assert_eq!(result[2].outcome, Outcome::Unattempted);
    }
}
