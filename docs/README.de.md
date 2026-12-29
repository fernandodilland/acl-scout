# acl-scout

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · **Deutsch** · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![crates.io downloads](https://img.shields.io/crates/d/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![docs.rs](https://img.shields.io/docsrs/acl-scout?style=social&logo=docsdotrs)](https://docs.rs/acl-scout)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/acl-scout/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/acl-scout/actions/workflows/ci.yml)

Beobachte die Befehle, die eine Anwendung an [Valkey](https://valkey.io) oder
Redis schickt, und erzeuge die kleinste ACL, die sie erlaubt.

Jeder Dienst sollte einen eigenen Benutzer haben, mit nur den Berechtigungen, die
er braucht. Diese Regeln von Hand zu schreiben ist mühsam, und ein vergessener
Befehl bedeutet einen `NOPERM`-Fehler in der Produktion. `acl-scout` zeichnet
auf, was der Dienst wirklich tut, und schreibt die Regeln für dich. Es hat keine
Abhängigkeiten.

## Von der Kommandozeile

```sh
cargo install acl-scout
timeout 60 valkey-cli monitor | acl-scout --user web
```

```text
user web on resetchannels -@all +get +publish +set %R~config:theme ~session:* &events
```

Die Zeile passt in eine ACL-Datei. Ihr Benutzer hat noch kein Passwort, also kann
sich niemand anmelden, bis du eines hinzufügst.

> [!WARNING]
> `MONITOR` bremst den Server und gibt die Daten aller Clients aus. Verwende es
> auf einem Entwicklungsserver, nicht in der Produktion.

## Als Bibliothek

```sh
cargo add acl-scout
```

Zeichne die Befehle selbst auf, zum Beispiel in deiner Testsuite:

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

## Worum es sich kümmert

- **Lesen und Schreiben bleiben getrennt.** Ein Schlüssel, der nur gelesen wird,
  bekommt `%R~`, und einer, der nur geschrieben wird, bekommt `%W~`.
- **Schlüssel an beliebiger Position**, wie bei `XREAD … STREAMS`, `EVAL`,
  `ZUNIONSTORE` oder `SORT … STORE`. Die Tabelle stammt aus den
  Befehlsdefinitionen von Valkey 9.0 selbst.
- **Unterbefehle.** `CONFIG GET` erlaubt `+config|get`, nicht ganz `CONFIG`.
- **Pub/Sub-Channels**, einschließlich der wörtlichen Muster von `PSUBSCRIBE`.
- **Bezeichner werden zu `*`**: Zahlen, Datumsangaben, UUIDs, lange Token und
  E-Mail-Adressen sowie jeder Teil eines Schlüssels mit mehr als acht
  verschiedenen Werten.
- **Warnungen** bei gefährlichen Befehlen und bei Regeln, die zu weit gefasst
  ausgefallen sind.

Die Testsuite installiert die Regeln für 77 Befehle in einem echten Server und
prüft mit `ACL DRYRUN`, dass jeder Befehl erlaubt ist und dass er es nicht mehr
ist, sobald eine einzelne Regel entfernt oder abgeschwächt wird.

## Bevor du das Ergebnis verwendest

- **Es kennt nur, was es gesehen hat.** Nutze jede Funktion der Anwendung und
  behalte nach dem Ausrollen der Regeln `ACL LOG` im Auge.
- **`MONITOR` lässt administrative Befehle aus**, etwa `CONFIG GET`. Wenn die
  Anwendung sie braucht, füge sie von Hand hinzu.
- **Befehle und Schlüssel werden kombiniert.** Ein Benutzer mit `+del` und
  `~session:*` kann Sitzungen löschen, auch wenn die Anwendung nur etwas anderes
  löscht.
- **Modulbefehle stehen nicht in der Tabelle.** Sie werden namentlich erlaubt,
  mit der Warnung, die Regeln für ihre Schlüssel zu ergänzen.

## Minimal unterstützte Rust-Version

Rust 1.88.

## Mitwirken

Fehlerberichte, Ideen und Pull Requests sind willkommen. Lies zuerst
[CONTRIBUTING.md](../CONTRIBUTING.md) und nutze die
[Discussions](https://github.com/fernandodilland/acl-scout/discussions) für
Fragen.

## Lizenz

[acl-scout](https://github.com/fernandodilland/acl-scout) wird unter der
[MIT-Lizenz](../LICENSE) veröffentlicht.
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

Die Tabelle in `src/commands.rs` ist aus den Befehlsdefinitionen von Valkey
abgeleitet, die unter der [BSD-3-Clause-Lizenz](../NOTICE-VALKEY) stehen.

Dieses Projekt steht in keiner Verbindung zu Valkey oder Redis.
