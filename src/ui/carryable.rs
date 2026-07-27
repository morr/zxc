use bevy::ecs::system::EntityCommands;

use crate::assets::FontAssets;
use crate::carryable::Carryable;
use crate::prelude::*;
use crate::ui::TargetEntityUiMarker;
use crate::ui::UiOpacity;
use crate::ui::headline_text_bundle;
use crate::ui::marked_property_text_bundle;
use crate::ui::render_entity_component_node_bundle;
use crate::ui::render_entity_node_bundle;
#[derive(Component)]
pub struct CarryableUIMarker {
    #[allow(dead_code)]
    carryable_id: Entity,
}

impl TargetEntityUiMarker for CarryableUIMarker {
    fn new(carryable_id: Entity) -> Self {
        Self { carryable_id }
    }
}

#[derive(Component, Default)]
pub struct CarryableComponentUIMarker {}

/// Какое поле предмета показывает текстовая нода.
#[derive(Clone, Copy)]
pub enum CarryableTextField {
    Kind,
    Amount,
}

/// Маркер текстовой ноды со ссылкой на предмет — как `PawnTextUIMarker`.
#[derive(Component)]
pub struct CarryableTextUIMarker {
    carryable_id: Entity,
    field: CarryableTextField,
}

pub struct UiCarryablePlugin;

impl Plugin for UiCarryablePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            update_carryable_ui.run_if(in_state(AppState::Playing)),
        );
    }
}

pub fn render_carryable_ui(
    carryable_id: Entity,
    container_ui_commands: &mut EntityCommands,
    carryable: &Carryable,
    font_assets: &Res<FontAssets>,
    opacity: UiOpacity,
) {
    let text = |field: CarryableTextField, value: String| {
        marked_property_text_bundle(
            CarryableTextUIMarker {
                carryable_id,
                field,
            },
            value,
            font_assets,
        )
    };

    container_ui_commands.with_children(|parent| {
        parent.spawn((
            render_entity_node_bundle::<CarryableUIMarker>(carryable_id, opacity),
            children![(
                render_entity_component_node_bundle::<CarryableComponentUIMarker>(),
                children![
                    headline_text_bundle(format!("Carryable {:?}", carryable_id), font_assets,),
                    text(CarryableTextField::Kind, carryable_kind_text(carryable)),
                    text(CarryableTextField::Amount, carryable_amount_text(carryable)),
                ],
            ),],
        ));
    });
}

fn update_carryable_ui(
    mut texts: Query<(&mut Text, &CarryableTextUIMarker)>,
    carryables: Query<&Carryable>,
) {
    for (mut text, marker) in &mut texts {
        let Ok(carryable) = carryables.get(marker.carryable_id) else {
            continue;
        };

        text.set_if_neq(Text(match marker.field {
            CarryableTextField::Kind => carryable_kind_text(carryable),
            CarryableTextField::Amount => carryable_amount_text(carryable),
        }));
    }
}

fn carryable_kind_text(carryable: &Carryable) -> String {
    format!("kind: {:?}", carryable.kind)
}

fn carryable_amount_text(carryable: &Carryable) -> String {
    format!("amount: {:?}", carryable.amount)
}
