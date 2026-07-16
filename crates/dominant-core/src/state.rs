use crate::tile::Tile;
use crate::bitmask::TileSet;
use crate::board::Board;
use crate::hash::ZOBRIST;

/// Defines the current status of the game.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GameStatus {
    /// The game is ongoing.
    Ongoing,
    /// The game ended because it is blocked (no player can make a legal play, boneyard is empty).
    Blocked,
    /// The game ended because a player played all their tiles. Stores the winner's index (0..3).
    Won(u8),
}

/// Represents the complete, objective state of a 4-player Domino game.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameState {
    /// The board layout containing played tiles.
    pub board: Board,
    /// Tile sets representing each player's private hand.
    pub hands: [TileSet; 4],
    /// Mask of tiles remaining in the boneyard.
    pub boneyard: TileSet,
    /// Player scores accumulated over rounds.
    pub player_scores: [u16; 4],
    /// The index of the player whose turn it is to act (0..3).
    pub current_turn: u8,
    /// Number of consecutive passes. A value of 4 triggers a blocked game.
    pub pass_count: u8,
    /// The current status of the game (Ongoing, Blocked, Won).
    pub status: GameStatus,
    /// The incremental Zobrist hash of the state.
    pub hash: u64,
}

impl GameState {
    /// Initializes a new game state by shuffling and distributing tiles.
    ///
    /// The player holding the double-six tile (`[6,6]`) starts the game.
    pub fn new_initial(seed: u64) -> Self {
        // Shuffle the 28 tiles using SplitMix64
        let mut prng_state = seed;
        let mut next_u64 = || {
            prng_state = prng_state.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = prng_state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            z ^ (z >> 31)
        };

        let mut indices: [u8; 28] = [0; 28];
        for i in 0..28 {
            indices[i] = i as u8;
        }

        // Fisher-Yates shuffle
        for i in (1..28).rev() {
            let j = (next_u64() % (i as u64 + 1)) as usize;
            indices.swap(i, j);
        }

        let mut hands = [TileSet::empty(); 4];
        for p in 0..4 {
            for t in 0..7 {
                let tile_idx = indices[p * 7 + t];
                hands[p].insert(Tile::from_index(tile_idx));
            }
        }

        // Find the player with the double-six [6,6] (tile index 27)
        let mut starting_player = 0;
        let d6 = Tile::new(6, 6);
        for p in 0..4 {
            if hands[p].contains(d6) {
                starting_player = p as u8;
                break;
            }
        }

        let mut state = GameState {
            board: Board::new(),
            hands,
            boneyard: TileSet::empty(), // 4 players with 7 tiles each = 28 tiles. No boneyard.
            player_scores: [0; 4],
            current_turn: starting_player,
            pass_count: 0,
            status: GameStatus::Ongoing,
            hash: 0,
        };

        state.hash = state.recalculate_hash();
        state
    }

    /// Recalculates the Zobrist hash from scratch.
    pub fn recalculate_hash(&self) -> u64 {
        let mut h = 0u64;

        // Hash active player turn
        h ^= ZOBRIST.active_player[self.current_turn as usize];

        // Hash player hands
        for p in 0..4 {
            for tile in self.hands[p].iter() {
                h ^= ZOBRIST.player_hand[p][tile.to_index() as usize];
            }
        }

        // Hash board history and sides
        for i in 0..(self.board.history_len as usize) {
            let play = self.board.history[i];
            if play.side == 0 {
                h ^= ZOBRIST.tile_left[play.tile_idx as usize];
            } else if play.side == 1 {
                h ^= ZOBRIST.tile_right[play.tile_idx as usize];
            }
        }

        h
    }

    /// Mutates the state by applying a play action.
    ///
    /// Updates turn, checks win conditions, and increments the Zobrist hash.
    ///
    /// # Panics
    /// Panics in debug mode if the player doesn't hold the tile or if it violates board ends.
    pub fn apply_play(&mut self, tile: Tile, side: u8) {
        let p = self.current_turn as usize;
        let tile_idx = tile.to_index();

        debug_assert!(self.hands[p].contains(tile), "Player does not hold tile");
        debug_assert!(self.status == GameStatus::Ongoing, "Game is already finished");

        // 1. Remove tile from player's hand
        self.hands[p].remove(tile);
        self.hash ^= ZOBRIST.player_hand[p][tile_idx as usize];

        // 2. Play tile on the board
        self.board.play(tile, side, self.current_turn);
        if side == 0 {
            self.hash ^= ZOBRIST.tile_left[tile_idx as usize];
        } else if side == 1 {
            self.hash ^= ZOBRIST.tile_right[tile_idx as usize];
        }

        // Reset consecutive pass count
        self.pass_count = 0;

        // Check if player won by going "domino" (hand is empty)
        if self.hands[p].is_empty() {
            self.status = GameStatus::Won(self.current_turn);
            
            // Add points to winner score: sum of all opponent remaining hand points
            let mut points = 0u16;
            for opp in 0..4 {
                if opp != p {
                    points += self.hands[opp].iter().map(|t| t.points() as u16).sum::<u16>();
                }
            }
            self.player_scores[p] += points;
            return;
        }

        // Transition turn
        let next_turn = (self.current_turn + 1) % 4;
        self.hash ^= ZOBRIST.active_player[p];
        self.hash ^= ZOBRIST.active_player[next_turn as usize];
        self.current_turn = next_turn;
    }

