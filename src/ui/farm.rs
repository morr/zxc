use bevy::ecs::system::EntityCommands;

use crate::assets::FontAssets;
use crate::prelude::*;
use crate::structure;
use crate::structure::Farm;
use crate::structure::FarmState;
use crate::ui::TargetEntityUiMarker;
use crate::ui::UiOpacity;
use crate::ui::headline_text_bundle;
use crate::ui::marked_property_text_bundle;
use crate::ui::render_entity_component_node_bunlde;
use crate::ui::render_entity_node_bunlde;
use crate::workable::Workable;
/// Маркер корня панели; сущность-источник носят текстовые ноды, здесь она
/// остаётся для отладки (инспектор, BRP).
#[derive(Component)]
pub struct FarmUIMarker {
    #[allow(dead_code)]
    farm_id: Entity,
}

impl TargetEntityUiMarker for FarmUIMarker {
    fn new(farm_id: Entity) -> Self {
        Self { farm_id }
    }
}

#[derive(Component, Default)]
pub struct FarmComponentUIMarker {}

#[derive(Component, Default)]
pub struct WorkableComponentUIMarker {}

/// Какое поле грядки показывает текстовая нода.
#[derive(Clone, Copy)]
pub enum FarmTextField {
    FarmState,
    FarmTendings,
    FarmYield,
    WorkableState,
    WorkableWorkKind,
    WorkableAmountDone,
    WorkableAmountTotal,
}

/// Маркер текстовой ноды со ссылкой на грядку — как `PawnTextUIMarker`,
/// см. комментарий там о том, почему поле, а не тип на каждое значение.
#[derive(Component)]
pub struct FarmTextUIMarker {
    farm_id: Entity,
    field: FarmTextField,
}

pub struct UiFarmPlugin;

impl Plugin for UiFarmPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            update_farm_ui.run_if(in_state(AppState::Playing)),
        );
    }
}

pub fn render_farm_ui(
    farm_id: Entity,
    container_ui_commands: &mut EntityCommands,
    farm: &Farm,
    workable: &Workable,
    font_assets: &Res<FontAssets>,
    opacity: UiOpacity,
) {
    let text = |field: FarmTextField, value: String| {
        marked_property_text_bundle(FarmTextUIMarker { farm_id, field }, value, font_assets)
    };

    container_ui_commands.with_children(|parent| {
        parent.spawn((
            render_entity_node_bunlde::<FarmUIMarker>(farm_id, opacity),
            children![
                (
                    render_entity_component_node_bunlde::<FarmComponentUIMarker>(),
                    children![
                        headline_text_bundle(format!("Farm {:?}", farm_id), font_assets,),
                        text(FarmTextField::FarmState, farm_state_text(farm)),
                        text(FarmTextField::FarmYield, farm_yield_text(farm)),
                        text(FarmTextField::FarmTendings, farm_tendings_text(farm)),
                    ],
                ),
                (
                    render_entity_component_node_bunlde::<WorkableComponentUIMarker>(),
                    children![
                        headline_text_bundle("Workable".into(), font_assets),
                        text(FarmTextField::WorkableState, workable_state_text(workable)),
                        text(
                            FarmTextField::WorkableWorkKind,
                            workable_work_kind_text(workable)
                        ),
                        text(
                            FarmTextField::WorkableAmountDone,
                            workable_amount_done_text(workable)
                        ),
                        text(
                            FarmTextField::WorkableAmountTotal,
                            workable_amount_total_text(workable)
                        ),
                    ],
                ),
            ],
        ));
    });
}

/// Плоский проход по текстовым нодам; `set_if_neq` не даёт дёргать `Text`
/// (и relayout) записью тем же значением.
fn update_farm_ui(
    mut texts: Query<(&mut Text, &FarmTextUIMarker)>,
    farms: Query<(&Farm, &Workable)>,
) {
    for (mut text, marker) in &mut texts {
        let Ok((farm, workable)) = farms.get(marker.farm_id) else {
            continue;
        };

        text.set_if_neq(Text(match marker.field {
            FarmTextField::FarmState => farm_state_text(farm),
            FarmTextField::FarmTendings => farm_tendings_text(farm),
            FarmTextField::FarmYield => farm_yield_text(farm),
            FarmTextField::WorkableState => workable_state_text(workable),
            FarmTextField::WorkableWorkKind => workable_work_kind_text(workable),
            FarmTextField::WorkableAmountDone => workable_amount_done_text(workable),
            FarmTextField::WorkableAmountTotal => workable_amount_total_text(workable),
        }));
    }
}

fn farm_state_text(farm: &Farm) -> String {
    match &farm.state {
        FarmState::Planted(planted_state) => {
            format!("state: {:?}", structure::PlantedStateDebug(planted_state))
        }
        FarmState::Harvested(harvested_state) => format!(
            "state: {:?}",
            structure::HarvestedStateDebug(harvested_state)
        ),
        _ => format!("state: {:?}", farm.state),
    }
}

fn farm_tendings_text(farm: &Farm) -> String {
    format!("tendings: {}", farm.tendings_done)
}

fn farm_yield_text(farm: &Farm) -> String {
    format!("yield: {}", farm.yield_amount())
}

pub fn workable_state_text(workable: &Workable) -> String {
    format!("state: {:?}", workable.state)
}
pub fn workable_work_kind_text(workable: &Workable) -> String {
    format!("work_kind: {:?}", workable.work_kind)
}
pub fn workable_amount_done_text(workable: &Workable) -> String {
    format!("amount_done: {:.2}", workable.amount_done)
}
pub fn workable_amount_total_text(workable: &Workable) -> String {
    format!("amount_total: {:.2}", workable.amount_total)
}
