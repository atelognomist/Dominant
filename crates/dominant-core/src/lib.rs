/// Tile representations and helpers.
pub mod tile;
/// Bitmask implementation for fast zero-allocation sets of tiles.
pub mod bitmask;
/// Pre-allocated arena allocator for zero-allocation tree nodes.
pub mod allocator;
/// Incremental Zobrist hashing utilities and keys.
pub mod hash;
/// Domino board layout and open ends tracking.
pub mod board;
/// Game state and history logging.
pub mod state;
/// Rule checkers and state transitions.
pub mod rules;

pub use tile::Tile;
pub use bitmask::{TileSet, TileSetIterator};
pub use allocator::MemoryArena;
pub use hash::{ZobristTable, ZOBRIST};
pub use board::{Board, CompactPlay};
pub use state::{GameState, GameStatus};
pub use rules::{Action, RuleError, GameRules, DoubleSixBlockRules};
