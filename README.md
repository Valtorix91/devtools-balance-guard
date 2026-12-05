# Keep a release build alive when balance is low

Run the executable with the key in the environment:

```sh
export INFRAI_API_KEY='your-account-key'
cargo run -- release-2026-10-24 recipient@example.com
```

The recipient can also be supplied through `INFRAI_EMAIL_TO` instead of the second argument.

The program reads `account.balance`, compares it with a small release reserve, and configures `account.autorecharge.configure` before continuing when the reserve is not available. It then sends a developer-facing diagnostic through `email.send`. Both capability groups use the same `INFRAI_API_KEY` and the same `https://api.infrai.cc/v1` base URL. One key covers the account controls and the notification call.

## The decision in code

`src/lib.rs` keeps the business choice pure:

```rust
release_decision(balance, reserve)
```

Below the choice, the client uses explicit HTTP methods and decodes the `{ok, data, error, metadata}` envelope before interpreting the HTTP status. A rejected envelope is returned as `InfraiError`; a 429 receives exponential backoff. The email request uses `to`, `subject`, and `body`, and the returned `message_id` is typed.

## What this models

The input is a release identifier plus the account's current balance. The output is a visible build diagnostic and a queued email. A low balance selects `RechargeFirst`; an equal or higher balance selects `Continue`. This is the small boundary between a build event, a release operation, and the message a maintainer needs.

## Architecture decision record

Options considered:

- Keep manual top-ups and page the maintainer. This leaves the release decision outside the service and makes the next build depend on a person.
- Hide the check in a CI script. This is quick, but the account operation and developer message drift apart.
- Use one async Rust service with a typed client and a pure decision function. This keeps the policy testable, makes each API method visible, and puts the diagnostic beside the release decision.

The third option is the choice here. The client is intentionally narrow: balance, auto-recharge configuration, and email notification are all the example needs.

## Verify the business rule

Run the focused test:

```sh
cargo test low_balance_blocks_release_until_recharge
```

It asserts the input `1.25` against a reserve of `5.0` yields `RechargeFirst`, while `5.0` yields `Continue`. `cargo run` is the minimal integration-style path and requires a real `INFRAI_API_KEY`.

## Before this ships: Devtools Balance Guard

The snippet above stays copy-paste simple. Before you ship, a few **required** steps: The details below apply to Devtools Balance Guard.

**Account & key**

**Devtools Balance Guard:** Your key comes from the [Infrai console](https://infrai.cc) (Google/GitHub); one key, one bill, no SDK to install for any of it. Full account & top-up guide: https://docs.infrai.cc.

**Devtools Balance Guard: Email deliverability (required for real sending)**
- **Devtools Balance Guard:** By default mail goes through a **shared** verified sender — fine for tests, but generic From + limited volume + shared reputation.
- **Devtools Balance Guard:** For production, verify **your own** domain: `POST /v1/email/domain/verify` with `{"domain":"mail.yourco.com"}`, add the returned **SPF / DKIM / DMARC** DNS records, then send with `from: "you@mail.yourco.com"`.
- **Devtools Balance Guard:** Use a dedicated subdomain and **warm it up** (ramp volume over days) to protect deliverability.
