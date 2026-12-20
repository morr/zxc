---
name: live-app
description: Use when a change has to be verified in the actually running app, not just by cargo test — launching the Bevy app in the background, querying and driving the live world over Bevy Remote Protocol with the bundled `brp` CLI, taking screenshots, reading its trace log, and shutting it down. Covers the post-refactor smoke-test loop.
---

# Running the app and inspecting it live

An app whose `main.rs` registers `RemotePlugin` + `RemoteHttpPlugin` exposes a
JSON-RPC 2.0 endpoint on `http://127.0.0.1:15702/`. Combined with the trace-level
log on stdout, that is enough to verify behaviour without touching the window.

**Talk to it through `scripts/brp`, never through raw `curl`.** The script is the
whole point of this skill: it resolves short type names, aggregates results,
sends synthetic input on every channel Bevy needs, waits for the things that are
asynchronous, and turns every failure into one readable line. Hand-rolled
`curl … | python3 -c "…json.load…"` pipelines were the single largest source of
wasted turns in past sessions — a dead app produced a twenty-line traceback that
hid the actual reason.

This file is engine-level and shared between projects. **Anything specific to
the app you are in — its types, resources, debug toggles, panel coordinates —
belongs in `<project-root>/.agents/live-app-project.md`. Read it first if it
exists**; it is the difference between querying `Pawn` and querying `Human`.

## When to use this

- After a refactor that compiles and passes tests but could break at runtime
  (observer/event migrations, state-tag hooks, plugin registration, UI spawns).
- To confirm entities actually get spawned / states actually transition.
- To inspect real values of components and resources, or to drive the app:
  trigger events, mutate config, click UI, move the camera, take a screenshot.

Do **not** boot the app for something a unit test in `tests/` already covers.

## 1. Launch — on your own port

Start the app detached from an ordinary Bash call, redirected into a log file
you name, and poll that log:

```bash
f=/tmp/brp-15703.log
nohup env BRP_PORT=15703 cargo run > $f 2>&1 &
```

- **Always background.** Foreground blocks until the window is closed. A
  harness with its own background-run option (ZCode) works too — its output
  file is then the log.
- The log is what everything log-based below greps — save its path in `$f`,
  repeated in every call like `b`.
- `2>&1` matters: Bevy logs to stderr.
- **Always `BRP_PORT`.** The user very often has the app open already, on the
  default 15702. Two apps cannot share a port: the second one's HTTP server fails
  to bind without logging anything at all (§13), and every BRP call is then
  answered by *their* process — counts,
  screenshots, `res set`, city switches all land in someone else's window, and
  nothing in any reply hints at it. The symptom is subtle and expensive: numbers
  that don't move, a screenshot that doesn't show your change, a toggle that
  "doesn't work". Launching on a port of your own makes that impossible.
- The port the client uses comes from `"port"` in `.agents/live-app.json` (§11) —
  keep the two the same, and the launch command is the only place the number is
  typed. If the app is not wired to `BRP_PORT` yet, wire it (see §11) instead of
  falling back to the shared default.
- **Another agent session may already hold that port.** The config port separates
  you from the user, not from a parallel session in the same repo. With the §11
  wiring an explicit busy port is a panic in the first lines of the launch output
  (`BRP port 15703 is busy … pick a free BRP_PORT`) — take the next one up and
  pass it to the client too, since the config still says 15703:

  ```bash
  BRP_PORT=15704 $b alive          # the prefix goes on every call in that session
  ```
- **One instance of yours at a time.** Stop your previous instance (§12)
  before relaunching; the user's instance is theirs, leave it alone.

## 2. Wait for it — don't guess

```bash
b=.agents/skills/live-app/scripts/brp
$b wait           # polls the port, prints `alive after 7.3s: …`
```

A warm build reaches the window in seconds, a cold one takes minutes, and asset
loading sits on top of that. A fixed sleep can only be too short (every later
command in the same line dies with connection-refused) or too long. `wait` blocks
until the port answers and gives up after 180 s with a message that says to check
the build.

`wait` covers "the app is up". Being *ready* — assets loaded, world spawned — is
project-specific, and `ready` covers both in one blocking call: it waits for the
port, then for the project's ready-marker regex (`ready.pattern` in the config)
to appear in the launch log, failing fast with the log tail when a compile error
or panic shows up instead:

