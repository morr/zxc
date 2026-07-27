use crate::map::GridTranslationHelper;
use crate::map::WorldTranslationHelper;
use crate::movable::Movable;
use crate::movable::MovableState;
use crate::movable::MovableStateMovingTag;
use crate::movable::PreviousSimPosition;
use crate::movable::SimPosition;
use crate::navigation::ArcNavmesh;
use crate::navigation::COST_MULTIPLIER;
use crate::navigation::OccupationChangeEvent;
use crate::navigation::PathfindingTask;
use crate::pawn::Pawn;
use crate::pawn::PawnDeathEvent;
use crate::prelude::*;
/// Снимок позиции на начало фиксированного шага — второй конец интерполяции.
/// Делается для **всех** сущностей с сим-позицией, а не только для движущихся:
/// иначе у остановившейся сущности `PreviousSimPosition` остаётся протухшим, и
/// `Transform` продолжает дрожать вокруг цели с каждым новым `overstep_fraction`.
pub fn snapshot_previous_sim_positions(mut query: Query<(&mut PreviousSimPosition, &SimPosition)>) {
    for (mut previous_sim_position, sim_position) in &mut query {
        previous_sim_position.0 = sim_position.0;
    }
}

/// Движение живёт в `FixedUpdate` и двигает `SimPosition`, а не `Transform`:
/// при высоком `time_scale` кадр покрывает несколько тайлов, и синхронизация
/// оккупации по «тайл в начале кадра → тайл в конце» проскакивала промежуточные.
/// Теперь шаг фиксирован, а внутри шага тайлы фиксируются на каждом пересечении.
pub fn move_moving_entities(
    mut commands: Commands,
    mut query_movable: Query<
        (Entity, &mut Movable, &mut SimPosition, Option<&Pawn>),
        With<MovableStateMovingTag>,
    >,
    time: Res<Time>,
    arc_navmesh: Res<ArcNavmesh>,
) {
    let mut occupant_changes: Vec<(Entity, IVec2, IVec2)> = Vec::new();

    for (entity, mut movable, mut sim_position, maybe_pawn) in &mut query_movable {
        // This can happen between switching states while executing commands
        continue_unless!(MovableState::Moving(_), movable.state);

        let mut crossed_tiles = Vec::new();
        move_to_target_location(
            entity,
            &mut movable,
            &mut sim_position,
            time.delta_secs(),
            &arc_navmesh,
            &mut commands,
            &mut crossed_tiles,
        );

        if crossed_tiles.is_empty() {
            continue;
        }

        // Нетто-эффект серии пересечений — «ушёл с первого тайла, встал на
        // последний»: промежуточные состояния применялись бы и снимались внутри
        // одного write-лока, не видимые никому. Слушателям промежуточные тайлы
        // несёт `OccupationChangeEvent`.
        if maybe_pawn.is_some() {
            let first_tile = crossed_tiles[0];
            let last_tile = *crossed_tiles.last().expect("crossed_tiles is non-empty");
            occupant_changes.push((entity, first_tile, last_tile));
        }
        commands.trigger(OccupationChangeEvent(crossed_tiles));
    }

    if !occupant_changes.is_empty() {
        let mut navmesh = arc_navmesh.write();
        for (entity, current_tile, final_tile) in &occupant_changes {
            navmesh.remove_occupant::<Pawn>(entity, current_tile.x, current_tile.y);
            navmesh.add_occupant::<Pawn>(entity, final_tile.x, final_tile.y);
        }
    }
}

