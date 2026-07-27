use bevy::ecs::system::EntityCommands;

use crate::assets::FontAssets;
use crate::prelude::*;
use crate::structure::Storage;
use crate::ui::TargetEntityUiMarker;
use crate::ui::UiOpacity;
use crate::ui::headline_text_bundle;
use crate::ui::render_entity_component_node_bundle;
use crate::ui::render_entity_node_bundle;
#[derive(Component)]
pub struct StorageUIMarker {
    #[allow(dead_code)]
    storage_id: Entity,
}

impl TargetEntityUiMarker for StorageUIMarker {
    fn new(storage_id: Entity) -> Self {
        Self { storage_id }
    }
}

#[derive(Component, Default)]
pub struct StorageComponentUIMarker {}

// #[derive(Component, Default)]
// pub struct StorageOwnerUIMarker {}

pub struct UiStoragePlugin;

impl Plugin for UiStoragePlugin {
    fn build(&self, _app: &mut App) {
        // app.add_systems(
        //     FixedUpdate,
        //     update_storage_ui.run_if(in_state(AppState::Playing)),
        // );
    }
}

pub fn render_storage_ui(
    storage_id: Entity,
    container_ui_commands: &mut EntityCommands,
    _storage: &Storage,
    font_assets: &Res<FontAssets>,
    opacity: UiOpacity,
) {
    container_ui_commands.with_children(|parent| {
        parent.spawn((
            render_entity_node_bundle::<StorageUIMarker>(storage_id, opacity),
            children![(
                render_entity_component_node_bundle::<StorageComponentUIMarker>(),
                children![headline_text_bundle(
                    format!("Storage {:?}", storage_id),
                    font_assets,
                )],
            )],
        ));
    });
}
