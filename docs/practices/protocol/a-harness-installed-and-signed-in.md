# A harness installed and signed in: `get_harness_setup`, `install_harness`, `sign_in_harness`, `harness_setup.changed`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

**Additive only**: three operations, one event kind, six types.
The protocol ID moves with `crates/ipc/src`, the operation files and the route table, and there is no number to take.
Bridge's half is not written yet: Bridge shows Codex greyed out with an Install button and drives these.
The installers, the sign-in commands and the proxy's configuration are the adapter's (`crates/adapters/src/codex_setup.rs`), so Fleet and the wire spell none of them.

| Where | Carries | Notes |
| --- | --- | --- |
| `get_harness_setup` (`GET /harness/setup`) | `HarnessSetups`: `harnesses`, one `HarnessSetup` each | Every harness Fleet installs and signs in. Not the agent CLI: its sign-in is `get_agent_sign_in`'s |
| `install_harness` (`POST /harness/install`) | `InstallHarness` `{ harness }`; answers `HarnessSetup` | Runs the first installer found, in the background |
| `sign_in_harness` (`POST /harness/sign_in`) | `SignInHarness` `{ harness, proxy? }`; answers `HarnessSetup` | The account in the browser, or `proxy` `{ url, key }` |
| `harness_setup.changed` (event) | `HarnessSetup`, whole | One harness's row, replaced by `harness` |

`HarnessSetup` is `harness`, `installed`, `installing?`, `signing_in?`, `signed_in?` (`account` or `proxy`), `proxy_url?`, `installer?`, `why?`, `account` and `proxy`.
The last two are the adapter's names for the two ways in, so Bridge names neither.
**The key is never answered**, and `HarnessProxy` prints it as `[hidden]`.

## Install

Homebrew first, at `/opt/homebrew/bin/brew`, `/usr/local/bin/brew` or on the `PATH`, as `brew install --cask codex`, which is what Codex's README gives; then npm on the `PATH`; then Codex's own install script, fetched with `curl` and run in `/bin/sh`.
`installer` names the one a press would run, and is absent once Codex is installed or where this Mac has none of the three, which `install_harness` refuses as `fleet.harness_not_installable`.
The run has the person's home and the `PATH` a Job is given, no terminal, and ten minutes.
**Installed means on that `PATH` after**: an installer that exits 0 and leaves Codex elsewhere is `why`.
Once installed, a Job may name Codex at once, `settings.changed` asks Bridge to read `list_models` again, and the sign-in is read.
`harness.agent` naming Codex still takes effect at the next Fleet start, as it did before.

## Sign-in

**The account**: `codex login`, which opens the browser, then `codex login status`, whose exit 0 is signed in.
The status command is read rather than Codex's auth file, so the file's layout is not Fleet's to follow.
A sign-in that takes forgets any proxy kept before.

**A proxy**: the URL, with or without its `/v1`, and a key.
The key is asked of `<url>/v1/models` as a bearer token first; **only a list that answers keeps anything**, so a wrong key leaves what was kept before.
Kept, the address and the key go in the macOS Keychain under `armada-codex-proxy`, one item each, written on `security -i`'s input.
Every Codex Job started after runs through it: five `--config` values on `codex app-server` (`model_provider`, and the provider's `name`, `base_url`, `env_key`, `wire_api = "responses"`) and the key in the App Server process's environment, read from Keychain by the turn runner.
**The key is in no argument, no launch, no log and no file.** A turn that cannot read it fails with a sign-in-again message rather than running on the account.
`list_models` serves the proxy's list as Codex's models while it is signed in through one.
A review run or a Judge press on Codex goes through it the same way: the same `--config` values, and the key read from the Keychain by the call's own shell (`security`, then `exec codex`), because a call and its environment are printable and so carry no secret.

Refusals, each a 422: `fleet.harness_unknown`, `fleet.harness_not_installed`, `fleet.harness_proxy_unacceptable` for a URL that is not `http` or `https` or a blank key.

All three are `Bridge only` and in the person's own acts: an install puts software on his Mac, and a sign-in opens his browser or keeps his key.

**In memory.** A restarted Fleet reads the proxy's address from the Keychain before it starts a Job, then the proxy's models or the account's status once it is serving, and says so on the stream.

**The event stream.** One more kind, sent when an install or a sign-in starts or ends, which is rare.
A Bridge that missed one reads `get_harness_setup` on the resync that follows a `Missed`.
