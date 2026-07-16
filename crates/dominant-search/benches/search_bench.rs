use criterion::{criterion_group, criterion_main, Criterion};
use dominant_core::{
    GameState, GameStatus, Tile, TileSet, Action,
    DoubleSixBlockRules, GameRules,
};
use dominant_inference::{ConstraintSolver, BayesianEstimator};
use dominant_search::ismcts::{IsMctsEngine, SearchConfig};

fn bench_new_initial(c: &mut Criterion) {
    c.bench_function("GameState::new_initial", |b| {
        let mut seed = 0u64;
        b.iter(|| {
            seed += 1;
            std::hint::black_box(GameState::new_initial(seed));
        });
    });
}

fn bench_legal_actions(c: &mut Criterion) {
    let mut state = GameState::new_initial(42);
    let rules = DoubleSixBlockRules;
    // Play one tile to get to a mid-game-like board
    let actions = rules.get_legal_actions(&state);
    let _ = rules.apply_action(&mut state, actions[0]);

    c.bench_function("get_legal_actions (mid-game)", |b| {
        b.iter(|| {
            std::hint::black_box(rules.get_legal_actions(&state));
        });
    });
}

fn bench_apply_action(c: &mut Criterion) {
    let state = GameState::new_initial(42);
    let rules = DoubleSixBlockRules;
    let actions = rules.get_legal_actions(&state);
    let action = actions[0];

    c.bench_function("apply_action (single play)", |b| {
        b.iter(|| {
            let mut s = state;
            std::hint::black_box(rules.apply_action(&mut s, action));
        });
    });
}

fn bench_csp_solve_one(c: &mut Criterion) {
    let mut solver = ConstraintSolver::new();
    // Register two passes to add constraints
    solver.register_pass(1, 3, 5);
    solver.register_pass(2, 0, 6);

    c.bench_function("ConstraintSolver::solve_one (2 passes)", |b| {
        let mut seed = 0u64;
        b.iter(|| {
            seed += 1;
            std::hint::black_box(solver.solve_one([7, 7, 7, 7], 0, seed));
        });
    });
}

fn bench_ismcts_search(c: &mut Criterion) {
    let state = GameState::new_initial(42);
    let solver = ConstraintSolver::new();
    let bayes = BayesianEstimator::default();
    let engine = IsMctsEngine::new();
    let config = SearchConfig {
        threads: 1,
        rollouts: 100,
        exploration_constant: 1.414,
    };

    c.bench_function("ISMCTS search (100 rollouts, 1 thread)", |b| {
        let mut seed = 0u64;
        b.iter(|| {
            seed += 1;
            std::hint::black_box(engine.search(&state, &solver, &bayes, config, seed));
        });
    });
}

criterion_group!(
    benches,
    bench_new_initial,
    bench_legal_actions,
    bench_apply_action,
    bench_csp_solve_one,
    bench_ismcts_search,
);
criterion_main!(benches);