/// Проходит путь за отведённое время, снимая waypoint'ы по одному. Каждый
/// пересечённый тайл дописывается в `crossed_tiles` (первый элемент — тайл, с
/// которого начали), чтобы оккупация обновилась на всех, а не только на крайних.
#[allow(clippy::too_many_arguments)]
fn move_to_target_location(
    entity: Entity,
    movable: &mut Movable,
    sim_position: &mut SimPosition,
    time_budget: f32,
    arc_navmesh: &ArcNavmesh,
    commands: &mut Commands,
    crossed_tiles: &mut Vec<IVec2>,
) {
    let mut remaining_time = time_budget;
    let mut current_tile = sim_position.0.world_pos_to_grid();

    loop {
        if movable.path.is_empty() {
            let is_destination_reached = matches!(movable.state, MovableState::Moving(target_tile) if current_tile == target_tile);
            movable.to_idle(entity, commands, is_destination_reached);
            return;
        }

        let current_point_world = sim_position.0;
        let speed_modifier = arc_navmesh
            .read()
            .navtiles
            .get(current_tile.x, current_tile.y)
            .cost
            .map_or(1.0, |cost| COST_MULTIPLIER / cost as f32);

        let actual_speed = movable.speed * speed_modifier;
        let distance_to_move = actual_speed * remaining_time;

        let target_point_world = movable
            .path
            .front()
            .expect("Movable path is empty after non-empty check")
            .grid_tile_center_to_world();
        let distance_between_points = (target_point_world - current_point_world).length();

        if distance_to_move < distance_between_points {
            let direction = (target_point_world - current_point_world).normalize_or_zero();
            sim_position.0 += direction * distance_to_move;
            push_crossed_tile(crossed_tiles, &mut current_tile, sim_position.0);
            return;
        }

        // дошли до waypoint'а — встаём точно на него и продолжаем с остатком времени
        sim_position.0 = target_point_world;
        movable.path.pop_front();
        push_crossed_tile(crossed_tiles, &mut current_tile, sim_position.0);

        remaining_time -= distance_between_points / actual_speed;
        if remaining_time <= 0.0 {
            return;
        }
    }
}

fn push_crossed_tile(crossed_tiles: &mut Vec<IVec2>, current_tile: &mut IVec2, position: Vec2) {
    let next_tile = position.world_pos_to_grid();
    if next_tile == *current_tile {
        return;
    }

    if crossed_tiles.is_empty() {
        crossed_tiles.push(*current_tile);
    }
    crossed_tiles.push(next_tile);
    *current_tile = next_tile;
}

/// Визуальная позиция: лерп между прошлым и текущим фиксированным шагом.
/// Живёт в `AfterFixedMainLoop`, поэтому системы `Update` видят уже тот
/// `Transform`, который окажется на экране.
pub fn interpolate_movable_transforms(
    fixed_time: Res<Time<Fixed>>,
    mut query: Query<(&mut Transform, &SimPosition, &PreviousSimPosition)>,
) {
    let alpha = fixed_time.overstep_fraction();

    for (mut transform, sim_position, previous_sim_position) in &mut query {
        let rendered = previous_sim_position.0.lerp(sim_position.0, alpha);
        // не дёргаем Transform (и распространение трансформов) без нужды
        if transform.translation.truncate() == rendered {
            continue;
        }
        transform.translation = rendered.extend(transform.translation.z);
    }
}

/// `SimPosition` инициализируется из `Transform`: позицию при спавне задают
/// именно трансформом, а сим-позиция — производное от неё представление.
pub fn on_movable_added_init_sim_position(
    event: On<Add, Movable>,
    mut query: Query<(&Transform, &mut SimPosition, &mut PreviousSimPosition)>,
) {
    let Ok((transform, mut sim_position, mut previous_sim_position)) = query.get_mut(event.entity)
    else {
        return;
    };

    sim_position.0 = transform.translation.truncate();
    previous_sim_position.0 = sim_position.0;
}

pub fn on_pawn_death_stop_movement(
    event: On<PawnDeathEvent>,
    mut commands: Commands,
    mut query: Query<&mut Movable>,
) {
    let PawnDeathEvent { entity, .. } = *event;

    let Ok(mut movable) = query.get_mut(entity) else {
        return;
    };

    movable.to_idle(entity, &mut commands, false);
    commands.entity(entity).remove::<PathfindingTask>();
}
