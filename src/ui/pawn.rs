use bevy::ecs::system::EntityCommands;

use crate::assets::FontAssets;
use crate::carryable::Carrying;
use crate::commandable::Commandable;
use crate::feedable::Feedable;
use crate::movable::Movable;
use crate::pawn::Pawn;
use crate::prelude::*;
use crate::restable::Restable;
use crate::story_time::year_day_to_season_day_label;
use crate::ui::TargetEntityUiMarker;
use crate::ui::UiOpacity;
use crate::ui::headline_text_bundle;
use crate::ui::marked_property_text_bundle;
use crate::ui::render_entity_component_node_bundle;
use crate::ui::render_entity_node_bundle;
/// Маркер корня панели. Сущность-источник теперь носят сами текстовые ноды
/// (`PawnTextUIMarker`), здесь она остаётся для отладки: по ней видно, чья это
/// панель, в инспекторе и в BRP.
#[derive(Component)]
pub struct PawnUIMarker {
    #[allow(dead_code)]
    pawn_id: Entity,
}

impl TargetEntityUiMarker for PawnUIMarker {
    fn new(pawn_id: Entity) -> Self {
        Self { pawn_id }
    }
}

#[derive(Component, Default)]
pub struct PawnComponentUIMarker {}

#[derive(Component, Default)]
pub struct MovableComponentUIMarker {}

#[derive(Component, Default)]
pub struct RestableComponentUIMarker {}

#[derive(Component, Default)]
pub struct FeedableComponentUIMarker {}

#[derive(Component, Default)]
pub struct CommandableComponentUIMarker {}

/// Какое поле пешки показывает текстовая нода.
#[derive(Clone, Copy)]
pub enum PawnTextField {
    PawnState,
    PawnAge,
    PawnLifetime,
    PawnBirthday,
    PawnInventory,
    MovableState,
    MovableSpeed,
    MovablePath,
    RestableState,
    RestableFatigue,
    FeedableHunger,
    CommandableState,
    CommandableExecuting,
    CommandableQueue,
}

/// Маркер текстовой ноды: помнит и сущность-источник, и что именно показывает.
/// Благодаря этому система обновления — один плоский запрос, без обхода
/// `Children` от корня панели ради `pawn_id` из корневого маркера.
///
/// Одним компонентом с полем, а не типом на поле: несколько
/// `Query<(&mut Text, &Marker)>` в одной системе конфликтуют по доступу к `Text`
/// (Bevy не может доказать, что маркеры не встречаются на одной сущности).
#[derive(Component)]
pub struct PawnTextUIMarker {
    pawn_id: Entity,
    field: PawnTextField,
}

pub struct UiPawnPlugin;

impl Plugin for UiPawnPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            update_pawn_ui.run_if(in_state(AppState::Playing)),
        );
    }
}

