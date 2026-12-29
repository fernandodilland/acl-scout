# acl-scout

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · **简体中文**

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![crates.io downloads](https://img.shields.io/crates/d/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![docs.rs](https://img.shields.io/docsrs/acl-scout?style=social&logo=docsdotrs)](https://docs.rs/acl-scout)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/acl-scout/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/acl-scout/actions/workflows/ci.yml)

观察应用向 [Valkey](https://valkey.io) 或 Redis 发送的命令，并生成允许这些命令的最小 ACL。

每个服务都应该有自己的用户，并且只拥有它需要的权限。手写这些规则很慢，而漏掉一个命令就意味着生产环境里的一个 `NOPERM` 错误。`acl-scout` 记录服务实际做了什么，并替你写出规则。它没有任何依赖。

## 在命令行中使用

```sh
cargo install acl-scout
timeout 60 valkey-cli monitor | acl-scout --user web
```

```text
user web on resetchannels -@all +get +publish +set %R~config:theme ~session:* &events
```

这一行可以直接放进 ACL 文件。其中的用户还没有密码，所以在你添加密码之前没有人能登录。

> [!WARNING]
> `MONITOR` 会拖慢服务器，并打印出每个客户端的数据。请在开发服务器上使用它，不要在生产环境中使用。

## 作为库使用

```sh
cargo add acl-scout
```

你可以自己记录命令，例如在测试套件中：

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

## 它替你处理的事情

- **读和写分开处理**。只被读取的键得到 `%R~`，只被写入的键得到 `%W~`。
- **键可以出现在任意位置**，例如 `XREAD … STREAMS`、`EVAL`、`ZUNIONSTORE` 或 `SORT … STORE`。这张表来自 Valkey 9.0 自身的命令定义。
- **子命令**。`CONFIG GET` 只放行 `+config|get`，而不是整个 `CONFIG`。
- **Pub/Sub 频道**，包括 `PSUBSCRIBE` 的字面模式。
- **标识符会变成 `*`** ：数字、日期、UUID、长令牌和电子邮件地址，以及键中不同取值超过八个的任何部分。
- **警告**：针对危险命令，以及最终过于宽泛的规则。

测试套件会在真实服务器上安装针对 77 个命令的规则，并用 `ACL DRYRUN` 检查每个命令都被允许，而且一旦移除或削弱任意一条规则，该命令就不再被允许。

## 使用结果之前

- **它只知道自己看到过的东西**。请把应用的每个功能都跑一遍，并在部署规则后关注 `ACL LOG`。
- **`MONITOR` 不包含管理类命令**，例如 `CONFIG GET`。如果应用需要这些命令，请手动添加。
- **命令和键会相互组合**。拥有 `+del` 和 `~session:*` 的用户可以删除会话，即使应用删除的只是别的东西。
- **模块命令不在表中**。它们按名称放行，同时给出警告，提醒你为它们的键添加规则。

## 最低支持的 Rust 版本

Rust 1.88。

## 参与贡献

欢迎提交 bug 报告、想法和 pull request。请先阅读 [CONTRIBUTING.md](../CONTRIBUTING.md)，有问题请到 [Discussions](https://github.com/fernandodilland/acl-scout/discussions) 提问。

## 许可证

[acl-scout](https://github.com/fernandodilland/acl-scout) 基于 [MIT 许可证](../LICENSE)发布。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland)。

`src/commands.rs` 中的表派生自 Valkey 的命令定义，这些定义受 [BSD 3-Clause 许可证](../NOTICE-VALKEY)约束。

本项目与 Valkey 或 Redis 没有任何关联。
