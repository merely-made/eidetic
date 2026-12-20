use muniment::MemoryBackend;
use p2panda_core::{Body, Header, Operation, SigningKey, Topic};
use p2panda_store::logs::LogStore;
use proofs::Digest;
use serde::{Deserialize, Serialize};

use stickleback::{
    Admission, CheckpointAuthority, DropExportProfile, DropLimits, MunimentStore, OperationPolicy,
    OperationProcessor, ProcessOutcome, ReceiptPeer, Reject, StoreTarget, export_topic_operations,
    import_plain_drop, write_plain_drop,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct LedgerExt {
    space: u8,
}

#[derive(Clone, Copy)]
struct LedgerPolicy;

impl OperationPolicy<LedgerExt> for LedgerPolicy {
    type LogId = u64;

    fn admit(&self, operation: &Operation<LedgerExt>) -> Result<Admission<u64>, Reject> {
        if operation.header.extensions.space != 7 {
            return Err(Reject::new("wrong-space", "entry addresses another ledger"));
        }
        if operation.body.is_none() {
            return Err(Reject::new("missing-body", "ledger entries require a body"));
        }
        Ok(Admission::keep(StoreTarget::new(Topic::from([7; 32]), 0)))
    }
}

struct LedgerAuthority {
    signers: Vec<[u8; 32]>,
    revision: Digest,
}

impl CheckpointAuthority for LedgerAuthority {
    fn authority_revision(&self) -> Digest {
        self.revision.clone()
    }

    fn permits_checkpoint(&self, author: [u8; 32], named_revision: &Digest) -> bool {
        *named_revision == self.revision && self.signers.contains(&author)
    }
}

fn entry(
    key: &SigningKey,
    space: u8,
    seq: u32,
    backlink: Option<p2panda_core::Hash>,
) -> Operation<LedgerExt> {
    let body = Body::from_bytes(format!("entry-{seq}").as_bytes());
    let header = Header::builder()
        .body(body.as_bytes())
        .seq_num(seq)
        .backlink(backlink)
        .build(key, LedgerExt { space });
    Operation {
        hash: header.hash(),
        header,
        body: Some(body),
    }
}

fn processor() -> OperationProcessor<MemoryBackend, LedgerExt, LedgerPolicy> {
    OperationProcessor::new(MunimentStore::new(MemoryBackend::new()), LedgerPolicy)
}

#[test]
fn policy_accepts_and_rejects_before_storage() {
    pollster::block_on(async {
        let key = SigningKey::generate();
        let processor = processor();

        let accepted = entry(&key, 7, 0, None);
        assert!(matches!(
            processor.process(&accepted).await.unwrap(),
            ProcessOutcome::Inserted { .. }
        ));
        assert_eq!(processor.store().operation_count().await.unwrap(), 1);

        let foreign = entry(&key, 9, 0, None);
        let rejected = processor.process(&foreign).await;
        assert!(rejected.is_err(), "foreign-space entry must be refused");
        assert_eq!(
            processor.store().operation_count().await.unwrap(),
            1,
            "a refused entry must not mutate the store"
        );
        assert!(
            !processor
                .store()
                .has_operation(&foreign.hash)
                .await
                .unwrap(),
            "refused entry must be absent"
        );
    });
}

#[test]
fn local_and_received_operations_share_one_store() {
    pollster::block_on(async {
        let processor = processor();

        let local_key = SigningKey::generate();
        let local = entry(&local_key, 7, 0, None);
        assert!(matches!(
            processor.process(&local).await.unwrap(),
            ProcessOutcome::Inserted { .. }
        ));

        let peer_key = SigningKey::generate();
        let received = entry(&peer_key, 7, 0, None);
        assert!(matches!(
            processor.process(&received).await.unwrap(),
            ProcessOutcome::Inserted { .. }
        ));

        assert_eq!(processor.store().operation_count().await.unwrap(), 2);
        assert!(processor.store().has_operation(&local.hash).await.unwrap());
        assert!(
            processor
                .store()
                .has_operation(&received.hash)
                .await
                .unwrap()
        );

        assert_eq!(
            processor.process(&received).await.unwrap(),
            ProcessOutcome::Duplicate
        );
        assert_eq!(processor.store().operation_count().await.unwrap(), 2);
    });
}

#[test]
fn checkpoint_authority_gates_destructive_retention() {
    pollster::block_on(async {
        let key = SigningKey::generate();
        let author = key.verifying_key();
        let authority = LedgerAuthority {
            signers: vec![*author.as_bytes()],
            revision: Digest::blake3(b"ledger authority revision 1"),
        };

        let processor = processor();
        let first = entry(&key, 7, 0, None);
        let second = entry(&key, 7, 1, Some(first.hash));
        let third = entry(&key, 7, 2, Some(second.hash));
        for operation in [&first, &second, &third] {
            processor.process(operation).await.unwrap();
        }
        let log_id = 0u64;

        let stranger = [3u8; 32];
        assert!(!authority.permits_checkpoint(stranger, &authority.authority_revision()));

        let stale = Digest::blake3(b"ledger authority revision 0");
        assert!(!authority.permits_checkpoint(*author.as_bytes(), &stale));
        assert_eq!(
            processor.store().operation_count().await.unwrap(),
            3,
            "no refused checkpoint may erase history"
        );

        assert!(authority.permits_checkpoint(*author.as_bytes(), &authority.authority_revision()));
        let pruned =
            LogStore::<Operation<LedgerExt>, _, u64, u32, p2panda_core::Hash>::prune_entries_tx(
                processor.store(),
                &author,
                &log_id,
                &2,
            )
            .await
            .unwrap();
        assert_eq!(pruned, 2);
        assert!(!processor.store().has_operation(&first.hash).await.unwrap());
        assert!(processor.store().has_operation(&third.hash).await.unwrap());
    });
}

#[test]
fn native_drop_import_passes_through_the_processor() {
    pollster::block_on(async {
        let key = SigningKey::generate();
        let source = processor();
        let first = entry(&key, 7, 0, None);
        let second = entry(&key, 7, 1, Some(first.hash));
        source.process(&first).await.unwrap();
        source.process(&second).await.unwrap();

        let records = export_topic_operations::<_, _, u64>(
            source.store(),
            &Topic::from([7; 32]),
            DropExportProfile::default(),
        )
        .await
        .unwrap();
        let mut drop_bytes = Vec::new();
        write_plain_drop(&mut drop_bytes, &records, DropLimits::default()).unwrap();

        let sink = processor();
        let report = import_plain_drop(drop_bytes.as_slice(), DropLimits::default(), &sink)
            .await
            .unwrap();
        assert_eq!(sink.store().operation_count().await.unwrap(), 2);
        assert_eq!(
            report.accepted, 2,
            "both carried operations must be admitted"
        );

        import_plain_drop(drop_bytes.as_slice(), DropLimits::default(), &sink)
            .await
            .unwrap();
        assert_eq!(
            sink.store().operation_count().await.unwrap(),
            2,
            "drop import must not duplicate operations"
        );
    });
}

#[test]
fn receipt_peer_scope_survives_the_promotion() {
    let peer = ReceiptPeer::from_authenticated_identity(b"stickleback-s0-fixed-identity");
    assert_eq!(
        hex::encode(peer.0),
        "3cb68dac6b318c71c04b526070017a84da3fe77f5bef063b39d1cea06c74a8e8",
        "ReceiptPeer derivation changed: the KDF context string must not be \
         renamed during the promotion"
    );
}
