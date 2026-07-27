//! Пост-рефакторный смоук по живому приложению через Bevy Remote Protocol.
//!
//! Запуск — вручную, одной командой:
//!
//! ```bash
//! cargo test --test brp_smoke -- --ignored --nocapture
//! ```
//!
//! В CI не гоняется (`#[ignore]`): нужно окно и GPU. Сам прогон быстрый (~3 с
//! на прогретой сборке) — ожидания событийные, а не по таймеру; с `--nocapture`
//! видно таймлайн этапов.
//! Тест поднимает уже собранный бинарь (`CARGO_BIN_EXE_zxc`, cargo соберёт его
//! сам), дожидается `Playing`, проверяет мир и цикл симуляции, дёргает кнопку
//! debug-тумблера и в конце гарантированно убивает процесс.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const BRP_ADDR: &str = "127.0.0.1:15702";
const GRID_TILES: usize = 500 * 500;

/// Убивает игру, даже если тест упал по ассерту.
struct GameProcess(Child);

impl Drop for GameProcess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn brp(method: &str, params: Value) -> Value {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let request = format!(
        "POST / HTTP/1.1\r\nHost: {BRP_ADDR}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );

    let mut stream = TcpStream::connect(BRP_ADDR).expect("BRP endpoint is not listening");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();

    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();

    let (headers, body) = response
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("BRP answered without headers:\n{response}"));
    let body = if headers
        .to_lowercase()
        .contains("transfer-encoding: chunked")
    {
        dechunk(body)
    } else {
        body.to_string()
    };

    let parsed: Value = serde_json::from_str(&body)
        .unwrap_or_else(|err| panic!("BRP answered with non-JSON: {err}\n{response}"));

    if let Some(error) = parsed.get("error") {
        panic!("BRP error on {method}: {error}");
    }
    parsed["result"].clone()
}

/// Сервер BRP отвечает `transfer-encoding: chunked`, поэтому тело собирается
/// из кусков «размер в hex + строка».
fn dechunk(body: &str) -> String {
    let mut rest = body;
    let mut decoded = String::new();

    while let Some((size_line, tail)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size_line.trim(), 16).unwrap_or(0);
        if size == 0 || tail.len() < size {
            break;
        }
        decoded.push_str(&tail[..size]);
        rest = tail[size..].trim_start_matches("\r\n");
    }

    decoded
}

fn brp_is_alive() -> bool {
    TcpStream::connect(BRP_ADDR).is_ok()
}

/// Сущностей с данным компонентом. `strict` — чтобы опечатка в пути типа была
/// ошибкой, а не молчаливым нулём.
fn count(component: &str) -> usize {
    let result = brp(
        "world.query",
        json!({"data": {"components": []}, "filter": {"with": [component]}, "strict": true}),
    );
    result.as_array().map_or(0, Vec::len)
}

fn query(components: &[&str]) -> Vec<Value> {
    brp(
        "world.query",
        json!({"data": {"components": components}, "strict": true}),
    )
    .as_array()
    .cloned()
    .unwrap_or_default()
}

/// Ждёт условия, опрашивая раз в 250 мс; паникует по таймауту. Каждый шаг
/// печатается: при ручном прогоне (`--nocapture`) видно, где именно встали.
fn wait_until(what: &str, timeout: Duration, mut condition: impl FnMut() -> bool) {
    let started_at = Instant::now();
    let deadline = started_at + timeout;

    while Instant::now() < deadline {
        if condition() {
            eprintln!("  ok: {what} ({:.1} s)", started_at.elapsed().as_secs_f32());
            return;
        }
        sleep(Duration::from_millis(250));
    }
    panic!("timed out waiting for {what} ({timeout:?})");
}

fn set_time(path: &str, value: Value) {
    brp(
        "world.mutate_resources",
        json!({
            "resource": "bevy_time::time::Time<bevy_time::virt::Virtual>",
            "path": path,
            "value": value,
        }),
    );
}

