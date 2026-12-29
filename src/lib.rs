//! Watch the commands an application sends to Valkey or Redis and generate the
//! smallest access control list (ACL) that allows them.
//!
//! Giving every service its own user with only the permissions it needs is good
//! practice, but writing those rules by hand is slow, and one forgotten command
//! means a `NOPERM` error in production. This crate works the other way round:
//! record what the service really does, for instance while its tests run, and
//! get the rules.
//!
//! ```
//! use acl_scout::Observer;
//!
//! let mut observer = Observer::new();
//! observer.record(&["SET", "session:8412", "data", "EX", "3600"]);
//! observer.record(&["GET", "session:97"]);
//! observer.record(&["GET", "config:theme"]);
//! observer.record(&["PUBLISH", "events", "login"]);
//!
//! let policy = observer.policy();
//! assert_eq!(
//!     policy.user_line("web"),
//!     "user web on resetchannels -@all +get +publish +set \
//!      %R~config:theme ~session:* &events",
//! );
//! ```
//!
//! The line fits an ACL file. Its user has no password yet, so nobody can log in
//! until you add one.
//!
//! # From `MONITOR`
//!
//! [`Observer::record_monitor_line`] reads the output of the `MONITOR` command,
//! so an application can be observed without changing it. The `acl-scout` binary
//! does the same from the command line:
//!
//! ```sh
//! timeout 60 valkey-cli monitor | acl-scout --user web
//! ```
//!
//! `MONITOR` slows the server down considerably and prints the data of every
//! client, so use it on a development server. It also leaves out administrative
//! commands such as `CONFIG GET`, for security reasons. If the application needs
//! them, add them with [`Observer::record`].
//!
//! # How keys become patterns
//!
//! Keys are split at `:`. A segment that looks like an identifier (a number, a
//! date, a UUID, a long token or an e-mail address) becomes `*`. So does a
//! segment that takes more than eight different values. Both the separator and
//! the limit can be [changed](Observer::separator).
//!
//! `*` also matches `:`, as everywhere in Valkey, so `session:*` allows
//! `session:1:cart` too.
//!
//! # Before you use the result
//!
//! - **It only knows what it saw.** Exercise every feature of the application,
//!   including the rare ones. Test the rules with `ACL DRYRUN` and watch
//!   `ACL LOG` after deploying them.
//! - **Read the [warnings](Policy::warnings).** They point out rules that are
//!   broader than you may like.
//! - **Commands and keys combine.** A user with `+del` and `~session:*` can
//!   delete sessions even if the application only deletes something else.
//!
//! The command table comes from Valkey 9.0. Unknown commands, such as those of
//! modules, are allowed by name and reported in a warning, because the position
//! of their keys is not known.

mod commands;
mod glob;
mod monitor;
mod observer;
mod policy;
mod usage;

pub use monitor::{MonitorLine, ParseMonitorError};
pub use observer::Observer;
pub use policy::{Access, Denied, KeyRule, Policy, Warning};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
