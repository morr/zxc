# ТЗ: улучшения по итогам сравнения с официальными примерами Bevy 0.19

Источник: анализ `~/develop/bevy/bevy/examples` (checkout `release-0.19.0` — ровно та версия, что в проекте) против кода ZXC, июль 2026. Справка по API в каждом пункте выверена по исходникам bevy из этого checkout'а, не по памяти модели.

Прошлый цикл модернизации (фазы 0–4: EntityEvent, relationships, exclusive tags, TilemapChunk, feature-коллекции, схема импортов) завершён — его ТЗ с журналом решений лежит в git-истории этого файла (до коммита, заменившего содержимое).

Уже сделано в этом цикле (не задачи):
- bevy skill дополнен секцией «APIs pre-0.19 priors don't know» + 5 новых pitfalls (`dbe785c`).
- live-app skill дополнен BRP-приёмами: `world.observe+watch` (SSE), скриншоты, синтетический ввод (`b28ee88`).

**Верификация после каждой задачи** (из AGENTS.md):

```bash
cargo build --verbose
cargo test --verbose
cargo clippy -- -D warnings
# fmt только изменённых файлов
```

Каждую задачу — отдельным коммитом. Вся работа — в `master`.

---

## Сводный список

**Фаза A — квази-баги и быстрые фиксы (S):** (A4 отменён — см. пункт)
- A1. Клики/hover проходят сквозь bevy_ui-панели в мир → guard по `HoverMap`
- A2. `block_on(poll_once)` в поллинге pathfinding-тасков → `check_ready`
- A3. `run_if` на `on_schedule_task` молча теряет события → убрать, аудит остальных гейтов
- A4. Мёртвый синхронный pathfinding-путь (`PathfindRequestEvent`/`PathfindAnswerEvent`) → удалить
- A5. Паника в `ai.rs` на протухшей task-сущности → fallible-обработка
- A6. `viewport_to_world_2d` + конверсия курсора один раз за кадр
- A7. `close_on_esc` → `run_if(input_just_pressed(Escape))`

**Фаза B — рефакторинги (M):**
- B1. `StateChangeEvent` дублирует `OnEnter`/`OnExit` → убрать двойной вызов
- B2. Вернуть state-теги `Commandable` (пометка «unreliable» устарела)
- B3. UI-текст: плоские маркер-запросы вместо рекурсии по `Children`; `&mut Text` вместо `TextUiWriter`; change detection
- B4. Hover/pressed-подсветка на debug-кнопках
- B5. Debug-состояния → `SubStates` от `AppState::Playing`

**Фаза C — крупное / опциональное:** (C2 и C4 отменены — см. пункты)
- C1. Движение в `FixedUpdate` + интерполяция `Transform` (туннелинг occupancy при высоком time_scale) — L
- C2. Атлас для 24 текстур деревьев (батчинг) — M
- C3. Diagnostics API вместо `AsyncQueueCounter`; `EntityCountDiagnosticsPlugin` — M
- C4. Тайлсет одним stacked-PNG через `ImageArrayLayout` (правка ассетов) — M
- C5. `bevy_pancam` → встроенный `PanCamera` (снимает ограничение на пин bevy_egui) — M, опционально
- C6. Автоматический BRP-интеграционный смоук-тест — M, опционально

**Фаза D — по итогам ревью изменений за 24–27.07.2026** (три ревью-агента по областям + ручной проход по движению и state-тегам; логических багов не найдено, ниже — смеллы и мёртвый код):
- D1. Протухшие комментарии: `on_add`-хук (механизм удалён в 50c2616) и ложные обоснования снятия гейтов
- D2. Мёртвые UI-маркеры (`*ComponentUIMarker` и др.) и пустой `UiStoragePlugin`
- D3. Упростить обновление оккупации в `move_moving_entities` (windows(2) → первый/последний)
- D4. `SimPosition` вместо `Transform` там, где сим-логика читает позицию пешки
- D5. Смерть пешки: выронить переносимые предметы на землю (иначе еда навсегда утекает из экономики)
- D6. `pathfinding/duration_ms`: мерить сам поиск, без ожидания RwLock
- D7. Синхронизировать `MapGeneratorConfig`-клон при runtime-правке `RootConfig`

**Не делать** (проверено против примеров, флагать повторно не нужно):
- Ручную аккумуляцию тиков в `restable`/`feedable` НЕ переводить на `Timer`/`on_timer` — при 5000× time_scale `on_timer` теряет время (зафиксировано в bevy skill, pitfall 16).
- Sprite picking как замену тайлового выделения — закрыто решением прошлого ТЗ (1.4): интеракция тайловая, navmesh-индекс остаётся источником истины. Допустим только гибрид «`Pickable`+`Hovered` на пешках/структурах для подсветки», и то при реальной необходимости.
- `TilemapChunk`-рендер карты — уже внедрён и опережает официальный пример (персистентные чанки, in-place rebuild).
- `Text2d`-подписи пешек, пауза через `Time<Virtual>`, required components, relationships, headless-виджеты в debug UI, лог-фильтр — уже идиоматичны, примеры ничего не добавляют.

---

## Фаза A — квази-баги и быстрые фиксы

### A1. Клики и hover проходят сквозь bevy_ui-панели

**Проблема:** `mouse_input` (`src/input.rs:13-27`) гейтится только по egui (`EguiWantsFocus`). Плоские bevy_ui-панели (hovered, selection, items-stock, simulation-speed, debug-toggles) мир не заслоняют: клик по debug-кнопке срабатывает и как `Activate` кнопки, и как `ClickStage0Event` по тайлу под ней (`src/input.rs:93-102`); hover-панель обновляется, пока курсор над окном UI. Это ограничение уже было зафиксировано в решении 3.2 прошлого ТЗ («bevy-ui клики проходят в мир») — данный пункт его закрывает.

**Справка по API:** `bevy::picking::hover::HoverMap` — ресурс `HashMap<PointerId, EntityHashMap<HitData>>`, наполняется UI-picking-бэкендом (cargo-фича `ui` транзитивно включает `picking` — уже в сборке, именно поэтому виджет-кнопки работают). Идиома — из `examples/ui/scroll_and_overflow/scroll.rs:27-49`.

**Что сделать:**

- [x] В `mouse_input` добавить ранний выход: если в `HoverMap` есть сущность с `Node` — курсор над UI, мировой ввод не обрабатывать. Реализация: параметры `hover_map: Res<HoverMap>`, `ui_nodes: Query<(), With<Node>>`; проверка вида `hover_map.values().flat_map(|m| m.keys()).any(|e| ui_nodes.contains(*e))`.
- [x] Существующий egui-гейт оставить — он про другой стек.
- [x] Если проверка понадобится ещё где-то — вынести в run condition; сейчас потребитель один. _(потребитель один — оставлено в системе)_

**Критерии:**

- [x] Клик по debug-кнопке не выдаёт приказ на тайл под ней; hover-панель не реагирует, пока курсор над панелью. _(BRP-смоук синтетическим вводом: клик в кнопку тумблера — 0 `ClickStage0Event`, 0 `HoverEvent`, `BackgroundColor` кнопки переключился в active)_
- [x] Клики по свободному полю работают как раньше (смоук). _(клик в (960,400) — 1 `ClickStage0Event`, 2 `HoverEvent`)_

**Риски:** `HoverMap` наполняется только picking-бэкендами; sprite picking в проекте выключен, так что там окажутся только UI-ноды — фильтр `With<Node>` страхует на будущее.

### A2. `check_ready` вместо `block_on(poll_once)`

**Проблема:** `listen_for_pathfinding_async_tasks` (`src/navigation/systems.rs:78`) поллит таски через `block_on(future::poll_once(task))` каждый кадр — ровно тот анти-паттерн, о котором предупреждает `examples/async_tasks/async_compute.rs:124-138` («expensive and can block the main thread»).

