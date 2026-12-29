# acl-scout

[English](../README.md) · [Español](README.es.md) · **Português** · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![crates.io downloads](https://img.shields.io/crates/d/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![docs.rs](https://img.shields.io/docsrs/acl-scout?style=social&logo=docsdotrs)](https://docs.rs/acl-scout)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/acl-scout/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/acl-scout/actions/workflows/ci.yml)

Observe os comandos que uma aplicação envia ao [Valkey](https://valkey.io) ou ao
Redis e gere a menor ACL que os permite.

Cada serviço deveria ter seu próprio usuário, apenas com as permissões de que
precisa. Escrever essas regras à mão é demorado, e um único comando esquecido
significa um erro `NOPERM` em produção. O `acl-scout` registra o que o serviço
realmente faz e escreve as regras para você. Ele não tem dependências.

## Pela linha de comando

```sh
cargo install acl-scout
timeout 60 valkey-cli monitor | acl-scout --user web
```

```text
user web on resetchannels -@all +get +publish +set %R~config:theme ~session:* &events
```

A linha pode ser colocada em um arquivo de ACL. O usuário dela ainda não tem
senha, portanto ninguém consegue fazer login até que você adicione uma.

> [!WARNING]
> O `MONITOR` deixa o servidor mais lento e imprime os dados de todos os
> clientes. Use-o em um servidor de desenvolvimento, não em produção.

## Como biblioteca

```sh
cargo add acl-scout
```

Registre você mesmo os comandos, por exemplo na sua suíte de testes:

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

## Do que ele cuida

- **Leitura e escrita ficam separadas.** Uma chave que só é lida recebe `%R~`, e
  uma que só é escrita recebe `%W~`.
- **Chaves em qualquer posição**, como em `XREAD … STREAMS`, `EVAL`,
  `ZUNIONSTORE` ou `SORT … STORE`. A tabela vem das definições de comandos do
  próprio Valkey 9.0.
- **Subcomandos.** `CONFIG GET` permite `+config|get`, não todo o `CONFIG`.
- **Canais de Pub/Sub**, incluindo os padrões literais de `PSUBSCRIBE`.
- **Identificadores viram `*`**: números, datas, UUIDs, tokens longos e
  endereços de e-mail, assim como qualquer parte de uma chave com mais de oito
  valores diferentes.
- **Avisos** para comandos perigosos e para regras que ficaram amplas demais.

A suíte de testes instala as regras de 77 comandos em um servidor real e
verifica com `ACL DRYRUN` que cada comando é permitido, e que deixa de ser
quando qualquer uma das regras é removida ou enfraquecida.

## Antes de usar o resultado

- **Ele só conhece o que viu.** Exercite todas as funcionalidades da aplicação
  e acompanhe o `ACL LOG` depois de implantar as regras.
- **O `MONITOR` deixa de fora comandos administrativos**, como `CONFIG GET`. Se
  a aplicação precisar deles, adicione-os à mão.
- **Comandos e chaves se combinam.** Um usuário com `+del` e `~session:*` pode
  excluir sessões mesmo que a aplicação só exclua outra coisa.
- **Comandos de módulos não estão na tabela.** Eles são permitidos pelo nome,
  com um aviso para você adicionar as regras das chaves deles.

## Versão mínima de Rust suportada

Rust 1.88.

## Como contribuir

Relatos de bugs, ideias e pull requests são bem-vindos. Leia primeiro o
[CONTRIBUTING.md](../CONTRIBUTING.md) e use as
[Discussions](https://github.com/fernandodilland/acl-scout/discussions) para
perguntas.

## Licença

O [acl-scout](https://github.com/fernandodilland/acl-scout) é distribuído sob a
[licença MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

A tabela em `src/commands.rs` é derivada das definições de comandos do Valkey,
que são cobertas pela [Licença BSD de 3 Cláusulas](../NOTICE-VALKEY).

Este projeto não é afiliado ao Valkey nem ao Redis.
