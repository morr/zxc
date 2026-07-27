use bevy::ecs::system::EntityCommands;

use crate::assets::FontAssets;
use crate::prelude::*;
use crate::structure::Bed;
use crate::structure::BedOwnedBy;
use crate::ui::TargetEntityUiMarker;
use crate::ui::UiOpacity;
use crate::ui::headline_text_bundle;
use crate::ui::marked_property_text_bundle;
use crate::ui::render_entity_component_node_bundle;
use crate::ui::render_entity_node_bundle;
#[derive(Component)]
pub struct BedUIMarker {
    #[allow(dead_code)]
    bed_id: Entity,
}

impl TargetEntityUiMarker for BedUIMarker {
    fn new(bed_id: Entity) -> Self {
        Self { bed_id }
    }
}

#[derive(Component, Default)]
pub struct BedComponentUIMarker {}

/// Маркер текстовой ноды со ссылкой на кровать. Поле у кровати одно, но схема
/// та же, что у остальных панелей: плоский запрос вместо обхода `Children`.
#[derive(Component)]
pub struct BedOwnerUIMarker {
    bed_id: Entity,
}

pub struct UiBedPlugin;

impl Plugin for UiBedPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            update_bed_ui.run_if(in_state(AppState::Playing)),
        );
    }
}

pub fn render_bed_ui(
    bed_id: Entity,
    container_ui_commands: &mut EntityCommands,
    owner: Option<Entity>,
    font_assets: &Res<FontAssets>,
    opacity: UiOpacity,
) {
    container_ui_commands.with_children(|parent| {
        parent.spawn((
            render_entity_node_bundle::<BedUIMarker>(bed_id, opacity),
            children![(
                render_entity_component_node_bundle::<BedComponentUIMarker>(),
                children![
                    headline_text_bundle(format!("Bed {:?}", bed_id), font_assets,),
                    marked_property_text_bundle(
                        BedOwnerUIMarker { bed_id },
                        bed_owner_text(owner),
                        font_assets,
                    ),
                ],
            ),],
        ));
    });
}

fn update_bed_ui(
    mut texts: Query<(&mut Text, &BedOwnerUIMarker)>,
    beds: Query<Option<&BedOwnedBy>, With<Bed>>,
) {
    for (mut text, marker) in &mut texts {
        let Ok(owned_by) = beds.get(marker.bed_id) else {
            continue;
        };

        text.set_if_neq(Text(bed_owner_text(owned_by.map(|owned_by| owned_by.0))));
    }
}

fn bed_owner_text(owner: Option<Entity>) -> String {
    format!("owner: {:?}", owner)
}
