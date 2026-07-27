use bevy::ecs::system::EntityCommands;

use crate::assets::FontAssets;
use crate::map::Tile;
use crate::prelude::*;
use crate::ui::UiOpacity;
use crate::ui::headline_text_bundle;
use crate::ui::property_text_bundle;
use crate::ui::render_entity_component_node_bundle;
use crate::ui::render_node_bundle;
#[derive(Component, Default)]
pub struct TileUIMarker {}

pub fn render_tile_ui(
    container_ui_commands: &mut EntityCommands,
    tile: &Tile,
    grid_tile: IVec2,
    font_assets: &Res<FontAssets>,
    opacity: UiOpacity,
) {
    container_ui_commands.with_children(|parent| {
        parent.spawn((
            render_node_bundle::<TileUIMarker>(opacity),
            children![(
                render_entity_component_node_bundle(),
                children![
                    headline_text_bundle(format!("Tile {:?}", grid_tile), font_assets,),
                    property_text_bundle(format!("{:?}", grid_tile), font_assets,),
                    property_text_bundle(format!("{:?}", tile.kind), font_assets,),
                    property_text_bundle(
                        format!("height noise: {:.4}", tile.height_noise),
                        font_assets,
                    ),
                    property_text_bundle(
                        format!("humidity noise: {:.4}", tile.humidity_noise),
                        font_assets,
                    ),
                    property_text_bundle(
                        format!("props noise: {:.4}", tile.props_noise),
                        font_assets,
                    ),
                ],
            ),],
        ));
    });
}
