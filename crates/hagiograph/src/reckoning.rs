use crate::record::Record;

pub struct Entry<A, H> {
    pub axis: A,
    pub value: i64,
    pub holder: H,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Judgement {
    pub took: bool,
    pub feat: bool,
}

impl<A: Ord + Clone, H: Ord + Clone> Record<A, H> {
    pub fn reckon(&mut self, entries: &[Entry<A, H>]) -> Vec<Judgement> {
        let feats: Vec<bool> = entries
            .iter()
            .map(|entry| {
                self.standing(&entry.axis)
                    .is_some_and(|mark| entry.value > mark.high)
            })
            .collect();

        entries
            .iter()
            .zip(feats)
            .map(|(entry, feat)| {
                let took = self.note(entry.axis.clone(), entry.value, entry.holder.clone());
                Judgement { took, feat }
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "reckoning_tests.rs"]
mod tests;
