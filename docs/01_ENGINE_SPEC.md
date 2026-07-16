Status: DRAFT
Version: 1.0.0
Last Updated: 2026-07-15
Authority: Chief Software Architect
Depends On: docs/00_PROJECT_VISION.md
Required Reading: None

# 01 Engine Specification: Dominant Core Constitution

---

## 1. Repository Layout & Folder Structure

To ensure strict modular isolation, optimal compile times, and clean dependency management, the Dominant engine is organized as a Cargo Workspace containing five core crates.

```
c:/Users/zaki/Desktop/Dominant/
├── Cargo.toml                          # Workspace root configuration
├── README.md                           # Main repository landing page
├── docs/                               # Architectural specification documents
│   ├── 00_PROJECT_VISION.md
│   ├── 01_ENGINE_SPEC.md
│   ├── 02_AI_ARCHITECTURE.md
│   ├── 03_IMPLEMENTATION_PLAN.md
│   ├── 04_CODING_STANDARD.md
│   ├── 05_PERFORMANCE_GUIDE.md
│   ├── 06_TESTING_GUIDE.md
│   └── 07_FUTURE_WORK.md
└── crates/
    ├── dominant-core/                  # Deterministic engine, memory, & math utilities
    │   ├── Cargo.toml
    │   └── src/
    │       ├── lib.rs                  # Module exports
    │       ├── tile.rs                 # Byte-level Tile representation
    │       ├── bitmask.rs              # High-performance tile set and state bitmasks
    │       ├── board.rs                # Domino board layout (left/right suit tracking)
    │       ├── state.rs                # Game state representations (Public vs. Private)
    │       ├── rules.rs                # Rule traits and Double-Six implementation
    │       ├── allocator.rs            # Zero-allocation Arena Allocator
    │       └── hash.rs                 # Zobrist / incremental hashing
    ├── dominant-inference/            # Constraint satisfaction & Bayesian probability
    │   ├── Cargo.toml
    │   └── src/
    │       ├── lib.rs
    │       ├── csp.rs                  # CSP Solver for tile location constraint satisfaction
    │       ├── bayes.rs                # Bayesian likelihood and probability tracking
    │       └── world_gen.rs            # Consistent world (hand distributions) generator
    ├── dominant-search/               # AI reasoning, search trees & endgame solvers
    │   ├── Cargo.toml
    │   └── src/
    │       ├── lib.rs
    │       ├── ismcts.rs               # Information Set Monte Carlo Tree Search
    │       ├── transposition.rs        # Concurrent lock-free Transposition Table
    │       ├── evaluator.rs            # Heuristic and future neural state evaluator
    │       └── solver.rs               # Exact endgame solver (retrograde/minimax)
    ├── dominant-py/                    # Python C-API bindings (PyO3)
    │   ├── Cargo.toml
    │   └── src/
    │       └── lib.rs                  # Python module interface declaration
    └── dominant-cli/                   # Command line interface for development and benchmarking
        ├── Cargo.toml
        └── src/
            └── main.rs                 # CLI entry point
```

---

## 2. Module Dependency Graph

The dependencies between modules are strictly unidirectional. Circular dependencies are forbidden. All low-level structures must reside in `dominant-core`.

```mermaid
graph TD
    %% Crates
    CLI[dominant-cli]
    PY[dominant-py]
    SEARCH[dominant-search]
    INF[dominant-inference]
    CORE[dominant-core]

    %% Dependencies
    CLI --> SEARCH
    CLI --> INF
    CLI --> CORE

    PY --> SEARCH
    PY --> INF
    PY --> CORE

    SEARCH --> INF
    SEARCH --> CORE

    INF --> CORE
```

### Dependency Invariants
1.  `dominant-core` must compile with **zero internal workspace dependencies**. It may only depend on standard library primitives and highly vetted low-level external crates (e.g., `lazy_static`, `rand`).
2.  `dominant-inference` depends only on `dominant-core`. It has no knowledge of tree nodes, search paths, or transposition tables.
3.  `dominant-search` has access to both `dominant-inference` (to generate valid worlds for rollouts) and `dominant-core` (to simulate game actions).
4.  Binding crates (`dominant-py`, `dominant-cli`) act as orchestrators and must not contain core algorithmic or state-manipulation logic.

---

## 3. Subsystem Architectural Specifications

### 3.1. Rules & State Engine (`dominant-core`)
**Purpose:** Represents the deterministic physics and mechanics of the game. It is responsible for validating moves, applying score rules, updating the board, and maintaining history.
*   **Why it exists:** The search engine needs a microsecond-fast simulator to execute millions of rollouts. This module must be bug-free, side-effect free, and perform no dynamic allocations.
*   **Key Invariant:** The sum of tiles in all player hands, on the board, and in the boneyard must always equal the total tile set size (28 tiles for Double-Six).

