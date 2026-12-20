use serde::{Deserialize, Serialize};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Seq(pub u64);

impl Seq {
    pub fn index(self) -> usize {
        self.0 as usize
    }

    pub fn next(self) -> Seq {
        Seq(self.0 + 1)
    }
}
