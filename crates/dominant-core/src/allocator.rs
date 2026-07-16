use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU32, Ordering};

/// A contiguous, thread-safe, pre-allocated memory pool for search tree nodes.
///
/// Eliminates heap allocations and fragmentation during ISMCTS search runs.
pub struct MemoryArena<T> {
    storage: Vec<UnsafeCell<T>>,
    next_index: AtomicU32,
    capacity: u32,
}

// SAFETY: MemoryArena allows concurrent allocation via atomic increments.
// The caller is responsible for ensuring that concurrent writes to the same allocated index
// do not happen, which is guaranteed by the fact that `alloc()` returns a unique ID to each caller.
unsafe impl<T> Sync for MemoryArena<T> {}
unsafe impl<T> Send for MemoryArena<T> {}

impl<T: Default + Clone> MemoryArena<T> {
    /// Creates a new `MemoryArena` with a pre-allocated capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        let mut storage = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            storage.push(UnsafeCell::new(T::default()));
        }
        Self {
            storage,
            next_index: AtomicU32::new(0),
            capacity: capacity as u32,
        }
    }

    /// Allocates an item in the arena, returning its index.
    /// Returns `None` if the arena is full.
    pub fn alloc(&self, value: T) -> Option<u32> {
        let idx = self.next_index.fetch_add(1, Ordering::Relaxed);
        if idx >= self.capacity {
            // Keep the index capped to avoid overflow
            self.next_index.store(self.capacity, Ordering::Relaxed);
            None
        } else {
            // SAFETY: The atomic increment guarantees that `idx` is unique to this caller,
            // giving exclusive write access to this storage slot.
            unsafe {
                *self.storage[idx as usize].get() = value;
            }
            Some(idx)
        }
    }

    /// Retrieves an immutable reference to the item at the specified index.
    ///
    /// # Panics
    /// Panics in debug mode if the index is out of bounds.
    #[inline]
    pub fn get(&self, id: u32) -> &T {
        debug_assert!(id < self.capacity, "Index {} out of capacity {}", id, self.capacity);
        // SAFETY: The bounds check ensures we are within the allocated array size.
        unsafe { &*self.storage[id as usize].get() }
    }

    /// Retrieves a mutable reference to the item at the specified index.
    ///
    /// Since this takes a mutable reference to the arena, it guarantees exclusive access.
    ///
    /// # Panics
    /// Panics in debug mode if the index is out of bounds.
    #[inline]
    pub fn get_mut(&mut self, id: u32) -> &mut T {
        debug_assert!(id < self.capacity, "Index {} out of capacity {}", id, self.capacity);
        // SAFETY: The exclusive &mut self borrow guarantees that no other thread is reading/writing.
        unsafe { &mut *self.storage[id as usize].get() }
    }

    /// Retrieves a mutable reference to the item at the specified index using interior mutability.
    ///
    /// # Safety
    /// The caller must guarantee that no other thread is concurrently reading or writing
    /// to this specific index.
    #[inline]
    pub unsafe fn get_mut_unsafe(&self, id: u32) -> &mut T {
        debug_assert!(id < self.capacity, "Index {} out of capacity {}", id, self.capacity);
        &mut *self.storage[id as usize].get()
    }

    /// Resets the allocator's index, making all storage slots available for reuse.
    /// This does not deallocate or reallocate memory.
    pub fn clear(&mut self) {
        self.next_index.store(0, Ordering::SeqCst);
    }

    /// Returns the number of items currently allocated.
    #[inline]
    pub fn len(&self) -> usize {
        let count = self.next_index.load(Ordering::Relaxed);
        std::cmp::min(count, self.capacity) as usize
    }

    /// Returns the capacity of the arena.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.capacity as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_alloc_and_get() {
        let mut arena: MemoryArena<i32> = MemoryArena::with_capacity(10);
        assert_eq!(arena.len(), 0);
        assert_eq!(arena.capacity(), 10);

        let id1 = arena.alloc(42).unwrap();
        let id2 = arena.alloc(100).unwrap();

        assert_eq!(id1, 0);
        assert_eq!(id2, 1);
        assert_eq!(arena.len(), 2);

        assert_eq!(*arena.get(id1), 42);
        assert_eq!(*arena.get(id2), 100);

        *arena.get_mut(id1) = 43;
        assert_eq!(*arena.get(id1), 43);
    }

    #[test]
    fn test_arena_full() {
        let mut arena: MemoryArena<i32> = MemoryArena::with_capacity(2);
        assert!(arena.alloc(1).is_some());
        assert!(arena.alloc(2).is_some());
        assert!(arena.alloc(3).is_none());
        assert_eq!(arena.len(), 2);
    }

    #[test]
    fn test_clear() {
        let mut arena: MemoryArena<i32> = MemoryArena::with_capacity(5);
        arena.alloc(1);
        arena.alloc(2);
        assert_eq!(arena.len(), 2);

        arena.clear();
        assert_eq!(arena.len(), 0);

        let id = arena.alloc(10).unwrap();
        assert_eq!(id, 0);
    }

    #[test]
    fn test_concurrent_allocation() {
        let arena = std::sync::Arc::new(MemoryArena::with_capacity(1000));
        let mut handles = Vec::new();

        for t in 0..10 {
            let arena_clone = arena.clone();
            handles.push(thread::spawn(move || {
                for i in 0..100 {
                    let val = t * 100 + i;
                    let id = arena_clone.alloc(val).unwrap();
                    assert_eq!(*arena_clone.get(id), val);
                }
            }));
        }

        for h in handles {
            h.join().unwrap();
        }

        assert_eq!(arena.len(), 1000);
    }
}
