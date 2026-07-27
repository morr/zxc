use crate::commandable::CommandCompleteEvent;
use crate::commandable::Commandable;
use crate::commandable::CommandableState;
use crate::commandable::ExternalCommandInterruptEvent;
use crate::commandable::commandable_state;
use crate::pawn::Pawn;
use crate::pawn::PawnState;
use crate::prelude::*;
pub fn process_pending_commands(
    mut commands: Commands,
    mut commandable_query: Query<
        (Entity, &mut Commandable, Option<&mut Pawn>),
        With<commandable_state::CommandableStatePendingExecutionTag>,
    >,
) {
    for (entity, mut commandable, maybe_pawn) in &mut commandable_query {
        continue_unless!(CommandableState::PendingExecution, commandable.state);

        if let Some(command_type) = commandable.start_executing(entity, &mut commands) {
            if let Some(mut pawn) = maybe_pawn {
                pawn.change_state(PawnState::ExecutingCommand, entity, &mut commands);
            }

            command_type.trigger(&mut commands);
        }
    }
}

pub fn on_command_complete(
    event: On<CommandCompleteEvent>,
    mut commands: Commands,
    // Фильтры по тегам тут не нужны: запрос точечный (`get_mut` по сущности
    // события), а `ensure_state!`/`return_unless!` ниже не только гасят, но и
    // логируют несовпадение состояния.
    mut pawn_query: Query<(Option<&mut Pawn>, &Commandable)>,
) {
    // println!("{:?}", CommandCompleteEvent(*entity));

    if let Ok((Some(mut pawn), commandable)) = pawn_query.get_mut(event.entity) {
        ensure_state!(fn: PawnState::ExecutingCommand, pawn.state);
        return_unless!(CommandableState::Idle, commandable.state);

        pawn.change_state(PawnState::Idle, event.entity, &mut commands);
    }
}

pub fn on_interrupt_command(
    event: On<ExternalCommandInterruptEvent>,
    mut commands: Commands,
    mut pawn_query: Query<(Option<&Pawn>, &mut Commandable)>,
) {
    if let Ok((Some(pawn), mut commandable)) = pawn_query.get_mut(event.entity) {
        ensure_state!(fn: PawnState::ExecutingCommand, pawn.state);

        commandable.abort_executing(event.entity, &mut commands);
    }
}
