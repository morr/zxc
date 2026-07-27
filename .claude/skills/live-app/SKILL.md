---
name: live-app
description: Use when a change has to be verified in the actually running app, not just by cargo test — launching the Bevy app in the background, querying and driving the live world over Bevy Remote Protocol with the bundled `brp` CLI, reading its trace log, and shutting it down. Covers the post-refactor smoke-test loop.
---

# Running the app and inspecting it live

`main.rs` registers `RemotePlugin` + `RemoteHttpPlugin`, so every run exposes a
JSON-RPC 2.0 endpoint on `http://127.0.0.1:15702/`. Combined with the trace-level
log on stdout, that is enough to verify behaviour without touching the window.

**Talk to it through `scripts/brp`, never through raw `curl`.** The script is the
whole point of this skill: it resolves short type names, aggregates results,
sends synthetic input on every channel Bevy needs, and turns every failure into
one readable line. Hand-rolled `curl … | python3 -c "…json.load…"` pipelines
were the single largest source of wasted turns in past sessions — a dead app
produced a twenty-line traceback that hid the actual reason.

## When to use this

- After a refactor that compiles and passes tests but could break at runtime
  (observer/event migrations, state-tag hooks, plugin registration, UI spawns).
- To confirm entities actually get spawned / states actually transition.
- To inspect real values of components and resources, or to drive the app:
  trigger events, mutate config, click UI, move a pawn.

Do **not** boot the app for something a unit test in `tests/` already covers.

## 1. Launch

```
Bash(command: "cargo run 2>&1", run_in_background: true)
```

- **Always background.** Foreground blocks until the window is closed.
- The tool reply gives the output file:
  `/private/tmp/claude-501/<project-slug>/<session>/tasks/<task_id>.output`.
  Everything log-based below greps that file — save the path.
- `2>&1` matters: Bevy logs to stderr.
- Warm build → window in ~5 s. Cold / dependency change → 3–6 min; poll the
  output file instead of guessing.
- **One instance at a time.** A second process cannot bind 15702 and its BRP
  calls silently answer from the *old* process. Stop the previous task first.

## 2. Waiting

Foreground `sleep` is blocked by the harness. Use:

```bash
perl -e 'select(undef,undef,undef,12)'   # 12 s
```

12–15 s after launch is enough for asset loading (in a project with a loading
state, `AppState::Loading` → `Playing`) plus a few seconds of simulation. For
behaviour that needs simulated time, wait longer or raise the time scale (§6).

## 3. Health check first

```bash
f=/private/tmp/.../tasks/<task_id>.output
grep -cE 'panicked|ERROR' $f
.claude/skills/live-app/scripts/brp alive
```

`brp alive` answers `alive: Bevy Remote Protocol 0.19.0 …` or exactly why not.
A build error also lands in the output file — a zero-byte or `error[E` output
means nothing is listening, so don't waste turns.

## 4. The `brp` CLI

`.claude/skills/live-app/scripts/brp` — `brp --help` prints the full list.
Type arguments accept **short names** (`Pawn`, `Movable`, `SpawnCarryableEvent`);
they are resolved against the live type registry, and an ambiguous or unknown
name prints candidates instead of silently returning nothing.

| | |
|---|---|
| `alive` / `methods` / `types [substr]` | is it up, `rpc.discover`, registered type paths |
| `count <Type>…` | entity count per type (strict — a typo is an error, not `0`) |
| `with <Type> [--without T]` | entity ids matching a filter |
| `get <entity> [Type…]` | component **values** on one entity (all components if none given) |
| `comps <entity>` | component type paths on one entity |
| `q <Type>… [--with T] [--without T] [--limit N]` | query, entity + values |
| `res [substr]` / `res get <R> [.path]` / `res set <R> <.path> <json>` | resources |
| `time` / `pause` / `resume` / `speed <mult>` | drive `Time<Virtual>` |
| `event <Type> [json]` / `msg <Type> <json>` | trigger an event / write a message |
| `window` / `hover <x> <y>` / `click <x> <y>` / `ui-at <x> <y>` / `texts [substr]` | window + synthetic input, all in **logical** px |
| `spawn <json>` / `despawn <e>` / `insert <e> <json>` / `remove <e> <Type>…` | world edits |
| `quit` | `AppExit::Success` |
| `raw <method> [params-json]` | escape hatch, prints the raw JSON-RPC response |

