# compose-tray

Menu bar app listing Docker Compose stacks (`docker compose ls --all`) with Start/Stop per stack. Built with [Rune](https://github.com/anomalyco/rune).

- Click the tray icon or press `ctrl+alt+d` to open the panel. Escape or clicking away hides it.
- The tray title shows how many stacks are up. The list refreshes every 3 s.
- Start/Stop run `docker compose -p <name> start|stop`. Stacks you `down` from a terminal disappear from the list, since they no longer have containers.
- Stacks listed in `COMPOSE_TRAY_SHARED` (comma-separated, e.g. `COMPOSE_TRAY_SHARED=dev-services,db`) are pinned to the top and need a second press to stop.

## Develop

```sh
rune dev
```

Edits to function bodies in `src/view.rs` patch live. State or signature changes rebuild and relaunch.

## Verify

```sh
cargo test
cargo run -- --snap preview.png --scene demo   # scenes: demo, busy, confirm, error
```

## Rune pin

Pinned to Rune `dev` revision `64e388254edc`. Update `rune` and every `[patch.crates-io]` entry together, then run `rune check --pins-only`.
