//! The programs `mandloadmanarticles` and `boarddreadcontent`, which print what mand and boardd
//! answer. Only the answer goes to stdout.

use std::io::Write;
use std::process::ExitCode;

use tokio::runtime::Runtime;

use super::log::{init_log, log_fatal};
use super::main_init::{DEFAULT_INI, exit_with_usage, parse_flags};
use crate::boardd::{self, BoardRef, PartialOptions, board_ref, partial_options::SelectType};
use crate::gocompat::error::{Error, Result};
use crate::{configutil, db, dbcs, mand, pttbbs, queue, schema, types};

/// Prints the entries of a directory in the digest of a board.
pub fn mandloadmanarticles(args: impl IntoIterator<Item = String>) -> ExitCode {
    let flags = [("ini", DEFAULT_INI), ("brdname", ""), ("path", "")];
    run(
        "mandloadmanarticles [-ini <filename>] [-brdname <board>] [-path <directory>]",
        parse_flags(flags, args),
        async |[ini, brdname, path]| {
            configutil::init_viper(&ini)?;
            types::init_config()?;
            mand::init_config()?;
            mand::init()?;
            print_man_entries(brdname, path).await;
            Ok(ExitCode::SUCCESS)
        },
    )
}

/// Prints an article of a board as boardd stores it.
pub fn boarddreadcontent(args: impl IntoIterator<Item = String>) -> ExitCode {
    let flags = [("ini", DEFAULT_INI), ("file", "")];
    let usage = "boarddreadcontent [-ini <filename>] -file <board>/<filename>";
    run(usage, parse_flags(flags, args), async |[ini, file]| {
        configutil::init_viper(&ini)?;
        types::init_config()?;
        db::init_config()?;
        schema::init_config()?;
        pttbbs::api::init_config()?;
        pttbbs::types::init_config()?;
        queue::init_config()?;
        boardd::init_config()?;
        dbcs::init_config()?;
        schema::init().await?;
        boardd::init()?;
        let mut parts = file.split('/').map(str::to_string);
        let (Some(brdname), Some(filename)) = (parts.next(), parts.next()) else {
            let error = Error::from_display(format!(
                "invalid value \"{file}\" for flag -file: it has to be <board>/<filename>"
            ));
            return Ok(exit_with_usage(&error, usage));
        };
        print_content(&file, brdname, filename).await;
        Ok(ExitCode::SUCCESS)
    })
}

/// `program` only fails when it cannot start. A failed request is in the log and the status is 0,
/// as in Go.
fn run<T>(
    usage: &str,
    options: Result<T>,
    program: impl AsyncFnOnce(T) -> Result<ExitCode>,
) -> ExitCode {
    init_log();
    let options = match options {
        Ok(options) => options,
        Err(error) => return exit_with_usage(&error, usage),
    };
    let result = Runtime::new()
        .map_err(Error::from_display)
        .and_then(|runtime| runtime.block_on(program(options)));
    result.unwrap_or_else(|error| {
        log_fatal(format_args!("unable to initMain: e: {error}"));
        ExitCode::FAILURE
    })
}

async fn print_man_entries(brdname: String, path: String) {
    let request = mand::ListRequest {
        board_name: brdname.clone(),
        path: path.clone(),
    };
    let reply = match mand::cli().list(request, None).await {
        Ok(reply) => reply,
        Err(error) => return tracing::error!("unable to get content: e: {error}"),
    };
    tracing::info!("brdname: {brdname} path: {path}");

    let count = reply.entries.len();
    let entries = reply.entries.iter().enumerate();
    let entries: String = entries
        .map(|(idx, entry)| format!("({idx}/{count}) {}", entry_text(entry)))
        .collect();
    print_answer(entries.as_bytes());
}

async fn print_content(file: &str, brdname: String, filename: String) {
    let request = boardd::ContentRequest {
        board_ref: Some(BoardRef {
            r#ref: Some(board_ref::Ref::Name(brdname)),
        }),
        filename,
        partial_options: Some(PartialOptions {
            select_type: SelectType::SelectFull.into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let reply = match boardd::cli().content(request, None).await {
        Ok(reply) => reply,
        Err(error) => return tracing::error!("unable to get content: e: {error}"),
    };
    // Panics without it, as in Go.
    let content = reply.content.expect("boardd answers with a content");
    tracing::info!(
        "filename: {file} consistency-token: {} offset: {} length: {} total-length: {}",
        content.consistency_token,
        content.offset,
        content.length,
        content.total_length
    );
    print_answer(&content.content);
}

/// Takes bytes, because articles are often Big5.
fn print_answer(answer: &[u8]) {
    let output = [b"=====begin=====\n", answer, b"====end=====\n"].concat();
    let mut stdout = std::io::stdout().lock();
    if let Err(error) = stdout.write_all(&output).and_then(|()| stdout.flush()) {
        tracing::error!("unable to write to stdout: e: {error}");
    }
}

/// The text format of protobuf on one line, as Go's `String()` writes it. Go puts one or two spaces
/// between the fields, at random for each build.
fn entry_text(entry: &mand::Entry) -> String {
    let texts = [
        ("board_name", &entry.board_name),
        ("path", &entry.path),
        ("title", &entry.title),
    ];
    let mut fields: Vec<String> = texts
        .iter()
        .filter(|(_, text)| !text.is_empty())
        .map(|(name, text)| format!("{name}:{}", quote_text(text)))
        .collect();
    if entry.is_dir {
        fields.push("is_dir:true".to_string());
    }
    fields.join(" ")
}

fn quote_text(text: &str) -> String {
    let mut quoted = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => quoted.extend(['\\', c]),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            c if c.is_ascii_control() => quoted.push_str(&format!("\\x{:02x}", c as u32)),
            c if c.is_control() => quoted.push_str(&format!("\\u{:04x}", c as u32)),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}
