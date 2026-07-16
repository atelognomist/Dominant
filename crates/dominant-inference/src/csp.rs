use dominant_core::tile::Tile;
use dominant_core::bitmask::TileSet;

/// Deduces and generates valid hidden tile distributions based on game history constraints.
#[derive(Clone, Debug)]
pub struct ConstraintSolver {
    /// Bitmask of possible tiles for each of the 4 players.
    pub player_possible_masks: [TileSet; 4],
    /// Bitmask of possible tiles in the boneyard.
    pub boneyard_possible_mask: TileSet,
    /// Known assignments for all 28 tiles:
    /// - 0..3: Hand of player 0..3
    /// - 4: Boneyard
    /// - 5: Played on board (already public)
    /// - 255: Unknown location
    pub known_assignments: [u8; 28],
}

impl Default for ConstraintSolver {
    #[inline]
    fn default() -> Self {
        ConstraintSolver {
            player_possible_masks: [TileSet::full(); 4],
            boneyard_possible_mask: TileSet::full(),
            known_assignments: [255; 28],
        }
    }
}

impl ConstraintSolver {
    /// Creates a new, unconstrained solver.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Constrains a tile to a specific player's hand.
    pub fn set_known_hand(&mut self, player: u8, tile_idx: u8) {
        debug_assert!(player < 4);
        debug_assert!(tile_idx < 28);
        self.known_assignments[tile_idx as usize] = player;
        
        let tile = Tile::from_index(tile_idx);
        for p in 0..4 {
            if p != player as usize {
                self.player_possible_masks[p].remove(tile);
            }
        }
        self.boneyard_possible_mask.remove(tile);
    }

    /// Records that a tile has been played on the board, removing it from all possible hands.
    pub fn register_play(&mut self, player: u8, tile_idx: u8) {
        debug_assert!(player < 4);
        debug_assert!(tile_idx < 28);

        self.known_assignments[tile_idx as usize] = 5; // Board
        let tile = Tile::from_index(tile_idx);

        for p in 0..4 {
            self.player_possible_masks[p].remove(tile);
        }
        self.boneyard_possible_mask.remove(tile);
    }

    /// Records that a player passed on their turn when the board ends had suits `left` and `right`.
    ///
    /// The solver prunes all tiles containing either of these suits from the player's domain.
    pub fn register_pass(&mut self, player: u8, left: u8, right: u8) {
        debug_assert!(player < 4);
        
        for idx in 0..28 {
            let tile = Tile::from_index(idx);
            if tile.suit1() == left || tile.suit2() == left || tile.suit1() == right || tile.suit2() == right {
                self.player_possible_masks[player as usize].remove(tile);
            }
        }
    }

    /// Generates a single valid allocation of unknown tiles matching hand sizes and constraints.
    ///
    /// Returns `Some([player_hands; 4])` if a solution exists, or `None` if the constraints
    /// are contradictory.
    pub fn solve_one(&self, hand_sizes: [u8; 4], boneyard_size: u8, seed: u64) -> Option<[TileSet; 4]> {
        let mut assigned = self.known_assignments;
        let mut current_counts = [0u8; 5]; // Counts for players (0..3) and boneyard (4)

        // Initialize counts with already known assignments
        for &loc in assigned.iter() {
            if loc < 5 {
                current_counts[loc as usize] += 1;
            }
        }

        // Verify that known assignments don't already exceed capacities
        for p in 0..4 {
            if current_counts[p] > hand_sizes[p] { return None; }
        }
        if current_counts[4] > boneyard_size { return None; }

        // Find all unassigned tiles
        let mut unassigned = Vec::with_capacity(28);
        for idx in 0..28 {
            if assigned[idx as usize] == 255 {
                unassigned.push(idx);
            }
        }

        // Simple PRNG to shuffle domain choices to ensure variety across seeds
        let mut prng = seed;
        let mut next_idx = || {
            prng = prng.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = prng;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            z ^ (z >> 31)
        };

        if self.backtrack(
            &mut unassigned,
            &mut assigned,
            &mut current_counts,
            &hand_sizes,
            boneyard_size,
            &mut next_idx,
        ) {
            let mut hands = [TileSet::empty(); 4];
            
            // Build the final hands from assignments
            for idx in 0..28 {
                let loc = assigned[idx as usize];
                if loc < 4 {
                    hands[loc as usize].insert(Tile::from_index(idx as u8));
                }
            }
            Some(hands)
        } else {
            None
        }
    }

