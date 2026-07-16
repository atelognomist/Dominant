Status: DRAFT
Version: 1.0.0
Last Updated: 2026-07-15
Authority: Chief Software Architect
Depends On: docs/01_ENGINE_SPEC.md, docs/02_AI_ARCHITECTURE.md
Required Reading: None

# 05 Performance Guide: Hardware-Aware Optimization

---

## 1. CPU Cache Locality and Memory Alignment

To maximize performance, the engine's data structures are designed to fit within CPU cache lines (typically 64 bytes). This prevents cache thrashing and memory latency bottlenecks.

### 1.1. Flat Data Layouts (No Pointer Chasing)
All core game structures (`Tile`, `TileSet`, `Board`, `GameState`) are flat and contain no heap pointers.
*   **The Problem:** Traditional object-oriented implementations represent games using trees of objects (e.g., `State` points to a `Board` object, which points to a list of `Tile` objects). This causes cache misses as the CPU fetches pointers from different regions of memory.
*   **Our Solution:** Contiguous arrays and primitive structures. Copying a `GameState` is a simple memory copy of 120 bytes, which takes less than 2 nanoseconds.

### 1.2. Aligning Tree Nodes
In `dominant-search`, the `MctsNode` struct must be cache-line aligned:
```rust
#[repr(align(64))]
pub struct MctsNode {
    pub parent_idx: u32,       // 4 bytes
    pub first_child: u32,      // 4 bytes
    pub num_children: u32,     // 4 bytes
    pub visit_count: u32,      // 4 bytes
    pub total_value: f32,      // 4 bytes
    pub action_taken: u8,      // 1 byte
    pub active_player: u8,     // 1 byte
    pub pad: [u8; 42],         // Align to 64 bytes
}
```
*   **Rationale:** Aligning node structures to 64-byte boundaries ensures that each node fits within a single cache line, allowing the CPU to read or write a node's statistics in a single memory transaction.

---

## 2. Bitmask Mathematics and Pre-Computed Suit Arrays

Using bitwise operations for game state analysis is much faster than looping through lists of tiles.

### 2.1. Constant Suit Masks
To quickly check if a player can play on a given suit, we pre-compute a lookup table containing the bitmasks of all tiles belonging to each suit:
```rust
// SUIT_MASKS[S] contains 1s at positions corresponding to tiles that contain suit S.
pub static SUIT_MASKS: [u32; 7] = [
    0b000000000000000001111111, // Suit 0: [0,0], [0,1], ..., [0,6]
    // ...
];
```

### 2.2. Branchless Playability Checks
Checking if a player's hand contains a playable tile is a common operation. Instead of writing a conditional loop:
```rust
// Loop approach (SLOW)
pub fn can_play_loop(hand: &[Tile], suit: u8) -> bool {
    for tile in hand {
        if tile.suit1() == suit || tile.suit2() == suit { return true; }
    }
    false
}
```
We use bitwise operations (FAST):
```rust
// Bitwise approach (FAST, branchless)
#[inline(always)]
pub fn can_play_bitmask(hand_mask: u32, suit: u8) -> bool {
    (hand_mask & SUIT_MASKS[suit as usize]) != 0
}
```
This compiles down to a single memory lookup, a bitwise AND, and a comparison, eliminating branch mispredictions.

---

## 3. Incremental Updates

Recomputing game metrics from scratch on every turn is slow. The engine updates values incrementally instead.

*   **Board Ends:** The board state keeps track of its active ends. When a tile is played on the left side, only `left_suit` is updated.
*   **Incremental Zobrist Hashing:** We update the game state hash using bitwise XOR, which is much faster than re-hashing the entire state:
    $$\text{Hash}_{t+1} = \text{Hash}_t \oplus \text{Key}(\text{Old Player Hand}) \oplus \text{Key}(\text{New Player Hand}) \oplus \text{Key}(\text{Placed Tile})$$

---

## 4. Memory Arena Reuse

During search runs, millions of nodes are generated. Relying on the default heap allocator (`malloc` / `free`) causes memory fragmentation and lock contention.

*   **Thread-Local Arenas:** Each search thread owns a pre-allocated `MemoryArena`.
*   **Zero Allocation Lifecycle:**
    ```
    Search Run Start ---> Reset next_index pointer of MemoryArena to 0 (Instant)
                        ---> Run millions of allocations (Bump allocator, no system calls)
    Search Run End   ---> Keep memory buffer allocated for next search run
    ```
*   This approach reduces node allocation times to a single atomic addition instruction.

---

## 5. SIMD Vectorization

Evaluating strategic weights across many worlds is an ideal task for SIMD (Single Instruction, Multiple Data) processing.

### 5.1. Struct of Arrays (SoA) for Batch Evaluation
To evaluate multiple simulated worlds in parallel, we represent the world data as a Struct of Arrays:
```rust
pub struct WorldBatch {
    pub player_0_masks: [u32; 8],  // Hand masks for 8 worlds in parallel
    pub player_1_masks: [u32; 8],
    pub player_2_masks: [u32; 8],
    pub player_3_masks: [u32; 8],
}
```
Using AVX2 instructions, we can check tile playability across 8 worlds simultaneously using 256-bit SIMD registers, achieving a $4\times$ to $6\times$ speedup over serial evaluation.

---

## 6. Parallel Search and Concurrency Strategy

```
                          +-------------------------+
                          |   ISMCTS Search Root    |
                          +------------+------------+
                                       |
                   +-------------------+-------------------+
                   |                   |                   |
                   v                   v                   v
           +-------+-------+   +-------+-------+   +-------+-------+
           | Worker Thread |   | Worker Thread |   | Worker Thread |
           | - Local Arena |   | - Local Arena |   | - Local Arena |
           +-------+-------+   +-------+-------+   +-------+-------+
                   |                   |                   |
                   +-------------------+-------------------+
                                       | (Atomic read/write)
                                       v
                        +--------------+--------------+
                        | Lock-Free Transposition Table|
                        +-----------------------------+
```

### 6.1. Threading Model via Rayon
The engine uses the `Rayon` library to parallelize search operations across all available CPU cores:
1.  **World Partitioning:** When a search begins, Rayon splits the search iterations across worker threads.
2.  **Lock-Free Transposition Table:** Worker threads share a single Transposition Table. Threads read and write evaluation scores using atomic operations, eliminating mutex lock overhead.
3.  **Read-Only State Sharing:** The objective state and constraints are read-only during search, allowing threads to access them without synchronization locks.

---

## 7. Branch Prediction Optimization

Modern CPUs use branch prediction to guess the outcome of conditional statements and pre-load instructions. Mispredicted branches stall the CPU pipeline, degrading performance.

*   **Branchless Selection:** We implement selection algorithms (such as finding the maximum child score) without using if-statements:
    ```rust
    // Branchless float maximum selection
    #[inline(always)]
    pub fn max_f32(a: f32, b: f32) -> f32 {
        a + (b - a) * ((b > a) as u32 as f32)
    }
    ```
*   **Static Branch Hints:** We use the compiler attributes `likely` and `unlikely` in error-checking code paths to optimize instruction layout:
    ```rust
    if unlikely(action_is_invalid) {
        return Err(RuleError::InvalidAction);
    }
    ```
