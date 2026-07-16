use proptest::prelude::*;
use dominant_core::{
    Tile, TileSet, GameState, GameStatus,
    DoubleSixBlockRules, GameRules, Action,
};

proptest! {
    /// For any valid suit pair, converting to index and back yields the same tile.
    #[test]
    fn prop_tile_index_roundtrip(s1 in 0u8..=6, s2_offset in 0u8..=6) {
        let s2 = std::cmp::max(s1, std::cmp::min(s1 + s2_offset, 6));
        let tile = Tile::new(s1, s2);
        let idx = tile.to_index();
        prop_assert!(idx < 28);
        let recovered = Tile::from_index(idx);
        prop_assert_eq!(tile, recovered);
    }

    /// Inserting N tiles into a TileSet and removing them all leaves count == 0.
    #[test]
    fn prop_tileset_insert_remove(indices in proptest::collection::vec(0u8..28, 1..28)) {
        let mut set = TileSet::empty();
        let mut inserted = std::collections::HashSet::new();

        for &idx in indices.iter() {
            let tile = Tile::from_index(idx);
            set.insert(tile);
            inserted.insert(idx);
        }

        prop_assert_eq!(set.count(), inserted.len() as u32);

        for &idx in inserted.iter() {
            let tile = Tile::from_index(idx);
            prop_assert!(set.contains(tile));
            set.remove(tile);
        }

        prop_assert_eq!(set.count(), 0);
        prop_assert!(set.is_empty());
    }

    /// After applying random legal actions, tile conservation always holds:
    /// sum of all hands + board + boneyard == 28.
    #[test]
    fn prop_game_tile_conservation(seed in 0u64..10000, num_moves in 1usize..20) {
        let rules = DoubleSixBlockRules;
        let mut state = GameState::new_initial(seed);

        for step in 0..num_moves {
            if state.status != GameStatus::Ongoing {
                break;
            }

            // Conservation check before action
            let total: u32 = state.hands.iter().map(|h| h.count()).sum::<u32>()
                + state.board.played_mask.count()
                + state.boneyard.count();
            prop_assert_eq!(total, 28, "Conservation violated before move {}", step);

            let actions = rules.get_legal_actions(&state);
            prop_assert!(!actions.is_empty());

            // Pick a deterministic action based on step index
            let action = actions[step % actions.len()];
            rules.apply_action(&mut state, action).unwrap();
        }

        // Final conservation check
        let total: u32 = state.hands.iter().map(|h| h.count()).sum::<u32>()
            + state.board.played_mask.count()
            + state.boneyard.count();
        prop_assert_eq!(total, 28);
    }

    /// After applying random legal actions, the incremental Zobrist hash
    /// must always match the hash recalculated from scratch.
    #[test]
    fn prop_zobrist_incremental(seed in 0u64..10000, num_moves in 1usize..20) {
        let rules = DoubleSixBlockRules;
        let mut state = GameState::new_initial(seed);

        // Verify initial hash
        prop_assert_eq!(state.hash, state.recalculate_hash());

        for step in 0..num_moves {
            if state.status != GameStatus::Ongoing {
                break;
            }

            let actions = rules.get_legal_actions(&state);
            let action = actions[step % actions.len()];
            rules.apply_action(&mut state, action).unwrap();

            let incremental = state.hash;
            let from_scratch = state.recalculate_hash();
            prop_assert_eq!(
                incremental, from_scratch,
                "Zobrist hash mismatch after move {} (inc: {:#x}, scratch: {:#x})",
                step, incremental, from_scratch
            );
        }
    }
}
