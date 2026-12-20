use muniment::MemoryBackend;
use p2panda_core::Topic;
use p2panda_core::{Body, Header, Operation, SigningKey};
use proofs::Digest;
use serde::{Deserialize, Serialize};
use stickleback::{
    Admission, CheckpointAuthority, MunimentStore, OperationPolicy, OperationProcessor,
    ProcessOutcome, Reject, StoreTarget,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct LedgerExt {
    space: u8,
}

struct LedgerPolicy {
    space: u8,
}

impl OperationPolicy<LedgerExt> for LedgerPolicy {
    type LogId = u64;

    fn admit(&self, operation: &Operation<LedgerExt>) -> Result<Admission<u64>, Reject> {
        if operation.header.extensions.space != self.space {
            return Err(Reject::new("wrong-space", "entry addresses another ledger"));
        }
        if operation.body.is_none() {
            return Err(Reject::new("missing-body", "ledger entries require a body"));
        }
        Ok(Admission::keep(StoreTarget::new(
            Topic::from([self.space; 32]),
            0,
        )))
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

fn main() {
    pollster::block_on(async {
        let key = SigningKey::generate();

        let processor = OperationProcessor::new(
            MunimentStore::new(MemoryBackend::new()),
            LedgerPolicy { space: 7 },
        );

        let first = entry(&key, 7, 0, None);
        let second = entry(&key, 7, 1, Some(first.hash));
        for operation in [&first, &second] {
            match processor.process(operation).await.unwrap() {
                ProcessOutcome::Inserted { .. } => println!("accepted {}", operation.hash),
                other => println!("unexpected outcome: {other:?}"),
            }
        }

        let repeat = processor.process(&second).await.unwrap();
        println!("re-offering the same entry: {repeat:?}");

        let foreign = entry(&key, 9, 0, None);
        match processor.process(&foreign).await {
            Err(error) => println!("refused before storage: {error}"),
            Ok(outcome) => println!("unexpectedly stored: {outcome:?}"),
        }
        println!(
            "stored entries: {}",
            processor.store().operation_count().await.unwrap()
        );

        let authority = LedgerAuthority {
            signers: vec![*key.verifying_key().as_bytes()],
            revision: Digest::blake3(b"ledger authority revision 1"),
        };
        let stranger = [3u8; 32];
        println!(
            "stranger may checkpoint: {}",
            authority.permits_checkpoint(stranger, &authority.authority_revision())
        );
        println!(
            "ledger signer may checkpoint: {}",
            authority.permits_checkpoint(
                *key.verifying_key().as_bytes(),
                &authority.authority_revision()
            )
        );
    });
}
