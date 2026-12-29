use crate::{
    Access, KeyRule, MonitorLine, ParseMonitorError, Policy, Warning,
    glob::{covers, escape, tokens},
    usage::usage,
};
use std::collections::{BTreeMap, BTreeSet};

/// A key or channel split into segments. `None` stands for `*`.
type Shape = Vec<Option<Vec<u8>>>;

/// Collects commands and turns them into a [`Policy`].
///
/// Values are discarded at once. Of the keys, only the parts that do not look
/// like identifiers are kept, so memory use depends on how many kinds of keys
/// there are and not on how many commands are recorded.
#[derive(Debug, Clone)]
pub struct Observer {
    separator: u8,
    max_values: usize,
    commands: BTreeSet<String>,
    keys: BTreeMap<Shape, u8>,
    channels: BTreeMap<Shape, u8>,
    channel_patterns: BTreeSet<Vec<u8>>,
    warnings: BTreeSet<Warning>,
}

impl Default for Observer {
    fn default() -> Self {
        Self {
            separator: b':',
            max_values: 8,
            commands: BTreeSet::new(),
            keys: BTreeMap::new(),
            channels: BTreeMap::new(),
            channel_patterns: BTreeSet::new(),
            warnings: BTreeSet::new(),
        }
    }
}

impl Observer {
    /// Starts without any observations.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The character between the parts of a key. The default is `:`.
    ///
    /// Set it before recording anything. Characters outside ASCII are ignored.
    ///
    /// ```
    /// use acl_scout::Observer;
    ///
    /// let mut observer = Observer::new().separator('/');
    /// observer.record(&["GET", "users/42/name"]);
    /// assert_eq!(observer.policy().keys()[0].pattern(), "users/*/name");
    /// ```
    #[must_use]
    pub fn separator(mut self, separator: char) -> Self {
        if let Ok(separator @ 0..=127) = u8::try_from(separator) {
            self.separator = separator;
        }
        self
    }

    /// How many different values a segment may take before it becomes `*`. The
    /// default is 8.
    #[must_use]
    pub fn max_values(mut self, max_values: usize) -> Self {
        self.max_values = max_values;
        self
    }

    /// Records one command: its name followed by its arguments.
    ///
    /// Commands that every connection may use, such as `AUTH`, need no
    /// permission and leave no trace.
    pub fn record(&mut self, args: &[impl AsRef<[u8]>]) {
        let args: Vec<&[u8]> = args.iter().map(AsRef::as_ref).collect();
        let Some(usage) = usage(&args).filter(|u| !u.is_open()) else {
            return;
        };
        if usage.entry.is_none() {
            self.warnings
                .insert(Warning::UnknownCommand(usage.command.clone()));
        }
        if usage.entry.is_some_and(|c| c.dangerous) {
            self.warnings
                .insert(Warning::DangerousCommand(usage.command.clone()));
        }
        if usage.reads_everything {
            self.warnings.insert(Warning::SortReadsEverything);
        }
        for (key, access) in usage.keys {
            *self.keys.entry(shape(key, self.separator)).or_default() |= access;
        }
        for channel in usage.channels {
            self.channels.insert(shape(channel, self.separator), 0);
        }
        self.channel_patterns
            .extend(usage.channel_patterns.into_iter().map(<[u8]>::to_vec));
        self.commands.insert(usage.command);
    }

    /// Records one line of `MONITOR` output.
    ///
    /// Commands run by a script are recorded too, because the server also checks
    /// them against the permissions of the user who runs it.
    ///
    /// # Errors
    ///
    /// Returns an error, and records nothing, if the line has another format.
    /// `MONITOR` prints `OK` first, so expect at least one such line.
    pub fn record_monitor_line(&mut self, line: &str) -> Result<(), ParseMonitorError> {
        let line: MonitorLine = line.parse()?;
        self.record(line.args());
        Ok(())
    }

