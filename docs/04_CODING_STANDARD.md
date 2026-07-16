Status: DRAFT
Version: 1.0.0
Last Updated: 2026-07-15
Authority: Chief Software Architect
Depends On: docs/01_ENGINE_SPEC.md
Required Reading: None

# 04 Coding Standards: Rust Implementation Guidelines

---

## 1. Toolchain and Configuration

The Dominant engine is built using the **Rust 2021 Edition**. All crates must compile cleanly on the stable channel.

### 1.1. Compiler Lints and Denials
To enforce high safety and quality standards, the following attributes must be declared at the root of every library crate (`lib.rs`):
```rust
#![deny(missing_docs)]
#![deny(unused_must_use)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
```

---

## 2. Naming Conventions

All code must adhere to standard Rust naming conventions:

| Construct | Convention | Example |
| :--- | :--- | :--- |
| **Types / Structs / Enums / Traits** | PascalCase | `GameState`, `TileSet`, `GameRules` |
| **Functions / Methods / Variables** | snake_case | `apply_action()`, `played_mask`, `tile_idx` |
| **Constants / Statics** | SCREAMING_SNAKE_CASE | `MAX_PLAYERS`, `TOTAL_TILES` |
| **Generics / Lifetimes** | Short CamelCase or single char | `'a`, `T`, `R` |

*   **Acronyms:** Treat acronyms as words (e.g., `IsMctsEngine` instead of `ISMCTSEngine`, and `CspSolver` instead of `CSPSolver`).
*   **Indices:** Suffix raw numeric indices with `_idx` (e.g., `tile_idx`) to distinguish them from struct values (e.g., `tile`).

---

## 3. Formatting and Style

The project uses default `rustfmt` formatting. The following modifications are enforced via `rustfmt.toml`:

```toml
max_width = 100
tab_spaces = 4
edition = "2021"
use_field_init_shorthand = true
write_mode = "Overwrite"
```

*   **Line Limit:** Strict limit of 100 characters. Code wrapping must occur at logical operator boundaries.
*   **Indentations:** 4 spaces for Rust code, 2 spaces for JSON/Markdown configurations.

---

## 4. Documentation and Comments

Clear documentation is required for all public interfaces. We run doc-tests to keep code and documentation in sync.

### 4.1. Public API Documentation
Every public struct, enum, and function must be documented using triple-slash (`///`) comments:
```rust
/// Represents a single tile in a Domino set.
///
/// Tiles are stored in canonical form where `suit1 <= suit2`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    suit1: u8,
    suit2: u8,
}
```
*   Include a `# Examples` section for helper functions.
*   Include an `# Errors` section if the function returns `Result`.

### 4.2. Internal / Implementation Comments
*   Use double-slash (`//`) comments to explain *why* code is written a certain way, not *what* it does.
*   Avoid redundant comments that describe obvious code.

---

## 5. Unsafe Code Policy

Unsafe code is prohibited in the Dominant project, except when strictly necessary for performance reasons in low-level utilities (such as raw memory management in the `MemoryArena` or atomic operations in the `TranspositionTable`).

If `unsafe` code is used:
1.  It must be isolated and encapsulated within private modules.
2.  Every `unsafe` block must have a `// SAFETY:` comment explaining why the invariants are satisfied.
```rust
// SAFETY: The index is verified to be within capacity bounds
// before dereferencing the raw pointer.
unsafe {
    *self.storage.get_unchecked(idx as usize)
}
```
3.  The crate must declare `#![allow(unsafe_code)]` at its root, but each use must be documented and reviewed.

---

## 6. Ownership & Memory Philosophy

Memory efficiency is critical to achieving high search throughput.

*   **Prefer Values over References for Primitives:** Small types (`Tile`, `TileSet`, `Board`, `GameState`) must implement `Copy` and `Clone`. Pass them by value rather than pointer.
*   **Stack Allocation:** Use fixed-size arrays or the `smallvec` crate for dynamic lists with a small maximum size (e.g., listing legal moves). Do not allocate a `Vec` on the heap in hot loops.
*   **Arena Allocation:** All nodes for search trees must be allocated inside pre-allocated arenas (`MemoryArena`). Do not use `Box` or `Rc` to build tree structures.

---

## 7. Error Handling

We distinguish between recoverable errors and program bugs:

### 7.1. Recoverable Errors
Use `Result<T, E>` for operations that can fail under normal circumstances (e.g., applying an illegal move).
*   Define a custom error enum for each crate using the `thiserror` crate.
*   Error structures must be lightweight and must not perform heap allocations.

### 7.2. Unrecoverable Errors (Bugs)
If the program encounters a state that violates logical invariants (e.g., a hand has $-1$ tiles), this is a bug.
*   Use `debug_assert!` to check invariants during development.
*   Do not use `panic!`, `unwrap()`, or `expect()` in library code. Use `Result` or return `Option::None` instead.

---

## 8. API Design and Visibility

*   **Strict Encapsulation:** All struct fields must be private by default. Expose fields using accessor methods only when necessary.
*   **Crate Visibility:** Use `pub(crate)` to share utilities within a crate, keeping the crate's public API as small as possible.
*   **Invariants:** Methods that mutate state must verify that all invariants (e.g., tile conservation) are preserved.

---

## 9. Code Review Checklist

Before opening a pull request, verify that:
1.  [ ] `cargo clippy --all-targets` runs without warnings.
2.  [ ] `cargo test` passes all unit, integration, and doc tests.
3.  [ ] `cargo fmt -- --check` reports no formatting issues.
4.  [ ] Every `unsafe` block is accompanied by a `// SAFETY:` comment.
5.  [ ] The changes introduce no heap allocations in the `dominant-search` or `dominant-core` simulation paths.
6.  [ ] No debug prints (`println!`, `dbg!`) remain in library code. Use the `log` or `tracing` crates instead.
