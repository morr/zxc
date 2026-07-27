use crate::assets::AssetsCollection;
use crate::assets::MeshesCollection;
use crate::carryable::CarriedBy;
use crate::carryable::Carryable;
use crate::carryable::Carrying;
use crate::carryable::FoodStock;
use crate::commandable::CommandType;
use crate::commandable::Commandable;
use crate::commandable::ReleaseCommandResourcesEvent;
use crate::interrupt_commandable_commands_queue;
use crate::map::WorldTranslationHelper;
use crate::movable::SimPosition;
use crate::navigation::ArcNavmesh;
use crate::pawn::Pawn;
use crate::prelude::*;
pub struct DropCarriedItemCommandPlugin;

impl Plugin for DropCarriedItemCommandPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(execute_command.run_if(in_state(AppState::Playing)))
            .add_observer(on_release_resources.run_if(in_state(AppState::Playing)));
    }
}

#[derive(EntityEvent, Debug, Clone, Reflect, PartialEq, Eq)]
pub struct DropCarriedItemCommand {
    #[event_target]
    pub commandable_entity: Entity,
    pub carryable_entity: Entity,
}

#[allow(clippy::too_many_arguments)]
fn execute_command(
    event: On<DropCarriedItemCommand>,
    mut commands: Commands,
    // `SimPosition`, а не `Transform`: тайл сброса предмета — по сим-позиции.
    mut commandable_query: Query<(&mut Commandable, &SimPosition), With<Pawn>>,
    carryable_query: Query<(&Carryable, Option<&CarriedBy>)>,
    assets_collection: Res<AssetsCollection>,
    meshes_collection: Res<MeshesCollection>,
    arc_navmesh: ResMut<ArcNavmesh>,
    mut food_stock: ResMut<FoodStock>,
) -> Result {
    let DropCarriedItemCommand {
        commandable_entity,
        carryable_entity,
    } = *event;

    // Пешка исчезла — выходим; ошибка уезжает в `FallbackErrorHandler`
    // (настроен на `warn` в `main.rs`).
    let (mut commandable, sim_position) = commandable_query.get_mut(commandable_entity)?;

    // Предмет исчез — это не выход, а прерывание очереди команд пешки.
    let Ok((carryable, carried_by)) = carryable_query.get(carryable_entity) else {
        warn!(
            "Interrupting commands queue: carryable entity {:?} is gone",
            carryable_entity
        );
        interrupt_commandable_commands_queue!(commands, commandable_entity);
        return Ok(());
    };

    carryable.drop_off(
        carryable_entity,
        carried_by,
        commandable_entity,
        sim_position.world_pos_to_grid(),
        &mut commands,
        &assets_collection,
        &meshes_collection,
        &mut arc_navmesh.write(),
        &mut food_stock,
    );

    commandable.complete_executing(commandable_entity, &mut commands);

    Ok(())
}

// The command is executed and completed within the same system (execute_command),
// so there won't be any interruption to handle.
// fn on_internal_interrupts(
//     event: On<InternalCommandInterruptEvent>,
//     mut commands: Commands,
// ) {
// }

#[allow(clippy::too_many_arguments)]
fn on_release_resources(
    event: On<ReleaseCommandResourcesEvent>,
    mut commands: Commands,
    commandable_query: Query<(&SimPosition, Option<&Carrying>), With<Pawn>>,
    carryable_query: Query<(&Carryable, Option<&CarriedBy>)>,
    assets_collection: Res<AssetsCollection>,
    meshes_collection: Res<MeshesCollection>,
    arc_navmesh: ResMut<ArcNavmesh>,
    mut food_stock: ResMut<FoodStock>,
) -> Result {
    if let CommandType::DropCarriedItem(DropCarriedItemCommand {
        commandable_entity,
        carryable_entity,
    }) = event.command_type
    {
        // Пешка исчезла — выходим; ошибка уезжает в `FallbackErrorHandler`
        // (настроен на `warn` в `main.rs`).
        let (sim_position, carrying) = commandable_query.get(commandable_entity)?;

        let Ok((carryable, carried_by)) = carryable_query.get(carryable_entity) else {
            // Пропавший предмет, который никто не несёт, — легальное состояние.
            // А вот живая связь `Carrying` на despawn'нутый предмет — нарушенный
            // инвариант отношений, его глушить нельзя.
            if carrying.is_some_and(|carrying| carrying.contains(carryable_entity)) {
                panic!(
                    "Failed to get query result for carryable_entity {:?} while pawn {:?} is carrying it",
                    carryable_entity, commandable_entity
                )
            } else {
                return Ok(());
            }
        };

        carryable.drop_off(
            carryable_entity,
            carried_by,
            commandable_entity,
            sim_position.world_pos_to_grid(),
            &mut commands,
            &assets_collection,
            &meshes_collection,
            &mut arc_navmesh.write(),
            &mut food_stock,
        );
    }

    Ok(())
}
