use crate::tile::Tile;
use crate::state::{GameState, GameStatus};
use smallvec::SmallVec;

/// Represents a single action a player can take on their turn.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Action {
    /// Plays a tile on the board. Side is: 0 = Left, 1 = Right, 2 = Initial/Root.
    Play(Tile, u8),
    /// Passes the turn when no legal plays are possible.
    Pass,
}

/// Errors that can occur when applying rules or actions.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum RuleError {
    /// Action attempted when the game has already completed.
    #[error("Game is already finished")]
    GameFinished,
    /// Play action was attempted but the player does not hold the tile.
    #[error("Tile not found in player hand")]
    TileNotFound,
    /// Play action does not connect to the board's open ends.
    #[error("Invalid connection to board ends")]
    InvalidBoardConnection,
    /// Pass action was attempted but the player has legal play options.
    #[error("Cannot pass when legal plays are available")]
    IllegalPass,
}

/// Trait defining the game rules and transitions.
pub trait GameRules {
    /// Generates all legal actions for the current player in the given state.
    fn get_legal_actions(&self, state: &GameState) -> SmallVec<[Action; 8]>;

    /// Validates and applies an action to mutate the state.
    fn apply_action(&self, state: &mut GameState, action: Action) -> Result<(), RuleError>;
}

/// Rules implementation for standard 4-player Double-Six Block dominoes.
pub struct DoubleSixBlockRules;

impl GameRules for DoubleSixBlockRules {
    fn get_legal_actions(&self, state: &GameState) -> SmallVec<[Action; 8]> {
        let mut actions = SmallVec::new();

        if state.status != GameStatus::Ongoing {
            return actions;
        }

        let player_hand = state.hands[state.current_turn as usize];

        for tile in player_hand.iter() {
            let (can_left, can_right) = state.board.can_play(tile);
            if state.board.is_empty() {
                // First move is always side 2 (Initial)
                actions.push(Action::Play(tile, 2));
            } else {
                if can_left {
                    actions.push(Action::Play(tile, 0));
                }
                // Avoid pushing duplicates if tile is playable on both ends but is a double
                // (some rules might treat left and right playing of doubles differently, but
                // normally we just want to allow playing it. If both are true, we push both sides).
                if can_right {
                    actions.push(Action::Play(tile, 1));
                }
            }
        }

        if actions.is_empty() {
            actions.push(Action::Pass);
        }

        actions
    }

    fn apply_action(&self, state: &mut GameState, action: Action) -> Result<(), RuleError> {
        if state.status != GameStatus::Ongoing {
            return Err(RuleError::GameFinished);
        }

        match action {
            Action::Play(tile, side) => {
                let player = state.current_turn as usize;
                
                // Verify ownership
                if !state.hands[player].contains(tile) {
                    return Err(RuleError::TileNotFound);
                }

                // Verify board compatibility
                let (can_left, can_right) = state.board.can_play(tile);
                if state.board.is_empty() {
                    if side != 2 {
                        return Err(RuleError::InvalidBoardConnection);
                    }
                } else {
                    if side == 0 && !can_left {
                        return Err(RuleError::InvalidBoardConnection);
                    }
                    if side == 1 && !can_right {
                        return Err(RuleError::InvalidBoardConnection);
                    }
                    if side != 0 && side != 1 {
                        return Err(RuleError::InvalidBoardConnection);
                    }
                }

                state.apply_play(tile, side);
            }
            Action::Pass => {
                // Verify that no plays are legal
                let player = state.current_turn as usize;
                let player_hand = state.hands[player];
                
                for tile in player_hand.iter() {
                    let (can_left, can_right) = state.board.can_play(tile);
                    if state.board.is_empty() || can_left || can_right {
                        return Err(RuleError::IllegalPass);
                    }
                }

                state.apply_pass();
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::Tile;

    #[test]
    fn test_rules_legal_actions_start() {
        let state = GameState::new_initial(42);
        let rules = DoubleSixBlockRules;
        let actions = rules.get_legal_actions(&state);

        assert!(!actions.is_empty());
        for action in actions.iter() {
            match action {
                Action::Play(_, side) => assert_eq!(*side, 2),
                Action::Pass => panic!("Cannot pass on start with full hand"),
            }
        }
    }

    #[test]
    fn test_apply_play() {
        let mut state = GameState::new_initial(42);
        let rules = DoubleSixBlockRules;
        let actions = rules.get_legal_actions(&state);
        let action = actions[0];

        let res = rules.apply_action(&mut state, action);
        assert!(res.is_ok());
    }

    #[test]
    fn test_illegal_pass() {
        let mut state = GameState::new_initial(42);
        let rules = DoubleSixBlockRules;

        // Player has starting tiles, passing should be illegal
        let res = rules.apply_action(&mut state, Action::Pass);
        assert_eq!(res, Err(RuleError::IllegalPass));
    }
}
