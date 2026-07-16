use pyo3::prelude::*;
use dominant_core::tile::Tile as CoreTile;
use dominant_core::bitmask::TileSet as CoreTileSet;
use dominant_core::board::Board as CoreBoard;
use dominant_core::state::{GameState as CoreGameState, GameStatus as CoreGameStatus};
use dominant_core::rules::{Action as CoreAction, DoubleSixBlockRules, GameRules};
use dominant_inference::csp::ConstraintSolver as CoreConstraintSolver;
use dominant_inference::bayes::BayesianEstimator as CoreBayesianEstimator;
use dominant_search::ismcts::{IsMctsEngine as CoreIsMctsEngine, SearchConfig};
use dominant_search::solver::ExactSolver as CoreExactSolver;

/// Python wrapper for domino `Tile`.
#[pyclass(name = "Tile")]
#[derive(Clone)]
pub struct PyTile {
    pub inner: CoreTile,
}

#[pymethods]
impl PyTile {
    #[new]
    pub fn new(s1: u8, s2: u8) -> Self {
        PyTile { inner: CoreTile::new(s1, s2) }
    }

    pub fn suit1(&self) -> u8 {
        self.inner.suit1()
    }

    pub fn suit2(&self) -> u8 {
        self.inner.suit2()
    }

    pub fn is_double(&self) -> bool {
        self.inner.is_double()
    }

    pub fn points(&self) -> u8 {
        self.inner.points()
    }

    pub fn to_index(&self) -> u8 {
        self.inner.to_index()
    }

    #[staticmethod]
    pub fn from_index(idx: u8) -> Self {
        PyTile { inner: CoreTile::from_index(idx) }
    }

    fn __repr__(&self) -> String {
        format!("[{}, {}]", self.inner.suit1(), self.inner.suit2())
    }
}

/// Python wrapper for `TileSet`.
#[pyclass(name = "TileSet")]
#[derive(Clone)]
pub struct PyTileSet {
    pub inner: CoreTileSet,
}

#[pymethods]
impl PyTileSet {
    #[new]
    pub fn new() -> Self {
        PyTileSet { inner: CoreTileSet::empty() }
    }

    #[staticmethod]
    pub fn full() -> Self {
        PyTileSet { inner: CoreTileSet::full() }
    }

    pub fn insert(&mut self, tile: PyTile) {
        self.inner.insert(tile.inner);
    }

    pub fn remove(&mut self, tile: PyTile) {
        self.inner.remove(tile.inner);
    }

    pub fn contains(&self, tile: PyTile) -> bool {
        self.inner.contains(tile.inner)
    }

    pub fn count(&self) -> u32 {
        self.inner.count()
    }

    pub fn to_list(&self) -> Vec<PyTile> {
        self.inner.iter().map(|t| PyTile { inner: t }).collect()
    }

    fn __repr__(&self) -> String {
        let tiles: Vec<String> = self.inner.iter().map(|t| format!("[{},{}]", t.suit1(), t.suit2())).collect();
        format!("{{ {} }}", tiles.join(", "))
    }
}

/// Python representation of a game action.
#[pyclass(name = "Action")]
#[derive(Clone)]
pub struct PyAction {
    pub inner: CoreAction,
}

#[pymethods]
impl PyAction {
    #[getter]
    pub fn action_type(&self) -> String {
        match self.inner {
            CoreAction::Play(_, _) => "play".to_string(),
            CoreAction::Pass => "pass".to_string(),
        }
    }

    #[getter]
    pub fn tile(&self) -> Option<PyTile> {
        match self.inner {
            CoreAction::Play(tile, _) => Some(PyTile { inner: tile }),
            CoreAction::Pass => None,
        }
    }

    #[getter]
    pub fn side(&self) -> Option<u8> {
        match self.inner {
            CoreAction::Play(_, side) => Some(side),
            CoreAction::Pass => None,
        }
    }

    fn __repr__(&self) -> String {
        match self.inner {
            CoreAction::Play(tile, side) => {
                let side_str = if side == 0 { "Left" } else if side == 1 { "Right" } else { "Initial" };
                format!("Play [{},{}] on {}", tile.suit1(), tile.suit2(), side_str)
            }
            CoreAction::Pass => "Pass".to_string(),
        }
    }
}