**Справка по API:** `bevy::tasks::futures::check_ready<F: Future + Unpin>(&mut F) -> Option<F::Output>` (`crates/bevy_tasks/src/futures.rs:22`).

**Что сделать:**

- [x] Заменить импорт `bevy::tasks::{block_on, futures_lite::future}` на `bevy::tasks::futures::check_ready`.
- [x] `systems.rs:78`: `if let Some(result) = check_ready(task)`. Семантика `retain_mut` не меняется.

**Критерии:**

- [x] `grep -rn 'block_on' src/` — 0; пешки ходят (смоук: 11 `MovableReachedDestinationEvent`, 10 `CommandCompleteEvent`, 0 паник за ~25 с).

### A3. Гейт на `on_schedule_task` теряет события; аудит гейтов наблюдателей

**Проблема:** у наблюдателей нет очереди — если `run_if` вернул false в момент `trigger`, событие исчезает навсегда (в отличие от `Message`). `on_schedule_task.run_if(in_state(AppState::Playing))` (`src/tasks_queue.rs:10`) гейтит мутацию ресурса `TasksQueue`, которой гейт не нужен вовсе: очередь инертна, пока AI не работает.

**Контекст прошлого цикла:** в задаче 2.7 стартовый поток событий проверялся — к моменту флаша `OnExit(Loading)` состояние уже `Playing`, гейт пропускает. То есть сейчас бага нет, но инвариант держится на порядке флашей, а не на построении.

**Что сделать:**

- [x] Снять `run_if` с `on_schedule_task`.
- [x] Пройти остальные ~40 гейченых наблюдателей (список — в задаче 2.7 старого ТЗ, git-история) с вопросом «допустима ли потеря события?»: командные/геймплейные — да (команды рождаются только в Playing); всё, что мутирует ресурсы или ведёт счётчики, — гейт снять.

**Критерии:**

- [x] На наблюдателях с эффектами уровня ресурсов гейтов нет; смоук — задачи назначаются, еда спавнится. _(за ~20 с игрового времени: 40 `ScheduleTaskEvent`, 44 `CommandCompleteEvent`, 27 `=> BeingWorked`, 2 `SpawnCarryableEvent`/`StoreCarryableEvent` на старте, 0 паник)_

### A4. Удалить мёртвый синхронный pathfinding-путь — ОТМЕНЕНО

**Решение пользователя (26.07.2026): не делать, синхронный pathfinding оставить.**
`PathfindRequestEvent`/`PathfindAnswerEvent` и наблюдатели `on_pathfinding_request`/
`on_pathfinding_answer` остаются в коде как рабочий синхронный путь (сейчас без
триггер-сайтов). Ниже — исходная постановка, для истории.


**Проблема:** `PathfindRequestEvent` нигде не триггерится: его единственные упоминания — определение (`src/navigation/components/mod.rs:35`) и наблюдатель `on_pathfinding_request` (`src/navigation/systems.rs:53-70`), который в свою очередь — единственный источник `PathfindAnswerEvent` (`systems.rs:122-164`). Живой поток — `MoveToCommand → Movable::to_pathfinding_async` (`src/movable/components.rs:87-118`) → `PathfindingTask`. Логика обработки ответа продублирована между живым (`systems.rs:80-113`) и мёртвым (`systems.rs:130-163`) путями.

**Что сделать:**

- [ ] Удалить оба события, оба наблюдателя и их регистрации в `src/navigation/mod.rs:16-17`.
- [ ] Если при удалении выяснится, что часть логики мёртвого пути всё же живая — извлечь общий хелпер `apply_pathfinding_result(..)` вместо копипасты.

**Критерии:**

- [ ] `grep -rn 'PathfindRequestEvent\|PathfindAnswerEvent' src/` — 0; смоук — MoveTo выполняется, пешки достигают целей.

### A5. Убрать панику в `ai.rs`, дорасширить fallible-паттерн

