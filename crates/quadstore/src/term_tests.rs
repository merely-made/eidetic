use std::collections::HashMap;

use crate::tests::{Rng, id};
use crate::{Dictionary, HashIndex, QuadMeta, TermId};

#[test]
fn the_dictionary_interns_once_and_never_mints_the_default_graph() {
    let mut dictionary = Dictionary::new();
    let a = dictionary.intern("a");
    let b = dictionary.intern("b");
    assert_eq!(dictionary.intern("a"), a);
    assert_eq!((a.as_u32(), b.as_u32()), (1, 2));
    assert_eq!(dictionary.len(), 2);
    assert_eq!(dictionary.lookup(&"b"), Some(b));
    assert_eq!(dictionary.lookup(&"c"), None);
    assert_eq!(*dictionary.resolve(a), "a");
    assert_eq!(dictionary.get(TermId::DEFAULT_GRAPH), None);
    assert_eq!(dictionary.get(id(3)), None);
    assert_eq!(TermId::from_u32(0), None);
    assert_eq!(size_of::<Option<TermId>>(), 4);
    assert_eq!(size_of::<QuadMeta>(), 12);
}

#[test]
#[should_panic(expected = "not minted")]
fn resolving_the_default_graph_panics() {
    let mut dictionary = Dictionary::new();
    dictionary.intern(1_u8);
    let _ = dictionary.resolve(TermId::DEFAULT_GRAPH);
}

#[test]
fn a_hash_index_finds_what_a_map_finds() {
    // Whole hashes, hashes that begin alike, and hashes of which many are the same.
    let kinds: [fn(u64) -> u64; 3] = [|hash| hash, |hash| hash >> 20, |hash| hash >> 52 << 52];
    for (at, kind) in kinds.into_iter().enumerate() {
        let mut rng = Rng(0xA076_1D64_78BD_642F + at as u64);
        let mut hash = || kind(u64::from(rng.next(u32::MAX)) << 32 | u64::from(rng.next(u32::MAX)));
        let count = [60_000, 60_000, 6_000][at];
        let hashes: Vec<u64> = (0..count).map(|_| hash()).collect();
        let hash_of = |id: TermId| hashes[id.as_u32() as usize - 1];
        let mut index = HashIndex::default();
        let mut copies = Vec::new();
        for raw in 1..=count {
            if raw % 17_000 == 5_000 {
                copies.push((raw, index.clone()));
            }
            assert_eq!(index.find(hash_of(id(raw)), |other| other == id(raw)), None);
            index.insert(hash_of(id(raw)), id(raw), hash_of);
        }
        copies.push((count + 1, index));
        for (end, index) in copies {
            let mut found: HashMap<u64, Vec<TermId>> = HashMap::new();
            for raw in 1..=count {
                let hash = hash_of(id(raw));
                assert_eq!(
                    index.find(hash, |other| other == id(raw)).is_some(),
                    raw < end
                );
                found.entry(hash).or_default().push(id(raw));
            }
            let mut seen = 0;
            for (&hash, ids) in &found {
                index.find(hash, |id| {
                    // Another hash can have the same tag.
                    seen += u32::from(ids.contains(&id));
                    false
                });
            }
            assert_eq!(seen, end - 1);
        }
    }
}

#[test]
fn a_full_dictionary_gives_every_term_back() {
    let mut dictionary = Dictionary::new();
    let terms: Vec<String> = (0..50_000).map(|n| format!("term {n}")).collect();
    let ids: Vec<TermId> = terms
        .iter()
        .map(|term| dictionary.intern(term.clone()))
        .collect();
    assert!(ids.iter().map(|id| id.as_u32()).eq(1..=50_000));
    for (term, &id) in terms.iter().zip(&ids) {
        assert_eq!(dictionary.lookup(term), Some(id));
        assert_eq!(dictionary.intern(term.clone()), id);
        assert_eq!(dictionary.resolve(id), term);
    }
}