```bash
$b ready $f          # alive after 6.2s: … / ready after 41.3s — panics: 0, ERROR: 0
```

In a **reload or city-switch series** the same launch log already holds the
previous world's marker, and plain `ready` returns the instant it is called.
`ready --next $f` waits for one marker more than the log held when the call
started — the one the reload is about to produce.

Don't hand-write `until grep -q …; do sleep 2; done` loops (or worse, bare
`sleep`s) for what `ready` already does.

Simulated time still costs real time; see §6 before waiting minutes for it.

## 3. Health check first

```bash
f=/tmp/brp-15703.log
grep -cE 'panicked|ERROR' $f
$b alive            # alive: qwe 0.1.0 on http://127.0.0.1:15703/ (pid 40321)
```

A build error also lands in the log — a zero-byte or `error[E` log means
nothing is listening, so don't waste turns.

**Check the pid is yours.** `alive` and `wait` print the pid that actually
listens on the port; it must be the process launched in §1 (`pgrep -f
<process>`, or the `qwe` line in the log). If it isn't, you are driving the
user's app. `brp procs` lists every copy of the
binary with its port and start time, which says at a glance who is who:

```bash
$b procs
# pid 40321  ports 15703  started Fri Aug  1 13:40:11 2026  <- this shell's brp
# pid 39004  ports 15702  started Fri Aug  1 09:12:55 2026
```

## 4. The `brp` CLI

`.agents/skills/live-app/scripts/brp` — `brp --help` prints the full list.
Type arguments accept **short names** (`Pawn`, `Movable`, `SpawnCarryableEvent`);
they are resolved against the live type registry, and an ambiguous or unknown
name prints candidates instead of silently returning nothing.

| | |
|---|---|
| `alive` / `wait [secs]` / `methods` / `types [substr]` | is it up (and which pid), block until it is, `rpc.discover`, registered type paths |
| `ready <logfile> [secs] [--next]` | `wait` + block until the project's ready marker appears in the launch log; `--next` waits for one more than the log already holds (reload series reuse one log) |
| `smoke <logfile> [secs]` | `ready` → resume (+ configured speed) → count the configured core types → `shot` |
| `procs` | every running copy of the app: pid, listening port, start time |
| `count <Type>…` | entity count per type (strict — a typo is an error, not `0`) |
| `with <Type> [--without T] [--ids]` | entity ids matching a filter; `--ids` prints bare ids for `$( … )` |
| `get <entity> [Type…]` | component **values** on one entity (all components if none given) |
| `comps <entity>` | component type paths on one entity |
| `q <Type>… [--with T] [--without T] [--limit N]` | query, entity + values |
| `res [substr]` / `res get <R> [.path]` / `res set <R> <.path> <json>` | resources |
| `time` / `pause` / `resume` / `speed <mult>` | drive simulation time |
| `run <sim-secs> [--wall S] [--pause]` | advance sim time under a wall-clock cap (default 60 s) |
| `delta <wall-secs> <Type\|Resource>…` | before → after deltas of counts / numeric resource fields over a bounded window |
| `event <Type> [json]` / `msg <Type> <json>` | trigger an event / write a message |
| `window` / `cam [x y [zoom]]` / `raise` / `shot [file]` | window, camera, focus, screenshot |
| `shot-at <x> <y> [zoom] [file] [--scale N]` | offscreen shot framed at world coordinates — the window may be locked or occluded (config `offscreen`) |
| `layers [substr]` / `hide <name>` / `show <name>` | the app's layers via a marker component (config `layers.marker`) — listing and elimination by name, no entity dump |
| `probe <x> <y> [radius]` | what the app draws at a point — the project's own probe event + report resource (config `probe`) |
| `hover <x> <y>` / `click <x> <y>` / `key <name>` / `ui-at <x> <y>` / `texts [substr]` | synthetic input + UI readback, all in **logical** px; `key` presses a hotkey through the app's virtual-key resource, when it has one |
| `spawn <json>` / `despawn <e>` / `insert <e> <json>` / `remove <e> <Type>…` | world edits |
| `quit` | `AppExit::Success` |
| `raw <method> [params-json]` | escape hatch, prints the raw JSON-RPC response |

The endpoint resolves in this order: `BRP_URL`, `BRP_PORT`, `"port"` from the
project config, then 15702. `BRP_TIMEOUT` overrides the 15 s timeout.