`BRP_URL` / `BRP_TIMEOUT` override the endpoint and the 5 s timeout.

Only reach for `raw` when a method has no subcommand (`schedule.graph`,
`registry.schema`, the `+watch` streams). If you find yourself writing a python
one-liner to post-process `raw` twice, add a subcommand to the script instead.

## 5. What is readable — and what makes it readable

Values are visible over BRP only for types that carry `ReflectComponent` /
`ReflectResource`, i.e. types that both derive `Reflect` **and** are registered:

```rust
#[derive(Component, Reflect)]
#[reflect(Component)]          // <- without this: "isn't reflectable"
pub struct Pawn { … }

app.register_type::<Pawn>();   // <- without this: not in the registry at all
```

In this project that is already done for the gameplay core — `Pawn`, `Movable`,
`Commandable`, `Restable`, `Feedable`, `Workable`, `Carryable` + relationships,
`Bed`/`BedOwnedBy`/`OwnedBed`, `Farm`, `Storage`, every state tag from
`exclusive_state_tags!` (the macro emits `register_types(app)` per group — call
it from the plugin), and the resources `TasksQueue`, `FoodStock`,
`AvailableBeds`, `RootConfig`, `MapGeneratorConfig`.

Consequences worth knowing:

- `world.query` on an **unregistered** project type still *counts* entities but
  returns `"components": {}`. If `get` shows `!! isn't reflectable`, the fix is
  the two lines above, not a different query.
- `filter.with` / `filter.without` work regardless of reflection, so state tags
  are always usable for counting.
- `count` passes `strict: true`, so a typo errors instead of masquerading as
  "feature broken".
- Adding `#[reflect(Component)]` inside a macro-generated module needs
  `use bevy::ecs::reflect::ReflectComponent;` in the expansion — the attribute
  resolves that name at the expansion site, not where the macro is defined.

### Events

`event <Type>` needs `#[reflect(Event)]` + `register_type`. Registered so far —
extend the list when a new one is needed:

```bash
brp event SpawnCarryableEvent '{"kind":"Food","amount":7,"grid_tile":[3,3]}'
brp event MoveToCommand '{"commandable_entity":4294966833,"grid_tile":[7,7]}'
brp event ScheduleTaskEvent '{"0":{"CarryItem":{"carryable_entity":123,"destination_grid_tile":[0,0]}},"1":"PushBack"}'
brp event PawnDeathEvent '{"entity":4294966833,"reason":"Starvation"}'
```

Tuple-struct events are serialized with positional keys (`"0"`, `"1"`).
An event triggered over BRP does **not** pass through the `log_event!` call
site, so it produces no `Event <Name>` log line — verify it by its effect
(`brp get`, `brp res get`), not by grepping the log.

## 6. Recipes

```bash
b=.claude/skills/live-app/scripts/brp

$b count Pawn Carryable Farm Bed              # the workhorse
$b with Pawn --without PawnStateDeadTag       # state machine actually moves
$b get 4294966833                             # everything on the pawn
$b get 4294966833 Movable Commandable         # just these
$b q Carryable Transform --limit 5            # note: a row needs ALL listed components
```

Read / drive game time — the cheapest way to fast-forward a simulation test:

```bash
$b time            # paused=True speed=25.0 elapsed=0.0s
$b resume; $b speed 100
# … wait, then check counters …
$b speed 25        # restore if the user is watching the same window
```

`Time<Virtual>` reports `paused: true` while the window is unfocused; that is
not a bug. `resume` un-pauses it regardless.

Config edits apply live, including derived fields:

```bash
$b res get RootConfig feedable
$b res set RootConfig .feedable.food_consumption_per_day 4.0
```

Avoid unbounded dumps: in a project with a tilemap, `Transform` alone matches
hundreds of thousands of entities. `count` / `q --limit` keep that in check —
never pipe a full query into the transcript.

## 7. Synthetic input

```bash
$b window                     # entity, physical size, scale_factor, logical size
$b hover 900 400              # logical px
$b click 1689 1059            # hover + press + release
$b ui-at 1689 1059            # which ui nodes are under that point
$b texts TasksQueue           # read UI text back
```

Coordinates are **logical** pixels; `ui-at` converts from the physical-px
`UiGlobalTransform` for you.

The reason `click` works where hand-written `curl` calls did not: Bevy consumes
mouse input on two independent channels, and neither derives the other.

