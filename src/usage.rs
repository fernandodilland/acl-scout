//! Which permissions a single command needs.
use crate::commands::COMMANDS;

/// Permission bits for a key. Zero means that any rule for the key will do.
pub(crate) const READ: u8 = 1;
pub(crate) const WRITE: u8 = 2;

pub(crate) struct Command {
    /// Lower case. Subcommands are written as `container|name`.
    pub(crate) name: &'static str,
    /// Always allowed, even before logging in.
    pub(crate) open: bool,
    /// Administrative, or in the server's `@dangerous` category.
    pub(crate) dangerous: bool,
    pub(crate) keys: &'static [KeySpec],
}

/// Where the keys of a command are. This mirrors Valkey's key specifications.
pub(crate) struct KeySpec {
    pub(crate) access: u8,
    pub(crate) begin: Begin,
    pub(crate) find: Find,
}

pub(crate) enum Begin {
    /// At a fixed position.
    Index(usize),
    /// After a keyword, looked for from a position. Negative positions count
    /// from the end and search backwards.
    Keyword(&'static str, isize),
}

pub(crate) enum Find {
    /// Up to `last`, relative to the first key or, if negative, to the end.
    Range {
        last: isize,
        step: usize,
        limit: usize,
    },
    /// The number of keys is itself an argument.
    KeyNum {
        count: usize,
        first: usize,
        step: usize,
    },
}

/// What one command needs.
pub(crate) struct Usage<'a> {
    /// The name to use in a rule, such as `get` or `config|get`.
    pub(crate) command: String,
    /// Its entry in the table, if it is a known command.
    pub(crate) entry: Option<&'static Command>,
    pub(crate) keys: Vec<(&'a [u8], u8)>,
    pub(crate) channels: Vec<&'a [u8]>,
    /// Patterns given to `PSUBSCRIBE`, which rules must repeat to the letter.
    pub(crate) channel_patterns: Vec<&'a [u8]>,
    /// `SORT` with `BY` or `GET` reads keys that cannot be known beforehand, so
    /// the server asks for read access to all of them.
    pub(crate) reads_everything: bool,
}

impl Usage<'_> {
    /// Whether every connection may run the command without permission.
    pub(crate) fn is_open(&self) -> bool {
        self.entry.is_some_and(|c| c.open)
    }
}

fn find(name: &str) -> Option<&'static Command> {
    COMMANDS
        .binary_search_by(|c| c.name.cmp(name))
        .ok()
        .map(|i| &COMMANDS[i])
}

fn is(argument: &[u8], keyword: &str) -> bool {
    argument.eq_ignore_ascii_case(keyword.as_bytes())
}

/// Lower-cases a command name and makes it safe to place in a rule.
fn clean(name: &[u8]) -> String {
    name.escape_ascii()
        .to_string()
        .replace([' ', '|'], "?")
        .to_ascii_lowercase()
}

/// Works out what `args` needs. Returns `None` for an empty command.
pub(crate) fn usage<'a>(args: &[&'a [u8]]) -> Option<Usage<'a>> {
    let name = clean(args.first()?);
    let subcommand = args
        .get(1)
        .and_then(|sub| find(&format!("{name}|{}", clean(sub))));
    let command = subcommand.or_else(|| find(&name));

    let mut usage = Usage {
        command: command.map_or(name, |c| c.name.to_owned()),
        entry: command,
        keys: Vec::new(),
        channels: Vec::new(),
        channel_patterns: Vec::new(),
        reads_everything: false,
    };
    for spec in command.map_or(&[][..], |c| c.keys) {
        let positions = positions(spec, args);
        usage
            .keys
            .extend(positions.into_iter().map(|i| (args[i], spec.access)));
    }
    adjust(&mut usage, args);
    Some(usage)
}

/// The positions of the keys that `spec` describes. Malformed commands have
/// none, just as the server would reject them.
fn positions(spec: &KeySpec, args: &[&[u8]]) -> Vec<usize> {
    let begin = match spec.begin {
        Begin::Index(index) => Some(index),
        Begin::Keyword(keyword, from) => {
            let found = |i: &usize| is(args[*i], keyword);
            let skip = from.unsigned_abs();
            let position = if from >= 0 {
                (skip..args.len()).find(found)
            } else {
                (1..(args.len() + 1).saturating_sub(skip)).rev().find(found)
            };
            position.map(|i| i + 1)
        }
    };
    let Some(begin) = begin.filter(|i| *i < args.len()) else {
        return Vec::new();
    };
    let (first, end, step) = match spec.find {
        Find::Range { last, step, limit } => {
            let rest = args.len() - begin;
            // The end is exclusive, hence the additional one.
            let end = match (last, limit) {
                (0.., _) => begin.saturating_add_signed(last) + 1,
                (_, 0) => (args.len() + 1).saturating_add_signed(last),
                (_, limit) => (begin + rest / limit + 1).saturating_add_signed(last),
            };
            (begin, end, step)
        }
        Find::KeyNum { count, first, step } => {
            let count = args
                .get(begin + count)
                .and_then(|n| str::from_utf8(n).ok()?.parse().ok());
            let count: usize = count.unwrap_or(0);
            let first = begin + first;
            (
                first,
                first.saturating_add(count.saturating_mul(step)),
                step,
            )
        }
    };
    if end > args.len() {
        Vec::new()
    } else {
        (first..end).step_by(step.max(1)).collect()
    }
}

/// Handles the commands whose needs depend on their arguments.
fn adjust<'a>(usage: &mut Usage<'a>, args: &[&'a [u8]]) {
    match usage.command.as_str() {
        // Plain SET only writes. With GET it also returns the old value.
        "set" if !args.iter().skip(3).any(|a| is(a, "get")) => {
            usage
                .keys
                .iter_mut()
                .for_each(|(_, access)| *access = WRITE);
        }
        "bitfield" if bitfield_only_reads(args) => {
            usage.keys.iter_mut().for_each(|(_, access)| *access = READ);
        }
        "sort" | "sort_ro" => {
            let mut i = 2;
            while i < args.len() {
                let next = args.get(i + 1).copied();
                match next {
                    Some(_) if is(args[i], "limit") => i += 2,
                    Some(by) if is(args[i], "by") => {
                        usage.reads_everything |= by.contains(&b'*');
                        i += 1;
                    }
                    Some(get) if is(args[i], "get") => {
                        usage.reads_everything |= get != b"#";
                        i += 1;
                    }
                    Some(target) if is(args[i], "store") => {
                        usage.keys.push((target, WRITE));
                        i += 1;
                    }
                    _ => {}
                }
                i += 1;
            }
        }
        // The single key is an empty string when KEYS is used instead.
        "migrate" => usage.keys.retain(|(key, _)| !key.is_empty()),
        "publish" | "spublish" => usage.channels.extend(args.get(1)),
        "subscribe" | "ssubscribe" => usage.channels.extend(&args[1..]),
        "psubscribe" => usage.channel_patterns.extend(&args[1..]),
        _ => {}
    }
}

fn bitfield_only_reads(args: &[&[u8]]) -> bool {
    let mut i = 2;
    while i < args.len() {
        i += match args[i] {
            a if is(a, "get") => 3,
            a if is(a, "overflow") => 2,
            _ => return false,
        };
    }
    true
}
