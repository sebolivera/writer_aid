//! The error type of every xtask command.

use std::io::Write as _;

/// A failed command or gate, with a human explanation.
#[derive(Debug)]
pub(crate) struct Failure {
    gate: String,
    message: String,
}

impl Failure {
    /// Creates a failure for `gate`.
    pub(crate) fn new(gate: &str, message: &str) -> Self {
        Self {
            gate: gate.to_owned(),
            message: message.to_owned(),
        }
    }

    /// The human explanation, without the gate name.
    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    /// Prints the failure to standard error.
    pub(crate) fn report(&self) {
        let mut stderr = std::io::stderr().lock();
        let _ignored: std::io::Result<()> = writeln!(stderr, "✗ {}: {}", self.gate, self.message);
    }
}
