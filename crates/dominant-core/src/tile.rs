/// Represents a single domino tile packed into a single byte.
///
/// The lower 4 bits store the smaller suit (`suit1`), and the upper 4 bits
/// store the larger suit (`suit2`). Tiles are always stored in canonical form
/// such that `suit1 <= suit2`.
#[derive(Copy, Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Tile(pub u8);

const TILE_TO_SUITS: [(u8, u8); 28] = [
    (0, 0), (0, 1), (0, 2), (0, 3), (0, 4), (0, 5), (0, 6),
    (1, 1), (1, 2), (1, 3), (1, 4), (1, 5), (1, 6),
    (2, 2), (2, 3), (2, 4), (2, 5), (2, 6),
    (3, 3), (3, 4), (3, 5), (3, 6),
    (4, 4), (4, 5), (4, 6),
    (5, 5), (5, 6),
    (6, 6)
];

impl Tile {
    /// Creates a new `Tile` from two suits.
    /// The suits will be ordered canonically such that `suit1 <= suit2`.
    ///
    /// # Panics
    /// Panics in debug mode if either suit is greater than 6.
    #[inline]
    pub fn new(s1: u8, s2: u8) -> Self {
        debug_assert!(s1 <= 6 && s2 <= 6, "Suits must be between 0 and 6");
        let (suit1, suit2) = if s1 <= s2 { (s1, s2) } else { (s2, s1) };
        Tile((suit2 << 4) | suit1)
    }

    /// Returns the smaller suit of the tile.
    #[inline]
    pub fn suit1(&self) -> u8 {
        self.0 & 0x0F
    }

    /// Returns the larger suit of the tile.
    #[inline]
    pub fn suit2(&self) -> u8 {
        (self.0 >> 4) & 0x0F
    }

    /// Returns `true` if the tile is a double (both suits are equal).
    #[inline]
    pub fn is_double(&self) -> bool {
        self.suit1() == self.suit2()
    }

    /// Returns the total sum of points on the tile.
    #[inline]
    pub fn points(&self) -> u8 {
        self.suit1() + self.suit2()
    }

    /// Converts the tile to a unique index in the range `0..27`.
    #[inline]
    pub fn to_index(&self) -> u8 {
        let s1 = self.suit1();
        let s2 = self.suit2();
        // Compute starting index for s1: s1 * 15 / 2 - s1^2 / 2
        let start = (s1 * (15 - s1)) >> 1;
        start + (s2 - s1)
    }

    /// Creates a tile from a unique index in the range `0..27`.
    ///
    /// # Panics
    /// Panics in debug mode if the index is out of bounds (>= 28).
    #[inline]
    pub fn from_index(idx: u8) -> Self {
        debug_assert!(idx < 28, "Tile index must be less than 28");
        let (s1, s2) = TILE_TO_SUITS[idx as usize];
        Tile((s2 << 4) | s1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canonical_form() {
        let t1 = Tile::new(5, 2);
        let t2 = Tile::new(2, 5);
        assert_eq!(t1, t2);
        assert_eq!(t1.suit1(), 2);
        assert_eq!(t1.suit2(), 5);
    }

    #[test]
    fn test_is_double() {
        assert!(Tile::new(4, 4).is_double());
        assert!(!Tile::new(3, 4).is_double());
    }

    #[test]
    fn test_points() {
        assert_eq!(Tile::new(6, 5).points(), 11);
        assert_eq!(Tile::new(0, 0).points(), 0);
    }

    #[test]
    fn test_index_roundtrip() {
        for idx in 0..28 {
            let tile = Tile::from_index(idx);
            assert_eq!(tile.to_index(), idx, "Failed roundtrip for index {}", idx);
        }
    }

    #[test]
    fn test_specific_indices() {
        // [0,0] -> index 0
        assert_eq!(Tile::new(0, 0).to_index(), 0);
        // [0,6] -> index 6
        assert_eq!(Tile::new(0, 6).to_index(), 6);
        // [1,1] -> index 7
        assert_eq!(Tile::new(1, 1).to_index(), 7);
        // [6,6] -> index 27
        assert_eq!(Tile::new(6, 6).to_index(), 27);
    }
}
