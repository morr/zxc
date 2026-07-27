use bevy::tasks::Task;

use crate::prelude::*;
mod navmesh;
mod navtile;
pub use self::{navmesh::*, navtile::*};

#[derive(Debug)]
pub struct PathfindingResult {
    pub path: Option<Vec<IVec2>>,
    pub start_tile: IVec2,
    pub end_tile: IVec2,
    /// Сколько занял сам поиск — замеряется в async-блоке, снимается в
    /// `listen_for_pathfinding_async_tasks`.
    pub duration: std::time::Duration,
}

/// Один таск на сущность: новый запрос вытесняет старый, а дроп `Task` его
/// отменяет. Вектор тут был нужен только пока счётчик очереди уменьшался внутри
/// самой future — непоплленный таск утёк бы в счётчике; теперь счётчик
/// производный (`diagnostics::PATHFINDING_IN_FLIGHT`), и вектор не нужен.
#[derive(Component, Debug)]
pub struct PathfindingTask(pub Task<PathfindingResult>);

#[derive(EntityEvent, Debug)]
pub struct PathfindRequestEvent {
    pub entity: Entity,
    pub start_tile: IVec2,
    pub end_tile: IVec2,
}

#[derive(EntityEvent, Debug)]
pub struct PathfindAnswerEvent {
    pub entity: Entity,
    pub start_tile: IVec2,
    pub end_tile: IVec2,
    pub path: Option<Vec<IVec2>>,
}

#[derive(Event, Debug)]
pub struct OccupationChangeEvent(pub Vec<IVec2>);

impl OccupationChangeEvent {
    pub fn new(grid_tile: IVec2) -> Self {
        Self(vec![grid_tile])
    }
}
