# Dominant: Uncertainty Reasoning Engine for Imperfect-Information Domino

Welcome to the **Dominant** engine specification repository. Dominant is a project dedicated to building the most advanced computational engine for imperfect-information dominoes. Rather than relying on simple heuristics or basic search techniques, Dominant combines deterministic game state rules, constraint satisfaction, Bayesian probability, weighted world generation (determinization), and persistent Information Set Monte Carlo Tree Search (ISMCTS) to solve uncertainty in dominoes.

This repository, `domino-engine-spec/`, contains the complete, rigorous architectural blueprint and design specification for the engine before any implementation begins.

---

## Documentation Registry and Roadmap

All specifications are stored within the `docs/` directory. Each document has a specific focus and forms part of an interconnected web of design constraints. Below is the documentation registry:

| Path | Document Name | Purpose & Scope | Dependency / Order |
| :--- | :--- | :--- | :--- |
| `docs/00_PROJECT_VISION.md` | **Project Vision** | Philosophy, core mission, computational ideology, and criteria for success. | None |
| `docs/01_ENGINE_SPEC.md` | **Engine Specification** | Repository structure, module dependencies, memory layout, invariants, public/private APIs, and subsystem layering. | `00_PROJECT_VISION` |
| `docs/02_AI_ARCHITECTURE.md` | **AI Architecture** | Objective/belief states, constraint satisfaction, Bayesian inference, weighted determinization, persistent ISMCTS, and solvers. | `01_ENGINE_SPEC` |
| `docs/03_IMPLEMENTATION_PLAN.md` | **Implementation Plan** | File-by-file compilation roadmap, dependencies, completion criteria, and bootstrap order. | `02_AI_ARCHITECTURE` |
| `docs/04_CODING_STANDARD.md` | **Coding Standards** | Language edition (Rust), naming conventions, unsafe safety rules, error handling, and ownership rules. | `01_ENGINE_SPEC` |
| `docs/05_PERFORMANCE_GUIDE.md` | **Performance & Optimization** | Cache locality, bitmask boards, arena allocation, lock-free structures, parallel search, and SIMD vectors. | `02_AI_ARCHITECTURE` |
| `docs/06_TESTING_GUIDE.md` | **Testing & Verification** | Unit, integration, property, regression, and correctness verification for belief and search states. | `03_IMPLEMENTATION_PLAN` |
| `docs/07_FUTURE_WORK.md` | **Future Extensions** | Neural integration, opening books, distributed search, endgame databases, and user interfaces. | `03_IMPLEMENTATION_PLAN` |

---

## Specification Metadata and Invariant Header

Every document in this specification must start with the following standard metadata header block:

```markdown
Status: [DRAFT / APPROVED]
Version: X.Y.Z
Last Updated: YYYY-MM-DD
Authority: Chief Software Architect
Depends On: [List of prerequisite documents]
Required Reading: [List of external literature, theories, or other documents]
```

This header maintains structural alignment and ensures that any engineer or agent reading the documentation understands its place in the dependency tree.

---

## Core System Architecture Overview

The Dominant engine is structured into five primary conceptual layers, each isolated and operating through clear, invariant boundaries:

```mermaid
graph TD
    A[Python Bindings / API Layer] --> B[Search & AI Layer: ISMCTS / Solver]
    B --> C[Inference & Belief Layer: Bayesian CSP]
    C --> D[Rules & State Engine: Deterministic Rules / Hashing]
    D --> E[Low-Level Utility: Arena Allocator / Bitmasks]
```

1. **Low-Level Utility Layer**: Handles custom memory management (Arena Allocators), efficient representations (Bitmasks), and fast hashing algorithms.
2. **Rules & State Engine**: Represents the deterministic mechanics of dominoes (placing tiles, tracking hands, keeping scores) with zero-allocation state transitions.
3. **Inference & Belief Layer**: Tracks hidden information, solves tile constraints using constraint satisfaction programming (CSP), and weights possible game realities via Bayesian probability.
4. **Search & AI Layer**: Orchestrates Information Set Monte Carlo Tree Search (ISMCTS), maintains transposition tables across search boundaries, and resolves exact endgame nodes.
5. **Python Bindings**: Exposes high-performance interfaces to Python for benchmarking, training, and scripting.
