use crate::tile::Tile;
use crate::bitmask::TileSet;

/// Represents a single move made on the board.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CompactPlay {
    /// Tile index (0..27)
    pub tile_idx: u8,
    /// Player index (0..3)
    pub player: u8,
    /// Side played on: 0 = Left, 1 = Right, 2 = Initial/Root
    pub side: u8,
}

impl Default for CompactPlay {
    #[inline]
    fn default() -> Self {
        CompactPlay {
            tile_idx: 0,
            player: 0,
            side: 2,
        }
    }
}

/// Represents the active board table where domino tiles are placed.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Board {
    /// The suit currently open on the left end (0..6, or 255 if the board is empty).
    pub left_suit: u8,
    /// The suit currently open on the right end (0..6, or 255 if the board is empty).
    pub right_suit: u8,
    /// Mask of all tiles currently played on the board.
    pub played_mask: TileSet,
    /// Chronological list of plays made.
    pub history: [CompactPlay; 28],
    /// Total number of tiles played on the board.
    pub history_len: u8,
}

impl Default for Board {
    #[inline]
    fn default() -> Self {
        Board {
            left_suit: 255,
            right_suit: 255,
            played_mask: TileSet::empty(),
            history: [CompactPlay::default(); 28],
            history_len: 0,
        }
    }
}

impl Board {
    /// Creates a new, empty board.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks if the board is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.history_len == 0
    }

    /// Determines if a tile can be played on the left and/or right ends of the board.
    ///
    /// Returns a tuple `(can_play_left, can_play_right)`.
    #[inline]
    pub fn can_play(&self, tile: Tile) -> (bool, bool) {
        if self.is_empty() {
            (true, true)
        } else {
            let s1 = tile.suit1();
            let s2 = tile.suit2();
            let left = s1 == self.left_suit || s2 == self.left_suit;
            let right = s1 == self.right_suit || s2 == self.right_suit;
            (left, right)
        }
    }

    /// Plays a tile on the specified side of the board.
    ///
    /// # Parameters
    /// * `tile`: The tile to play.
    /// * `side`: 0 for Left, 1 for Right, 2 for Initial (if board is empty).
    /// * `player`: Index of the player playing the tile (0..3).
    ///
    /// # Panics
    /// Panics in debug mode if the play is invalid or if the board is full.
    pub fn play(&mut self, tile: Tile, side: u8, player: u8) {
        debug_assert!(self.history_len < 28, "Board history overflow");
        
        let tile_idx = tile.to_index();
        debug_assert!(!self.played_mask.contains(tile), "Tile already played");

        if self.is_empty() {
            self.left_suit = tile.suit1();
            self.right_suit = tile.suit2();
            self.played_mask.insert(tile);
            self.history[0] = CompactPlay {
                tile_idx,
                player,
                side: 2,
            };
            self.history_len = 1;
        } else {
            let s1 = tile.suit1();
            let s2 = tile.suit2();

            if side == 0 {
                // Play on Left
                debug_assert!(s1 == self.left_suit || s2 == self.left_suit, "Invalid play on Left");
                self.left_suit = if s1 == self.left_suit { s2 } else { s1 };
            } else if side == 1 {
                // Play on Right
                debug_assert!(s1 == self.right_suit || s2 == self.right_suit, "Invalid play on Right");
                self.right_suit = if s1 == self.right_suit { s2 } else { s1 };
            } else {
                panic!("Invalid side specified for non-empty board");
            }

            self.played_mask.insert(tile);
            self.history[self.history_len as usize] = CompactPlay {
                tile_idx,
                player,
                side,
            };
            self.history_len += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_board_empty() {
        let board = Board::new();
        assert!(board.is_empty());
        assert_eq!(board.left_suit, 255);
        assert_eq!(board.right_suit, 255);
    }

    #[test]
    fn test_initial_play() {
        let mut board = Board::new();
        let tile = Tile::new(2, 5);
        
        let (left, right) = board.can_play(tile);
        assert!(left && right);

        board.play(tile, 2, 0);
        assert!(!board.is_empty());
        assert_eq!(board.left_suit, 2);
        assert_eq!(board.right_suit, 5);
        assert_eq!(board.history_len, 1);
        assert!(board.played_mask.contains(tile));
    }

    #[test]
    fn test_sequential_plays() {
        let mut board = Board::new();
        
        // Initial play: [3, 5]
        board.play(Tile::new(3, 5), 2, 0);
        // Left suit = 3, Right suit = 5

        // Play [3, 4] on Left (side 0)
        // Since s1 (3) matches left_suit (3), the new left_suit becomes s2 (4).
        let t2 = Tile::new(3, 4);
        let (l, r) = board.can_play(t2);
        assert!(l && !r);
        board.play(t2, 0, 1);
        assert_eq!(board.left_suit, 4);
        assert_eq!(board.right_suit, 5);

        // Play [5, 6] on Right (side 1)
        // Since s1 (5) matches right_suit (5), the new right_suit becomes s2 (6).
        let t3 = Tile::new(5, 6);
        let (l, r) = board.can_play(t3);
        assert!(!l && r);
        board.play(t3, 1, 2);
        assert_eq!(board.left_suit, 4);
        assert_eq!(board.right_suit, 6);
    }
}
