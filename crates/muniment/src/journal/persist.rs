use serde::{Serialize, de::DeserializeOwned};

use crate::{Backend, Codec, SlotStore, StoreError};

use super::log::Journal;

impl<T> Journal<T> {
    pub async fn save<B, C>(&self, slots: &SlotStore<B, C>, key: &str) -> Result<(), StoreError>
    where
        B: Backend,
        C: Codec,
        T: Serialize,
    {
        slots.save(key, self).await
    }

    pub async fn load<B, C>(slots: &SlotStore<B, C>, key: &str) -> Result<Self, StoreError>
    where
        B: Backend,
        C: Codec,
        T: DeserializeOwned,
    {
        Ok(slots.load(key).await?.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{JsonSlots, MemoryBackend};

    #[test]
    fn log_round_trips_through_a_muniment_slot() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());

            let mut log: Journal<String> = Journal::new();
            log.append("first edit".into());
            log.append("second edit".into());
            log.save(&slots, "history").await.unwrap();

            let restored: Journal<String> = Journal::load(&slots, "history").await.unwrap();
            assert_eq!(restored, log);
            assert_eq!(restored.len(), 2);
        });
    }

    #[test]
    fn absent_slot_loads_an_empty_log() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());
            let log: Journal<u32> = Journal::load(&slots, "never-saved").await.unwrap();
            assert!(log.is_empty());
        });
    }

    #[test]
    fn reload_then_append_continues_the_sequence() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());
            let mut log: Journal<u32> = Journal::new();
            log.append(1);
            log.save(&slots, "k").await.unwrap();

            let mut reloaded: Journal<u32> = Journal::load(&slots, "k").await.unwrap();
            let seq = reloaded.append(2);
            assert_eq!(
                seq,
                super::super::Seq(1),
                "the sequence resumes after reload"
            );
            assert_eq!(reloaded.entries(), &[1, 2]);
        });
    }
}
