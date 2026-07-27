use crate::commandable::CompleteTaskCommand;
use crate::commandable::DropCarriedItemCommand;
use crate::commandable::FeedCommand;
use crate::commandable::MoveToCommand;
use crate::commandable::PickUpItemCommand;
use crate::commandable::SleepCommand;
use crate::commandable::ToRestCommand;
use crate::commandable::UserSelectionCommand;
use crate::commandable::WorkOnCommand;
use crate::prelude::*;
use bevy_inspector_egui::prelude::InspectorOptions;
use bevy_inspector_egui::prelude::ReflectInspectorOptions;
use std::collections::VecDeque;

#[derive(Debug, Clone, Reflect)]
pub enum CommandType {
    CompleteTask(CompleteTaskCommand),
    DropCarriedItem(DropCarriedItemCommand),
    Feed(FeedCommand),
    MoveTo(MoveToCommand),
    PickUpItem(PickUpItemCommand),
    Sleep(SleepCommand),
    ToRest(ToRestCommand),
    UserSelection(UserSelectionCommand),
    WorkOn(WorkOnCommand),
}

impl CommandType {
    pub fn trigger(self, commands: &mut Commands) {
        match self {
            CommandType::CompleteTask(command) => commands.trigger(log_event!(command)),
            CommandType::DropCarriedItem(command) => commands.trigger(log_event!(command)),
            CommandType::Feed(command) => commands.trigger(log_event!(command)),
            CommandType::MoveTo(command) => commands.trigger(log_event!(command)),
            CommandType::PickUpItem(command) => commands.trigger(log_event!(command)),
            CommandType::Sleep(command) => commands.trigger(log_event!(command)),
            CommandType::ToRest(command) => commands.trigger(log_event!(command)),
            CommandType::UserSelection(command) => commands.trigger(log_event!(command)),
            CommandType::WorkOn(command) => commands.trigger(log_event!(command)),
        }
    }
}

// it is implemented so a single command can be passed into Commandable.schedule
impl IntoIterator for CommandType {
    type Item = CommandType;
    type IntoIter = std::iter::Once<CommandType>;

    fn into_iter(self) -> Self::IntoIter {
        std::iter::once(self)
    }
}

#[derive(Component, Debug, InspectorOptions, Reflect)]
#[reflect(Component, InspectorOptions)]
#[require(commandable_state::CommandableStateIdleTag)]
pub struct Commandable {
    pub executing: Option<CommandType>,
    pub queue: VecDeque<CommandType>,
    pub state: CommandableState,
}

impl Default for Commandable {
    fn default() -> Self {
        Self {
            executing: None,
            queue: VecDeque::default(),
            state: CommandableState::Idle,
        }
    }
}

#[derive(EntityEvent, Debug)]
pub struct CommandCompleteEvent {
    pub entity: Entity,
}

#[derive(EntityEvent, Debug)]
/// Event to interrupt command initiated by an external entity
pub struct ExternalCommandInterruptEvent {
    pub entity: Entity,
}

#[derive(Event, Debug)]
/// Event to interrupt command initiated by the Commandable itself
pub struct InternalCommandInterruptEvent {
    pub command_type: CommandType,
}

#[derive(Event, Debug)]
/// Event to restore world resources claimed by the command
pub struct ReleaseCommandResourcesEvent {
    pub command_type: CommandType,
}

impl Commandable {
    pub fn clear_queue(&mut self, entity: Entity, commands: &mut Commands) {
        trace!("Commandable({:?}) clear_queue", entity);

        self.drain_queue(commands);
        self.change_state(CommandableState::Idle, entity, commands);
    }

    pub fn set_queue<I>(&mut self, command_or_commands: I, entity: Entity, commands: &mut Commands)
    where
        I: IntoIterator<Item = CommandType>,
    {
        let new_queue = command_or_commands.into_iter().collect();
        trace!("Commandable({:?}) set_queue {:?}", entity, new_queue);

        self.drain_queue(commands);
        self.queue = new_queue;
        self.change_state(CommandableState::PendingExecution, entity, commands);
    }

