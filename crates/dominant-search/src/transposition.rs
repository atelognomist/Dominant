use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, Ordering};

/// Represents an entry in the transposition table.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TranspositionEntry {
    /// Incremental Zobrist hash of the game state.
    pub hash: u64,
    /// The remaining depth when this state was searched.
    pub depth: u16,
    /// The score evaluated from search.
    pub score: i16,
    /// Bounds flag: 0 = Exact, 1 = Lower Bound (Alpha cut), 2 = Upper Bound (Beta cut).
    pub bounds: u8,
    /// The index of the recommended best action (255 if none).
    pub best_action: u8,
}

/// A thread-safe, lock-striped slot inside the transposition table.
struct TranspositionSlot {
    lock: AtomicBool,
    entry: UnsafeCell<Option<TranspositionEntry>>,
}

// SAFETY: Synchronization is guaranteed by the spinlock guarding the entry.
unsafe impl Sync for TranspositionSlot {}
unsafe impl Send for TranspositionSlot {}

impl TranspositionSlot {
    fn new() -> Self {
        TranspositionSlot {
            lock: AtomicBool::new(false),
            entry: UnsafeCell::new(None),
        }
    }

    /// Looks up an entry matching the state hash.
    fn lookup(&self, hash: u64) -> Option<TranspositionEntry> {
        // Acquire the spinlock
        while self.lock.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            std::hint::spin_loop();
        }

        // SAFETY: We have successfully locked the slot, granting exclusive access to this thread.
        let entry = unsafe { *self.entry.get() };

        // Release the spinlock
        self.lock.store(false, Ordering::Release);

        if let Some(e) = entry {
            if e.hash == hash {
                return Some(e);
            }
        }
        None
    }

    /// Inserts an entry into the slot if it is empty or has a greater depth.
    fn insert(&self, entry: TranspositionEntry) {
        // Acquire the spinlock
        while self.lock.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            std::hint::spin_loop();
        }

        // SAFETY: Lock acquired, exclusive write access granted.
        unsafe {
            let slot_ref = &mut *self.entry.get();
            let replace = match slot_ref {
                None => true,
                Some(existing) => entry.depth >= existing.depth,
            };
            if replace {
                *slot_ref = Some(entry);
            }
        }

        // Release the spinlock
        self.lock.store(false, Ordering::Release);
    }
}

/// A concurrent, fixed-size Transposition Table.
pub struct TranspositionTable {
    slots: Vec<TranspositionSlot>,
    mask: usize,
}

impl TranspositionTable {
    /// Creates a new `TranspositionTable` with the specified number of buckets.
    ///
    /// Capacity will be rounded up to the nearest power of two.
    pub fn new(capacity: usize) -> Self {
        let actual_cap = capacity.next_power_of_two();
        let mut slots = Vec::with_capacity(actual_cap);
        for _ in 0..actual_cap {
            slots.push(TranspositionSlot::new());
        }
        let mask = actual_cap - 1;
        TranspositionTable { slots, mask }
    }

    /// Looks up a Zobrist hash in the table.
    #[inline]
    pub fn lookup(&self, hash: u64) -> Option<TranspositionEntry> {
        let idx = (hash as usize) & self.mask;
        self.slots[idx].lookup(hash)
    }

    /// Inserts an entry into the table, replacing existing if new depth is larger.
    #[inline]
    pub fn insert(&self, entry: TranspositionEntry) {
        let idx = (entry.hash as usize) & self.mask;
        self.slots[idx].insert(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn test_tt_insert_lookup() {
        let tt = TranspositionTable::new(1024);
        
        let entry = TranspositionEntry {
            hash: 0x1234567890ABCDEF,
            depth: 5,
            score: 42,
            bounds: 0,
            best_action: 1,
        };

        assert!(tt.lookup(entry.hash).is_none());
        
        tt.insert(entry);
        let found = tt.lookup(entry.hash).unwrap();
        assert_eq!(found, entry);
    }

    #[test]
    fn test_tt_replacement_depth() {
        let tt = TranspositionTable::new(1); // Force collisions on index 0
        
        let entry_shallow = TranspositionEntry {
            hash: 1,
            depth: 2,
            score: 10,
            bounds: 0,
            best_action: 0,
        };

        let entry_deep = TranspositionEntry {
            hash: 1,
            depth: 5,
            score: 100,
            bounds: 0,
            best_action: 0,
        };

        tt.insert(entry_shallow);
        assert_eq!(tt.lookup(1).unwrap().depth, 2);

        // Deeper entry should replace shallow
        tt.insert(entry_deep);
        assert_eq!(tt.lookup(1).unwrap().depth, 5);

        // Shallow entry should NOT replace deep entry
        tt.insert(entry_shallow);
        assert_eq!(tt.lookup(1).unwrap().depth, 5);
    }

    #[test]
    fn test_concurrent_read_write() {
        let tt = Arc::new(TranspositionTable::new(512));
        let mut handles = Vec::new();

        for t in 0..8 {
            let tt_clone = tt.clone();
            handles.push(thread::spawn(move || {
                for i in 0..1000 {
                    let h = (t * 1000 + i) as u64;
                    tt_clone.insert(TranspositionEntry {
                        hash: h,
                        depth: i as u16,
                        score: i as i16,
                        bounds: 0,
                        best_action: 0,
                    });
                    if let Some(entry) = tt_clone.lookup(h) {
                        assert_eq!(entry.hash, h);
                    }
                }
            }));
        }

        for h in handles {
            h.join().unwrap();
        }
    }
}