/// Python wrapper for `GameState`.
#[pyclass(name = "GameState")]
#[derive(Clone)]
pub struct PyGameState {
    pub inner: CoreGameState,
}

#[pymethods]
impl PyGameState {
    #[new]
    pub fn new(seed: u64) -> Self {
        PyGameState { inner: CoreGameState::new_initial(seed) }
    }

    #[getter]
    pub fn current_turn(&self) -> u8 {
        self.inner.current_turn
    }

    #[getter]
    pub fn pass_count(&self) -> u8 {
        self.inner.pass_count
    }

    #[getter]
    pub fn status(&self) -> String {
        match self.inner.status {
            CoreGameStatus::Ongoing => "ongoing".to_string(),
            CoreGameStatus::Blocked => "blocked".to_string(),
            CoreGameStatus::Won(w) => format!("won_{}", w),
        }
    }

    #[getter]
    pub fn hash(&self) -> u64 {
        self.inner.hash
    }

    pub fn get_hand(&self, player: u8) -> PyTileSet {
        PyTileSet { inner: self.inner.hands[player as usize] }
    }

    pub fn get_legal_actions(&self) -> Vec<PyAction> {
        let rules = DoubleSixBlockRules;
        let actions = rules.get_legal_actions(&self.inner);
        actions.into_iter().map(|a| PyAction { inner: a }).collect()
    }

    pub fn apply_action(&mut self, action: PyAction) -> PyResult<()> {
        let rules = DoubleSixBlockRules;
        rules.apply_action(&mut self.inner, action.inner)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))
    }
}

/// Python wrapper for `ConstraintSolver`.
#[pyclass(name = "ConstraintSolver")]
pub struct PyConstraintSolver {
    pub inner: CoreConstraintSolver,
}

#[pymethods]
impl PyConstraintSolver {
    #[new]
    pub fn new() -> Self {
        PyConstraintSolver { inner: CoreConstraintSolver::new() }
    }

    pub fn register_play(&mut self, player: u8, tile_idx: u8) {
        self.inner.register_play(player, tile_idx);
    }

    pub fn register_pass(&mut self, player: u8, left: u8, right: u8) {
        self.inner.register_pass(player, left, right);
    }

    pub fn set_known_hand(&mut self, player: u8, tile_idx: u8) {
        self.inner.set_known_hand(player, tile_idx);
    }
}

/// Python wrapper for `BayesianEstimator`.
#[pyclass(name = "BayesianEstimator")]
pub struct PyBayesianEstimator {
    pub inner: CoreBayesianEstimator,
}

#[pymethods]
impl PyBayesianEstimator {
    #[new]
    pub fn new(beta: f64) -> Self {
        PyBayesianEstimator { inner: CoreBayesianEstimator::new(beta) }
    }

    pub fn register_play(&mut self, player: u8, tile: PyTile, left_suit: u8, right_suit: u8) {
        self.inner.register_play(player, tile.inner, left_suit, right_suit);
    }
}

/// Python wrapper for `IsMctsEngine`.
#[pyclass(name = "IsMctsEngine")]
pub struct PyIsMctsEngine {
    inner: CoreIsMctsEngine,
}

#[pymethods]
impl PyIsMctsEngine {
    #[new]
    pub fn new() -> Self {
        PyIsMctsEngine { inner: CoreIsMctsEngine::new() }
    }

    pub fn search(
        &self,
        state: &PyGameState,
        solver: &PyConstraintSolver,
        bayes: &PyBayesianEstimator,
        threads: usize,
        rollouts: usize,
        exploration_constant: f32,
        seed: u64,
    ) -> PyAction {
        let config = SearchConfig {
            threads,
            rollouts,
            exploration_constant,
        };
        let act = self.inner.search(&state.inner, &solver.inner, &bayes.inner, config, seed);
        PyAction { inner: act }
    }
}

/// Exposes the Rust Dominant Engine as a Python module.
#[pymodule]
fn dominant(_py: Python, m: &PyModule) -> PyResult<()> {
    m.add_class::<PyTile>()?;
    m.add_class::<PyTileSet>()?;
    m.add_class::<PyAction>()?;
    m.add_class::<PyGameState>()?;
    m.add_class::<PyConstraintSolver>()?;
    m.add_class::<PyBayesianEstimator>()?;
    m.add_class::<PyIsMctsEngine>()?;
    Ok(())
}
