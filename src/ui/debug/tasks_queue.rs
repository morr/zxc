use crate::ui::headline_text_bundle;

use crate::assets::FontAssets;
use crate::prelude::*;
use crate::tasks_queue::TasksQueue;
use crate::ui::DebugUiContainerMarker;
use crate::ui::debug_ui_window_node;
#[derive(Component, Default)]
pub struct DebugTasksUIMarker {}

#[derive(Component, Default)]
pub struct DebugTasksQueueHeadlineUIMarker {}

#[derive(Component, Default)]
pub struct DebugTasksQueueDetailsUIMarker {}

pub fn render_tasks_ui(
    mut commands: Commands,
    font_assets: Res<FontAssets>,
    root_ui_id: Single<Entity, With<DebugUiContainerMarker>>,
    tasks_queue: Res<TasksQueue>,
) {
    let mut root_ui_commands = commands.entity(*root_ui_id);

    root_ui_commands.with_children(|parent| {
        parent.spawn((
            debug_ui_window_node::<DebugTasksUIMarker>(),
            children![
                (
                    headline_text_bundle(format_headline(&tasks_queue), &font_assets),
                    DebugTasksQueueHeadlineUIMarker::default(),
                ),
                (
                    Text(format_details(&tasks_queue)),
                    TextFont {
                        font: font_assets.fira.clone().into(),
                        font_size: FontSize::Px(12.),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Node {
                        margin: UiRect {
                            top: px(8.0),
                            right: px(0.0),
                            bottom: px(0.0),
                            left: px(0.0),
                        },
                        ..default()
                    },
                    DebugTasksQueueDetailsUIMarker::default(),
                ),
            ],
        ));
    });
}

/// Панель одна, поэтому маркеры плоские и `Single` достаточно. Система висит на
/// `run_if(resource_changed::<TasksQueue>)` — см. регистрацию в `UiDebugPlugin`.
pub fn update_debug_tasks_queue(
    headline: Single<&mut Text, With<DebugTasksQueueHeadlineUIMarker>>,
    details: Single<
        &mut Text,
        (
            With<DebugTasksQueueDetailsUIMarker>,
            Without<DebugTasksQueueHeadlineUIMarker>,
        ),
    >,
    tasks_queue: Res<TasksQueue>,
) {
    let mut headline = headline.into_inner();
    let mut details = details.into_inner();

    headline.set_if_neq(Text(format_headline(&tasks_queue)));
    details.set_if_neq(Text(format_details(&tasks_queue)));
}

fn format_headline(tasks_queue: &Res<TasksQueue>) -> String {
    format!("TasksQueue: {}", tasks_queue.len())
}

fn format_details(tasks_queue: &Res<TasksQueue>) -> String {
    tasks_queue
        .tasks
        .iter()
        .map(|task| format!("{:?}", task))
        .collect::<Vec<String>>()
        .join("\n")
}