    pub fn extend_queue<I>(
        &mut self,
        command_or_commands: I,
        entity: Entity,
        commands: &mut Commands,
    ) where
        I: IntoIterator<Item = CommandType>,
    {
        let additional_queue = command_or_commands.into_iter().collect::<Vec<_>>();
        trace!(
            "Commandable({:?}) extend_queue {:?}",
            entity, additional_queue
        );

        self.queue.extend(additional_queue);
        if self.state == CommandableState::Idle {
            self.change_state(CommandableState::PendingExecution, entity, commands);
        }
    }

    pub fn start_executing(
        &mut self,
        entity: Entity,
        commands: &mut Commands,
    ) -> Option<CommandType> {
        let maybe_command_type = self.queue.pop_front();
        trace!(
            "Commandable({:?}) start_executing {:?}",
            entity, maybe_command_type
        );

        if let Some(ref command_type) = maybe_command_type {
            self.executing = Some(command_type.clone());
            self.change_state(CommandableState::Executing, entity, commands);
        } else {
            warn!("Commandable.queue is empty {:?}", self);
            self.change_state(CommandableState::Idle, entity, commands);
        }

        maybe_command_type
    }

    pub fn abort_executing(&mut self, entity: Entity, commands: &mut Commands) {
        trace!(
            "Commandable({:?}) abort_executing {:?}",
            entity, self.executing
        );

        if let Some(command_type) = self.executing.take() {
            commands.trigger(log_event!(InternalCommandInterruptEvent { command_type }));
        }

        self.drain_queue(commands);
        self.change_state(CommandableState::Idle, entity, commands);
        // this sync pawn state
        commands.trigger(log_event!(CommandCompleteEvent { entity }));
    }

    pub fn complete_executing(&mut self, entity: Entity, commands: &mut Commands) {
        trace!(
            "Commandable({:?}) complete_executing {:?}",
            entity, self.executing
        );

        self.executing = None;
        self.change_state(
            if self.queue.is_empty() {
                CommandableState::Idle
            } else {
                CommandableState::PendingExecution
            },
            entity,
            commands,
        );

        if self.state == CommandableState::Idle {
            // this sync pawn state
            commands.trigger(log_event!(CommandCompleteEvent { entity }));
        }
    }

    // pub fn interrupt_executing(&mut self, entity: Entity, commands: &mut Commands) {
    //     if let Some(command) = self.executing.take() {
    //         self.queue.push_front(command);
    //     }
    //
    //     if self.state != CommandableState::Idle && !self.queue.is_empty() {
    //         self.change_state(CommandableState::PendingExecution, entity, commands);
    //     }
    // }

    // fn clear_executing(&mut self, entity: Entity, commands: &mut Commands) {
    //     self.executing = None;
    //     self.change_state(
    //         if self.queue.is_empty() {
    //             CommandableState::Idle
    //         } else {
    //             CommandableState::PendingExecution
    //         },
    //         entity,
    //         commands,
    //     );
    // }

    fn drain_queue(&mut self, commands: &mut Commands) {
        if let Some(command_type) = self.executing.take() {
            commands.trigger(log_event!(InternalCommandInterruptEvent { command_type }));
        }

        // cleanup queue and maybe do something with its content
        while let Some(command_type) = self.queue.pop_back() {
            commands.trigger(log_event!(ReleaseCommandResourcesEvent { command_type }));

            // #[allow(clippy::single_match)]
            // match command_type {
            //     CommandType::WorkOn(WorkOnCommand {
            //         commandable_entity: _,
            //         task,
            //     }) => {
            //         tasks_scheduler.write(ScheduleTaskEvent::push_front(task));
            //     }
            //     CommandType::DropItem(DropItemCommand { commandable_entity, carryable_entity }) => {
            //     }
            //     _ => {}
            // }
        }
    }
}

