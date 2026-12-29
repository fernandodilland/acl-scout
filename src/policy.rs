use crate::{
    glob::{covers, literal, tokens},
    usage::{READ, WRITE, usage},
};
use std::fmt;

/// What a rule allows to do with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::exhaustive_enums)]
pub enum Access {
    /// Read its data: `%R~`.
    Read,
    /// Change it without seeing its data: `%W~`.
    Write,
    /// Both: `~`.
    ReadWrite,
}

impl Access {
    pub(crate) fn from_bits(bits: u8) -> Option<Self> {
        match bits & (READ | WRITE) {
            READ => Some(Self::Read),
            WRITE => Some(Self::Write),
            0 => None,
            _ => Some(Self::ReadWrite),
        }
    }

    fn bits(self) -> u8 {
        match self {
            Self::Read => READ,
            Self::Write => WRITE,
            Self::ReadWrite => READ | WRITE,
        }
    }

    pub(crate) fn includes(self, other: Self) -> bool {
        self.bits() & other.bits() == other.bits()
    }
}

/// Access to the keys that match a pattern.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyRule {
    pub(crate) pattern: String,
    pub(crate) access: Access,
}

impl KeyRule {
    /// The pattern, without the `~`.
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// What may be done with matching keys.
    #[must_use]
    pub fn access(&self) -> Access {
        self.access
    }
}

impl fmt::Display for KeyRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.access {
            Access::Read => "%R~",
            Access::Write => "%W~",
            Access::ReadWrite => "~",
        })?;
        f.write_str(&self.pattern)
    }
}

/// Something about a [`Policy`] that a person should look at.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Warning {
    /// The application uses an administrative or otherwise dangerous command.
    DangerousCommand(String),
    /// `SORT` with `BY` or `GET` requires read access to every key.
    SortReadsEverything,
    /// The command is not in the table, so its keys are not covered.
    UnknownCommand(String),
    /// A pattern given to `PSUBSCRIBE` contains characters that do not fit in a
    /// rule.
    UnsupportedChannelPattern(String),
    /// The keys have no common structure, so the rules allow all of them.
    WholeKeyspace,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DangerousCommand(name) => write!(f, "`{name}` is a dangerous command"),
            Self::SortReadsEverything => {
                f.write_str("SORT with BY or GET requires read access to every key")
            }
            Self::UnknownCommand(name) => {
                write!(
                    f,
                    "`{name}` is not a known command; add rules for its keys by hand"
                )
            }
            Self::UnsupportedChannelPattern(pattern) => {
                write!(
                    f,
                    "the channel pattern \"{pattern}\" does not fit in a rule"
                )
            }
            Self::WholeKeyspace => {
                f.write_str("the keys have no common structure, so every key is allowed")
            }
        }
    }
}

/// Why a [`Policy`] does not allow a command.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Denied {
    /// The command itself is not allowed.
    Command(String),
    /// A key is not covered by any rule with enough access.
    Key(Vec<u8>),
    /// A channel is not covered by any rule.
    Channel(Vec<u8>),
}

impl fmt::Display for Denied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Command(name) => write!(f, "no permission to run `{name}`"),
            Self::Key(key) => write!(f, "no permission for the key \"{}\"", key.escape_ascii()),
            Self::Channel(channel) => {
                write!(
                    f,
                    "no permission for the channel \"{}\"",
                    channel.escape_ascii()
                )
            }
        }
    }
}

impl std::error::Error for Denied {}

/// A set of ACL rules, produced by [`Observer::policy`](crate::Observer::policy).
///
/// Its [`Display`](fmt::Display) form is the list of rules, ready to be placed
/// after `ACL SETUSER <name>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub(crate) commands: Vec<String>,
    pub(crate) keys: Vec<KeyRule>,
    pub(crate) channels: Vec<String>,
    pub(crate) warnings: Vec<Warning>,
}

impl Policy {
    /// The allowed commands in alphabetical order, such as `get` or
    /// `config|get`.
    #[must_use]
    pub fn commands(&self) -> &[String] {
        &self.commands
    }

    /// The rules for keys, ordered by pattern.
    #[must_use]
    pub fn keys(&self) -> &[KeyRule] {
        &self.keys
    }

    /// The patterns for Pub/Sub channels, in alphabetical order.
    #[must_use]
    pub fn channels(&self) -> &[String] {
        &self.channels
    }

    /// What to review before using the rules.
    #[must_use]
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    /// The individual rules, as separate arguments for `ACL SETUSER`.
    ///
    /// They start by taking away every command and channel. They do not remove
    /// key patterns that the user already has: send `resetkeys` first when
    /// changing an existing user.
    pub fn rules(&self) -> impl Iterator<Item = String> {
        ["resetchannels".to_owned(), "-@all".to_owned()]
            .into_iter()
            .chain(self.commands.iter().map(|c| format!("+{c}")))
            .chain(self.keys.iter().map(ToString::to_string))
            .chain(self.channels.iter().map(|c| format!("&{c}")))
    }

    /// The line for an ACL file that creates the user `name`.
    ///
    /// The user has no password, so nobody can log in until you add one, either
    /// as `>password` or as `#` followed by its SHA-256 hash.
    #[must_use]
    pub fn user_line(&self, name: &str) -> String {
        format!("user {name} on {self}")
    }

    /// Checks a command against the rules without a server.
    ///
    /// This is handy in a test that fails when the application starts using
    /// something its user is not allowed to. The server has the last word: use
    /// `ACL DRYRUN` to ask it.
    ///
    /// # Errors
    ///
    /// Returns the first thing that is not allowed.
    ///
    /// ```
    /// use acl_scout::{Denied, Observer};
    ///
    /// let policy = Observer::from_iter([["GET", "user:1"]]).policy();
    /// assert_eq!(policy.check(&["GET", "user:2"]), Ok(()));
    /// assert_eq!(policy.check(&["DEL", "user:2"]), Err(Denied::Command("del".into())));
    /// assert_eq!(policy.check(&["GET", "admin"]), Err(Denied::Key(b"admin".to_vec())));
    /// ```
    pub fn check(&self, args: &[impl AsRef<[u8]>]) -> Result<(), Denied> {
        let args: Vec<&[u8]> = args.iter().map(AsRef::as_ref).collect();
        let Some(usage) = usage(&args).filter(|u| !u.is_open()) else {
            return Ok(());
        };
        if !self.commands.contains(&usage.command) {
            return Err(Denied::Command(usage.command));
        }
        let readable = usage.reads_everything.then_some((&b"*"[..], READ));
        for (key, access) in usage.keys.into_iter().chain(readable) {
            let allowed = self.keys.iter().any(|rule| {
                rule.access.bits() & access == access
                    && covers(&tokens(&rule.pattern), &literal(key))
            });
            if !allowed {
                return Err(Denied::Key(key.to_vec()));
            }
        }
        for channel in usage.channels {
            if !self
                .channels
                .iter()
                .any(|rule| covers(&tokens(rule), &literal(channel)))
            {
                return Err(Denied::Channel(channel.to_vec()));
            }
        }
        for pattern in usage.channel_patterns {
            if !self
                .channels
                .iter()
                .any(|rule| rule == "*" || rule.as_bytes() == pattern)
            {
                return Err(Denied::Channel(pattern.to_vec()));
            }
        }
        Ok(())
    }
}

impl fmt::Display for Policy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, rule) in self.rules().enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            f.write_str(&rule)?;
        }
        Ok(())
    }
}
