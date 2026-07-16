use lazy_static::lazy_static;

/// Contains pre-generated random 64-bit keys for Zobrist hashing.
pub struct ZobristTable {
    /// Keys for each of the 28 tiles placed on the left end of the board.
    pub tile_left: [u64; 28],
    /// Keys for each of the 28 tiles placed on the right end of the board.
    pub tile_right: [u64; 28],
    /// Keys for each of the 28 tiles held in each of the 4 players' hands.
    pub player_hand: [[u64; 28]; 4],
    /// Keys for the active player's turn (0..3).
    pub active_player: [u64; 4],
}

lazy_static! {
    /// Global instance of the Zobrist hashing table.
    pub static ref ZOBRIST: ZobristTable = generate_zobrist_table();
}

/// Generates a reproducible Zobrist table using SplitMix64.
fn generate_zobrist_table() -> ZobristTable {
    let mut seed = 0xDEADEADBEAF00D11u64;
    
    // Helper function to generate pseudo-random numbers
    let mut next_u64 = || {
        seed = seed.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    };

    let mut tile_left = [0u64; 28];
    for val in tile_left.iter_mut() {
        *val = next_u64();
    }

    let mut tile_right = [0u64; 28];
    for val in tile_right.iter_mut() {
        *val = next_u64();
    }

    let mut player_hand = [[0u64; 28]; 4];
    for p in 0..4 {
        for val in player_hand[p].iter_mut() {
            *val = next_u64();
        }
    }

    let mut active_player = [0u64; 4];
    for val in active_player.iter_mut() {
        *val = next_u64();
    }

    ZobristTable {
        tile_left,
        tile_right,
        player_hand,
        active_player,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zobrist_table_initialization() {
        // Assert that the global Zobrist keys are initialized and non-zero
        assert_ne!(ZOBRIST.tile_left[0], 0);
        assert_ne!(ZOBRIST.tile_right[0], 0);
        assert_ne!(ZOBRIST.player_hand[0][0], 0);
        assert_ne!(ZOBRIST.active_player[0], 0);
    }

    #[test]
    fn test_zobrist_table_reproducibility() {
        let table1 = generate_zobrist_table();
        let table2 = generate_zobrist_table();
        
        assert_eq!(table1.tile_left, table2.tile_left);
        assert_eq!(table1.tile_right, table2.tile_right);
        assert_eq!(table1.player_hand, table2.player_hand);
        assert_eq!(table1.active_player, table2.active_player);
    }

    #[test]
    fn test_different_keys() {
        // Ensure distinct features have different Zobrist keys
        assert_ne!(ZOBRIST.tile_left[0], ZOBRIST.tile_right[0]);
        assert_ne!(ZOBRIST.player_hand[0][0], ZOBRIST.player_hand[1][0]);
        assert_ne!(ZOBRIST.active_player[0], ZOBRIST.active_player[1]);
    }
}