macro_rules! commandable_states {
    (
        $( ($name:ident, $state_component_name:ident )),* $(,)?
    ) => {
        #[derive(Debug, Clone, PartialEq, Eq, Reflect)]
        pub enum CommandableState {
            $($name),*
        }

        pub mod commandable_state {
            $crate::exclusive_state_tags!($($state_component_name),*);
        }

        impl Commandable {
            pub fn change_state(
                &mut self,
                new_state: CommandableState,
                entity: Entity,
                commands: &mut Commands
            ) -> CommandableState {
                use std::mem;
                log_state_change!("Commandable({:?}) state {:?} => {:?} executing={:?} queue={:?}", entity, self.state, new_state, self.executing, self.queue);

                let prev_state = mem::replace(&mut self.state, new_state);
                // Tag::set removes the sibling tags in the same command batch
                self.add_new_state_component(commands, entity);

                prev_state
            }

            fn add_new_state_component(&self, commands: &mut Commands, entity: Entity) {
                match &self.state {
                    $(CommandableState::$name => {
                        commandable_state::$state_component_name::set(commands, entity);
                    },)*
                }
            }
        }
    };
}

commandable_states!(
    (Idle, CommandableStateIdleTag),
    (PendingExecution, CommandableStatePendingExecutionTag),
    (Executing, CommandableStateExecutingTag)
);

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::world::CommandQueue;

    /// Применяет команды одним батчем, как это делает один прогон системы.
    fn apply(world: &mut World, f: impl FnOnce(&mut Commands)) {
        let mut queue = CommandQueue::default();
        {
            let mut commands = Commands::new(&mut queue, world);
            f(&mut commands);
        }
        queue.apply(world);
        world.flush();
    }

    /// Два перехода состояния в одном флаше — обычное дело для `Commandable`
    /// (`set_queue` → PendingExecution, затем `start_executing` → Executing).
    /// Именно на этом сценарии ломался старый вариант с `on_add`-хуком:
    /// отложенное удаление сиблингов срабатывало после обеих вставок и сносило
    /// свежий тег, а машина состояний вставала.
    #[test]
    fn two_state_changes_in_one_flush_leave_exactly_one_tag() {
        let mut world = World::new();
        let entity = world.spawn_empty().id();

        apply(&mut world, |commands| {
            commandable_state::CommandableStatePendingExecutionTag::set(commands, entity);
            commandable_state::CommandableStateExecutingTag::set(commands, entity);
        });

        assert!(
            !world
                .entity(entity)
                .contains::<commandable_state::CommandableStatePendingExecutionTag>(),
            "stale tag survived the second transition"
        );
        assert!(
            world
                .entity(entity)
                .contains::<commandable_state::CommandableStateExecutingTag>(),
            "the tag of the final state is missing"
        );
    }

    #[test]
    fn state_tags_are_exclusive() {
        let mut world = World::new();
        let entity = world.spawn_empty().id();

        apply(&mut world, |commands| {
            commandable_state::CommandableStateIdleTag::set(commands, entity)
        });
        apply(&mut world, |commands| {
            commandable_state::CommandableStatePendingExecutionTag::set(commands, entity)
        });

        assert!(
            !world
                .entity(entity)
                .contains::<commandable_state::CommandableStateIdleTag>()
        );
        assert!(
            world
                .entity(entity)
                .contains::<commandable_state::CommandableStatePendingExecutionTag>()
        );

        apply(&mut world, |commands| {
            commandable_state::CommandableStateExecutingTag::set(commands, entity)
        });

        assert!(
            !world
                .entity(entity)
                .contains::<commandable_state::CommandableStatePendingExecutionTag>()
        );
        assert!(
            world
                .entity(entity)
                .contains::<commandable_state::CommandableStateExecutingTag>()
        );
    }
}
