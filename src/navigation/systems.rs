use bevy::diagnostic::Diagnostics;
use bevy::tasks::futures::check_ready;

use crate::diagnostics::PATHFINDING_DURATION_MS;

use crate::commandable::CommandType;
use crate::commandable::Commandable;
use crate::commandable::MoveToCommand;
use crate::input::ClickStage1Event;
use crate::movable::Movable;
use crate::movable::MovableState;
use crate::navigation::ArcNavmesh;
use crate::navigation::PathfindAnswerEvent;
use crate::navigation::PathfindRequestEvent;
use crate::navigation::PathfindingTask;
use crate::navigation::pathfinding_algo;
use crate::pawn::pawn_state;
use crate::prelude::*;
use crate::user_selection::CurrentUserSelection;
use crate::user_selection::UserSelectionData;
use crate::user_selection::UserSelectionKind;
pub fn on_click_stage1(
    event: On<ClickStage1Event>,
    mut commands: Commands,
    user_selection: Res<CurrentUserSelection>,
    mut pawn_query: Query<
        &mut Commandable,
        Or<(
            With<pawn_state::PawnStateIdleTag>,
            With<pawn_state::PawnStateExecutingCommandTag>,
        )>,
    >,
) {
    let ClickStage1Event(grid_tile) = *event;

    let Some(UserSelectionData { entity, kind }) = &user_selection.0 else {
        return;
    };
    let UserSelectionKind::Pawn = kind else {
        return;
    };
    let Ok(mut commandable) = pawn_query.get_mut(*entity) else {
        return;
    };

    commandable.set_queue(
        CommandType::MoveTo(MoveToCommand {
            commandable_entity: *entity,
            grid_tile,
        }),
        *entity,
        &mut commands,
    );
}

pub fn on_pathfinding_request(
    event: On<PathfindRequestEvent>,
    mut commands: Commands,
    arc_navmesh: Res<ArcNavmesh>,
) {
    let path = pathfinding_algo::astar_pathfinding(
        &arc_navmesh.read(),
        &event.start_tile,
        &event.end_tile,
    );

    commands.trigger(log_event!(PathfindAnswerEvent {
        entity: event.entity,
        start_tile: event.start_tile,
        end_tile: event.end_tile,
        path,
    }));
}

pub fn listen_for_pathfinding_async_tasks(
    mut commands: Commands,
    mut diagnostics: Diagnostics,
    mut tasks: Query<(Entity, &mut Movable, &mut PathfindingTask)>,
) {
    for (entity, mut movable, mut pathfinding_task) in &mut tasks {
        let Some(result) = check_ready(&mut pathfinding_task.0) else {
            continue;
        };
        commands.entity(entity).remove::<PathfindingTask>();
        diagnostics.add_measurement(&PATHFINDING_DURATION_MS, || {
            result.duration.as_secs_f64() * 1000.0
        });

        let MovableState::Pathfinding(end_tile) = movable.state else {
            continue;
        };
        // check if it is an outdated pathfinding answer
        if end_tile != result.end_tile {
            continue;
        }

        let Some(path) = &result.path else {
            movable.to_pathfinding_error(entity, end_tile, &mut commands);
            continue;
        };

        // pathfinding always returns the tile of the current location,
        // so a single IVec2 means the path leads to where we already are
        if path.len() == 1 {
            movable.to_idle(entity, &mut commands, true);
        } else {
            movable.to_moving(
                end_tile,
                path.iter().skip(1).cloned().collect(),
                entity,
                &mut commands,
            );
        }
    }
}

pub fn on_pathfinding_answer(
    event: On<PathfindAnswerEvent>,
    mut commands: Commands,
    mut query_movable: Query<(Entity, &mut Movable), With<Movable>>,
) {
    let Ok((entity, mut movable)) = query_movable.get_mut(event.entity) else {
        return;
    };
    if let MovableState::Pathfinding(end_tile) = movable.state {
        // check if it an is outdated pathfinding answer
        if end_tile != event.end_tile {
            // println!(
            //     "end_tile != event.end, end_tile={}, event.end={}",
            //     end_tile, event.end
            // );
            return;
        }

        if let Some(path) = &event.path {
            // pathfindign always return tile of current location,
            // so if it has returned only one IVec2,
            // then it means that we are pathfinding path to our
            // current location. no movement needed
            if path.len() == 1 {
                movable.to_idle(entity, &mut commands, true);
            } else {
                movable.to_moving(
                    event.end_tile,
                    path.iter().skip(1).cloned().collect(),
                    entity,
                    &mut commands,
                );
            }
        } else {
            movable.to_pathfinding_error(entity, event.end_tile, &mut commands);
        }
    } else {
        // println!(
        //     "movable.state != MovableState::Pathfinding, movable.state={:?}",
        //     movable.state
        // );
    }
}