Only reach for `raw` when a method has no subcommand (`schedule.graph`,
`registry.schema`, the `+watch` streams). If you find yourself writing a python
one-liner to post-process `raw` twice, or repeating the same three-command
incantation in every session, add a subcommand to the script instead.

## 5. What is readable — and what makes it readable

Values are visible over BRP only for types that carry `ReflectComponent` /
`ReflectResource`, i.e. types that both derive `Reflect` **and** are registered:

```rust
#[derive(Component, Reflect)]
#[reflect(Component)]          // <- without this: "isn't reflectable"
pub struct Pawn { … }

app.register_type::<Pawn>();   // <- without this: not in the registry at all
```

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
- Engine types are registered by Bevy itself, project types are not — a
  third-party or engine component that never got `register_type` (some camera
  controllers, for instance) is simply invisible; query `Transform` instead.

### Resources

```bash
$b res get RootConfig .feedable            # dot path into the value
$b res set RootConfig .feedable.food_consumption_per_day 4.0
$b res set City . '"Tula"'                 # `.` replaces the WHOLE resource
$b res set City '"Tula"'                   # same write, path omitted
$b res set DebugDoors .0 true              # tuple struct field
```

A newtype resource prints its inner value bare — `res get SimTick` answers
`1449`, no JSON unwrapping. The `.0` path form is for `res set` on them.

Values are JSON, so a unit-enum variant is a *quoted string* (`'"Tula"'`), and
the shell quoting has to survive that. Path `.` (or `''`) means the whole
resource; bevy's own path parser rejects a literal `.` with "expected an
identifier", so the script rewrites it.

### Events

`event <Type>` needs `#[reflect(Event)]` + `register_type`.

```bash
$b event SpawnCarryableEvent '{"kind":"Food","amount":7,"grid_tile":[3,3]}'
$b event PawnDeathEvent '{"entity":4294966833,"reason":"Starvation"}'
```

Tuple-struct events are serialized with positional keys (`"0"`, `"1"`).
An event triggered over BRP does **not** pass through the project's own
`log_event!`-style call site, so it may produce no log line — verify it by its
effect (`brp get`, `brp res get`), not by grepping the log.

## 6. Time and speed

```bash
$b time            # paused=True speed=25.0 elapsed=0.0s
$b resume; $b speed 20
```

`Time<Virtual>` reports `paused: true` while the window is unfocused; that is
not a bug. `resume` un-pauses it regardless.

**Check how the project drives time before trusting `speed`.** An app with its
own speed governor — a system writing `set_relative_speed` every frame from its
own resource — reverts a direct write on the next frame: the call answers
`speed=20.0`, the simulation keeps crawling, and the only symptom is that the
counters you waited for never move. When `.agents/live-app.json` names that
resource, `brp speed` writes it instead; if the project has one and the config
doesn't mention it, add it there.

Such a governor usually also **caps** the speed by frame rate (there is only so
much `FixedUpdate` time in a frame), so a requested 100x can silently settle at
15x. Read the effective value back before concluding that N minutes of
simulation have passed.

### Measurement budget — a live check is seconds, not minutes

The recurring failure mode: "let it run for a while" turns into 5–10 minutes of
real waiting, when the question needed a 30-second measurement. Simulated time
is bought with `speed`, not with wall clock; the wall-clock budget for a live
check is **~30–60 s**, and going past it wants a stated reason. Two subcommands
make the bounded version the easy one:

```bash
$b speed 30; $b run 300              # 300 sim-seconds, capped at 60s wall
$b run 600 --wall 90 --pause         # explicit cap, freeze world after
$b delta 30 Telemetry Human CorpseTag
# 30s wall, sim +142.3s (actual 4.7x)
# Telemetry.killed              220 -> 260  (+40)
# Human                       19850 -> 19810  (-40)
```

`run` targets sim seconds under a hard wall cap (default 60 s) and reports how
much it actually got; `delta` answers the most common question shape — "does
this counter grow / drain / leak" — with two samples around a bounded resume,
for entity counts and numeric resource fields alike. When a question genuinely
needs many sim-minutes (long-horizon behaviour, rare events), don't watch the
live app at all: run a seeded headless example (`examples/`) where sim time is
not bound by the frame budget.

## 7. Screenshots and the window