    /// Internal recursive backtracking search with MRV and capacity Forward Checking.
    fn backtrack<F>(
        &self,
        unassigned: &mut Vec<u8>,
        assigned: &mut [u8; 28],
        current_counts: &mut [u8; 5],
        hand_sizes: &[u8; 4],
        boneyard_size: u8,
        rng: &mut F,
    ) -> bool 
    where
        F: FnMut() -> u64
    {
        if unassigned.is_empty() {
            return true;
        }

        // 1. Minimum Remaining Values (MRV) heuristic selection
        let mut best_mrv_idx = 0;
        let mut min_domain_size = usize::MAX;
        let mut best_domain = Vec::with_capacity(5);

        for (i, &tile_idx) in unassigned.iter().enumerate() {
            let domain = self.get_domain(tile_idx, current_counts, hand_sizes, boneyard_size);
            if domain.len() < min_domain_size {
                min_domain_size = domain.len();
                best_mrv_idx = i;
                best_domain = domain;
            }
        }

        // If a variable has an empty domain, we have reached a contradiction
        if min_domain_size == 0 {
            return false;
        }

        // Remove the selected variable
        let tile_idx = unassigned.swap_remove(best_mrv_idx);

        // Shuffle the domain using the RNG to generate different valid worlds
        for i in (1..best_domain.len()).rev() {
            let j = (rng() % (i as u64 + 1)) as usize;
            best_domain.swap(i, j);
        }

        // Try assigning the tile to each location in the domain
        for &loc in best_domain.iter() {
            assigned[tile_idx as usize] = loc;
            current_counts[loc as usize] += 1;

            if self.backtrack(unassigned, assigned, current_counts, hand_sizes, boneyard_size, rng) {
                return true;
            }

            // Undo assignment
            current_counts[loc as usize] -= 1;
            assigned[tile_idx as usize] = 255;
        }

        // Restore variable to unassigned list
        unassigned.push(tile_idx);
        false
    }

    /// Computes the domain of a tile based on capacity and mask constraints.
    fn get_domain(
        &self,
        tile_idx: u8,
        current_counts: &[u8; 5],
        hand_sizes: &[u8; 4],
        boneyard_size: u8,
    ) -> Vec<u8> {
        let mut domain = Vec::with_capacity(5);
        let tile = Tile::from_index(tile_idx);

        // Check if player assignments are allowed
        for p in 0..4 {
            if current_counts[p] < hand_sizes[p] && self.player_possible_masks[p].contains(tile) {
                domain.push(p as u8);
            }
        }

        // Check if boneyard assignment is allowed
        if current_counts[4] < boneyard_size && self.boneyard_possible_mask.contains(tile) {
            domain.push(4);
        }

        domain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dominant_core::tile::Tile;

    #[test]
    fn test_csp_initial() {
        let solver = ConstraintSolver::new();
        let hand_sizes = [7, 7, 7, 7];
        
        let solution = solver.solve_one(hand_sizes, 0, 42);
        assert!(solution.is_some());
        
        let hands = solution.unwrap();
        for p in 0..4 {
            assert_eq!(hands[p].count(), 7);
        }
    }

    #[test]
    fn test_csp_with_known_tiles() {
        let mut solver = ConstraintSolver::new();
        // Give player 0 the tile [6,6] (index 27)
        solver.set_known_hand(0, 27);
        
        let hand_sizes = [7, 7, 7, 7];
        let hands = solver.solve_one(hand_sizes, 0, 100).unwrap();
        
        assert!(hands[0].contains(Tile::new(6, 6)));
        assert!(!hands[1].contains(Tile::new(6, 6)));
        assert!(!hands[2].contains(Tile::new(6, 6)));
        assert!(!hands[3].contains(Tile::new(6, 6)));
    }

    #[test]
    fn test_csp_with_passes() {
        let mut solver = ConstraintSolver::new();
        // Player 1 passed when ends were 3 and 5.
        // Thus, player 1 cannot have any tile containing 3 or 5.
        solver.register_pass(1, 3, 5);

        let hand_sizes = [7, 7, 7, 7];
        let hands = solver.solve_one(hand_sizes, 0, 999).unwrap();

        for tile in hands[1].iter() {
            assert_ne!(tile.suit1(), 3);
            assert_ne!(tile.suit2(), 3);
            assert_ne!(tile.suit1(), 5);
            assert_ne!(tile.suit2(), 5);
        }
    }
}