/// Гейта по `Changed<..>` нет намеренно: `Carrying` — компонент отношения, он
/// появляется и исчезает целиком, так что `Changed` пропустил бы «отдал
/// последний предмет». Дорогая часть — не `format!`, а мутация `Text`, тянущая
/// relayout; её отсекает `set_if_neq`.
fn update_pawn_ui(
    mut texts: Query<(&mut Text, &PawnTextUIMarker)>,
    pawns: Query<(
        &Pawn,
        &Movable,
        &Restable,
        &Feedable,
        &Commandable,
        Option<&Carrying>,
    )>,
) {
    for (mut text, marker) in &mut texts {
        let Ok((pawn, movable, restable, feedable, commandable, carrying)) =
            pawns.get(marker.pawn_id)
        else {
            continue;
        };

        text.set_if_neq(Text(match marker.field {
            PawnTextField::PawnState => pawn_state_text(pawn),
            PawnTextField::PawnAge => pawn_age_text(pawn),
            PawnTextField::PawnLifetime => pawn_lifetime_text(pawn),
            PawnTextField::PawnBirthday => pawn_birthday_text(pawn),
            PawnTextField::PawnInventory => pawn_inventory_text(carrying),
            PawnTextField::MovableState => movable_state_text(movable),
            PawnTextField::MovableSpeed => movable_speed_text(movable),
            PawnTextField::MovablePath => movable_path_text(movable),
            PawnTextField::RestableState => restable_state_text(restable),
            PawnTextField::RestableFatigue => restable_fatigue_text(restable),
            PawnTextField::FeedableHunger => feedable_hunger_text(feedable),
            PawnTextField::CommandableState => commandable_state_text(commandable),
            PawnTextField::CommandableExecuting => commandable_executing_text(commandable),
            PawnTextField::CommandableQueue => commandable_queue_text(commandable),
        }));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_pawn_ui(
    pawn_id: Entity,
    container_ui_commands: &mut EntityCommands,
    pawn: &Pawn,
    movable: &Movable,
    restable: &Restable,
    feedable: &Feedable,
    commandable: &Commandable,
    carrying: Option<&Carrying>,
    font_assets: &Res<FontAssets>,
    opacity: UiOpacity,
) {
    let text = |field: PawnTextField, value: String| {
        marked_property_text_bundle(PawnTextUIMarker { pawn_id, field }, value, font_assets)
    };

    container_ui_commands.with_children(|parent| {
        parent.spawn((
            render_entity_node_bundle::<PawnUIMarker>(pawn_id, opacity),
            children![
                (
                    render_entity_component_node_bundle::<PawnComponentUIMarker>(),
                    children![
                        headline_text_bundle(format!("Pawn {:?}", pawn_id), font_assets,),
                        text(PawnTextField::PawnState, pawn_state_text(pawn)),
                        text(PawnTextField::PawnAge, pawn_age_text(pawn)),
                        text(PawnTextField::PawnLifetime, pawn_lifetime_text(pawn)),
                        text(PawnTextField::PawnBirthday, pawn_birthday_text(pawn)),
                        text(PawnTextField::PawnInventory, pawn_inventory_text(carrying)),
                    ],
                ),
                (
                    render_entity_component_node_bundle::<MovableComponentUIMarker>(),
                    children![
                        headline_text_bundle("Movable".into(), font_assets),
                        text(PawnTextField::MovableState, movable_state_text(movable)),
                        text(PawnTextField::MovableSpeed, movable_speed_text(movable)),
                        text(PawnTextField::MovablePath, movable_path_text(movable)),
                    ],
                ),
                (
                    render_entity_component_node_bundle::<RestableComponentUIMarker>(),
                    children![
                        headline_text_bundle("Restable".into(), font_assets),
                        text(PawnTextField::RestableState, restable_state_text(restable)),
                        text(
                            PawnTextField::RestableFatigue,
                            restable_fatigue_text(restable)
                        ),
                    ],
                ),
                (
                    render_entity_component_node_bundle::<FeedableComponentUIMarker>(),
                    children![
                        headline_text_bundle("Feedable".into(), font_assets),
                        text(
                            PawnTextField::FeedableHunger,
                            feedable_hunger_text(feedable)
                        ),
                    ],
                ),
                (
                    render_entity_component_node_bundle::<CommandableComponentUIMarker>(),
                    children![
                        headline_text_bundle("Commandable".into(), font_assets),
                        text(
                            PawnTextField::CommandableState,
                            commandable_state_text(commandable)
                        ),
                        text(
                            PawnTextField::CommandableExecuting,
                            commandable_executing_text(commandable)
                        ),
                        text(
                            PawnTextField::CommandableQueue,
                            commandable_queue_text(commandable)
                        ),
                    ],
                ),
            ],
        ));
    });
}

fn pawn_age_text(pawn: &Pawn) -> String {
    format!("age: {}", pawn.age)
}
fn pawn_lifetime_text(pawn: &Pawn) -> String {
    if pawn.lifetime > config().time.day_duration {
        format!(
            "lifetime: {}y {}d",
            (pawn.lifetime / config().time.year_duration).floor(),
            ((pawn.lifetime % config().time.year_duration) / config().time.day_duration).floor()
        )
    } else {
        // hours displayed in this case only because only in the last day we track lifetime by
        // miniMal chunk of time
        format!(
            "lifetime: 0y 0d {}h {}m",
            (pawn.lifetime / config().time.hour_duration).floor(),
            ((pawn.lifetime % config().time.hour_duration) / config().time.minute_duration).floor()
        )
    }
}
fn pawn_birthday_text(pawn: &Pawn) -> String {
    format!(
        "birthday: {}",
        year_day_to_season_day_label(pawn.birth_year_day)
    )
}
fn pawn_state_text(pawn: &Pawn) -> String {
    format!("state: {:?}", pawn.state)
}
fn pawn_inventory_text(carrying: Option<&Carrying>) -> String {
    format!(
        "carrying: {:?}",
        carrying.map(Carrying::entities).unwrap_or_default()
    )
}

fn movable_speed_text(movable: &Movable) -> String {
    format!("speed: {}", movable.speed)
}
fn movable_path_text(movable: &Movable) -> String {
    format!("path: {:?}", movable.path)
}
fn movable_state_text(movable: &Movable) -> String {
    format!("state: {:?}", movable.state)
}

fn restable_state_text(restable: &Restable) -> String {
    format!("state: {:?}", restable.state)
}
fn restable_fatigue_text(restable: &Restable) -> String {
    format!("fatigue: {:.2}", restable.fatigue)
}

fn feedable_hunger_text(feedable: &Feedable) -> String {
    format!("hunger: {:.2}", feedable.hunger)
}

fn commandable_state_text(commandable: &Commandable) -> String {
    format!("state: {:?}", commandable.state)
}
fn commandable_executing_text(commandable: &Commandable) -> String {
    match &commandable.executing {
        Some(command_type) => format!("executing: {:?}", command_type),
        None => format!("executing: {:?}", commandable.executing),
    }
}
fn commandable_queue_text(commandable: &Commandable) -> String {
    format!("queue: {:?}", commandable.queue)
}
