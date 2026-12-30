use super::*;
use crate::authoring::*;

#[test]
fn compound_preflights_every_target_and_stops_after_a_racing_rejection() {
    use std::cell::Cell;
    struct Router(Cell<usize>, Vec<u32>);
    impl Owner<u32> for Router {
        type Receipt = u32;
        type Failure = ();
        fn check(&self, request: &u32) -> Result<(), Rejection<()>> {
            self.0.set(self.0.get() + 1);
            if *request == 0 {
                Err(Rejection::Stale)
            } else {
                Ok(())
            }
        }
        fn submit(&mut self, request: &u32) -> Outcome<u32, ()> {
            self.1.push(*request);
            match *request {
                2 => Outcome::Refused(()),
                4 => Outcome::Submitted,
                5 => Outcome::Accepted,
                6 => Outcome::Durable(6),
                _ => Outcome::Applied(*request),
            }
        }
    }
    let mut r = Router(Cell::default(), vec![]);
    use Outcome::*;
    assert_eq!(
        dispatch(&mut r, &[1, 0, 3, 0]),
        [Unattempted, Stale, Unattempted, Stale]
    );
    assert_eq!(r.0.get(), 4);
    assert!(r.1.is_empty());
    assert_eq!(
        dispatch(&mut r, &[1, 2, 3]),
        [Applied(1), Refused(()), Unattempted]
    );
    assert_eq!(r.1, [1, 2]);
    for (pending, result) in [(4, Submitted), (5, Accepted)] {
        r.1.clear();
        assert_eq!(
            dispatch(&mut r, &[6, pending, 3]),
            [Durable(6), result, Unattempted]
        );
        assert_eq!(r.1, [6, pending]);
        assert_eq!(dispatch(&mut r, &[3]), [Applied(3)]);
        assert_eq!(r.1, [6, pending, 3]);
    }
}

#[test]
fn text_routing_and_snapshot_are_both_bound() {
    let p = Proposal::prepare(stamp(), "text", vec![edit(0, 1, "T")]).unwrap();
    let r = TextRequest::text("run:1", "pack", "knot", p);
    assert!(r.check_text("knot", &stamp(), "text").is_ok());
    assert_eq!(
        r.check_text("knot", &stamp(), "edit"),
        Err(Rejection::Stale)
    );
    assert!(matches!(
        r.check_text("other", &stamp(), "text"),
        Err(Rejection::Refused(_))
    ));
    for field in ["owner", "schema", "target", "request", "author", "version"] {
        let mut bad = r.clone();
        match field {
            "owner" => bad.owner.clear(),
            "schema" => bad.schema.clear(),
            "target" => bad.target.clear(),
            "request" => bad.request_id.clear(),
            "author" => bad.author.clear(),
            _ => bad.expected.revision += 1,
        }
        assert!(matches!(
            bad.check_text("knot", &stamp(), "text"),
            Err(Rejection::Refused(_))
        ));
    }
}
