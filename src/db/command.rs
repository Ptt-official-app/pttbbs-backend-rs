//! The write commands of the Go driver, with its retries, results and error texts.
//!
//! The write operations of the Rust driver cannot be used: they only take strings that are valid
//! UTF-8, which the texts from PttBBS are not always, and a bulk write needs MongoDB 8 and is
//! another command.

use mongodb::bson::{RawArray, RawBsonRef, RawDocument, RawDocumentBuf};
use mongodb::error::{
    Error as DriverError, ErrorKind, NO_WRITES_PERFORMED, RETRYABLE_WRITE_ERROR, WriteConcernError,
    WriteFailure,
};

use super::{Client, ERR_CLIENT_DISCONNECTED};
use crate::gocompat::bson::{EMBEDDED_DOCUMENT, write_document, write_element, write_element_with};
use crate::gocompat::error::{Error, Result};

/// Why a write failed.
#[derive(Debug, Clone)]
pub(super) enum Failure {
    /// It could not be encoded.
    NotSent(Error),
    /// The command as a whole failed. Boxed because the error is large.
    Command(Box<DriverError>),
    Write(WriteErrors),
}

/// What the server reports about a command that it accepted. Never empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct WriteErrors {
    pub(super) messages: Vec<String>,
    pub(super) write_concern_error: Option<String>,
    labels: Vec<String>,
}

impl Failure {
    /// Whether the driver sends the command again, once.
    fn is_retryable(&self) -> bool {
        match self {
            Failure::Command(error) => {
                error.contains_label(RETRYABLE_WRITE_ERROR)
                    || matches!(
                        *error.kind,
                        ErrorKind::Io(_) | ErrorKind::ConnectionPoolCleared { .. }
                    )
            }
            Failure::Write(errors) => errors.has_label(RETRYABLE_WRITE_ERROR),
            Failure::NotSent(_) => false,
        }
    }

    /// Whether this attempt says nothing about what an earlier one has done.
    fn did_not_reach_the_data(&self) -> bool {
        match self {
            Failure::Command(error) => {
                error.contains_label(NO_WRITES_PERFORMED)
                    || matches!(*error.kind, ErrorKind::ServerSelection { .. })
            }
            Failure::Write(errors) => errors.has_label(NO_WRITES_PERFORMED),
            Failure::NotSent(_) => true,
        }
    }

    /// The error of an operation other than a bulk write.
    pub(super) fn into_error(self) -> Error {
        match self {
            Failure::Command(error) => driver_error(*error),
            Failure::Write(errors) => errors.to_error("write exception"),
            Failure::NotSent(error) => error,
        }
    }
}

impl WriteErrors {
    fn has_label(&self, label: &str) -> bool {
        self.labels.iter().any(|l| l == label)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.messages.is_empty() && self.write_concern_error.is_none()
    }

    /// `WriteException.Error` and `BulkWriteException.Error`
    pub(super) fn to_error(&self, exception: &str) -> Error {
        let write_concern_error = self
            .write_concern_error
            .as_ref()
            .map(|error| format!("write concern error: {error}"));
        let write_errors = (!self.messages.is_empty())
            .then(|| format!("write errors: {}", join_errors(&self.messages)));
        let causes: Vec<String> = write_concern_error
            .into_iter()
            .chain(write_errors)
            .collect();
        Error::from_display(format!("{exception}: {}", causes.join(", ")))
    }
}

/// `joinBatchErrors`
fn join_errors(messages: &[String]) -> String {
    const TARGET_LENGTH: usize = 2000;
    let mut joined = String::from("[");
    for (i, message) in messages.iter().enumerate() {
        if i > 0 {
            joined.push_str(", ");
        }
        if joined.len() > TARGET_LENGTH {
            joined.push_str(&format!("+{} more errors...", messages.len() - i));
            break;
        }
        joined.push_str(message);
    }
    joined.push(']');
    joined
}

fn named(name: &str, message: &str) -> String {
    if name.is_empty() {
        message.to_string()
    } else {
        format!("({name}) {message}")
    }
}

