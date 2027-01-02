//! The decoded-sound cache's memory budget and oldest-first eviction.

use std::{mem::size_of_val, sync::Arc};

use super::{Pcm, SoundBank};

/// Most decoded PCM kept for replays.
const CACHE_BUDGET_BYTES: usize = 96 * 1024 * 1024;
/// The same limit for players who trade repeated decodes for memory.
const SAVING_CACHE_BUDGET_BYTES: usize = 24 * 1024 * 1024;

impl SoundBank {
    /// The limit now in force; a larger sound plays without being cached.
    pub(super) fn cache_budget(&self) -> usize {
        if self.save_memory {
            SAVING_CACHE_BUDGET_BYTES
        } else {
            CACHE_BUDGET_BYTES
        }
    }

    /// Selects the cache budget, evicting at once when it shrinks. Playing voices share their
    /// PCM, so they finish normally.
    pub(in crate::audio) fn set_save_memory(&mut self, save_memory: bool) {
        if self.save_memory != save_memory {
            self.save_memory = save_memory;
            self.evict_to(self.cache_budget());
        }
    }

    /// Caches one decoded sound, or hands an oversized one to the next starts only.
    pub(super) fn remember(&mut self, path: &str, pcm: &Arc<Pcm>) {
        let size = size_of_val(&*pcm.samples);
        let Some(room) = self.cache_budget().checked_sub(size) else {
            self.ready_streams.insert(path.into(), Arc::clone(pcm));
            return;
        };
        self.evict_to(room);
        self.cache.insert(path.into(), Arc::clone(pcm));
        self.cache_order.push_back(path.into());
        self.cache_bytes += size;
    }

    /// Drops the oldest sounds until at most `limit` bytes stay cached.
    fn evict_to(&mut self, limit: usize) {
        // End speculative work at the first eviction so it cannot cycle through the cache.
        if self.cache_bytes > limit {
            self.next_prewarm = None;
        }
        while self.cache_bytes > limit {
            let Some(oldest) = self.cache_order.pop_front() else {
                break;
            };
            if let Some(evicted) = self.cache.remove(&oldest) {
                self.cache_bytes -= size_of_val(&*evicted.samples);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::PcmLookup;
    use super::*;

    /// Silence filling `mebibytes`; entries sharing it are still charged separately.
    fn silence(mebibytes: usize) -> Arc<Pcm> {
        Arc::new(Pcm {
            channels: 1,
            rate: 48_000,
            samples: vec![0; mebibytes * 1024 * 1024 / size_of::<i16>()].into(),
        })
    }

    fn cached(bank: &SoundBank) -> Vec<&str> {
        assert_eq!(bank.cache.len(), bank.cache_order.len());
        bank.cache_order.iter().map(Box::as_ref).collect()
    }

    #[test]
    fn saving_memory_evicts_the_oldest_sounds_at_once_and_keeps_the_smaller_budget() {
        let mut bank = SoundBank::default();
        let pcm = silence(10);
        for path in ["a", "b", "c", "d", "e", "f", "g", "h", "i"] {
            bank.remember(path, &pcm);
        }
        assert_eq!(
            bank.cache_bytes,
            90 * 1024 * 1024,
            "the default keeps 96 MiB"
        );
        bank.remember("j", &pcm);
        assert_eq!(cached(&bank), ["b", "c", "d", "e", "f", "g", "h", "i", "j"]);

        bank.next_prewarm = Some(0);
        bank.set_save_memory(true);
        assert_eq!(cached(&bank), ["i", "j"]);
        assert_eq!(bank.cache_bytes, 20 * 1024 * 1024);
        assert!(bank.next_prewarm.is_none(), "prewarming must not refill it");
        bank.remember("k", &pcm);
        assert_eq!(cached(&bank), ["j", "k"]);

        bank.set_save_memory(false);
        bank.remember("l", &pcm);
        assert_eq!(cached(&bank), ["j", "k", "l"]);
    }

    #[test]
    fn a_sound_above_the_smaller_budget_still_plays_without_being_cached() {
        let mut bank = SoundBank::default();
        bank.set_save_memory(true);
        bank.remember("small", &silence(1));
        let long = silence(25);
        bank.remember("long", &long);
        assert!(
            matches!(bank.lookup("long", false), PcmLookup::Ready(found) if Arc::ptr_eq(&found, &long))
        );
        assert_eq!(cached(&bank), ["small"]);
        bank.release_unclaimed_streams();
        assert!(bank.ready_streams.is_empty());
    }
}