    /// Generates the rules for everything recorded so far.
    #[must_use]
    pub fn policy(&self) -> Policy {
        let mut warnings = self.warnings.clone();
        let separator = self.separator;
        let mut keys: Vec<_> = generalize(self.keys.clone(), self.max_values)
            .into_iter()
            .map(|(shape, access)| KeyRule {
                pattern: render(&shape, separator),
                // A key that is only named, as in EXISTS, needs some rule.
                access: Access::from_bits(access).unwrap_or(Access::Read),
            })
            .collect();
        if warnings.contains(&Warning::SortReadsEverything) {
            keys.push(KeyRule {
                pattern: "*".into(),
                access: Access::Read,
            });
        } else if keys.iter().any(|k| k.pattern == "*") {
            warnings.insert(Warning::WholeKeyspace);
        }
        let mut channels: Vec<_> = generalize(self.channels.clone(), self.max_values)
            .into_keys()
            .map(|shape| render(&shape, separator))
            .collect();

        // Drop whatever a broader rule already allows.
        let all = keys.clone();
        keys.retain(|key| {
            !all.iter().any(|other| {
                other != key
                    && other.access.includes(key.access)
                    && covers(&tokens(&other.pattern), &tokens(&key.pattern))
            })
        });
        let all = channels.clone();
        channels.retain(|c| !all.iter().any(|o| o != c && covers(&tokens(o), &tokens(c))));
        keys.sort_by(|a, b| a.pattern.cmp(&b.pattern));

        // The server compares these to the letter, so they are kept as they are.
        for pattern in &self.channel_patterns {
            match str::from_utf8(pattern) {
                Ok(p) if !p.contains(|c: char| c.is_whitespace() || c.is_control()) => {
                    channels.push(p.to_owned());
                }
                _ => {
                    let shown = pattern.escape_ascii().to_string();
                    warnings.insert(Warning::UnsupportedChannelPattern(shown));
                }
            }
        }
        channels.sort();
        channels.dedup();
        Policy {
            commands: self.commands.iter().cloned().collect(),
            keys,
            channels,
            warnings: warnings.into_iter().collect(),
        }
    }
}

impl<C: IntoIterator<Item: AsRef<[u8]>>> Extend<C> for Observer {
    fn extend<I: IntoIterator<Item = C>>(&mut self, commands: I) {
        for command in commands {
            self.record(&command.into_iter().collect::<Vec<_>>());
        }
    }
}

impl<C: IntoIterator<Item: AsRef<[u8]>>> FromIterator<C> for Observer {
    fn from_iter<I: IntoIterator<Item = C>>(commands: I) -> Self {
        let mut observer = Self::new();
        observer.extend(commands);
        observer
    }
}

/// Splits a name and drops the segments that look like identifiers.
fn shape(name: &[u8], separator: u8) -> Shape {
    let segments: Vec<_> = name.split(|b| *b == separator).collect();
    // A name that is nothing but an identifier would become `*`, which allows
    // everything. It is kept, and generalised only if there are many of them.
    let single = segments.len() == 1;
    segments
        .into_iter()
        .map(|s| (single || !is_identifier(s)).then(|| s.to_vec()))
        .collect()
}

/// Whether a segment is more likely to name one record than a kind of record.
fn is_identifier(segment: &[u8]) -> bool {
    // Cluster hash tags: `{42}`.
    let inner = segment
        .strip_prefix(b"{")
        .and_then(|s| s.strip_suffix(b"}"))
        .unwrap_or(segment);
    let digits = inner.iter().filter(|b| b.is_ascii_digit()).count();
    let only = |allowed: fn(&u8) -> bool| inner.iter().all(allowed);
    let number_or_date = only(|b| b.is_ascii_digit() || matches!(b, b'-' | b'.'));
    let hexadecimal = inner.len() >= 8 && only(|b| b.is_ascii_hexdigit() || *b == b'-');
    let token =
        inner.len() >= 16 && only(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    (digits > 0 && (number_or_date || hexadecimal || token)) || inner.contains(&b'@')
}

/// Replaces segments that take more than `max_values` values with `*`.
fn generalize(mut shapes: BTreeMap<Shape, u8>, max_values: usize) -> BTreeMap<Shape, u8> {
    let longest = shapes.keys().map(Vec::len).max().unwrap_or(0);
    // From the last segment to the first, because names usually go from the
    // general to the particular.
    for position in (0..longest).rev() {
        let mut groups: BTreeMap<Shape, Vec<(Shape, u8)>> = BTreeMap::new();
        for (shape, access) in shapes {
            let mut group = shape.clone();
            if let Some(segment) = group.get_mut(position) {
                *segment = None;
            }
            groups.entry(group).or_default().push((shape, access));
        }
        shapes = BTreeMap::new();
        for (group, members) in groups {
            let merge = members.len() > max_values;
            for (shape, access) in members {
                let shape = if merge { group.clone() } else { shape };
                *shapes.entry(shape).or_default() |= access;
            }
        }
    }
    shapes
}

fn render(shape: &Shape, separator: u8) -> String {
    let mut out = String::new();
    for (i, segment) in shape.iter().enumerate() {
        if i > 0 {
            escape(&[separator], &mut out);
        }
        match segment {
            Some(text) => escape(text, &mut out),
            None => out.push('*'),
        }
    }
    out
}
