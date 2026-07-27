use bevy::diagnostic::{Diagnostic, DiagnosticPath, Diagnostics, RegisterDiagnostic};

use crate::navigation::PathfindingTask;
use crate::prelude::*;

/// Сколько pathfinding-тасков сейчас в полёте. Значение производное — считается
/// по живым компонентам, а не счётчиком, который надо синхронно уменьшать
/// внутри самой future.
pub const PATHFINDING_IN_FLIGHT: DiagnosticPath =
    DiagnosticPath::const_new("pathfinding/in_flight");

/// Сколько миллисекунд занял поиск пути (замер внутри async-блока).
pub const PATHFINDING_DURATION_MS: DiagnosticPath =
    DiagnosticPath::const_new("pathfinding/duration_ms");

pub struct GameDiagnosticsPlugin;

impl Plugin for GameDiagnosticsPlugin {
    fn build(&self, app: &mut App) {
        app.register_diagnostic(
            Diagnostic::new(PATHFINDING_IN_FLIGHT)
                .with_suffix(" tasks")
                .with_max_history_length(1),
        )
        .register_diagnostic(Diagnostic::new(PATHFINDING_DURATION_MS).with_suffix(" ms"))
        .add_systems(Update, measure_pathfinding_in_flight);

        // Дешёвый детектор утечек сущностей; `LogDiagnosticsPlugin` намеренно не
        // включаем — он засыпает trace-лог, по которому грепает live-app-цикл.
        #[cfg(feature = "debug_ui")]
        app.add_plugins(bevy::diagnostic::EntityCountDiagnosticsPlugin::default());
    }
}

fn measure_pathfinding_in_flight(mut diagnostics: Diagnostics, tasks: Query<&PathfindingTask>) {
    let in_flight = tasks.iter().count();
    diagnostics.add_measurement(&PATHFINDING_IN_FLIGHT, || in_flight as f64);
}