```bash
$b shot                       # raise the window, trigger, wait for the file
$b shot /tmp/frame.png        # custom target — handed to the app inside the
                              #   event (`shot.path_field`), absolute
$b cam 2800 1850 4.5          # frame a spot first (world units, zoom = ortho scale)
$b cam                        # read back where the camera is
```

`shot` writes two files: the full-resolution capture and a downscaled
`<name>.small.png` sibling (long edge `shot.small_px`, default 1568 — the size
past which the API downscales images anyway). **`Read` the small one.** A
4K/Retina capture is the single most expensive thing a session can Read, and the
change→shot→look loop re-reads it many times; the small copy shows the same
frame for a fraction of the tokens. Reach for the original only to zoom into
pixels, and then crop first (`magick screenshot.png -crop WxH+X+Y …`) instead of
Reading the whole frame.

Two failure modes the command handles for you, both of
which read as "the feature is broken" when they happen:

- **An occluded window renders black.** The capture is of the real surface, so
  anything on top of the game window ends up in the png. `shot` raises the app
  first (macOS, via the `process` key in the project config) — the *right* app:
  it raises whoever listens on our port, so a second copy on screen cannot steal
  the focus and hand you a screenshot of the wrong world.
- **The png is written asynchronously.** A trigger followed by `ls` shows the
  *previous* screenshot; `shot` waits for the file to change and settle.

`shot` needs the project config to know how this app takes a screenshot
(`shot.event` / `shot.path`) — see §11. Bevy's own route (`world.spawn_entity` a
`Screenshot` + `world.observe+watch` for `ScreenshotCaptured`) still needs `raw`
and cannot attach the `save_to_disk` observer, which is why apps expose an event.

A cheap sanity check on the result without spending a Read:

```bash
magick identify -format "mean brightness: %[fx:mean]\n" screenshot.png
```

Beware a camera controller that smooths or clamps: after `cam`, read it back if
the framing looks wrong — the app may have pulled the camera somewhere else.

### Who reads the png — you do, with `Read`

The intended loop is `Read` on the small copy: the frame arrives in the
conversation, and the picture — not a description of it — is what gets judged.
Work from it directly: small copy for the overall frame, `magick -crop` on the
full-size png for detail. Two rules learned from sessions that went the other
way:

- **Check what your `Read` actually returned before building on it.** Some
  harnesses attach the image; others return a hosted link and no image at all —
  a past hunt concluded "reading images is impossible" from exactly that and
  quietly shipped every frame to an external analyzer for hours. If the frame
  did not arrive, say so; a numeric check (`magick identify -format %[fx:mean]`)
  or a crop re-Read is cheaper than believing a description you cannot see.
- **Use the harness's vision path deliberately.** Some harnesses attach the
  image on `Read`; others (ZCode) return a hosted link and expect the
  built-in vision tool (`analyze_image` on that link) to do the looking — the
  built-in is the sanctioned path there, not a workaround. What *is* a
  workaround: silently shipping frames to some other hosted analyzer because
  reading "didn't work" — that publishes every frame to a service nobody
  vetted. Know which tool looked at the frame, and verify surprising claims
  against the pixels (a crop re-Read, or `magick identify -format %[fx:...]`);
  one hunt was told about "red/cyan route stripes" that do not exist in the
  app, and only a histogram caught it.
- **If no image reaches you at all, say so.** The user can switch the model
  or take the judging half themselves; that beats a quiet substitute.

## 8. Synthetic input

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

`brp click` writes both, plus the cursor *position* for
`Window::cursor_position()` readers: the app's `VirtualCursor` resource when it
has one (`_cursor` in the script explains the lookup), and only otherwise
`Window.internal.physical_cursor_position` — which `bevy_winit` treats as a
programmatic request and warps the **real** cursor to. Sending only
`WindowEvent` — the pattern in Bevy's own `examples/remote/integration_test.rs`
— clicks UI buttons but leaves `just_pressed` false forever, which reads as
"the click did nothing".

A UI text node is often the cheapest telemetry the app already computes: read it
with `texts <substr>` instead of recomputing the same number over BRP.

## 9. Log-based verification (still the stronger half)

Where the project emits structured lines for state transitions and events,
counting them proves things BRP cannot see:

```bash
f=/tmp/brp-15703.log
echo "panics:          $(grep -cE 'panicked|ERROR' $f)"
echo "work started:    $(grep -c 'Idle => BeingWorked' $f)"
```