/// The text of the Go driver for an error of the Rust driver.
pub(super) fn driver_error(error: DriverError) -> Error {
    match *error.kind {
        ErrorKind::Shutdown => ERR_CLIENT_DISCONNECTED,
        ErrorKind::Command(error) => Error::from_display(named(&error.code_name, &error.message)),
        ErrorKind::Write(failure) => {
            let mut errors = WriteErrors::default();
            match failure {
                WriteFailure::WriteConcernError(WriteConcernError {
                    code_name, message, ..
                }) => errors.write_concern_error = Some(named(&code_name, &message)),
                WriteFailure::WriteError(error) => errors.messages.push(error.message),
                other => return Error::from_display(format!("write exception: {other:?}")),
            }
            errors.to_error("write exception")
        }
        kind => Error::from_display(kind),
    }
}

/// Runs a write command. `write_fields` appends its elements, the name of the command first.
///
/// `is_retryable` tells whether it only writes one document for each statement. Only then can the
/// server recognize the command when it is sent again.
pub(super) async fn run_write(
    client: &Client,
    is_retryable: bool,
    write_fields: impl Fn(&mut Vec<u8>) -> Result<()>,
) -> std::result::Result<RawDocumentBuf, Failure> {
    if !is_retryable || !client.has_retryable_writes() {
        let command = encode(None, write_fields)?;
        let reply = client.database.run_raw_command(command).as_raw().await?;
        return check_reply(reply);
    }

    let mut session = client
        .client
        .start_session()
        .causal_consistency(false)
        .await?;
    // Only now that no other write can use the session: the server refuses a number that is lower
    // than one it has seen in the session.
    let number = client.next_write_number();
    let command = encode(Some(number), write_fields)?;
    let mut attempt = async || {
        let command = client.database.run_raw_command(command.clone());
        check_reply(command.session(&mut session).as_raw().await?)
    };
    match attempt().await {
        Err(first) if first.is_retryable() => match attempt().await {
            Err(second) if second.did_not_reach_the_data() => Err(first),
            second => second,
        },
        first => first,
    }
}

fn encode(
    number: Option<i64>,
    write_fields: impl Fn(&mut Vec<u8>) -> Result<()>,
) -> Result<RawDocumentBuf> {
    let mut command = Vec::new();
    write_document(&mut command, |out| {
        write_fields(out)?;
        write_element_with(out, b"writeConcern", |out| {
            write_document(out, |out| write_element(out, b"w", &"majority".to_string()))?;
            Ok(EMBEDDED_DOCUMENT)
        })?;
        match &number {
            Some(number) => write_element(out, b"txnNumber", number),
            None => Ok(()),
        }
    })?;
    RawDocumentBuf::from_bytes(command).map_err(Error::from_display)
}

impl From<DriverError> for Failure {
    fn from(error: DriverError) -> Self {
        Failure::Command(Box::new(error))
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Failure::NotSent(error)
    }
}

/// `ExtractErrorFromServerResponse` for a command that was accepted.
fn check_reply(reply: RawDocumentBuf) -> std::result::Result<RawDocumentBuf, Failure> {
    let errors = write_errors(&reply)?;
    if errors.is_empty() {
        Ok(reply)
    } else {
        Err(Failure::Write(errors))
    }
}

fn write_errors(reply: &RawDocument) -> std::result::Result<WriteErrors, DriverError> {
    let mut errors = WriteErrors::default();
    let text =
        |document: &RawDocument, key: &str| document.get_str(key).unwrap_or_default().to_string();
    let mut add_labels = |labels: &RawArray| {
        let labels = labels.into_iter().flatten();
        errors
            .labels
            .extend(labels.filter_map(|label| label.as_str().map(str::to_string)));
    };
    if let Ok(labels) = reply.get_array("errorLabels") {
        add_labels(labels);
    }
    if let Ok(error) = reply.get_document("writeConcernError") {
        if let Ok(labels) = error.get_array("errorLabels") {
            add_labels(labels);
        }
        errors.write_concern_error = Some(named(&text(error, "codeName"), &text(error, "errmsg")));
    }
    if let Ok(write_errors) = reply.get_array("writeErrors") {
        for error in write_errors {
            if let RawBsonRef::Document(error) = error? {
                errors.messages.push(text(error, "errmsg"));
            }
        }
    }
    Ok(errors)
}
