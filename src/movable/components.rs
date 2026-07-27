use crate::navigation::ArcNavmesh;
use crate::navigation::PathfindingResult;
use crate::navigation::PathfindingTask;
use crate::navigation::astar_pathfinding;
use crate::prelude::*;
use bevy_inspector_egui::prelude::InspectorOptions;
use bevy_inspector_egui::prelude::ReflectInspectorOptions;
use std::collections::VecDeque;

#[derive(Debug, Clone, Eq, PartialEq, Hash, Default, InspectorOptions, Reflect)]
#[reflect(InspectorOptions)]
pub enum MovableState {
    #[default]
    Idle,
    Moving(IVec2),
    Pathfinding(IVec2),
    PathfindingError(IVec2),
}

#[derive(Component, Default, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct MovableStateMovingTag;

#[derive(Component, Debug, InspectorOptions, Reflect)]
#[reflect(Component, InspectorOptions)]
#[require(SimPosition, PreviousSimPosition)]
pub struct Movable {
    pub speed: f32,
    pub path: VecDeque<IVec2>,
    pub state: MovableState,
}

/// Позиция сущности в симуляции — источник истины для движения. Двигается в
/// `FixedUpdate`, тогда как `Transform` — только визуальное представление,
/// которое интерполируется между двумя фиксированными шагами.
///
/// Начальное значение берётся из `Transform` наблюдателем `On<Add, Movable>`:
/// спавн-сайты задают позицию именно трансформом.
#[derive(Component, Debug, Default, Deref, DerefMut, Reflect)]
#[reflect(Component)]
pub struct SimPosition(pub Vec2);

/// Значение `SimPosition` на прошлом фиксированном шаге — второй конец
/// интерполяции.
#[derive(Component, Debug, Default, Deref, DerefMut, Reflect)]
#[reflect(Component)]
pub struct PreviousSimPosition(pub Vec2);

#[derive(EntityEvent, Debug, Clone)]
pub struct MovableReachedDestinationEvent {
    pub entity: Entity,
    pub grid_tile: IVec2,
}

impl Movable {
    pub fn new(speed: f32) -> Self {
        Self {
            speed,
            path: VecDeque::new(),
            state: MovableState::Idle,
        }
    }

    pub fn to_idle(
        &mut self,
        entity: Entity,
        commands: &mut Commands,
        is_destination_reached: bool,
    ) {
        if is_destination_reached
            && self.path.is_empty()
            && let MovableState::Moving(end_tile) | MovableState::Pathfinding(end_tile) = self.state
        {
            commands.trigger(log_event!(MovableReachedDestinationEvent {
                entity,
                grid_tile: end_tile
            }));
        }

        self.stop_moving(entity, commands);
        self.state = MovableState::Idle;

        // if let Some(movable_state_change_event_writer) = maybe_movable_state_change_event_writer {
        //     commands.trigger(log_event!(EntityStateChangeEvent(entity, self.state.clone())));
        // }
    }

    pub fn to_moving(
        &mut self,
        end_tile: IVec2,
        path: VecDeque<IVec2>,
        entity: Entity,
        commands: &mut Commands,
    ) {
        self.state = MovableState::Moving(end_tile);
        self.path = path;
        commands.entity(entity).insert(MovableStateMovingTag);
        // commands.trigger(log_event!(EntityStateChangeEvent(entity, self.state.clone())));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn to_pathfinding_async(
        &mut self,
        entity: Entity,
        start_tile: IVec2,
        end_tile: IVec2,
        arc_navmesh: &Res<ArcNavmesh>,
        commands: &mut Commands,
    ) {
        // println!("MovableState {:?}=>{:?}", self.state, MovableState::Pathfinding(end_tile));
        self.stop_moving(entity, commands);
        self.state = MovableState::Pathfinding(end_tile);
        // commands.trigger(log_event!(EntityStateChangeEvent(entity, self.state.clone())));

        let navmesh_arc_clone = arc_navmesh.0.clone();
        let task = bevy::tasks::AsyncComputeTaskPool::get().spawn(async move {
            let navmesh = navmesh_arc_clone.read().unwrap();
            // после захвата лока: метрика — сам поиск, без ожидания RwLock
            let started_at = std::time::Instant::now();

            PathfindingResult {
                start_tile,
                end_tile,
                path: astar_pathfinding(&navmesh, &start_tile, &end_tile),
                duration: started_at.elapsed(),
            }
        });

        // Вставка вытесняет прошлый таск этой сущности; его дроп отменяет поиск,
        // ответ которого всё равно был бы отброшен как устаревший.
        commands.entity(entity).insert(PathfindingTask(task));
    }

    pub fn to_pathfinding_error(
        &mut self,
        entity: Entity,
        end_tile: IVec2,
        commands: &mut Commands,
    ) {
        // println!("MovableState {:?}=>{:?}", self.state, MovableState::PathfindingError(end_tile));
        self.stop_moving(entity, commands);
        self.state = MovableState::PathfindingError(end_tile);
        // commands.trigger(log_event!(EntityStateChangeEvent(entity, self.state.clone())));
    }

    fn stop_moving(&mut self, entity: Entity, commands: &mut Commands) {
        self.path = [].into();
        commands.entity(entity).remove::<MovableStateMovingTag>();
    }
}
