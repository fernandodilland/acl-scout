# acl-scout

[English](../README.md) · **Español** · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![crates.io downloads](https://img.shields.io/crates/d/acl-scout?style=social&logo=rust)](https://crates.io/crates/acl-scout)
[![docs.rs](https://img.shields.io/docsrs/acl-scout?style=social&logo=docsdotrs)](https://docs.rs/acl-scout)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/acl-scout/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/acl-scout/actions/workflows/ci.yml)

Observa los comandos que una aplicación envía a [Valkey](https://valkey.io) o
Redis y genera la ACL más pequeña que los permite.

Cada servicio debe tener su propio usuario con solo los permisos que necesita.
Escribir esas reglas a mano es lento, y un comando olvidado significa un error
`NOPERM` en producción. `acl-scout` registra lo que el servicio hace en realidad y
escribe las reglas por ti. No tiene dependencias.

## Desde la línea de comandos

```sh
cargo install acl-scout
timeout 60 valkey-cli monitor | acl-scout --user web
```

```text
user web on resetchannels -@all +get +publish +set %R~config:theme ~session:* &events
```

La línea tiene el formato de un archivo de ACL. Su usuario todavía no tiene
contraseña, así que nadie puede iniciar sesión hasta que le agregues una.

> [!WARNING]
> `MONITOR` vuelve más lento el servidor e imprime los datos de todos los
> clientes. Úsalo en un servidor de desarrollo, no en producción.

## Como biblioteca

```sh
cargo add acl-scout
```

Registra los comandos tú mismo, por ejemplo en tu suite de pruebas:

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

## De qué se encarga

- **La lectura y la escritura se mantienen separadas.** Una llave que solo se lee
  recibe `%R~`, y una que solo se escribe recibe `%W~`.
- **Llaves en cualquier posición**, como en `XREAD … STREAMS`, `EVAL`,
  `ZUNIONSTORE` o `SORT … STORE`. La tabla viene de las definiciones de comandos
  del propio Valkey 9.0.
- **Subcomandos.** `CONFIG GET` permite `+config|get`, no todo `CONFIG`.
- **Canales de Pub/Sub**, incluidos los patrones literales de `PSUBSCRIBE`.
- **Los identificadores se convierten en `*`**: números, fechas, UUID, tokens
  largos y direcciones de correo, así como cualquier parte de una llave con más de
  ocho valores distintos.
- **Advertencias** para los comandos peligrosos y para las reglas que quedaron
  demasiado amplias.

La suite de pruebas instala las reglas de 77 comandos en un servidor real y
comprueba con `ACL DRYRUN` que cada comando esté permitido, y que deje de estarlo
cuando se quita o se debilita cualquier regla.

## Antes de usar el resultado

- **Solo sabe lo que vio.** Ejercita todas las funciones de la aplicación, y
  vigila `ACL LOG` después de desplegar las reglas.
- **`MONITOR` omite los comandos administrativos** como `CONFIG GET`. Si la
  aplicación los necesita, agrégalos a mano.
- **Los comandos y las llaves se combinan.** Un usuario con `+del` y `~session:*`
  puede borrar sesiones aunque la aplicación solo borre otra cosa.
- **Los comandos de módulos no están en la tabla.** Se permiten por nombre, con
  una advertencia para que agregues las reglas de sus llaves.

## Versión mínima de Rust

Rust 1.88.

## Cómo contribuir

Los reportes de errores, las ideas y los pull requests son bienvenidos. Primero
lee [CONTRIBUTING.md](../CONTRIBUTING.md), y usa
[Discussions](https://github.com/fernandodilland/acl-scout/discussions) para las preguntas.

## Licencia

[acl-scout](https://github.com/fernandodilland/acl-scout) se publica bajo la [licencia MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

La tabla de `src/commands.rs` se deriva de las definiciones de comandos de
Valkey, que están cubiertas por la [licencia BSD de 3 cláusulas](../NOTICE-VALKEY).

Este proyecto no tiene relación con Valkey ni con Redis.
