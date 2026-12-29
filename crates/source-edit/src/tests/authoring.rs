use super::*;
use crate::authoring::*;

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
