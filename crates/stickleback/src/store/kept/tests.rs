use super::*;
use muniment::MemoryBackend;
use p2panda_core::SigningKey;

fn operation(key: &SigningKey, seq: u32, backlink: Option<Hash>, payload: &[u8]) -> Operation<()> {
    let header = Header::<()>::builder()
        .body(payload)
        .seq_num(seq)
        .backlink(backlink)
        .build(key, ());
    Operation {
        hash: header.hash(),
        header,
        body: Some(Body::from_bytes(payload)),
    }
}

fn writes(operation: &Operation<()>) -> Vec<WriteOp> {
    let prefix = log_prefix(&operation.header.verifying_key, &0u64).unwrap();
    let key = format!("{prefix}{:016x}", operation.header.seq_num);
    vec![
        WriteOp::Put {
            key: key.clone(),
            value: encode_op(operation).unwrap(),
        },
        WriteOp::Put {
            key: op_ptr(&operation.hash),
            value: key.into_bytes(),
        },
    ]
}

fn refusal(backend: &MemoryBackend, writes: &[WriteOp]) -> String {
    pollster::block_on(check_kept_writes(backend, writes))
        .unwrap_err()
        .to_string()
}

#[test]
fn a_chain_is_taken_in_one_batch_or_one_at_a_time() {
    pollster::block_on(async {
        let key = SigningKey::generate();
        let first = operation(&key, 0, None, b"one");
        let second = operation(&key, 1, Some(first.hash), b"two");
        let backend = MemoryBackend::new();
        let both: Vec<_> = writes(&second).into_iter().chain(writes(&first)).collect();
        check_kept_writes(&backend, &both).await.unwrap();

        check_kept_writes(&backend, &writes(&first)).await.unwrap();
        backend.apply(&writes(&first)).await.unwrap();
        check_kept_writes(&backend, &writes(&first)).await.unwrap();
        check_kept_writes(&backend, &writes(&second)).await.unwrap();
    });
}

#[test]
fn what_the_store_itself_writes_is_taken() {
    pollster::block_on(async {
        let key = SigningKey::generate();
        let backend = MemoryBackend::new();
        let store = MunimentStore::<_, ()>::new(backend.clone());
        let first = operation(&key, 0, None, b"one");
        store
            .insert_operation_tx(&first.hash, &first, &0u64)
            .await
            .unwrap();
        let mut written = Vec::new();
        for key in backend.list("").await.unwrap() {
            let value = backend.get(&key).await.unwrap().unwrap();
            written.push(WriteOp::Put { key, value });
        }
        assert!(written.len() >= 3);
        check_kept_writes(&MemoryBackend::new(), &written)
            .await
            .unwrap();
    });
}

#[test]
fn history_cannot_be_replaced_removed_or_left_with_a_gap() {
    let key = SigningKey::generate();
    let backend = MemoryBackend::new();
    let first = operation(&key, 0, None, b"one");
    pollster::block_on(backend.apply(&writes(&first))).unwrap();

    let other = operation(&key, 0, None, b"another");
    assert!(refusal(&backend, &writes(&other)).contains("different operation"));

    let ahead = operation(&key, 2, Some(first.hash), b"three");
    assert!(refusal(&backend, &writes(&ahead)).contains("does not follow"));

    for write in writes(&first) {
        let WriteOp::Put { key, .. } = write else {
            unreachable!()
        };
        assert!(refusal(&backend, &[WriteOp::Delete { key }]).contains("cannot be removed"));
    }

    let mut bare = first.clone();
    bare.body = None;
    assert!(refusal(&backend, &writes(&bare)).contains("lose its body"));
}

#[test]
fn forged_misplaced_and_misdirected_entries_are_refused() {
    let key = SigningKey::generate();
    let backend = MemoryBackend::new();
    let first = operation(&key, 0, None, b"one");

    let mut swapped = first.clone();
    swapped.body = Some(Body::from_bytes(b"two"));
    assert!(refusal(&backend, &writes(&swapped)).contains("invalid operation"));

    let mut elsewhere = writes(&first);
    let stranger = log_prefix(&SigningKey::generate().verifying_key(), &0u64).unwrap();
    if let WriteOp::Put { key, .. } = &mut elsewhere[0] {
        *key = format!("{stranger}{:016x}", 0);
    }
    assert!(refusal(&backend, &elsewhere[..1]).contains("another author"));

    let mut pointer = writes(&first);
    if let WriteOp::Put { key, .. } = &mut pointer[1] {
        *key = op_ptr(&Hash::digest(b"something else"));
    }
    assert!(refusal(&backend, &pointer).contains("does not point"));

    let twice: Vec<_> = writes(&first).into_iter().chain(writes(&first)).collect();
    assert!(refusal(&backend, &twice).contains("written twice"));
}
