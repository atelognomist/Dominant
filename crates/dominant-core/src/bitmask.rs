use crate::tile::Tile;

/// A lightweight, zero-allocation set of domino tiles represented as a 32-bit integer.
///
/// Bits 0 to 27 correspond to the tile indices. Bits 28 to 31 are unused.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct TileSet(pub u32);

impl TileSet {
    /// Creates an empty `TileSet`.
    #[inline]
    pub fn empty() -> Self {
        TileSet(0)
    }

    /// Creates a full `TileSet` containing all 28 tiles.
    #[inline]
    pub fn full() -> Self {
        TileSet(0x0FFFFFFF)
    }

    /// Inserts a tile into the set.
    #[inline]
    pub fn insert(&mut self, tile: Tile) {
        self.0 |= 1 << tile.to_index();
    }

    /// Removes a tile from the set.
    #[inline]
    pub fn remove(&mut self, tile: Tile) {
        self.0 &= !(1 << tile.to_index());
    }

    /// Checks if a tile is present in the set.
    #[inline]
    pub fn contains(&self, tile: Tile) -> bool {
        (self.0 & (1 << tile.to_index())) != 0
    }

    /// Checks if a tile index is present in the set.
    #[inline]
    pub fn contains_index(&self, idx: u8) -> bool {
        (self.0 & (1 << idx)) != 0
    }

    /// Returns the intersection of this set and another.
    #[inline]
    pub fn intersect(&self, other: TileSet) -> TileSet {
        TileSet(self.0 & other.0)
    }

    /// Returns the union of this set and another.
    #[inline]
    pub fn union(&self, other: TileSet) -> TileSet {
        TileSet(self.0 | other.0)
    }

    /// Returns the difference of this set and another (elements in `self` but not in `other`).
    #[inline]
    pub fn difference(&self, other: TileSet) -> TileSet {
        TileSet(self.0 & !other.0)
    }

    /// Returns the number of tiles in the set.
    #[inline]
    pub fn count(&self) -> u32 {
        self.0.count_ones()
    }

    /// Checks if the set is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    /// Returns an iterator over the tiles in the set.
    #[inline]
    pub fn iter(&self) -> TileSetIterator {
        TileSetIterator { mask: self.0 }
    }
}

/// An iterator over the tiles in a `TileSet`.
///
/// Iteration order is based on tile index (0 to 27).
pub struct TileSetIterator {
    mask: u32,
}

impl Iterator for TileSetIterator {
    type Item = Tile;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.mask == 0 {
            None
        } else {
            let idx = self.mask.trailing_zeros() as u8;
            self.mask &= self.mask - 1; // Clear the lowest set bit
            Some(Tile::from_index(idx))
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let count = self.mask.count_ones() as usize;
        (count, Some(count))
    }
}

impl ExactSizeIterator for TileSetIterator {
    #[inline]
    fn len(&self) -> usize {
        self.mask.count_ones() as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_and_full() {
        let empty = TileSet::empty();
        let full = TileSet::full();
        assert_eq!(empty.count(), 0);
        assert_eq!(full.count(), 28);
        assert!(empty.is_empty());
        assert!(!full.is_empty());
    }

    #[test]
    fn test_insert_remove_contains() {
        let mut set = TileSet::empty();
        let tile = Tile::new(3, 4);
        assert!(!set.contains(tile));
        
        set.insert(tile);
        assert!(set.contains(tile));
        assert_eq!(set.count(), 1);
        
        set.remove(tile);
        assert!(!set.contains(tile));
        assert_eq!(set.count(), 0);
    }

    #[test]
    fn test_set_operations() {
        let mut set1 = TileSet::empty();
        let mut set2 = TileSet::empty();
        let t1 = Tile::new(0, 0);
        let t2 = Tile::new(1, 1);
        let t3 = Tile::new(2, 2);

        set1.insert(t1);
        set1.insert(t2);

        set2.insert(t2);
        set2.insert(t3);

        let intersection = set1.intersect(set2);
        assert!(intersection.contains(t2));
        assert!(!intersection.contains(t1));
        assert!(!intersection.contains(t3));

        let union = set1.union(set2);
        assert!(union.contains(t1));
        assert!(union.contains(t2));
        assert!(union.contains(t3));

        let diff = set1.difference(set2);
        assert!(diff.contains(t1));
        assert!(!diff.contains(t2));
    }

    #[test]
    fn test_iterator() {
        let mut set = TileSet::empty();
        let t1 = Tile::new(0, 1);
        let t2 = Tile::new(4, 5);
        set.insert(t1);
        set.insert(t2);

        let mut iter = set.iter();
        assert_eq!(iter.len(), 2);
        assert_eq!(iter.next(), Some(t1));
        assert_eq!(iter.len(), 1);
        assert_eq!(iter.next(), Some(t2));
        assert_eq!(iter.len(), 0);
        assert_eq!(iter.next(), None);
    }
}