### 3.2. Inference & Belief Engine (`dominant-inference`)
**Purpose:** Models what the players cannot see. It manages the constraints of the game (e.g., who passed on what suits) and updates the belief distribution of the hidden tiles.
*   **Why it exists:** Naive Monte Carlo simulation (which assigns random hands to players) yields weak play because it simulates impossible worlds (e.g., assigning a tile of suit `5` to a player who passed when `5` was open). The inference engine ensures that search rollouts are performed *only* on worlds that could actually exist, weighted by their probabilistic likelihood.

### 3.3. Search Engine (`dominant-search`)
**Purpose:** Computes the best move given the current game state and belief state. It runs ISMCTS to evaluate decisions under uncertainty, and transitions to an exact minimax solver when the game approaches its final stages (e.g., $\le 10$ unplayed tiles).
*   **Why it exists:** Dominoes is too complex for simple heuristic search because the game state changes rapidly and branches based on opponent decisions. MCTS tracks the value of moves across multiple worlds, stabilizing into a mathematically robust strategy.

### 3.4. PyO3 Bindings (`dominant-py`)
**Purpose:** Bridges the high-performance Rust core to Python.
*   **Why it exists:** Machine learning researchers require Python bindings to train neural networks (using frameworks like PyTorch). The bindings allow Python scripts to invoke search iterations, retrieve state representations, and run fast simulations.

---

## 4. Memory Layout and Data Representation

To maximize CPU cache hits and avoid the overhead of pointer chasing, all core data models are designed with contiguous memory layouts, utilizing fixed-size arrays and bitmasks.

### 4.1. Tile Representation
A double-six tile contains two suits ($0..6$). We represent each tile as a single `u8`.
*   **Internal Layout:** A single byte. The lower 4 bits represent the smaller suit; the upper 4 bits represent the larger suit.
*   **Tile Index:** Since there are exactly 28 tiles in a double-six set, we also map each tile to a unique index $0..27$. This enables high-performance bitmask operations.
*   **Memory Footprint:** 1 byte.

```
Byte Layout:
+-------------------+-------------------+
|   Suit 2 (4 bits) |   Suit 1 (4 bits) |
+-------------------+-------------------+
```

