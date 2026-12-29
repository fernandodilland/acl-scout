//! Generates ACL rules from the output of `MONITOR`.
use acl_scout::{MonitorLine, Observer};
use std::{
    env,
    io::{self, BufRead},
    process::ExitCode,
};

const HELP: &str = "\
Generate the smallest Valkey or Redis ACL for an application.

Usage: valkey-cli monitor | acl-scout [options]

Reads the output of MONITOR until it ends and prints a line for an ACL file.
Warnings go to standard error. Use `timeout 60 valkey-cli monitor` to observe
for one minute.

Options:
  --user <name>        Name of the user (default: app)
  --client <address>   Only commands from clients whose address starts with this,
                       such as 10.0.0.7: (scripts are always included)
  --separator <char>   Character between the parts of a key (default: :)
  --max-values <n>     Values a part may take before it becomes * (default: 8)
  -h, --help           Print this help
  -V, --version        Print the version
";

struct Options {
    user: String,
    client: Option<String>,
    observer: Observer,
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Option<Options>, String> {
    let mut options = Options {
        user: "app".into(),
        client: None,
        observer: Observer::new(),
    };
    while let Some(option) = args.next() {
        if matches!(option.as_str(), "-h" | "--help") {
            print!("{HELP}");
            return Ok(None);
        }
        if matches!(option.as_str(), "-V" | "--version") {
            println!("acl-scout {}", env!("CARGO_PKG_VERSION"));
            return Ok(None);
        }
        let mut value = || args.next().ok_or(format!("{option} needs a value"));
        match option.as_str() {
            "--user" => {
                options.user = value()?;
                if options.user.is_empty() || options.user.contains(char::is_whitespace) {
                    return Err("the user name cannot be empty or contain spaces".into());
                }
            }
            "--client" => options.client = Some(value()?),
            "--separator" => {
                let value = value()?;
                let separator = value.parse().ok().filter(char::is_ascii_graphic);
                let separator = separator.ok_or("the separator must be one ASCII character")?;
                options.observer = options.observer.separator(separator);
            }
            "--max-values" => {
                let limit = value()?
                    .parse()
                    .map_err(|_| "--max-values needs a number")?;
                options.observer = options.observer.max_values(limit);
            }
            _ => return Err(format!("unknown option {option}; see --help")),
        }
    }
    Ok(Some(options))
}

fn run() -> Result<(), String> {
    let Some(Options {
        user,
        client,
        mut observer,
    }) = options(env::args().skip(1))?
    else {
        return Ok(());
    };
    let mut recorded = 0_u64;
    for line in io::stdin().lock().split(b'\n') {
        let line = line.map_err(|e| format!("cannot read standard input: {e}"))?;
        let Ok(line) = String::from_utf8_lossy(&line).parse::<MonitorLine>() else {
            continue;
        };
        let wanted = client
            .as_ref()
            .is_none_or(|c| line.client().starts_with(c.as_str()));
        if wanted || line.client() == "lua" {
            observer.record(line.args());
            recorded += 1;
        }
    }
    if recorded == 0 {
        return Err("no commands found in standard input; see --help".into());
    }
    let policy = observer.policy();
    println!("{}", policy.user_line(&user));
    eprintln!("{recorded} commands recorded");
    policy
        .warnings()
        .iter()
        .for_each(|warning| eprintln!("warning: {warning}"));
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
