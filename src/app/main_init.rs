use std::process::ExitCode;

use crate::gocompat::error::{Error, Result};
use crate::pttbbs::ptttype::{HOTBOARDCACHE, MAX_ACTIVE, MAX_BOARD, MAX_USERS};
use crate::{boardd, configutil, db, dbcs, mand, pttbbs, queue, schema, types};

pub(super) const DEFAULT_INI: &str = "config.ini";

/// `flag.ErrHelp`.
pub(super) const ERR_HELP: Error = Error::new("flag: help requested");

/// The status that Go's `flag` package exits with.
const USAGE_ERROR: u8 = 2;

/// Loads the config of every package. The order decides which error is reported.
pub fn init_all_config(filename: &str) -> Result<()> {
    configutil::init_viper(filename)?;
    types::init_config()?;
    db::init_config()?;
    schema::init_config()?;
    pttbbs::api::init_config()?;
    pttbbs::types::init_config()?;
    queue::init_config()?;
    boardd::init_config()?;
    mand::init_config()?;
    dbcs::init_config()
}

/// `initMain` without the flags.
pub(super) async fn init_main(filename: &str) -> Result<()> {
    init_all_config(filename)?;
    schema::init().await?;
    boardd::init()?;
    mand::init()?;
    tracing::info!(
        "initMain: done: MAX_USERS: {MAX_USERS} MAX_ACTIVE: {MAX_ACTIVE} MAX_BOARD: {MAX_BOARD} \
         HOTBOARDCACHE: {HOTBOARDCACHE}"
    );
    Ok(())
}

/// The value of `-ini` in the arguments after the program name.
pub fn parse_ini_flag(args: impl IntoIterator<Item = String>) -> Result<String> {
    parse_flags([("ini", DEFAULT_INI)], args).map(|[filename]| filename)
}

/// The values of `flags`, given as names with their defaults, with the rules of Go's `flag`:
/// one or two dashes, the value after `=` or as the next argument, up to the first other argument.
pub(super) fn parse_flags<const N: usize>(
    flags: [(&str, &str); N],
    args: impl IntoIterator<Item = String>,
) -> Result<[String; N]> {
    let mut values = flags.map(|(_, default)| default.to_string());
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let Some(flag) = arg.strip_prefix('-').filter(|flag| !flag.is_empty()) else {
            break;
        };
        let flag = flag.strip_prefix('-').unwrap_or(flag);
        if flag.is_empty() {
            break;
        }
        let (name, value) = match flag.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (flag, None),
        };
        if name.is_empty() || name.starts_with('-') {
            return Err(Error::from_display(format!("bad flag syntax: {arg}")));
        }
        let Some(index) = flags.iter().position(|(known, _)| *known == name) else {
            if name == "h" || name == "help" {
                return Err(ERR_HELP);
            }
            return Err(Error::from_display(format!(
                "flag provided but not defined: -{name}"
            )));
        };
        values[index] = value
            .or_else(|| args.next())
            .ok_or_else(|| Error::from_display(format!("flag needs an argument: -{name}")))?;
    }
    Ok(values)
}

/// Writes to stderr what is wrong with the flags, and returns the status. `-h` is not an error.
pub fn exit_with_usage(error: &Error, usage: &str) -> ExitCode {
    if *error == ERR_HELP {
        eprintln!("usage: {usage}");
        return ExitCode::SUCCESS;
    }
    eprintln!("{error}\nusage: {usage}");
    ExitCode::from(USAGE_ERROR)
}