To see what a healthy run looks like, histogram it:

```bash
grep -oE 'Event [A-Za-z]+' $f | sort | uniq -c | sort -rn | head
grep -oE '=> [A-Za-z]+'     $f | sort | uniq -c | sort -rn | head
```

All-zero counters after a refactor mean observers stopped firing even though the
build is green. Measure **deltas** around an action (`before=$(grep -c … $f)`)
rather than absolute counts — a live simulation keeps producing events on its own.

## 10. One-shot smoke test

```bash
b=.agents/skills/live-app/scripts/brp
f=/tmp/brp-15703.log
$b smoke $f
```

`smoke` chains the whole ritual: `ready` (port + marker + panic count), resume
and the configured speed, `count` over `smoke.types` from the config, `shot`.
Then `Read` the `*.small.png` it printed and stop the app (§12). The manual spelling
(`wait` → grep panics → `resume`/`speed` → `count` → `shot`) is still there for
when a step needs different arguments.

## 11. Project config

`<project-root>/.agents/live-app.json` — read by the script, every key optional:

```json
{
  "process": "target/debug/myapp",
  "port": 15703,
  "shot": {"event": "TakeScreenshotEvent", "path": "screenshot.png", "path_field": "path", "small_px": 1568},
  "speed": {"resource": "SimSpeed", "path": ".requested"},
  "ready": {"pattern": "warmup: done"},
  "smoke": {"types": ["Pawn", "Carryable"], "speed": 10}
}
```

Without a key the subcommand that needs it says exactly what to add, so a new
project starts working after one edit here instead of a per-project fork of this
skill.

`"port"` is the agent's own BRP port (§1) and needs a few lines in the app so it
can be launched there — the default stays 15702, so the user's plain `cargo run`
is unaffected:

```rust
let port = std::env::var("BRP_PORT")
    .map(|v| v.parse().expect("BRP_PORT is not a port number"))
    .unwrap_or(bevy::remote::http::DEFAULT_PORT);
// bevy_remote detaches its server task, so a failed bind is never reported —
// probe the port here and refuse to start rather than run without BRP
match std::net::TcpListener::bind(("127.0.0.1", port)) {
    Ok(_) => { app.add_plugins(RemoteHttpPlugin::default().with_port(port)); }
    Err(err) => panic!("BRP port {port} is busy ({err}) — pick a free BRP_PORT"),
}
```

That panic is the whole safety net: it turns "my BRP calls are answering from
someone else's app" into a launch that visibly fails on line one. (Softening it
to a warning for the *default* port keeps a hand-started second window working —
see `qwe/src/main.rs::brp_port`.)

Putting the port in the window title (`format!("myapp :{port}")`) is worth the
one line too: two identical windows on screen are otherwise indistinguishable,
for you in a screenshot and for the user.

`<project-root>/.agents/live-app-project.md` — the prose companion: which types
and resources are registered, the debug toggles, the ready marker in the log, the
panel coordinates for `click`, the world coordinates worth framing with `cam`.
Keep it in step with the code; a stale inventory costs more than no inventory.

## 12. Shutdown

```bash
kill <pid>          # the pid `alive` / `procs` print for your port
```

`brp quit` also works (`AppExit::Success`). Stop the app before rebuilding or
relaunching: leaving it running holds the port, keeps a window on the user's
screen, and makes the next run's BRP answers come from the stale process. If
the user asked for the app to stay open, say so and leave it.

**Stop only your own instance.** Kill by the pid that listens on *your* port —
the process launched in §1 — which is the point: never `pkill -f
target/debug/app` or `brp quit` against the default port, both of which kill
the app the user is working in.

## 13. Gotchas

- **A BRP answer never says which app it came from.** Port collision is silent
  in both directions, and the losing side is *completely* silent: `bevy_remote`
  spawns `server_main` with `.detach()`, so the `bind` error is dropped without
  a single log line and the app runs on looking healthy. The client meanwhile
  gets perfectly valid answers from the wrong world. `BRP_PORT` at launch (§1)
  plus the pid in `alive` (§3) are what make it visible; nothing downstream will.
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
- Avoid unbounded dumps: in a project with a tilemap, `Transform` alone matches
  hundreds of thousands of entities. `count` / `q --limit` keep that in check —
  never pipe a full query into the transcript.
