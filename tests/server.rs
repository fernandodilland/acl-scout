//! Compares the generated rules with the verdict of a real server.
//!
//! ```sh
//! VALKEY_SERVER=/usr/bin/valkey-server cargo test --test server -- --ignored
//! ```
mod support;

use acl_scout::{Observer, Policy};
use support::{Reply, Server};

/// One command per line, chosen to cover every way of placing keys.
const COMMANDS: &str = "\
GET k:a
SET k:a v
SET k:a v GET
SET k:a v EX 10 NX
MSET k:a 1 k:b 2
MGET k:a k:b
DEL k:a k:b
EXISTS k:a
APPEND k:a x
INCR k:a
GETSET k:a v
GETDEL k:a
STRLEN k:a
EXPIRE k:a 10
TTL k:a
TYPE k:a
RENAME k:a k:b
COPY k:a k:b
OBJECT ENCODING k:a
MEMORY USAGE k:a
BITFIELD k:a GET u4 0
BITFIELD k:a SET u4 0 1
BITOP AND k:d k:a k:b
HSET h:a f v
HGETALL h:a
HINCRBY h:a f 1
HDEL h:a f
LPUSH l:a v
LMOVE l:a l:b LEFT RIGHT
LMPOP 2 l:a l:b LEFT
BLPOP l:a l:b 1
BLMPOP 1 2 l:a l:b LEFT
SADD s:a v
SINTERSTORE s:d s:a s:b
SINTERCARD 2 s:a s:b
SMOVE s:a s:b v
ZADD z:a 1 v
ZUNIONSTORE z:d 2 z:a z:b WEIGHTS 1 2
ZUNION 2 z:a z:b
ZRANGESTORE z:d z:a 0 1
ZDIFFSTORE z:d 2 z:a z:b
GEOADD g:a 1 1 v
GEORADIUS g:a 1 1 1 km STORE g:b
GEOSEARCHSTORE g:d g:a FROMLONLAT 1 1 BYRADIUS 1 km
SORT l:a LIMIT 0 1 STORE l:d
SORT l:a BY nosort ALPHA
SORT_RO l:a
PFADD p:a v
PFCOUNT p:a p:b
PFMERGE p:d p:a p:b
XADD x:a * f v
XREAD COUNT 1 STREAMS x:a x:b 0 0
XREADGROUP GROUP g c COUNT 1 STREAMS x:a x:b > >
XGROUP CREATE x:a g 0
XACK x:a g 1-1
XINFO STREAM x:a
XTRIM x:a MAXLEN 1
EVAL script 2 k:a k:b arg
EVALSHA sha 1 k:a
FCALL f 1 k:a
MIGRATE host 1 k:a 0 1
SCAN 0 MATCH k:*
KEYS *
PUBLISH c:a v
SUBSCRIBE c:a c:b
PSUBSCRIBE c:*
SPUBLISH c:a v
SSUBSCRIBE c:a
CONFIG GET maxmemory
CLIENT SETNAME x
INFO
PING
MULTI
WATCH k:a
WAIT 0 0
DUMP k:a
FLUSHDB";

fn install(server: &mut Server, rules: impl IntoIterator<Item = String>) {
    let mut args: Vec<_> = ["ACL", "SETUSER", "app", "reset", "on"]
        .map(String::from)
        .into();
    args.extend(rules);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    assert_eq!(server.send(&args), Reply::Text("OK".into()), "{args:?}");
}

/// Asks the server whether the user may run `command`.
fn allowed(server: &mut Server, command: &[&str]) -> bool {
    match server.send(&[&["ACL", "DRYRUN", "app"], command].concat()) {
        Reply::Text(verdict) => verdict == "OK",
        Reply::Error(error) => panic!("{command:?}: {error}"),
    }
}

fn split(commands: &str) -> Vec<Vec<&str>> {
    commands
        .lines()
        .map(|line| line.split(' ').collect())
        .collect()
}

fn policy(commands: &[Vec<&str>]) -> Policy {
    Observer::from_iter(commands).policy()
}

#[test]
#[ignore = "needs a server"]
fn every_rule_is_enough_and_none_is_superfluous() {
    let mut server = Server::start();
    for command in split(COMMANDS) {
        let policy = policy(std::slice::from_ref(&command));
        let rules: Vec<_> = policy.rules().collect();
        install(&mut server, rules.clone());
        assert!(
            allowed(&mut server, &command),
            "{command:?} needs more than {policy}"
        );
        assert_eq!(policy.check(&command), Ok(()), "{command:?}");

        for (i, rule) in rules
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.contains("reset") && *r != "-@all")
        {
            let mut fewer = rules.clone();
            fewer.remove(i);
            // Reading or writing alone has to be too little as well.
            if let Some(pattern) = rule.strip_prefix('~') {
                for weaker in [format!("%R~{pattern}"), format!("%W~{pattern}")] {
                    let mut weakened = fewer.clone();
                    weakened.push(weaker.clone());
                    install(&mut server, weakened);
                    let enough = allowed(&mut server, &command);
                    assert!(!enough, "{command:?} only needs {weaker}");
                }
            }
            install(&mut server, fewer);
            assert!(
                !allowed(&mut server, &command),
                "{command:?} does not need {rule}"
            );
        }
    }
}

#[test]
#[ignore = "needs a server"]
fn everything_together_is_still_allowed() {
    let mut server = Server::start();
    let commands = split(COMMANDS);
    let policy = policy(&commands);
    install(&mut server, policy.rules());
    for command in &commands {
        assert!(allowed(&mut server, command), "{command:?}");
    }
    for denied in split("GET other\nHGET h:a f\nPUBLISH other v\nCONFIG SET a b") {
        assert!(!allowed(&mut server, &denied), "{denied:?}");
        assert!(policy.check(&denied).is_err(), "{denied:?}");
    }
}

#[test]
#[ignore = "needs a server"]
fn unusual_names_make_valid_rules() {
    let mut server = Server::start();
    let keys = [
        "a b:c",
        "a*b:c",
        "a[1]:x",
        r"back\slash:x",
        "ñandú:x",
        "tab\t:x",
        "?:x",
        "~:x",
    ];
    let commands: Vec<_> = keys.iter().map(|key| vec!["GET", *key]).collect();
    install(&mut server, policy(&commands).rules());
    for command in &commands {
        assert!(allowed(&mut server, command), "{command:?}");
    }
    assert!(!allowed(&mut server, &["GET", "aXb:d"]));
}

#[test]
#[ignore = "needs a server"]
fn monitor_output_is_understood() {
    let mut server = Server::start();
    let mut watched = server.connect();
    assert_eq!(watched.send(&["MONITOR"]), Reply::Text("OK".into()));
    server.send(&["SET", "user:1", "a \"quoted\" \\ value\r\n"]);
    server.send(&["EVAL", "return redis.call('GET', KEYS[1])", "1", "user:2"]);

    let mut observer = Observer::new();
    for _ in 0..3 {
        observer.record_monitor_line(&watched.next_line()).unwrap();
    }
    assert_eq!(observer.policy().commands(), ["eval", "get", "set"]);
    assert_eq!(observer.policy().keys()[0].to_string(), "~user:*");
}
