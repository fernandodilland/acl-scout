# acl-scout

**English** · [Español](docs/README.es.md) · [Português](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md) · [日本語](docs/README.ja.md) · [简体中文](docs/README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](LICENSE)
[![crates.io version](https://img.shields.io/crates/v/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![crates.io downloads](https://img.shields.io/crates/d/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![docs.rs](https://img.shields.io/docsrs/acl-scout?style=social&logo=docsdotrs)](https://docs.rs/acl-scout)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/acl-scout/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/acl-scout/actions/workflows/ci.yml)

Watch the commands an application sends to [Valkey](https://valkey.io) or Redis
and generate the smallest ACL that allows them.

Every service should have its own user with only the permissions it needs.
Writing those rules by hand is slow, and one forgotten command means a `NOPERM`
error in production. `acl-scout` records what the service really does and writes
the rules for you. It has no dependencies.

## From the command line

```sh
cargo install acl-scout
timeout 60 valkey-cli monitor | acl-scout --user web
```

```text
user web on resetchannels -@all +get +publish +set %R~config:theme ~session:* &events
```

The line fits an ACL file. Its user has no password yet, so nobody can log in
until you add one.

> [!WARNING]
> `MONITOR` slows the server down and prints the data of every client. Use it on
> a development server, not in production.

## As a library

```sh
cargo add acl-scout
```

Record the commands yourself, for example in your test suite:

```rust
use acl_scout::Observer;

let mut observer = Observer::new();
observer.record(&["SET", "session:8412", "data"]);
observer.record(&["GET", "session:97"]);

let policy = observer.policy();
assert_eq!(policy.to_string(), "resetchannels -@all +get +set ~session:*");

// Later, make sure that the application stays within its permissions.
assert!(policy.check(&["GET", "session:5"]).is_ok());
assert!(policy.check(&["FLUSHALL"]).is_err());
```

## What it takes care of

- **Read and write are kept apart.** A key that is only read gets `%R~`, and one
  that is only written gets `%W~`.
- **Keys at any position**, as in `XREAD … STREAMS`, `EVAL`, `ZUNIONSTORE` or
  `SORT … STORE`. The table comes from Valkey 9.0's own command definitions.
- **Subcommands.** `CONFIG GET` allows `+config|get`, not all of `CONFIG`.
- **Pub/Sub channels**, including the literal patterns of `PSUBSCRIBE`.
- **Identifiers become `*`**: numbers, dates, UUIDs, long tokens and e-mail
  addresses, as well as any part of a key with more than eight different values.
- **Warnings** for dangerous commands and for rules that ended up too broad.

The test suite installs the rules for 77 commands in a real server and checks
with `ACL DRYRUN` that each command is allowed, and that it no longer is when
any single rule is removed or weakened.

## Before you use the result

- **It only knows what it saw.** Exercise every feature of the application, and
  watch `ACL LOG` after deploying the rules.
- **`MONITOR` leaves out administrative commands** such as `CONFIG GET`. If the
  application needs them, add them by hand.
- **Commands and keys combine.** A user with `+del` and `~session:*` can delete
  sessions even if the application only deletes something else.
- **Module commands are not in the table.** They are allowed by name, with a
  warning to add the rules for their keys.

## Minimum supported Rust version

Rust 1.88.

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and use
[Discussions](https://github.com/fernandodilland/acl-scout/discussions) for questions.

## License

[acl-scout](https://github.com/fernandodilland/acl-scout) is released under the [MIT license](LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

The table in `src/commands.rs` is derived from Valkey's command definitions,
which are covered by the [BSD 3-Clause License](NOTICE-VALKEY).

This project is not affiliated with Valkey or Redis.
