use std::mem::size_of;
use std::sync::Arc;

use crate::TermId;

/// A page has 16 slots at first. A full one with this many is split.
const SLOTS: usize = 1024;
/// No more than 2^24 pages. After that they grow.
const DEPTH: u32 = 24;

/// Finds ids by the hash of what they name.
///
/// A copy is cheap and shares its pages with the original.
#[derive(Clone, Debug)]
pub struct HashIndex {
    /// The page for each value of the first `depth` bits of a hash.
    directory: Vec<u32>,
    depth: u32,
    pages: Vec<Arc<Page>>,
}

#[derive(Clone, Debug)]
struct Page {
    /// How many bits of the hash all its ids have in common.
    depth: u32,
    used: usize,
    /// A byte of the hash for each slot, or 0 if nothing is there. Eight slots are looked at in one step.
    tags: Box<[u64]>,
    ids: Box<[[u32; 8]]>,
}

impl Default for HashIndex {
    fn default() -> Self {
        Self {
            directory: vec![0],
            depth: 0,
            pages: vec![Arc::new(Page::new(16, 0))],
        }
    }
}

impl HashIndex {
    /// The id with this hash for which `is` holds.
    pub fn find(&self, hash: u64, is: impl FnMut(TermId) -> bool) -> Option<TermId> {
        self.pages[self.page(hash)].find(hash, is)
    }

    /// Adds an id that is not there yet. `hash_of` gives the hash of one that is.
    pub fn insert(&mut self, hash: u64, id: TermId, hash_of: impl Fn(TermId) -> u64) {
        loop {
            let at = self.page(hash);
            let page = &self.pages[at];
            let slots = 8 * page.ids.len();
            if page.used < slots / 8 * 7 {
                return Arc::make_mut(&mut self.pages[at]).put(hash, id);
            }
            if slots < SLOTS || page.depth == DEPTH {
                let mut larger = Page::new(2 * slots, page.depth);
                page.ids().for_each(|id| larger.put(hash_of(id), id));
                self.pages[at] = Arc::new(larger);
            } else {
                self.split(hash, &hash_of);
            }
        }
    }

    /// Splits the page of a hash by the next bit.
    fn split(&mut self, hash: u64, hash_of: impl Fn(TermId) -> u64) {
        let at = self.page(hash);
        let depth = self.pages[at].depth;
        if depth == self.depth {
            self.directory = self.directory.iter().flat_map(|&page| [page; 2]).collect();
            self.depth += 1;
        }
        let mut halves = [(); 2].map(|()| Page::new(SLOTS, depth + 1));
        for id in self.pages[at].ids() {
            let hash = hash_of(id);
            halves[prefix(hash, depth + 1) & 1].put(hash, id);
        }
        let [lower, upper] = halves;
        // The entries of a page are next to each other, and the later half of them is for the new page.
        let entries = 1 << (self.depth - depth);
        let first = prefix(hash, depth) * entries;
        let new = u32::try_from(self.pages.len()).expect("no more than 2^24 pages");
        self.directory[first + entries / 2..first + entries].fill(new);
        self.pages[at] = Arc::new(lower);
        self.pages.push(Arc::new(upper));
    }

    fn page(&self, hash: u64) -> usize {
        self.directory[prefix(hash, self.depth)] as usize
    }

    #[must_use]
    pub fn memory_bytes(&self) -> usize {
        let page = |page: &Arc<Page>| {
            2 * size_of::<usize>() + size_of::<Page>() + 8 * page.ids.len() * (1 + size_of::<u32>())
        };
        size_of::<Self>()
            + self.directory.capacity() * size_of::<u32>()
            + self.pages.capacity() * size_of::<usize>()
            + self.pages.iter().map(page).sum::<usize>()
    }
}

/// The first bits of a hash.
fn prefix(hash: u64, bits: u32) -> usize {
    // It takes two steps, because a shift by all 64 bits is an error.
    (hash >> 1 >> (63 - bits)) as usize
}

/// The highest bit of each byte that is 0. Above the first such byte, a byte that is 1 can be marked too.
fn zeros(bytes: u64) -> u64 {
    bytes.wrapping_sub(u64::from_ne_bytes([1; 8])) & !bytes & u64::from_ne_bytes([0x80; 8])
}

impl Page {
    fn new(slots: usize, depth: u32) -> Self {
        Self {
            depth,
            used: 0,
            tags: vec![0; slots / 8].into(),
            ids: vec![[0; 8]; slots / 8].into(),
        }
    }

    fn ids(&self) -> impl Iterator<Item = TermId> {
        self.ids
            .iter()
            .flatten()
            .filter_map(|&id| TermId::from_u32(id))
    }

    /// The groups of slots where an id with this hash can be, and its tag.
    fn groups(&self, hash: u64) -> (impl Iterator<Item = usize> + use<>, u8) {
        let last = self.ids.len() - 1;
        let first = hash as usize;
        (
            (0..=last).map(move |step| (first + step) & last),
            (hash >> 32) as u8 | 1,
        )
    }

    fn find(&self, hash: u64, mut is: impl FnMut(TermId) -> bool) -> Option<TermId> {
        let (groups, tag) = self.groups(hash);
        for group in groups {
            let mut same = zeros(self.tags[group] ^ u64::from_ne_bytes([tag; 8]));
            while same != 0 {
                let id = self.ids[group][same.trailing_zeros() as usize / 8];
                if let Some(id) = TermId::from_u32(id).filter(|&id| is(id)) {
                    return Some(id);
                }
                same &= same - 1;
            }
            if zeros(self.tags[group]) != 0 {
                return None;
            }
        }
        None
    }

    fn put(&mut self, hash: u64, id: TermId) {
        let (mut groups, tag) = self.groups(hash);
        let group = groups.find(|&group| zeros(self.tags[group]) != 0);
        let group = group.expect("a page is never full");
        let slot = zeros(self.tags[group]).trailing_zeros() as usize / 8;
        self.tags[group] |= u64::from(tag) << (8 * slot);
        self.ids[group][slot] = id.as_u32();
        self.used += 1;
    }
}