#[test]
#[ignore = "нужны окно и GPU; запуск: cargo test --test brp_smoke -- --ignored"]
fn game_starts_simulates_and_reacts_to_ui() {
    assert!(
        !brp_is_alive(),
        "порт {BRP_ADDR} уже занят — закрой запущенную игру, иначе тест будет опрашивать её"
    );

    let game = GameProcess(
        Command::new(env!("CARGO_BIN_EXE_zxc"))
            // вывод не нужен, а незаполняемый пайп рано или поздно застопорит игру
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("failed to start the game binary"),
    );

    wait_until("BRP endpoint", Duration::from_secs(60), brp_is_alive);
    // пешки спавнятся в OnExit(Loading) — их появление и означает Playing
    wait_until("AppState::Playing", Duration::from_secs(60), || {
        count("zxc::pawn::components::Pawn") > 0
    });

    // --- мир построен
    let pawns = count("zxc::pawn::components::Pawn");
    let farms = count("zxc::structure::farm::components::Farm");
    let beds = count("zxc::structure::bed::Bed");
    let carryables = count("zxc::carryable::components::Carryable");
    eprintln!("  мир: {pawns} пешек, {farms} грядок, {beds} кроватей, {carryables} предметов");

    assert!(farms > 0, "нет грядок");
    assert!(beds > 0, "нет кроватей");
    assert!(carryables > 0, "нет предметов");

    // --- симуляция крутится: разгоняем время и ждём, пока пешка получит команду
    set_time(".context.paused", json!(false));
    set_time(".context.relative_speed", json!(50.0));

    wait_until(
        "выполняемую команду у пешки",
        Duration::from_secs(30),
        || {
            query(&["zxc::commandable::components::Commandable"])
                .iter()
                .any(|row| {
                    row["components"]["zxc::commandable::components::Commandable"]["executing"]
                        != Value::Null
                })
        },
    );

    let position_of_pawn = || {
        query(&[
            "zxc::movable::components::SimPosition",
            "zxc::pawn::components::Pawn",
        ])
        .first()
        .map(|row| row["components"]["zxc::movable::components::SimPosition"].to_string())
        .unwrap_or_default()
    };
    let position_before = position_of_pawn();
    assert!(!position_before.is_empty(), "у пешки нет сим-позиции");
    wait_until(
        "движение пешки",
        Duration::from_secs(30),
        || {
            let position_now = position_of_pawn();
            !position_now.is_empty() && position_now != position_before
        },
    );

    // --- UI реагирует: тумблер навмеша спавнит и убирает слой
    let navmesh_button = find_toggle_button("navmesh");
    let meshes_before = count("bevy_mesh::components::Mesh2d");
    eprintln!("  кнопка навмеша: {navmesh_button}, Mesh2d до клика: {meshes_before}");

    activate(navmesh_button);
    wait_until("слой навмеша", Duration::from_secs(10), || {
        count("bevy_mesh::components::Mesh2d") >= meshes_before + GRID_TILES
    });

    eprintln!(
        "  Mesh2d со слоем: {}",
        count("bevy_mesh::components::Mesh2d")
    );

    activate(navmesh_button);
    wait_until(
        "исчезновение слоя навмеша",
        Duration::from_secs(10),
        || count("bevy_mesh::components::Mesh2d") < meshes_before + GRID_TILES,
    );
    eprintln!(
        "  Mesh2d после выключения: {}",
        count("bevy_mesh::components::Mesh2d")
    );

    drop(game);
}

/// Кнопка ищется по её текстовой подписи, а не по позиции в ряду: подпись
/// стабильнее порядка спавна.
fn find_toggle_button(label: &str) -> u64 {
    let text_entity = query(&[
        "bevy_ui::widget::text::Text",
        "bevy_ecs::hierarchy::ChildOf",
    ])
    .into_iter()
    .find(|row| {
        row["components"]["bevy_ui::widget::text::Text"]
            .as_str()
            .is_some_and(|text| text.starts_with(label))
    })
    .unwrap_or_else(|| panic!("не найдена подпись кнопки {label:?}"));

    text_entity["components"]["bevy_ecs::hierarchy::ChildOf"]
        .as_u64()
        .or_else(|| text_entity["components"]["bevy_ecs::hierarchy::ChildOf"][0].as_u64())
        .expect("у текстовой ноды кнопки нет родителя")
}

/// Дёргает наблюдатель кнопки напрямую — не нужен ни фокус окна, ни
/// синтетический ввод.
fn activate(button: u64) {
    brp(
        "world.trigger_event",
        json!({"event": "bevy_ui_widgets::Activate", "value": {"entity": button}}),
    );
}
