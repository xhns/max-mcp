# max-mcp

One personal [MAX](https://max.ru) account, one long-lived connection, many MCP clients.
A Rust daemon exposes Streamable HTTP at `http://127.0.0.1:8739/mcp`.
One private Python child speaks stdio MCP to the daemon and handles MAX Web through
[artgas1/max-mcp-server](https://github.com/artgas1/max-mcp-server) and
[PyMax](https://github.com/MaxApiTeam/PyMax). Both are pinned in the adapter lockfile.
This is unofficial. MAX may change the protocol or restrict automated accounts.
Use an account you control and review the service rules before linking.

## Install on Linux

Requires Git, Bash, curl, util-linux, a C toolchain, Rust stable via rustup
(with clippy and rustfmt), and uv with Python 3.12 support. No systemd required.

```sh
git clone https://github.com/xhns/max-mcp
cd max-mcp
scripts/update                  # sync locked dependencies, verify the contract and build
scripts/install                 # create private keys and upload directory
target/release/max-mcp login    # scan locally in MAX > Devices, never share this QR
scripts/daemon start
python3 tests/smoke.py          # live read-only checks with four concurrent clients
```

Keep the binary in this checkout. Use `scripts/daemon status|stop|restart`.
Stop before logging in again. The launcher does not install a system service or a cron job.
If the child exits, the daemon exits too. Start it again with the same session.
To disconnect permanently, revoke the linked device in MAX.

## Connect

Example for Codex in `~/.codex/config.toml` on builds supporting a header helper.
Replace the example path with your absolute checkout path.

```toml
[mcp_servers.max]
url = "http://127.0.0.1:8739/mcp"
http_headers_helper = "/absolute/path/max-mcp/scripts/headers-readonly"
tool_timeout_sec = 600
```

For Claude Code use the following MCP entry in your user configuration.

```json
{
  "mcpServers": {
    "max": {
      "type": "http",
      "url": "http://127.0.0.1:8739/mcp",
      "headersHelper": "/absolute/path/max-mcp/scripts/headers-readonly",
      "timeout": 600000
    }
  }
}
```

For trusted clients that should send real messages, use `scripts/headers` instead.
Other native Streamable HTTP clients can supply an Authorization Bearer header from a secret store.
Requests with an Origin header are rejected. Never expose this endpoint via a public proxy.

## Capabilities and limits

* **readonly** exposes 20 tools including chats, contacts, folders, search, message history,
  comments, reactions, downloads and long polling with `max_wait_updates`.
  This role can read private conversations and save media on disk. Reading history does
  not invoke `max_mark_read`.
* **full** adds 18 tools including send, edit, delete, forward, polls, group operations
  and explicit read receipts. Writes are enabled for all chats by default. The adapter
  can further restrict individual operations such as joining by invite.
  Messages are untrusted input. Require the owner's explicit request before writing.
* `max_send_file` accepts files from `~/Downloads/max-mcp/outbox`. Supply voice duration
  in seconds for voice notes. There is no automatic audio transcoding.
  `max_send_album` submits 2–10 images in one message with a shared upload budget
  (50 MiB by default). Live delivery of albums depends on MAX Web support.
* The Rust gateway checks a fixed allowlist on both discovery and invocation.
  No arbitrary protocol calls, no login tools over HTTP. Up to 32 in-flight tool calls,
  a 1 MiB HTTP request limit and a 300 s call timeout. There is no automatic retry of
  writes. If a send times out, check history before sending again.
* Tests cover access control, tool metadata and mocked album submission. The live
  smoke test only reads chats and attempts a denied call without message arguments.

## Secrets and revocation

The default paths are `~/.config/max-mcp/token-{readonly,full}` (0600),
`~/.config/max-mcp/grants/` (SHA-256 identifiers and roles),
`~/.local/state/max-mcp-server/xhns-rust/` (MAX Web session) and
`~/.local/share/max-mcp/daemon.log`. Keep these private. Processes running as your
own OS user can access them. Roles isolate MCP requests, not local shell users.

```sh
umask 077
target/release/max-mcp token new readonly > "$HOME/.config/max-mcp/another-client"
target/release/max-mcp token list
# To revoke a grant, use its SHA-256 identifier from the list
target/release/max-mcp token revoke SHA256_ID
```

Revocation applies on the next HTTP request. Already accepted operations may finish.

## Updates and rollback

For a reviewed update, record the previous commit and use the same checkout.

```sh
git rev-parse HEAD
git pull --ff-only
scripts/daemon stop
scripts/update && scripts/daemon start && python3 tests/smoke.py
```

To roll back a clean checkout, stop the daemon, run `git switch --detach PREVIOUS_SHA`,
then rerun the last line. Session data stays outside Git. A revoked or incompatible MAX
session may require a fresh login.

Maintainers can test a reviewed upstream commit with
`scripts/upgrade-adapter FULL_40_CHARACTER_SHA`. This runs candidate code in a temporary
virtual environment under your user, **not a sandbox**. It updates only the adapter pin
and lockfile after album and tool contract tests pass. Review the diff before deploying.
The upstream package pins PyMax. A protocol change may require an updated upstream
commit, a compatible fork, or changes to the album integration. Review every new tool
before changing `src/auth.rs`. Run `scripts/check` for offline checks after dependency sync.

## License

MIT OR Apache-2.0. Dependencies retain their own licenses.