### 4.2. Tile Sets (Bitmasks)
A set of tiles (e.g., a player's hand, the boneyard, or the board) is represented by a `u32` bitmask.
*   **Bit Allocation:** Bits $0..27$ represent the presence (1) or absence (0) of the corresponding tile index. Bits $28..31$ are reserved as padding.
*   **Memory Footprint:** 4 bytes.
*   **Operations:** Set addition (`mask | tile_bit`), removal (`mask & !tile_bit`), and intersection (`mask_a & mask_b`) compile down to single-cycle CPU instructions.

### 4.3. The Board State (`Board`)
Tracks tiles placed on the table, their order, and the active outer suits.
*   **Structure:**
    ```rust
    #[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
    pub struct Board {
        pub left_suit: u8,               // Suit open on the left end (0..6, 255 if empty)
        pub right_suit: u8,              // Suit open on the right end (0..6, 255 if empty)
        pub played_mask: u32,            // 28-bit mask of tiles currently on the board
        pub history: [CompactPlay; 28],  // Sequential log of actions taken on the board
        pub history_len: u8,             // Number of tiles currently on the board
    }
    ```
*   **CompactPlay Struct:** Represents a single move.
    ```rust
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct CompactPlay {
        pub tile_idx: u8,  // Tile index (0..27)
        pub player: u8,    // Player index (0..3)
        pub side: u8,      // 0 = Left, 1 = Right, 2 = Initial/Root
    }
    ```
*   **Memory Footprint:** `Board` is exactly 92 bytes, which fits comfortably inside two CPU cache lines (64 bytes each).

### 4.4. Objective Game State (`GameState`)
Represents the complete ground-truth of the game (used by the engine during simulation or exact rollouts).
*   **Structure:**
    ```rust
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct GameState {
        pub board: Board,
        pub hands: [u32; 4],             // Tile set mask for each of the 4 players
        pub boneyard: u32,               // Tile set mask of remaining undrawn tiles
        pub player_scores: [u16; 4],     // Accumulated scores
        pub current_turn: u8,            // Active player index (0..3)
        pub pass_count: u8,              // Track consecutive passes to detect blockages
        pub status: GameStatus,          // Enum: Ongoing, Blocked, Won
    }
    ```
*   **Memory Footprint:** Approximately 120 bytes. It contains no heap pointers, allowing cheap copy-on-write during search rollouts.

---

## 5. System APIs and Invariants

### 5.1. Core Module APIs (`dominant-core`)

#### Game State API
```rust
impl GameState {
    /// Initializes a new game using the standard Double-Six setup.
    /// Invariants:
    /// - All hands + boneyard must contain exactly the 28 unique tiles.
    pub fn new(player_count: u8, seed: u64) -> Self;

    /// Validates and applies a move. Returns an error if the play violates game rules.
    /// Invariants:
    /// - The tile must be present in the active player's hand.
    /// - The tile must match one of the open suits on the board (unless the board is empty).
    pub fn apply_action(&mut self, action: Action) -> Result<(), RuleError>;

    /// Generates all valid legal actions for the current turn.
    /// Invariants:
    /// - If no tile in the player's hand matches the board ends, and the rules allow drawing,
    ///   the only legal action is to Draw.
    /// - If no tile matches and the boneyard is empty, the only legal action is to Pass.
    pub fn legal_actions(&self) -> SmallVec<[Action; 8]>;
}
```

#### Arena Allocator API
```rust
/// A contiguous, thread-safe, fixed-size memory pool for search tree nodes.
/// Prevents allocation overhead and heap fragmentation during ISMCTS.
pub struct MemoryArena<T> {
    storage: Vec<T>,
    next_index: AtomicU32,
    capacity: u32,
}

impl<T: Default + Clone> MemoryArena<T> {
    pub fn with_capacity(capacity: usize) -> Self;
    pub fn alloc(&self, value: T) -> Option<u32>; // Returns an index index (NodeId)
    pub fn get(&self, id: u32) -> &T;
    pub fn get_mut(&mut self, id: u32) -> &mut T;
    pub fn clear(&mut self);
}
```

### 5.2. Inference Module APIs (`dominant-inference`)

#### Constraint Satisfaction Solver API
```rust
pub struct ConstraintSolver {
    player_possible_masks: [u32; 4], // Bitmask representing possible tiles for each player
    boneyard_possible_mask: u32,     // Bitmask of possible tiles in the boneyard
    known_assignments: [u8; 28],     // 255 if unknown, player_id if known, 4 if boneyard
}

impl ConstraintSolver {
    pub fn new() -> Self;

    /// Records that a player passed on their turn when the board ends had suits `left` and `right`.
    /// Invariant:
    /// - This player cannot hold any tile containing suit `left` or suit `right`.
    /// - The solver immediately prunes these tiles from the player's possible mask.
    pub fn register_pass(&mut self, player: u8, left: u8, right: u8);

    /// Records that a player played a tile, confirming they had it, and revealing it to the table.
    pub fn register_play(&mut self, player: u8, tile_idx: u8);

    /// Generates random hand distributions (worlds) consistent with current constraints.
    /// Uses backtracking with MRV (Minimum Remaining Values) heuristic to ensure speed.
    pub fn generate_worlds(&self, count: usize, seed: u64) -> Vec<GameState>;
}
```

#### Bayesian Likelihood API
```rust
pub struct BayesianEstimator {
    // Stores probability distribution vectors for tile assignments based on strategy models
}

impl BayesianEstimator {
    /// Modifies tile likelihoods based on a strategic evaluation of the player's history.
    /// Example: If a player plays a high-value double early, it is highly likely they are trying
    /// to dump high points, suggesting they hold other high-value tiles.
    pub fn update_from_play(&mut self, player: u8, tile_idx: u8, possible_plays: &[Action]);

    /// Evaluates the likelihood of a generated world.
    /// Returns a weight value representing the probability of this distribution.
    pub fn evaluate_world_weight(&self, world: &GameState) -> f64;
}
```

### 5.3. Search Module APIs (`dominant-search`)

#### ISMCTS AI Search API
```rust
pub struct IsMctsEngine {
    arena: MemoryArena<MctsNode>,
    transposition_table: TranspositionTable,
}

impl IsMctsEngine {
    /// Executes Information Set Monte Carlo Tree Search.
    /// Parameter `belief_state` provides the ConstraintSolver and Bayesian weights.
    pub fn search(
        &mut self,
        root_state: &GameState,
        solver: &ConstraintSolver,
        bayes: &BayesianEstimator,
        config: SearchConfig,
    ) -> Action;
}
```

---

## 6. Critical Engine Invariants

To guarantee execution correctness, the engine enforces these logical invariants at runtime (debug assertions) and unit tests:

1.  **Conservation of Tiles:** At any point during a game, the intersection of any two players' hands, the boneyard, and the board played-set must be empty:
    $$\text{Hand}_i \cap \text{Hand}_j = \emptyset \quad (\forall i \neq j)$$
    $$\text{Hand}_i \cap \text{Boneyard} = \emptyset \quad (\forall i)$$
    $$\text{Hand}_i \cap \text{Board} = \emptyset \quad (\forall i)$$
    $$\bigcup_{i=0}^{3} \text{Hand}_i \cup \text{Boneyard} \cup \text{Board} = \text{Full Tile Set (28 tiles)}$$
2.  **Pass Constraint Consistency:** If a player $P$ passes when the open ends are $L$ and $R$, then for all subsequent moves until the round ends:
    $$\forall t \in \text{Hand}_P, \text{suit1}(t) \neq L \land \text{suit2}(t) \neq L \land \text{suit1}(t) \neq R \land \text{suit2}(t) \neq R$$
3.  **Monotonically Decreasing Hidden State:** The number of unknown tiles must decrease monotonically as the game progresses:
    $$\mathcal{U}_{n+1} \le \mathcal{U}_n$$
    Where $\mathcal{U}$ is the count of unrevealed tiles.
4.  **No Strategy Fusion in Tree:** The tree search nodes represent *Information Sets* (what the current player can see), not individual concrete states. A single node in the MCTS tree must aggregate statistics from multiple simulated worlds.
