# acl-scout

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · **Français** · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![crates.io downloads](https://img.shields.io/crates/d/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![docs.rs](https://img.shields.io/docsrs/acl-scout?style=social&logo=docsdotrs)](https://docs.rs/acl-scout)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/acl-scout/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/acl-scout/actions/workflows/ci.yml)

Observez les commandes qu'une application envoie à [Valkey](https://valkey.io) ou
Redis et générez la plus petite ACL qui les autorise.

Chaque service devrait avoir son propre utilisateur avec uniquement les
permissions dont il a besoin. Écrire ces règles à la main est long, et une seule
commande oubliée se traduit par une erreur `NOPERM` en production. `acl-scout`
enregistre ce que le service fait réellement et écrit les règles pour vous. Il
n'a aucune dépendance.

## En ligne de commande

```sh
cargo install acl-scout
timeout 60 valkey-cli monitor | acl-scout --user web
```

```text
user web on resetchannels -@all +get +publish +set %R~config:theme ~session:* &events
```

La ligne peut être placée dans un fichier ACL. Son utilisateur n'a pas encore de
mot de passe : personne ne peut donc se connecter tant que vous n'en ajoutez pas.

> [!WARNING]
> `MONITOR` ralentit le serveur et affiche les données de tous les clients.
> Utilisez-le sur un serveur de développement, pas en production.

## En tant que bibliothèque

```sh
cargo add acl-scout
```

Enregistrez vous-même les commandes, par exemple dans votre suite de tests :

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

## Ce qu'il prend en charge

- **La lecture et l'écriture sont séparées.** Une clé uniquement lue reçoit
  `%R~`, et une clé uniquement écrite reçoit `%W~`.
- **Des clés à n'importe quelle position**, comme dans `XREAD … STREAMS`, `EVAL`,
  `ZUNIONSTORE` ou `SORT … STORE`. La table provient des définitions de commandes
  de Valkey 9.0.
- **Les sous-commandes.** `CONFIG GET` autorise `+config|get`, et non tout
  `CONFIG`.
- **Les canaux Pub/Sub**, y compris les motifs littéraux de `PSUBSCRIBE`.
- **Les identifiants deviennent `*`** : nombres, dates, UUID, longs jetons et
  adresses e-mail, ainsi que toute partie d'une clé qui prend plus de huit valeurs
  différentes.
- **Des avertissements** pour les commandes dangereuses et pour les règles qui se
  sont révélées trop larges.

La suite de tests installe les règles de 77 commandes dans un serveur réel et
vérifie avec `ACL DRYRUN` que chaque commande est autorisée, et qu'elle ne l'est
plus dès qu'une seule règle est supprimée ou affaiblie.

## Avant d'utiliser le résultat

- **Il ne connaît que ce qu'il a vu.** Exercez toutes les fonctionnalités de
  l'application, et surveillez `ACL LOG` après avoir déployé les règles.
- **`MONITOR` omet les commandes d'administration** telles que `CONFIG GET`. Si
  l'application en a besoin, ajoutez-les à la main.
- **Les commandes et les clés se combinent.** Un utilisateur disposant de `+del`
  et de `~session:*` peut supprimer des sessions, même si l'application ne
  supprime que d'autres choses.
- **Les commandes des modules ne figurent pas dans la table.** Elles sont
  autorisées par leur nom, avec un avertissement vous invitant à ajouter les
  règles pour leurs clés.

## Version minimale de Rust prise en charge

Rust 1.88.

## Contribuer

Les signalements de bugs, les idées et les pull requests sont les bienvenus.
Lisez d'abord [CONTRIBUTING.md](../CONTRIBUTING.md), et utilisez les
[Discussions](https://github.com/fernandodilland/acl-scout/discussions) pour vos
questions.

## Licence

[acl-scout](https://github.com/fernandodilland/acl-scout) est distribué sous la
[licence MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

La table de `src/commands.rs` est dérivée des définitions de commandes de Valkey,
qui sont couvertes par la [licence BSD 3-Clause](../NOTICE-VALKEY).

Ce projet n'est pas affilié à Valkey ni à Redis.
