use crate::assets::FontAssets;
use crate::prelude::*;
use std::sync::LazyLock;
mod bed;
mod carryable;
mod debug;
mod farm;
mod hovered;
mod items_stock;
mod pawn;
mod simulation_state;
mod storage;
mod tile;
mod user_select;
pub use self::{
    bed::*, carryable::*, debug::*, farm::*, hovered::*, items_stock::*, pawn::*,
    simulation_state::*, storage::*, tile::*, user_select::*,
};

pub static UI_COLOR: LazyLock<Color> = LazyLock::new(|| Color::from(Srgba::hex("181a1c").unwrap()));
pub static UI_SCREEN_EDGE_PX_OFFSET: Val = Val::Px(8.);
pub static UI_WINDOWS_GAP: Val = Val::Px(25.);

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            UiSimulationStatePlugin,
            UiItemsStockPlugin,
            UiPawnPlugin,
            UiFarmPlugin,
            UiBedPlugin,
            UiCarryablePlugin,
            UiStoragePlugin,
            UiHoveredPlugin,
            UiUserSelectedPlugin,
            UiDebugPlugin,
        ));
    }
}

pub trait TargetEntityUiMarker {
    fn new(target_id: Entity) -> Self;
}

pub enum UiOpacity {
    Light,
    Medium,
    Heavy,
}

pub fn ui_color(opacity: UiOpacity) -> Color {
    let mut color = *UI_COLOR;
    color.set_alpha(match opacity {
        UiOpacity::Light => 0.25,
        UiOpacity::Medium => 0.65,
        UiOpacity::Heavy => 0.85,
    });
    color
}

// pub fn bg_color(opacity: UiOpacity) -> BackgroundColor {
//     ui_color(opacity).into()
// }

fn render_entity_node_bundle<T: TargetEntityUiMarker>(
    target_id: Entity,
    opacity: UiOpacity,
) -> (Node, BackgroundColor, T) {
    (
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(10.),
            padding: UiRect {
                top: px(10.),
                right: px(10.),
                bottom: px(10.),
                left: px(10.),
            },
            // max_width: percent(25.0),
            width: px(300.),
            ..default()
        },
        BackgroundColor(ui_color(opacity)),
        T::new(target_id),
    )
}

fn render_node_bundle<T: Default>(opacity: UiOpacity) -> (Node, BackgroundColor, T) {
    (
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(10.),
            padding: UiRect {
                top: px(10.),
                right: px(10.),
                bottom: px(10.),
                left: px(10.),
            },
            width: px(300.),
            ..default()
        },
        BackgroundColor(ui_color(opacity)),
        T::default(),
    )
}

fn render_entity_component_node_bundle<T: Default>() -> (Node, T) {
    (
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..default()
        },
        T::default(),
    )
}

fn headline_text_bundle(
    text: String,
    font_assets: &Res<FontAssets>,
) -> (Text, TextFont, TextColor) {
    (
        Text(text),
        TextFont {
            font: font_assets.fira.clone().into(),
            font_size: FontSize::Px(18.),
            ..default()
        },
        TextColor(Color::WHITE),
    )
}

fn property_text_bundle<T: Default>(
    text: String,
    font_assets: &Res<FontAssets>,
) -> (Text, TextFont, TextColor, T) {
    (
        Text(text),
        TextFont {
            font: font_assets.fira.clone().into(),
            font_size: FontSize::Px(16.),
            ..default()
        },
        TextColor(Color::WHITE),
        T::default(),
    )
}

/// То же, что `property_text_bundle`, но маркер передаётся значением — так он
/// может нести сущность-источник и имя поля, и система обновления обходится
/// одним плоским запросом вместо рекурсии по `Children`.
fn marked_property_text_bundle<T: Component>(
    marker: T,
    text: String,
    font_assets: &Res<FontAssets>,
) -> (Text, TextFont, TextColor, T) {
    (
        Text(text),
        TextFont {
            font: font_assets.fira.clone().into(),
            font_size: FontSize::Px(16.),
            ..default()
        },
        TextColor(Color::WHITE),
        marker,
    )
}