    /// Mutates the state by applying a pass action.
    ///
    /// Increments turn and checks if the game has become blocked.
    pub fn apply_pass(&mut self) {
        debug_assert!(self.status == GameStatus::Ongoing, "Game is already finished");

        self.pass_count += 1;

        if self.pass_count == 4 {
            // Game is blocked!
            self.status = GameStatus::Blocked;

            // Determine hand points for all players
            let hand_points: [u16; 4] = [
                self.hands[0].iter().map(|t| t.points() as u16).sum(),
                self.hands[1].iter().map(|t| t.points() as u16).sum(),
                self.hands[2].iter().map(|t| t.points() as u16).sum(),
                self.hands[3].iter().map(|t| t.points() as u16).sum(),
            ];

            // Find the player with the lowest score
            let mut min_val = hand_points[0];
            let mut winner = 0u8;
            let mut is_tie = false;

            for p in 1..4 {
                if hand_points[p] < min_val {
                    min_val = hand_points[p];
                    winner = p as u8;
                    is_tie = false;
                } else if hand_points[p] == min_val {
                    is_tie = true;
                }
            }

            if !is_tie {
                // Winner scores the sum of all hands points (some rules deduct their own points,
                // here we add sum of opponents' remaining points to simplify).
                let mut points = 0u16;
                for p in 0..4 {
                    if p != winner as usize {
                        points += hand_points[p];
                    }
                }
                self.player_scores[winner as usize] += points;
            }
            return;
        }

        // Transition turn
        let old_p = self.current_turn as usize;
        let next_turn = (self.current_turn + 1) % 4;
        self.hash ^= ZOBRIST.active_player[old_p];
        self.hash ^= ZOBRIST.active_player[next_turn as usize];
        self.current_turn = next_turn;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state() {
        let state = GameState::new_initial(42);
        
        let mut total_tiles = TileSet::empty();
        for p in 0..4 {
            assert_eq!(state.hands[p].count(), 7);
            for t in state.hands[p].iter() {
                assert!(!total_tiles.contains(t), "Duplicate tile found in hands");
                total_tiles.insert(t);
            }
        }
        
        assert_eq!(total_tiles.count(), 28);
        assert_eq!(state.status, GameStatus::Ongoing);
        assert_eq!(state.hash, state.recalculate_hash());
    }

    #[test]
    fn test_incremental_hash_play() {
        let mut state = GameState::new_initial(100);
        let turn = state.current_turn;
        
        // Find a tile in the starting player's hand that they can play
        let mut playable_tile = None;
        for tile in state.hands[turn as usize].iter() {
            let (l, r) = state.board.can_play(tile);
            if l || r {
                playable_tile = Some(tile);
                break;
            }
        }

        let tile = playable_tile.unwrap();
        state.apply_play(tile, 2); // Play initial on empty board

        assert_eq!(state.hash, state.recalculate_hash(), "Incremental hash mismatch after play");
    }

    #[test]
    fn test_incremental_hash_pass() {
        let mut state = GameState::new_initial(12345);
        state.apply_pass();
        assert_eq!(state.hash, state.recalculate_hash(), "Incremental hash mismatch after pass");
    }

    #[test]
    fn test_game_domino_win() {
        let mut state = GameState::new_initial(999);
        let p = state.current_turn as usize;
        
        // Cheat and empty player hand
        state.hands[p] = TileSet::empty();
        
        // To trigger win, we apply a play. Let's insert one playable tile to play.
        let tile = Tile::new(6, 6);
        state.hands[p].insert(tile);
        state.board = Board::new(); // Ensure board is empty
        state.apply_play(tile, 2);

        assert_eq!(state.status, GameStatus::Won(p as u8));
    }

    #[test]
    fn test_game_blocked_win() {
        let mut state = GameState::new_initial(111);
        
        // Cheat to make hands contain unplayable tiles on a specific board
        state.board.play(Tile::new(5, 5), 2, 0); // ends are 5 and 5
        
        // Give everyone only tiles that don't contain 5
        for p in 0..4 {
            state.hands[p] = TileSet::empty();
            state.hands[p].insert(Tile::new(1, 1)); // points = 2
        }
        // Give player 2 a higher hand
        state.hands[2] = TileSet::empty();
        state.hands[2].insert(Tile::new(6, 6)); // points = 12

        // Player 2 should have lowest points? No, player 0, 1, 3 have points 2. Player 2 has 12.
        // Let's make Player 1 have the lowest points (e.g. [0,0] -> 0 points)
        state.hands[1] = TileSet::empty();
        state.hands[1].insert(Tile::new(0, 0)); // points = 0

        state.pass_count = 0;
        state.apply_pass();
        state.apply_pass();
        state.apply_pass();
        state.apply_pass(); // 4th pass triggers block

        assert_eq!(state.status, GameStatus::Blocked);
        // Player 1 had 0 points, others had 2 and 12. Player 1 should win.
        assert_eq!(state.player_scores[1], 2 + 2 + 12);
    }
}
