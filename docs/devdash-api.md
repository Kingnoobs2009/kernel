# yaiba-dev API

Interface spec for a UI client. The daemon is `yaiba-dev daemon`, a user-level
Rust service; the CLI (`yaiba-dev status`, `env`, `task`, `service`) is written
against the same socket, so anything the CLI does a UI can do.

## Transport

- Unix domain socket at `$XDG_RUNTIME_DIR/yaiba/devd.sock`, mode `0600`.
  Same user only; there is no token or password.
- One request per connection: client sends one JSON object plus `\n`, reads one
  JSON object plus `\n`, and the server closes.
- Server read timeout 10 s, write timeout 30 s. The client may wait up to 1 h
  for long tasks.
- Limits: request 64 KiB, response 512 KiB, captured command output 64 KiB per
  stream (`stdout_truncated` / `stderr_truncated` say when it was cut).

## Envelope

Request:

```json
{"id": 1, "method": "v1.ping"}
```

| field | type | notes |
| --- | --- | --- |
| `id` | any JSON | optional, echoed back; use it if you pipeline requests |
| `method` | string | required, see the table below |
| `project` | string | absolute project path. **Always send it**: when omitted the daemon uses its own working directory, which for the systemd user service is `$HOME`, and you get `MANIFEST_NOT_FOUND` |
| `name` | string | task or service name, where the method needs one |
| `profile` | string | override the project's selected profile |
| `confirmed` | bool | only `v1.project.trust`, must be `true` |
| `tail` | number | only `v1.service.logs`, 1–500, default 100 |

Unknown fields are rejected (`INVALID_JSON`), so send exactly what is listed.

Response:

```json
{"id": 1, "ok": true, "result": {"status": "ready", "api_version": 1}}
{"id": 1, "ok": false, "error": {"code": "TRUST_REQUIRED", "message": "..."}}
```

## Methods

| method | needs | result |
| --- | --- | --- |
| `v1.ping` | — | `{status: "ready", api_version: 1}` |
| `v1.project.describe` | `project` | `{name, description, root, manifest, trusted, environment: {provider, profile, profiles: [{name, attribute, description}]}, services: [...], tasks: [name]}` |
| `v1.env.list` | `project` | `{active_profile, trusted, profiles: [{name, attribute, description}]}` |
| `v1.env.check` | `project` | `{provider, nix_available, nix_version, flake_nix_present, flake_lock_present, flake_nix, flake_lock, trusted, ready}` |
| `v1.env.select` | `project`, `profile` | `{active_profile}` — persists the choice outside the repo |
| `v1.env.shell` | `project`, optional `profile` | `{profile, cwd, argv: ["nix", ...]}` — **argv, not a command string**; the client execs it |
| `v1.project.trust` | `project`, `confirmed: true` | `{trusted: true, trust_fingerprint}` |
| `v1.task.run` | `project`, `name` | `{name, profile, success, exit_code, duration_ms, stdout, stderr, stdout_truncated, stderr_truncated}` — synchronous |
| `v1.service.list` | `project` | `{services: [{name, unit, active_state, ports: [{port, tcp_listening}]}]}` |
| `v1.service.start` | `project`, `name` | `{name, unit, profile, started: true}` |
| `v1.service.stop` | `project`, `name` | `{name, unit, stopped: true}` |
| `v1.service.logs` | `project`, `name`, `tail?` | `{name, unit, logs: string, truncated}` — `journalctl -o cat` output, 64 KiB cap |

`active_state` is `systemctl --user show --property=ActiveState` (`active`,
`inactive`, `failed`, …); it is `systemd-unavailable` when systemd is missing.

Service units are named `yaiba-dev-<hash of project path>-<service>.service`.

## Trust

Running project code needs a one-time approval per project content:

1. `v1.project.describe` → `trusted`.
2. If `trusted` is false, show the fingerprint worth of state: the manifest and
   `flake.nix` / `flake.lock` are hashed; changing any of them revokes trust.
3. On user confirmation send `v1.project.trust` with `confirmed: true`.
4. Calls needing trust (`env.shell`, `task.run`, `service.start`) fail with
   `TRUST_REQUIRED` until then.

`v1.project.describe`, `v1.env.list` and `v1.service.list` never need trust.

## Error codes

`INVALID_JSON` (malformed or unknown field), `INVALID_ARGUMENT`,
`METHOD_NOT_FOUND`, `MANIFEST_NOT_FOUND`, `MANIFEST_INVALID`,
`MANIFEST_TOO_LARGE`, `PROJECT_INVALID`, `STATE_INVALID`,
`CONFIRMATION_REQUIRED`, `TRUST_REQUIRED`, `FLAKE_NOT_READY`,
`PROFILE_NOT_FOUND`, `TASK_NOT_FOUND`, `SERVICE_NOT_FOUND`,
`SERVICE_START_FAILED`, `SERVICE_STOP_FAILED`, `SERVICE_LOGS_FAILED`,
`DAEMON_UNAVAILABLE`, `REQUEST_TOO_LARGE`, `RESPONSE_TOO_LARGE`, `IO_ERROR`.

## Building a UI

- A **browser page cannot open a Unix socket**. Use a desktop shell that can
  (Tauri, Electron, or a native toolkit), or add a thin HTTP/WebSocket bridge in
  front of this socket. The daemon has no TCP listener on purpose.
- `v1.task.run` blocks until the process exits. Long tasks are fine (client
  timeout 1 h) but the UI should show progress and allow cancel by killing the
  connection's process externally — there is no cancel method yet.
- `v1.service.logs` is a snapshot, not a stream. Poll it, e.g. every 2 s.
- No shell strings exist anywhere in the manifest or the API: commands are
  arrays. Keep it that way in the UI as well.
