use std::fmt;

/// One line printed by the `MONITOR` command.
///
/// ```
/// use acl_scout::MonitorLine;
///
/// let line = r#"1339518083.107412 [0 127.0.0.1:60866] "GET" "user:\x01""#;
/// let line: MonitorLine = line.parse()?;
///
/// assert_eq!(line.client(), "127.0.0.1:60866");
/// assert_eq!(line.args(), [b"GET".to_vec(), b"user:\x01".to_vec()]);
/// # Ok::<(), acl_scout::ParseMonitorError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorLine {
    client: String,
    args: Vec<Vec<u8>>,
}

impl MonitorLine {
    /// The address of the client, or `lua` for commands run by a script.
    #[must_use]
    pub fn client(&self) -> &str {
        &self.client
    }

    /// The command and its arguments.
    #[must_use]
    pub fn args(&self) -> &[Vec<u8>] {
        &self.args
    }
}

impl std::str::FromStr for MonitorLine {
    type Err = ParseMonitorError;

    fn from_str(line: &str) -> Result<Self, Self::Err> {
        parse(line.trim()).ok_or(ParseMonitorError(()))
    }
}

fn parse(line: &str) -> Option<MonitorLine> {
    let (timestamp, rest) = line.trim_start_matches('+').split_once(" [")?;
    timestamp.parse::<f64>().ok()?;
    let (source, mut rest) = rest.split_once("] ")?;
    let (_database, client) = source.split_once(' ')?;
    let mut args = Vec::new();
    while !rest.is_empty() {
        let (arg, after) = unquote(rest)?;
        args.push(arg);
        rest = after
            .strip_prefix(' ')
            .or_else(|| after.is_empty().then_some(""))?;
    }
    (!args.is_empty()).then(|| MonitorLine {
        client: client.to_owned(),
        args,
    })
}

/// Reads one quoted argument and returns it with the text that follows.
fn unquote(text: &str) -> Option<(Vec<u8>, &str)> {
    let body = text.strip_prefix('"')?;
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        match *bytes.get(i)? {
            b'"' => return Some((out, body.get(i + 1..)?)),
            b'\\' => {
                i += 1;
                out.push(match *bytes.get(i)? {
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'a' => 7,
                    b'b' => 8,
                    b'x' => {
                        let hex = body.get(i + 1..i + 3)?;
                        i += 2;
                        u8::from_str_radix(hex, 16).ok()?
                    }
                    other => other,
                });
            }
            byte => out.push(byte),
        }
        i += 1;
    }
}

/// The text is not a line of `MONITOR` output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseMonitorError(());

impl fmt::Display for ParseMonitorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a line of MONITOR output")
    }
}

impl std::error::Error for ParseMonitorError {}