**Проблема:** `src/ai.rs:100-107` — `unwrap_or_else(|| panic!(...))` на запросе workable-сущности из задачи: протухшая задача (сущность despawn'нута) роняет игру. Рядом — повторяющийся boilerplate `Err(err) => warn!("Failed to get query result: {:?}", err)` (`src/commandable/move_to_command.rs:53-56`, `src/pawn/systems.rs:199-202`).

**Справка по API:** системы и наблюдатели могут возвращать `Result<(), BevyError>`; `?` на `query.get(..)` уходит в error handler (тот логирует систему + ошибку). Fallible-паттерн в проекте уже внедрён (задача 1.5 прошлого ТЗ) — это расширение, не новинка.

**Что сделать:**

- [x] `ai.rs`: паника → задача отбрасывается/возвращается в очередь + `warn!` (протухшая задача — легальное состояние мира, не нарушенный инвариант). _(отбрасывается: возвращать в очередь бессмысленно — работать не над чем)_
- [x] Match-arms с `warn!` → `-> Result` + `?` там, где ошибка означает «сущность исчезла, выходим». _(7 наблюдателей: move_to, work_on, to_rest, complete_task, pick_up_item, drop_carried_item ×2, on_pawn_death)_
- [x] Проверить, задан ли глобальный обработчик (`FallbackErrorHandler`) — паника по умолчанию для наблюдателей нежелательна; при отсутствии — настроить на `bevy::ecs::error::warn`. _(не был задан; выставлен в `main.rs`)_

**Критерии:**

- [x] Смоделированная протухшая задача (despawn workable при живой задаче в очереди) не роняет игру, а логирует warn; clippy/тесты зелёные. _(через BRP despawn'нуты все 4 грядки: 3 × «Discarding stale task: workable entity … is gone», 0 паник, симуляция продолжилась — 101 `CommandCompleteEvent`)_

### A6. `viewport_to_world_2d`, конверсия курсора один раз

**Проблема:** `src/input.rs:72-76` и `:94-97` — 3D-путь `viewport_to_world(...).map(|ray| ray.origin.truncate())`, и он выполняется дважды за кадр (hover-ветка и click-ветка).

**Справка по API:** `Camera::viewport_to_world_2d(&GlobalTransform, Vec2) -> Result<Vec2, _>` (`examples/2d/2d_viewport_to_world.rs:31`).

**Что сделать:**

- [x] В начале `mouse_input` посчитать `world_pos` один раз через `viewport_to_world_2d`, переиспользовать в обеих ветках.

**Критерии:**

- [x] Hover и клик работают; 3D-вариант `viewport_to_world(` в `src/` — 0. _(курсор физ. (1800,800) → лог. (900,400) → мир (-75,175) → тайл (-3,5); `HoverEvent(IVec2(-3, 5))` совпал с расчётом. Клик берёт тот же `grid_tile`.)_

### A7. `close_on_esc` под run condition

**Проблема:** `src/main.rs` (`close_on_esc`) гоняет каждый кадр два тяжёлых диагностических запроса (дамп пешек/фарм), а проверка Esc зарыта в середине функции.

**Справка по API:** `bevy::input::common_conditions::input_just_pressed(KeyCode::Escape)` (идиома — `examples/time/virtual_time.rs:20-22`).

**Что сделать:**

- [x] `.add_systems(Update, close_on_esc.run_if(input_just_pressed(KeyCode::Escape)))`; внутреннюю проверку фокуса окна оставить.

**Критерии:**

- [ ] Esc завершает игру как раньше (штатный выход через `AppExit`, см. `cf02951`); дамп в лог на выходе сохраняется. _(нужна ручная проверка: клавиатурный путь синтетическим вводом не покрывается — `ButtonInput` сбрасывается при потере фокуса окна)_

---

## Фаза B — рефакторинги

### B1. `StateChangeEvent` → `OnEnter`/`OnExit`

**Проблема:** каждый debug-тумблер обязан делать два вызова: `NextState::set(..)` **и** `commands.trigger(StateChangeEvent(..))` (`src/ui/debug/navmesh.rs:26-28`, `toggles.rs:83,103`, `info.rs:148,159`) — забыл второй, и спавн/despawn слоя рассинхронизировался. Наблюдатель `on_debug_navmesh_state_change` (`navmesh.rs:36-47`) вручную проверяет «вошли ли в Visible» — то, что `OnEnter` даёт бесплатно. Despawn уже правильно едет на `DespawnOnExit` (`navmesh.rs:58`).

**Справка по API:** `examples/state/states.rs:18-22` — единственная обязанность триггер-сайта это `next_state.set(..)`; реакция — системы в `OnEnter(S::Variant)` / `OnExit(S::Variant)`.

**Что сделать:**

- [x] Тела наблюдателей `StateChangeEvent` перенести в `add_systems(OnEnter(DebugNavmeshState::Visible), ..)` (и аналоги для noise-слоёв). _(navmesh → `spawn_navmesh_tiles`; noise → `spawn_current_noise_visual`, одна система на три `OnEnter` видимых вариантов, состояние читается из `Res<State<_>>`)_
- [x] Убрать `commands.trigger(StateChangeEvent(..))` со всех тумблер-сайтов. _(toggles.rs ×2, info.rs ×2, init-замыкания navmesh/noise)_
- [x] `StateChangeEvent<T>` в `src/events.rs` после этого, вероятно, мёртв — удалить.
- [x] Бонус: уходит однокадровое сосуществование старого/нового noise-меша, задокументированное в 2.1 старого ТЗ (спавн был в наблюдателе, despawn — в `StateTransition`; теперь обе стороны в `StateTransition`).

**Критерии:**

- [x] Тумблеры n/p работают, слои появляются/исчезают; `grep -rn 'StateChangeEvent' src/` — 0. _(проверено через BRP `world.trigger_event` `bevy_ui_widgets::Activate` по кнопкам тумблеров — это тот же путь, что и клавиши: навмеш off → `Mesh2d` 250404→404, on → 250404; цикл noise Height→Humidity→Props держит один меш, →Hidden теряет его (250403), →Height возвращает; 0 паник)_

**Риски:** порядок внутри `StateTransition` — `OnExit` старого до `OnEnter` нового; для спавна/despawn слоёв это корректно.

### B2. Вернуть state-теги `Commandable`

**Проблема:** тег-машинерия `Commandable` закомментирована (~90 строк, `src/commandable/components.rs:253-298`) с пометками «component tags seems to be working unreliable» (`systems.rs:12-13,33-40,56-63`, `ai.rs:51`, `main.rs:129-131`). Пометки датируются временем **до** hook-based `exclusive_state_tags!` (`src/macros.rs:91-115`), который теперь доказанно надёжен (unit-тест эксклюзивности, `src/pawn/components.rs:139-174`) и используется Pawn/Workable/Farm. Из-за этого `process_pending_commands` (`systems.rs:8-27`) сканирует **всех** Commandable каждый кадр с ручными `continue_unless!`.

**Что сделать:**

- [x] Сгенерировать `commandable_state`-теги через `exclusive_state_tags!` (варианты Idle/PendingExecution/Executing — payload-free, ложатся на теги напрямую).
- [x] Вставку тега добавить в `Commandable::change_state` (`components.rs:263-278` — параметр `_commands` уже есть и не используется). _(+ `#[require(CommandableStateIdleTag)]` на `Commandable`, как у `Pawn`, иначе до первого перехода тега нет)_
- [x] Вернуть фильтры: `With<CommandableStatePendingExecutionTag>` в `process_pending_commands`, idle-тег в выборку AI (`ai.rs:51`).
- [x] Удалить закомментированный код и пометки «unreliable».
- [x] **Сверх плана: починить сам механизм `exclusive_state_tags!`** — пометка «unreliable» оказалась верной, см. «Решения».

**Критерии:**

- [x] Полный цикл команд жив (смоук: `MoveToCommand → … → CommandCompleteEvent` в логе, счётчики ненулевые); unit-тест эксклюзивности для новой группы по образцу пешечного. _(за 20 с при speed 50: 75 `CommandCompleteEvent`, 43 `Idle => BeingWorked`, 0 паник; в любой момент ровно один тег; после паузы состояние и тег сходятся. Тестов теперь 4: эксклюзивность и «два перехода в одном флаше» для pawn и commandable)_

**Риски:** найти места, где `state` меняется мимо `change_state` (grep по `state =`), до внедрения; двойная защита `ensure_state!` остаётся.

### B3. UI-текст: плоские маркеры, `&mut Text`, change detection

**Проблема, три слоя:**
1. Обновление панелей идёт рекурсивным обходом `Query<&Children>` от корня с запросом из 14 `Option<&Marker>` + 14-местным `Or<>` (`src/ui/pawn.rs:88-284`; клоны — `src/ui/farm.rs:116-235`, `src/ui/debug/tasks_queue.rs:57-118`). Рекурсия существует лишь потому, что target-Entity хранится в корне (`PawnUIMarker.pawn_id`), а маркеры текстовых нод его не знают.
2. Везде `TextUiWriter` + `*writer.text(entity, 0) = ..` (`simulation_state.rs:81-87`, `items_stock.rs:112-118`, `pawn.rs:225-265`, `debug/info.rs:89-95`, `debug/toggles.rs:187`), хотя весь текст проекта одно-секционный — `TextUiWriter` нужен только для multi-span.
3. Системы обновления пишут строки безусловно каждый тик — `Text` дёргается, relayout каждый кадр.

**Идиома примеров:** маркер на самой текстовой ноде + плоский `Query<&mut Text, With<Marker>>` / `Single<..>` (`examples/ui/text/text.rs:190-202`, `widgets/feathers_counter.rs:85-91`); обновление под `run_if(resource_changed::<T>)` (`feathers_counter.rs:34-37`).

**Что сделать (по коммиту на слой/панель):**

- [x] В маркеры текстовых нод положить target: `struct PawnStateTextUIMarker(Entity)` и т.д. — спавн-сайт (`render_pawn_ui`, `pawn.rs:287`) уже владеет `pawn_id`. _(один маркер с полем-перечислением вместо типа на поле — см. «Решения»)_
- [x] Системы обновления → плоские: `for (mut text, marker) in &mut q { let Ok(pawn) = pawns.get(marker.0) else { continue }; .. }`. Удалить рекурсивный хелпер и мега-запросы (~150 строк только в pawn.rs). Бонус: несколько одновременных панелей (hovered + selected) работают без спецлогики. _(рекурсия была в пяти файлах, не в трёх: pawn, farm, debug/tasks_queue, bed, carryable; мёртвая копия в storage.rs удалена)_
- [x] `TextUiWriter` → `Query<&mut Text>`/`Single<&mut Text, With<Marker>>` во всех перечисленных местах. _(+ `Text2dWriter` в `pawn/systems.rs`)_
- [x] Гейты: `run_if(resource_changed::<FoodStock>)` (`items_stock.rs:20-26`), `resource_changed::<TasksQueue>` (`debug/tasks_queue.rs:57`), `resource_changed::<AsyncQueueCounter>` (`debug/info.rs:89-95`); `update_toggle_buttons` (`toggles.rs:160-195`) — на `state_changed`-условия или перенести в Activate-наблюдатели; pawn/farm — `Changed<Pawn>`/`Changed<Farm>` на сущности-источнике. Дата-время в `simulation_state` меняется каждый тик — не гейтить. _(кроме `AsyncQueueCounter` и `Changed<Pawn>`/`Changed<Farm>` — оба не годятся, см. «Решения»)_
- [x] Попутно исправить опечатку `render_..._bunlde` → `..._bundle`, раз файлы всё равно трогаются; после — убрать пометку «match the typo» из bevy skill (`ui_development.md`). _(32 вхождения; секция skill переписана под новую схему маркеров)_

**Критерии:**

- [x] Панели pawn/farm/hovered/selected/items/speed показывают те же значения (визуальная проверка + BRP-подсчёт `Text`-нод); рекурсивных обходов `Children` в UI — 0; `TextUiWriter` — 0. _(живой смоук: панель пешки — все 14 полей, обновляются на ходу (`hunger: 93.48 → 84.59 → 75.70`); farm/bed/carryable/tile — те же значения; `TasksQueue: 5 → 0`, склад еды `20 → 16`, дата-время идёт; подсветка тумблера под `state_changed` переключается 0.102 ↔ 0.5)_

**Риски:** самый объёмный пункт фазы — резать по панели на коммит. `Changed<Pawn>` пропустит обновление, если значение меняется мимо `&mut Pawn` — проверить перед гейтингом.

### B4. Hover/pressed-подсветка debug-кнопок

**Проблема:** кнопки (`src/ui/debug/toggles.rs:123-158`, headless `bevy_ui_widgets::Button`) имеют только active/inactive-цвет по состоянию — ни hover, ни pressed.

**Справка по API:** `examples/ui/widgets/standard_widgets.rs:192-220,270-302` — вставить `bevy::picking::hover::Hovered::default()` в бандл кнопки; красить по `Changed<Hovered>` + `Has<Pressed>` (`bevy::ui::Pressed`), снятие pressed ловить `RemovedComponents<Pressed>` либо наблюдателями `On<Add/Remove, Pressed>` (`standard_widgets_observers.rs:25-29`).

**Что сделать:**

- [x] `Hovered::default()` в бандл; в `update_toggle_buttons` подмешивать hover/pressed к выбранному цвету. _(подмешивается белым через `lighten_color`: +0.12 на hover, +0.24 на pressed — работает и поверх активного зелёного, и поверх неактивного тёмного)_
- [x] Дополнительно: run condition системы расширен на `Changed<Hovered>`/`Added<Pressed>`/`any_component_removed::<Pressed>` — иначе гейт по `state_changed` (из B3) съедал бы подсветку.

**Критерии:**

- [x] Кнопка визуально реагирует на наведение и нажатие; active/inactive-логика не сломана. _(BRP: активная кнопка (0.16, 0.50, 0.20) → hover (0.28, 0.62, 0.32) → pressed (0.40, 0.74, 0.44); после отпускания состояние переключилось, и подсветка легла уже на неактивный цвет (0.21, 0.22, 0.23), увод курсора вернул (0.094, 0.102, 0.110))_

### B5. Debug-состояния → `SubStates`

**Проблема:** `DebugGridState`, `DebugMovepathState`, `DebugNavmeshState`, noise-состояния — независимые корневые `States`, осмысленные только в `Playing`; `DebugNavmeshState` принудительно выставляется замыканием в `OnExit(AppState::Loading)` (`navmesh.rs:23-31`).

**Справка по API:** `examples/state/sub_states.rs:22-33` — `#[derive(SubStates)] #[source(AppState = AppState::Playing)]`; sub-state существует, только пока источник совпадает; начальное значение — через `Default`/`SubStates::should_exist`.

**Что сделать:**

- [x] Перевести четыре состояния на `SubStates`; init-замыкания из `OnExit(Loading)` заменить дефолтом, читающим `config().debug.*`. _(grid и navmesh — через `impl Default`; noise — через `OnEnter(Playing)`, см. «Решения»)_
- [x] Делать после B1: `OnEnter`-системы sub-state сработают при его создании (вход в Playing) — «навмеш включён с конфига» получается бесплатно.
- [x] Заодно: из run condition'ов слоёв убран лишний `in_state(AppState::Playing)` — вне `Playing` sub-state не существует, и `in_state` по нему даёт false.

**Критерии:**

- [x] Тумблеры работают; включённый в конфиге навмеш появляется при входе в Playing; вне Playing debug-состояний не существует. _(смоук с `is_grid/is_navmesh: true`, `noise_state: HeightNoise`: на старте 250 404 `Mesh2d` (слой навмеша построен без init-системы), все четыре кнопки подсвечены активными, подпись «noise: height»; цикл noise кнопкой height→humidity→props→hidden, навмеш off→on возвращает 250 403 `Mesh2d`; 0 паник)_

**Риски:** низкая срочность — текущий код работает; чистая идиоматика.

---

## Фаза C — крупное / опциональное

### C1. Движение в `FixedUpdate` с интерполяцией `Transform`

**Проблема:** движение — в `Update` с `time.delta_secs()` (`src/movable/mod.rs:12-15`, `src/movable/systems.rs:13-59`), геймплейные тики — в `FixedUpdate`. При высоком time_scale пешка проходит несколько тайлов за один кадр, а синхронизация occupancy фиксирует только start/end тайл кадра (`systems.rs:37-44`) — промежуточные тайлы проскакиваются (туннелинг индекса занятости). На обычных скоростях бага нет.

**Справка по API:** канонический паттерн — `examples/movement/physics_in_fixed_timestep.rs`: сим-позиция (`PhysicalTranslation`/`PreviousPhysicalTranslation`) двигается в `FixedUpdate`; визуальный `Transform` лерпится по `Time<Fixed>::overstep_fraction()` в `RunFixedMainLoopSystems::AfterFixedMainLoop`; накопление ввода — в `BeforeFixedMainLoop`. Согласуется с доктриной времени в AGENTS.md.

**Что сделать:**

- [x] Компоненты сим-позиции на движимых сущностях; `move_moving_entities` → `FixedUpdate` (делта — `Res<Time>`, там это `Time<Fixed>`). _(`SimPosition`/`PreviousSimPosition`, требуются `Movable`, инициализируются из `Transform` наблюдателем `On<Add, Movable>`)_
- [x] Обход waypoint'ов пошагово внутри fixed-тика — occupancy обновляется на каждом пересечении тайла, а не раз в кадр; рекурсивная обработка overshoot (`systems.rs:105-121`) переезжает в fixed-шаг. _(рекурсия заменена циклом; пересечённые тайлы копятся в `crossed_tiles` и целиком уходят в `OccupationChangeEvent`)_
- [x] Интерполяционная система в `RunFixedMainLoopSystems::AfterFixedMainLoop` пишет `Transform` — визуально гладко при любом FPS/шаге.
- [x] Проверить `MovableReachedDestinationEvent` (сейчас триггерится из Update-системы) — момент срабатывания сместится на fixed-тик. _(смещается; на пропускную способность цикла команд это не влияет — замер ниже)_

**Критерии:**

- [x] На time_scale ×100+ occupancy не пропускает тайлы (лог/debug-оверлей навмеша); на обычной скорости движение визуально не дёргается; тесты движения зелёные. _(интеграционный тест `tests/movable.rs`: пешка проходит 4 тайла за один фиксированный шаг, каждый тайл отмечен в `OccupationChangeEvent`; A/B — при возврате к старой схеме «первый+последний тайл» тест падает с «tile 1 was skipped, reported: [(0,0), (4,0)]». Живой прогон: при движении `Transform` отстаёт от `SimPosition` на доли пикселя, на остановке совпадает точно; за 20 с при speed 50 — 80 `CommandCompleteEvent` / 45 `Idle => BeingWorked` против 75/43 до C1; после прогона на speed 300 оккупация тайла пешки корректна (панель показывает `Pawn`); 0 паник)_

**Риски:** самый инвазивный пункт — затрагивает movable, navigation-occupancy и события достижения цели. Делать отдельным экспериментом со сравнением до/после, как TilemapChunk в прошлом цикле.

### C2. Атлас для текстур деревьев — ОТМЕНЕНО

**Решение пользователя (27.07.2026): не делать.** Ниже — исходная постановка, для истории.

#### (архив)

**Проблема:** 24 отдельных поля `Handle<Image>` (`src/assets.rs:97-154`), массив хэндлов собирается вручную (`src/map/systems.rs:118-143`); каждая уникальная текстура — отдельный bind group, батчинг спрайтов деревьев рвётся.

**Справка по API:** `examples/2d/texture_atlas.rs:217-248` — `asset_server.load_folder("sprites/tree")` + `TextureAtlasBuilder` в startup-системе; спавн через `Sprite::from_atlas_image(atlas_texture, sources.handle(layout, &handle))`; аспекты читаются из rect'ов `TextureAtlasSources` вместо констант.

**Что сделать:**

- [ ] Startup-система строит атлас из папки; поле-на-файл в tree-ассетах и ручной массив — удалить.
- [ ] Спавн деревьев через `from_atlas_image`; хардкоженные аспекты → из rect'ов.

**Критерии:**

- [ ] Деревья визуально идентичны; в `assets.rs` нет 24 полей; (опционально) draw calls по деревьям — 1 (замер).

### C3. Diagnostics API: pathfinding-метрики, счётчик сущностей

**Проблема:** `AsyncQueueCounter(Arc<AtomicI32>)` (`src/async_queue.rs:11-32`) декрементится внутри самой future (`:47-51`) — из-за этого `PathfindingTask` вынужден быть `Vec<Task>` (обоснование — комментарий `src/navigation/components/mod.rs:17-22`: непоплленный дропнутый таск утёк бы в счётчике). Отображение — bespoke-заголовок в debug-панели (`src/ui/debug/info.rs:89-99`). Тайминга pathfinding нет вовсе.

**Справка по API:** `examples/diagnostics/custom_diagnostic.rs` — `app.register_diagnostic(Diagnostic::new(PATH).with_suffix(..))`, измерение через параметр `mut diagnostics: Diagnostics` → `add_measurement(&PATH, || value)`, чтение — `Res<DiagnosticsStore>`; история и сглаживание бесплатно. Плагины: `EntityCountDiagnosticsPlugin`, `FrameTimeDiagnosticsPlugin`. `LogDiagnosticsPlugin` НЕ включать по умолчанию — спамит trace-лог, по которому грепает live-app-цикл.

**Что сделать:**

- [x] Диагностика `pathfinding/in_flight`: система суммирует длины `PathfindingTask`-векторов — счётчик становится производным; атомик и его протаскивание в future удаляются. Заодно пересмотреть, нужен ли Vec: дроп `Task` отменяет таск, утечки счётчика больше нет. _(Vec убран — один таск на сущность)_
- [x] Диагностика `pathfinding/duration_ms`: `Instant::now()` в async-блоке (`src/movable/components.rs:103-111`), elapsed в `PathfindingResult`, `add_measurement` в поллинг-системе.
- [x] `EntityCountDiagnosticsPlugin` (+`FrameTimeDiagnosticsPlugin` при желании) за `#[cfg(feature = "debug_ui")]` — дешёвый детектор утечек сущностей для симуляции. _(FrameTime не добавлял: FPS уже показывает Metal HUD, см. комментарий в `main.rs`)_
- [x] Debug-панель читает `Res<DiagnosticsStore>` вместо `AsyncQueueCounter`; ресурс удалить. _(вместе с ним удалён весь модуль `async_queue`; правки в AGENTS.md и bevy skill)_

**Критерии:**

- [x] В debug-панели видны in-flight/duration/entity count; `AsyncQueueCounter` удалён; смоук — pathfinding работает. _(заголовок панели: «pathfinding: 0 in flight, 0.02 ms avg / entities: 39875»; за прогон 20 `MovableReachedDestinationEvent`, 21 `CommandCompleteEvent`, 0 паник; `grep AsyncQueue src/` — 0)_

### C4. Тайлсет одним stacked-PNG через `ImageArrayLayout` — ОТМЕНЕНО

**Решение пользователя (27.07.2026): не делать.** Ниже — исходная постановка, для истории.

#### (архив)

**Проблема:** `src/map/tileset.rs:21-116` — 9 отдельных PNG, ручная нормализация смешанных форматов (8-бит sRGB / 16-бит linear, включая ручное linear→sRGB) и побайтовая сборка array texture (~95 строк), плюс ordering-зависимость `OnExit(Loading)` в `src/map/mod.rs:17-19`.

**Справка по API:** `examples/2d/tilemap_chunk.rs:48-55` — `assets.load_builder().with_settings(|s: &mut ImageLoaderSettings| s.array_layout = Some(ImageArrayLayout::RowCount { rows: N })).load(..)` — один вертикально-стековый PNG становится слоистой array texture на этапе загрузки.

**Что сделать:**

- [ ] Пересобрать 9 тайловых PNG в один вертикальный rgba8-стек (скриптом, скрипт закоммитить; порядок слоёв = `TileKind as u16`).
- [ ] Загрузка через `load_builder` + `ImageArrayLayout::RowCount { rows: 9 }`; `build_tileset`/`rgba8_data`/`linear_to_srgb_byte` удалить; ordering-зависимость уходит.

**Критерии:**

- [ ] Карта визуально идентична (внимание на цвета — прошлый цикл ловил гамму на 16-битных исходниках, см. решение 2.3); `tileset.rs` сведён к загрузке.

**Риски:** правка ассет-пайплайна; исходные PNG сохранить, чтобы тайлы оставались редактируемыми по отдельности.

### C5. `bevy_pancam` → встроенный `PanCamera` — ЗАКРЫТ, остаёмся на pancam

**Контекст:** в 0.19 появился первопартийный `bevy::camera_controller::pan_camera::{PanCamera, PanCameraPlugin}` (пан клавишами/мышью, зум колесом, `min_zoom`/`max_zoom`; проверено в `crates/bevy_camera_controller/src/pan_camera.rs`). Проект использует `bevy_pancam` (`src/camera.rs:2-3,47-59`). Память проекта: пин `bevy_egui = 0.40` частично держится на совместимости с pancam — замена снимает одно ограничение на апгрейд egui.

**Против:** встроенный `MousePanSettings` поддерживает одну кнопку пана (в проекте Left+Middle) и не знает про egui (у pancam есть egui-фича). Своя машинерия `EguiWantsFocus` (`src/input.rs:47-60`) может гейтить `enabled`-флаг контроллера.

**Что сделать (если решено):**

- [x] Прототип: `PanCameraPlugin` + маппинг текущих настроек (grab buttons → что возможно, move keys, min/max scale ↔ `min_zoom`/`max_zoom`).
- [x] Гейт по egui через `enabled`-флаг из `EguiWantsFocus`.
- [x] Если однокнопочный пан неприемлем — закрыть пункт как «проверено, остаёмся на pancam» с записью здесь.

**Критерии:**

- [x] Управление камерой не хуже текущего и `bevy_pancam` удалён из Cargo.toml — **либо пункт закрыт с обоснованием**. → закрыт с обоснованием, прототип откачен, см. «Решения».

### C6. Автоматический BRP-интеграционный смоук-тест (опционально)

**Контекст:** `examples/remote/integration_test.rs` показывает полный цикл «внешний процесс ↔ живое приложение»: ожидание события через `world.observe+watch` (SSE), скриншот через спавн `Screenshot`-сущности, синтетический клик через `world.write_message` + `WindowEvent` (CursorMoved/Pressed/Released → настоящий `Pointer<Click>`, т.е. можно нажимать реальные debug-кнопки). Приёмы задокументированы в live-app skill (§7). Сейчас смоук — ручной цикл по skill'у.

**Что сделать (если решено):**

- [x] Тест в `tests/` с `#[ignore]` (или отдельный example) на `bevy::remote::BrpRequest` + `ureq`: запустить игру, дождаться `Playing`, прогнать текущий смоук-чеклист (счётчики сущностей, цикл задач по логу/BRP, клик по кнопке навмеша + проверка появления слоя), убить процесс. _(без `ureq`: JSON-RPC поверх `std::net::TcpStream`, из зависимостей добавлен только dev-`serde_json`; процесс поднимается из `CARGO_BIN_EXE_zxc`, убивается через `Drop`)_
- [x] Не гонять в CI по умолчанию (нужно окно/GPU) — ручной запуск одной командой.

**Критерии:**

- [x] Один вызов `cargo test --test brp_smoke -- --ignored` заменяет ручной пост-рефакторный смоук. _(таймлайн прогона: BRP 1.3 с → Playing 0.3 с → мир «1 пешка, 4 грядки, 1 кровать, 2 предмета» → команда у пешки → движение → тумблер навмеша `Mesh2d` 403 → 250403 → 403; всего ~3 с)_

---

## Фаза D — по итогам ревью 27.07.2026

Каждый пункт — отдельным коммитом, верификация из AGENTS.md после каждого.

### D1. Протухшие и неверные комментарии

- [x] «the on_add hook of the new tag removes the old one» ×4 (`src/pawn/components.rs:94`, `src/commandable/components.rs:269`, `src/workable/components.rs:97`, `src/structure/farm/components.rs:56`) — хук удалён в 50c2616, сиблингов снимает `Tag::set` одним батчем.
- [x] Обоснования снятия гейтов (A3) ссылаются на потерю событий из `OnExit(Loading)` — это ложная посылка: в 0.19 `State<S>` подменяется в `DependentTransitions` **до** `ExitSchedules`, т.е. во время `OnExit(Loading)` уже `in_state(Playing)` == true. Переписать на верное обоснование (учёт мира должен работать в любом состоянии; событие может прийти в любой момент, в т.ч. по BRP): `src/tasks_queue.rs`, `src/carryable/mod.rs`, `src/structure/farm/mod.rs`.

### D2. Мёртвые UI-маркеры

После B3-рефакторинга spawn-only и никем не читаются:

- [x] `render_entity_component_node_bundle::<T>()` → без дженерика, вернуть голый `Node`; удалить `PawnComponentUIMarker`, `MovableComponentUIMarker`, `RestableComponentUIMarker`, `FeedableComponentUIMarker`, `CommandableComponentUIMarker`, `FarmComponentUIMarker`, `WorkableComponentUIMarker`, `BedComponentUIMarker`, `CarryableComponentUIMarker`, `StorageComponentUIMarker`, `TileComponentUIMarker`.
- [x] `property_text_bundle::<T>` → без дженерика; удалить `TileTextUIMarker`. Корневые `*UIMarker` (несущие entity) оставить — инспектор/BRP.
- [x] `UiStoragePlugin` — пустая оболочка с закомментированным телом: удалить плагин и комментарии, `render_storage_ui` оставить.
- [x] `DebugNavmeshTile` (`navmesh.rs:27`) и `DebugNoise` (`noise/components.rs:4`) — spawn-only, удалить.
- [x] `workable_*_text` в `src/ui/farm.rs` — `pub` без внешних потребителей → приватные; заодно снести закомментированный `bg_color` в `src/ui/mod.rs`.

### D3. Оккупация: windows(2) → первый/последний

`move_moving_entities` (`src/movable/systems.rs:59-72`) гоняет по паре remove/add на каждый промежуточный тайл внутри одного write-лока — нетто-эффект равен `remove(первый)` + `add(последний)`, промежуточные состояния никому не видны (слушателям их несёт `OccupationChangeEvent`). Упростить до двух операций.

### D4. `SimPosition` вместо `Transform` в сим-логике

После C1 `Transform` — производная визуальная позиция (отстаёт до одного фиксированного шага). Решение C1 «читатели остаются на Transform» пересмотрено для мест, где от позиции зависит **тайловая** логика: на границе тайла отставание меняет результат (`pick_up_item` сравнивает тайл пешки с тайлом предмета — ложный interrupt; `move_to` строит путь от тайла, где пешки уже нет).

- [x] `move_to_command.rs` — стартовый тайл пути.
- [x] `pick_up_item_command.rs` — тайл пешки при подборе.
- [x] `to_rest_command.rs` — текущий тайл пешки (сон на земле).
- [x] `drop_carried_item_command.rs` ×2 — тайл сброса предмета.
- [x] UI/AI-читатели чужих позиций (кровати, грядки, склады — статичны) не трогать.

### D5. Смерть пешки: выронить переносимое

Сейчас `on_pawn_death` освобождает кровать, но `Carrying` остаётся: у предмета нет `Transform`/`Mesh2d`, из `FoodStock` он вычтен при подборе — еда утекает из экономики навсегда (пешки не despawn'ятся). **Решение пользователя (27.07.2026): в момент смерти всё из инвентаря вываливается на землю.**

- [x] Наблюдатель `On<PawnDeathEvent>` в `carryable` (без гейта — учёт мира): для каждого предмета из `Carrying` — `Carryable::drop_off` на тайл `SimPosition` пешки; `drop_off` сам решает «положить или слить в кучу» и возвращает еду в `FoodStock`. _(despawn'нутый предмет в живом `Carrying` — паника, та же граница инварианта, что в `drop_carried_item_command`)_
- [x] Тест: после смерти несущей пешки предмет снова в мире (меш/оккупация) и еда вернулась в `FoodStock`. _(`tests/carryable.rs`, плюс проверка разрыва `CarriedBy`/`Carrying`)_

### D6. `pathfinding/duration_ms` без ожидания лока

`started_at` берётся до `navmesh.read()` (`src/movable/components.rs:118`), т.е. метрика включает ожидание RwLock, а док `PathfindingResult.duration` обещает «сколько занял сам поиск». Брать `Instant` после захвата лока. — **сделано**

### D7. Синхронизация `MapGeneratorConfig` с `RootConfig`

`src/map/mod.rs:14` вставляет клон `config().map_generator`; `on_root_config_changed` пересчитывает снапшот, но клон не трогает — BRP-правка `RootConfig.map_generator` ничего не меняет, вопреки заявке c13396d. Синхронизировать клон при изменении `RootConfig` (источник истины — `RootConfig`; локальные правки из noise-UI при этом перезаписываются — задокументировать). — **сделано**: клон обновляется прямо в `on_root_config_changed` через `set_if_neq` (ресурс опционален — в тестах его может не быть); тест в `tests/config.rs`.

### Заметки ревью (не задачи)

- Ручная reflect-регистрация (6f813cc) **нужна** для BRP/`world.list_components`, что бы ни обещал `reflect_auto_register` (0809721 удалял её ошибочно — BRP возвращал пустые мапы). Не удалять «как избыточную» при будущих чистках; задокументировано в `src/macros.rs`.
- `FallbackErrorHandler(warn)` глобален — осознанное решение A5; граница «сущность исчезла → `?`, нарушенный инвариант → panic» описана там же.
- Счётчик пешек в панели показывает 0 до первого анпауза (панели живут в `FixedUpdate`, старт с `is_paused: true`) — предсуществующее, косметика.
- Навмеш-слой — статичный снимок на момент включения (изменения проходимости не отражает до перевключения) — предсуществующее.
- SubStates дебаг-слоёв сбросятся к конфигу при повторном входе в `Playing` — сегодня недостижимо (`Loading → Playing` односторонний).
- `bevy_dev_tools` в Cargo.toml обслуживает только закомментированный FPS-оверлей — решить при следующем пересмотре фич (раскомментировать или снести вместе с фичей).

---

## Порядок и зависимости

- Фаза A — в любом порядке, все пункты независимы; A1 и A6 трогают один файл (`input.rs`) — удобно подряд.
- B1 → B5 (SubStates после переезда на OnEnter/OnExit, чтобы не переписывать дважды).
- B3 — резать по панели на коммит; B4 можно внутри B3 (тот же файл toggles.rs).
- C1 — изолированным экспериментом со сравнением до/после.
- C3 удобно после A2 (оба трогают поллинг-систему pathfinding).
- C4 независим; C5, C6 — по желанию.

## Прогресс

- [x] A1 HoverMap-guard мирового ввода
- [x] A2 `check_ready`
- [x] A3 Гейты наблюдателей
- [~] A4 Мёртвый pathfinding-путь — отменено, синхронный путь оставлен
- [x] A5 Паника в ai.rs
- [x] A6 `viewport_to_world_2d`
- [x] A7 `close_on_esc` run condition (Esc — за ручной проверкой)
- [x] B1 `StateChangeEvent` → OnEnter/OnExit
- [x] B2 State-теги Commandable (+ починка `exclusive_state_tags!`)
- [x] B3 UI-текст: маркеры/Text/change detection
- [x] B4 Hover/pressed на кнопках
- [x] B5 SubStates
- [x] C1 Движение в FixedUpdate
- [~] C2 Атлас деревьев — отменено
- [x] C3 Diagnostics API
- [~] C4 Тайлсет stacked-PNG — отменено
- [~] C5 PanCamera — проверено прототипом, остаёмся на bevy_pancam
- [x] C6 BRP-смоук-тест
- [x] D1 Протухшие комментарии
- [x] D2 Мёртвые UI-маркеры
- [x] D3 Оккупация первый/последний
- [x] D4 SimPosition в сим-логике
- [x] D5 Смерть пешки роняет инвентарь
- [x] D6 duration без лока
- [x] D7 Синхронизация MapGeneratorConfig

## Решения

- **A1.** Гейт живёт прямо в `mouse_input` (не run condition) — потребитель один.
  `HoverMap` наполняется только UI-picking-бэкендом (sprite picking выключен), фильтр
  `With<Node>` оставлен как страховка на будущее. egui-гейт не тронут: это другой стек.
  Побочный эффект: пока курсор над панелью, `HoveredGridTile` замирает на последнем
  мировом тайле — hover-панель просто не обновляется, что и требовалось.
- **A2.** `check_ready(task)` — ровно та же семантика «поллим, забираем результат, если готов»,
  но без `block_on`; `retain_mut` не тронут. Смоук на движение делался по
  `MovableReachedDestinationEvent` в логе: переходы `Movable` через `log_state_change!` не идут,
  так что состояния движения в логе не видно — считать надо события.
- **A1-fix (регрессия).** Первая версия гейта блокировала мировой ввод по любому `Node`
  в `HoverMap` — и ловила информационные панели. Панель hovered/selected разворачивается
  из левого нижнего угла и вырастает **под курсор**, как только под ним оказалась пешка/
  кровать/склад: панель попадала в `HoverMap`, гейт глушил hover и клик, панель замирала.
  Починка: `UiPickingSettings { require_markers: true }` (`InputPlugin`) + `UiPickingCamera`
  на камере + `Pickable::default()` на панели debug-тумблеров и её кнопках. Теперь в
  пикинге (а значит и в `HoverMap`) участвует только интерактивный UI; информационные
  панели прозрачны и для курсора, и для гейта. Новый интерактивный виджет обязан
  получить `Pickable` — иначе он не получит `Activate`.
- **A3.** Гейт снят с 6 наблюдателей, ведущих учёт мира: `on_schedule_task` (TasksQueue),
  `on_spawn_carryable` (FoodStock + оккупация + спавн), `on_store_carryable` (TasksQueue),
  `on_merge_carryable` (оккупация + despawn), `on_food_consumed` (оккупация + despawn),
  `on_farm_state_change` (TasksQueue). Два из них реально триггерятся из `OnExit(Loading)`
  (`spawn_initial_items` → `SpawnCarryableEvent` → `StoreCarryableEvent`), т.е. работали
  только за счёт порядка флашей. Остальные ~28 гейтов оставлены осознанно: командные
  (`commandable/*`), вводные (`on_click_stage0/1`, UI hover/select) и презентационные
  (`on_pawn_entity_state_change` — подпись над пешкой) события вне `Playing` не рождаются,
  а если родятся — потеря безвредна, тогда как выполнение вне Playing вредно.
- **A5.** Ключевая находка: в 0.19 `FallbackErrorHandler` по умолчанию — `match_severity`,
  а `impl From<E> for BevyError` ставит `Severity::Panic`. То есть перевод системы на
  `-> Result` + `?` **без** настройки обработчика превратил бы мягкий `warn!` в панику —
  ровно наоборот задуманному. Поэтому сперва `FallbackErrorHandler(bevy::ecs::error::warn)`
  в `main.rs`, потом конверсия. Граница: «сущность исчезла» → `?`; нарушенный инвариант
  (`Carrying` указывает на despawn'нутый предмет, workable завершил работу не из
  `BeingWorked`, рассинхрон `AvailableBeds`) остаётся паникой — это баг, а не состояние мира.
  Пропавший предмет в pick_up/drop_carried — не выход, а `interrupt_commandable_commands_queue!`.
- **A6.** Курсор→мир считается один раз; ветки hover и click берут общий `grid_tile`.
  Ранний выход обычным `let ... else`, а не `?`: курсор вне окна — штатная ситуация,
  через `?` она бы сыпала warn каждый кадр (после A5 обработчик логирует).
  Заметка по BRP-смоуку: синтетический `WindowEvent::CursorMoved` **не** двигает
  `Window::cursor_position` (её пишет только winit из реальных событий) — курсор
  для теста ставится через `world.mutate_components` по пути
  `.internal.physical_cursor_position` (физические пиксели). Синтетический клик
  при неактивном окне не проходит: `ButtonInput` сбрасывается при потере фокуса.
- **A7.** Проверка Esc уехала в run condition, из тела ушли `Res<ButtonInput<KeyCode>>`
  и флаг `is_quiting`; проверка фокуса окна осталась (Esc в неактивном окне игру не
  закрывает). Дамп пешек/грядок нетронут — но теперь два тяжёлых запроса выполняются
  не каждый кадр, а раз на нажатие. Смоук делался при параллельной правке репозитория
  пользователем, поэтому проверка выхода по Esc — ручная.
- **B1.** Init-замыкания в `OnExit(Loading)` оставлены (только `NextState::set`, без триггера):
  `insert_state(Visible)` не годится — `OnEnter` сработал бы на старте, когда `ArcNavmesh`
  и `TileGrid` ещё не существуют. Отложенный `set` переносит `OnEnter` на следующий
  `StateTransition`, когда карта уже построена. Для noise хватило одной системы на три
  `OnEnter`: `internal_apply_state_transition` подменяет `State<S>` **до** запуска
  `OnExit`/`OnEnter`, так что в `OnEnter(X)` ресурс уже равен X.
  Приём для смоука: `world.trigger_event` с `bevy_ui_widgets::Activate` и entity кнопки
  дёргает наблюдатель тумблера напрямую — не нужен ни фокус окна, ни синтетический ввод.
- **B2.** Посылка задачи («hook-based `exclusive_state_tags!` доказанно надёжен, пометка
  „unreliable“ устарела») оказалась **неверной**. Хук получает только `DeferredWorld`,
  поэтому удаление сиблингов уходит в очередь команд и применяется **после** более
  поздней вставки — свежий тег сносится. Живой смоук с включённым фильтром показал
  ровно это: `Commandable.state = Idle`, а на сущности висит `PendingExecutionTag`,
  оба потребителя мимо (`ai_idle_pawns` ждёт idle-тег, `process_pending_commands`
  отсекается `continue_unless!`) → пешка встала навсегда. Починка: хук убран,
  эксклюзивность делает сгенерированный `Tag::set(commands, entity)` —
  `remove::<(сиблинги)>().insert(Self)` одним батчем, порядок сохраняется при любом
  числе переходов за кадр. Все четыре группы (pawn/commandable/workable/farm) ходят
  через `set`. Расхождение «состояние ↔ тег» на один кадр остаётся by design (поле
  меняется сразу, тег — на флаше), поэтому guard-макросы `ensure_state!`/`continue_unless!`
  оставлены как вторая линия.
- **B3.** Резалось на 4 коммита (pawn / farm / остальные панели + `TextUiWriter` / гейты
  и опечатка). Три решения против буквы ТЗ:
  1. **Один маркер с полем-перечислением**, а не тип-маркер на каждое значение: несколько
     `Query<(&mut Text, &MarkerX)>` в одной системе Bevy считает конфликтующими по `Text`
     (он не доказывает, что маркеры не встретятся на одной сущности), и потребовались бы
     попарные `Without<>` — при 14 полях это комбинаторика.
  2. **`set_if_neq` вместо `Changed<Pawn>`/`Changed<Farm>`**: `Carrying` — компонент
     отношения, при удалении `Changed` не срабатывает, и «отдал последний предмет»
     потерялось бы. Дорогая часть — не `format!`, а мутация `Text` (relayout), её
     `set_if_neq` и снимает.
  3. **`AsyncQueueCounter` не гейтится** `resource_changed`: внутри `Arc<AtomicI32>`,
     мутация идёт мимо `ResMut`, условие не сработает никогда. Ресурс всё равно уходит
     в C3, там и решится.
  Гейты, которые встали: `resource_changed::<TasksQueue>`, `resource_changed::<FoodStock>`,
  `state_changed::<Debug*State>` (через `.or_else`, `.or` в 0.19 deprecated) на подсветку
  кнопок.
- **B4.** Подсветка — подмешивание белого (`lighten_color`), а не отдельная палитра:
  цвет кнопки зависит от active/inactive, и две готовые пары цветов пришлось бы держать
  синхронно. Важный побочный эффект B3: гейт `state_changed` на `update_toggle_buttons`
  делал подсветку мёртвой — в run condition добавлены `any_match_filter::<(Or<(Changed<Hovered>,
  Added<Pressed>)>, With<DebugToggleButton>)>` и `any_component_removed::<Pressed>`
  (удаление компонента `Changed` не ловит).
- **B5.** Начальное значение sub-state берётся из его `Default` (так работает
  `should_exist` у derive), поэтому у `DebugGridState`/`DebugNavmeshState` появился
  ручной `impl Default`, читающий `config().debug.*` — init-системы в `OnExit(Loading)`
  удалены. Исключение — `DebugNoiseState`: это тип **из конфига**, и `Default`, читающий
  `config()`, замкнул бы конфиг на себя (плюс сломался бы, если кто-то добавит к полю
  `#[serde(default)]`). Для него дефолт остался `Hidden`, а значение из конфига ставится
  системой на `OnEnter(AppState::Playing)`. Порядок безопасен: карта строится в
  `OnExit(Loading)`, то есть до создания sub-state, поэтому `spawn_navmesh_tiles`
  видит уже заполненный навмеш (проверено: 250 000 тайлов слоя на старте).
- **C3.** Модуль `async_queue` удалён целиком: после того как счётчик стал производным
  (`Diagnostics`-система считает живые `PathfindingTask`), от него оставался только
  однострочный хелпер над `AsyncComputeTaskPool`. Заодно ушёл `Vec<Task>` в
  `PathfindingTask` — он существовал ровно потому, что непоплленный дропнутый таск
  утёк бы в счётчике (об этом был комментарий в коде); теперь новый запрос вытесняет
  старый, а дроп `Task` его отменяет. Поллинг-система заодно распрямилась: вместо
  `retain_mut` с вложенными ветками — линейные `let ... else`.
- **C1.** Источник истины для движения — `SimPosition`; `Transform` стал производным и
  пишется только интерполяцией. Побочный эффект, который вылез на живом прогоне и был
  починен: снимок `PreviousSimPosition` нужно делать **для всех** сущностей с сим-позицией
  каждый фиксированный шаг, а не только для движущихся, — иначе у остановившейся пешки
  предыдущая позиция протухает и `Transform` дрожит вокруг цели с каждым новым
  `overstep_fraction`. Отдельная система `snapshot_previous_sim_positions` перед движением.
  Читатели позиции (AI, команды, UI) оставлены на `Transform`: отставание — максимум один
  фиксированный шаг виртуального времени (при speed 96 px/s это ~1.5 px против тайла в 32 px).
  *Пересмотрено в D4:* тайловая логика команд (move_to, pick_up_item, to_rest,
  drop_carried_item) переведена на `SimPosition` — на границе тайла даже 1.5 px меняют
  результат сравнения тайлов; UI и AI-читатели чужих (статичных) позиций остались на `Transform`.
- **C5.** Прототип собран и проверен вживую (drag-пан, зум колесом, гейт по egui через
  `PanCamera::enabled`, `bevy_pancam` выкинут из Cargo.toml), затем **откачен**. Три причины:
  1. **Зум линейный** (`zoom_factor -= scroll * zoom_speed`), у pancam — мультипликативный
     (`proj.scale *= 1. - delta`). С текущим диапазоном 0.1…20 путь от 1.25 до максимума —
     ~190 щелчков колеса против ~30. Подкрутка `zoom_speed` не спасает: шаг, приемлемый
     при отдалении, у приближения перепрыгивает через весь диапазон.
  2. **Нет зума к курсору.** pancam удерживает мировую точку под курсором (`zoom_to_cursor`,
     lib.rs:186-192), встроенный зумит в центр вьюпорта. На карте 500×500 это заметно.
  3. **Пан одной кнопкой** (`MousePanSettings.button`), сейчас Left+Middle.

  Плюс главный мотив отпадает: пин `bevy_egui = 0.40` держит не только pancam, но и
  `bevy-inspector-egui 0.37` (обе зависимости в Cargo.lock), так что удаление pancam
  апгрейд egui не разблокирует.

  Проверено при этом, что встроенный контроллер работоспособен: drag сдвинул камеру
  (0,0) → (-200, 25), колесо меняло `Transform::scale` 1.25 → 0.95, мировой клик
  продолжал выдавать `ClickStage0Event`. Если однокнопочный пан и зум в центр когда-нибудь
  станут приемлемы — переезд занимает ~40 строк, вместе с гейтом по egui.
- **C6.** `ureq` из постановки не понадобился: BRP — это JSON-RPC по HTTP на localhost,
  запрос пишется в `std::net::TcpStream` руками (единственная тонкость — ответ приходит
  `transfer-encoding: chunked`, тело собирается из кусков). Из зависимостей добавлен
  только dev-`serde_json`. Бинарь берётся из `CARGO_BIN_EXE_zxc` — cargo собирает его сам,
  вызывать `cargo run` из теста не нужно; процесс убивается в `Drop`, даже если ассерт упал.
  Ожидания событийные (опрос раз в 250 мс до условия), поэтому весь смоук проходит за ~3 с,
  а не за фиксированные «подождать 25 секунд», как в ручном цикле. Кнопка тумблера ищется
  по текстовой подписи, а не по позиции в ряду.
