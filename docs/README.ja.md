# acl-scout

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **日本語** · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![crates.io downloads](https://img.shields.io/crates/d/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![docs.rs](https://img.shields.io/docsrs/acl-scout?style=social&logo=docsdotrs)](https://docs.rs/acl-scout)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/acl-scout/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/acl-scout/actions/workflows/ci.yml)

アプリケーションが [Valkey](https://valkey.io) や Redis に送るコマンドを監視し、それらを許可する最小限の ACL を生成します。

サービスごとに専用のユーザーを用意し、必要な権限だけを与えるのが望ましい運用です。しかし、そのルールを手作業で書くのは時間がかかり、コマンドを 1 つ書き忘れるだけで本番環境で `NOPERM` エラーになります。`acl-scout` はサービスが実際に行っている操作を記録し、ルールを代わりに書き出します。依存クレートはありません。

## コマンドラインから使う

```sh
cargo install acl-scout
timeout 60 valkey-cli monitor | acl-scout --user web
```

```text
user web on resetchannels -@all +get +publish +set %R~config:theme ~session:* &events
```

この行は ACL ファイルにそのまま記述できます。このユーザーにはまだパスワードがないため、追加するまで誰もログインできません。

> [!WARNING]
> `MONITOR` はサーバーの速度を低下させ、すべてのクライアントのデータを出力します。本番環境ではなく、開発用サーバーで使用してください。

## ライブラリとして使う

```sh
cargo add acl-scout
```

テストスイートなどで、コマンドを自分で記録することもできます。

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

## 対応していること

- **読み取りと書き込みを区別します。** 読み取りだけのキーには `%R~`、書き込みだけのキーには `%W~` が付きます。
- **キーはどの位置にあっても認識します。** `XREAD … STREAMS`、`EVAL`、`ZUNIONSTORE`、`SORT … STORE` などが該当します。対応表は Valkey 9.0 自体のコマンド定義に基づいています。
- **サブコマンドに対応します。** `CONFIG GET` に対して許可するのは `+config|get` であり、`CONFIG` 全体ではありません。
- **Pub/Sub のチャンネルに対応します。** `PSUBSCRIBE` のリテラルパターンも含みます。
- **識別子は `*` にまとめます。** 数値、日付、UUID、長いトークン、メールアドレスのほか、キーの中で 8 種類を超える値を持つ部分も対象です。
- **警告を出します。** 危険なコマンドや、範囲が広くなりすぎたルールが対象です。

テストスイートでは、77 個のコマンドに対するルールを実際のサーバーに設定し、`ACL DRYRUN` を使って、各コマンドが許可されること、そしてルールをどれか 1 つでも削除するか弱めると許可されなくなることを確認しています。

## 結果を使う前に

- **把握できるのは、観測した操作だけです。** アプリケーションのすべての機能を実行し、ルールを適用した後は `ACL LOG` を監視してください。
- **`MONITOR` の出力には `CONFIG GET` などの管理コマンドが含まれません。** アプリケーションで必要な場合は、手作業で追加してください。
- **コマンドとキーは組み合わせて適用されます。** `+del` と `~session:*` を持つユーザーは、アプリケーションが別のものしか削除していなくても、セッションを削除できます。
- **モジュールのコマンドは対応表にありません。** コマンド名で許可し、そのキーに対するルールを追加するよう警告を出します。

## サポートする最小の Rust バージョン

Rust 1.88 です。

## コントリビューション

バグ報告、アイデア、プルリクエストを歓迎します。まず [CONTRIBUTING.md](../CONTRIBUTING.md) をお読みください。質問には [Discussions](https://github.com/fernandodilland/acl-scout/discussions) をご利用ください。

## ライセンス

[acl-scout](https://github.com/fernandodilland/acl-scout) は [MIT ライセンス](../LICENSE)の下で公開されています。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

`src/commands.rs` の対応表は Valkey のコマンド定義から派生したもので、これには [BSD 3-Clause License](../NOTICE-VALKEY) が適用されます。

このプロジェクトは Valkey および Redis とは提携していません。