- `bevy_window::event::WindowEvent` is read **only** by `bevy_picking::input`,
  producing `Pointer<Click>` / `Pointer<Over>` — this is what makes
  `bevy_ui_widgets::Button` observers fire.
- The typed `bevy_input::mouse::MouseButtonInput` / `bevy_window::event::CursorMoved`
  messages are what `bevy_input` folds into `ButtonInput<MouseButton>` — this is
  what a system polling `just_pressed` sees.

`brp click` writes both, plus `Window.internal.physical_cursor_position` so
`Window::cursor_position()` agrees. Sending only `WindowEvent` — the pattern in
Bevy's own `examples/remote/integration_test.rs` — clicks UI buttons but leaves
`just_pressed` false forever, which reads as "the click did nothing".

Screenshots over BRP (`world.spawn_entity` a `Screenshot` + `world.observe+watch`
for `ScreenshotCaptured`) still need `raw`; the window must be actually visible,
an occluded window renders black.

## 8. Log-based verification (still the stronger half)

`LogPlugin` runs with `filter: "info,<crate>=trace"`. Where the project emits
structured lines for state transitions and events (via `log_state_change!` /
`log_event!`), counting them proves things BRP cannot see:

```bash
f=/private/tmp/.../tasks/<task_id>.output
echo "panics:          $(grep -cE 'panicked|ERROR' $f)"
echo "tasks scheduled: $(grep -c 'ScheduleTaskEvent' $f)"
echo "work started:    $(grep -c 'Idle => BeingWorked' $f)"
echo "commands done:   $(grep -c 'CommandCompleteEvent' $f)"
```

To see what a healthy run looks like, histogram it:

```bash
grep -oE 'Event [A-Za-z]+' $f | sort | uniq -c | sort -rn | head
grep -oE '=> [A-Za-z]+'     $f | sort | uniq -c | sort -rn | head
```

A healthy ~30 s run shows hundreds of `EntityStateChangeEvent`, dozens of
`MoveToCommand` / `CommandCompleteEvent`, and non-zero `=> Idle`. All-zero
counters after a refactor mean observers stopped firing even though the build is
green. Measure **deltas** around an action (`before=$(grep -c … $f)`) rather
than absolute counts — the AI keeps producing events on its own.

## 9. One-shot smoke test

```bash
perl -e 'select(undef,undef,undef,15)'
f=/private/tmp/.../tasks/<task_id>.output
b=.claude/skills/live-app/scripts/brp
echo "panics: $(grep -cE 'panicked|ERROR' $f)"
$b alive
$b resume; $b speed 50
perl -e 'select(undef,undef,undef,10)'
echo "work started:  $(grep -c 'Idle => BeingWorked' $f)"
echo "commands done: $(grep -c 'CommandCompleteEvent' $f)"
$b count Pawn Carryable Farm
$b get $($b with Pawn | grep -oE '[0-9]+' | tail -1) Pawn Movable Commandable
```

## 10. Shutdown

```
TaskStop(task_id: "<task_id>")
```

`brp quit` also works (`AppExit::Success`) but leaves the background task
around. Stop the app before rebuilding or relaunching: leaving it running holds
15702, keeps a window on the user's screen, and makes the next run's BRP answers
come from the stale process. If the user asked for the app to stay open, say so
and leave it.

## 11. Gotchas

- **`http_proxy` in the environment breaks naive python clients.** `urllib`
  honours it and sends the request in absolute form with a
  `Proxy-Authorization` header; the BRP server answers by closing the
  connection, which looks exactly like "the app is down". The script uses
  `http.client` directly for this reason — one more argument against
  hand-rolling the call.
- `cargo run` occasionally dies with `failed to build archive … libbevy_*.rlib:
  failed to open object file` — an artifact of `dynamic_linking` after an
  interrupted build. Re-run `cargo build`; it succeeds. A concurrent cargo shows
  as `Blocking waiting for file lock on build directory`.
- Entity ids come back as packed u64 (`4294966761`), not indices. Pass them back
  verbatim.
- BRP runs in the `RemoteLast` schedule — calls see world state between frames,
  so a value can be one frame stale. Never build a tight polling loop; wait,
  then ask once.
- `world.list_components` lists only components; events and plain data types
  live in `registry.schema`. The script's name resolution merges both, so short
  names work for `event` / `msg` too.
