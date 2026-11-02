//! The arguments of a call by identifier: named values a host passes with a command.

use std::collections::BTreeMap;

use super::CallError;

/// One value of a call's arguments.
#[derive(Clone, Debug, PartialEq)]
pub enum ArgValue {
    Number(f64),
    Text(String),
    Bool(bool),
}

/// The named arguments of a call by identifier, in the shape a host gives them (a JavaScript
/// object of numbers, strings and booleans). A command reads the ones it takes and refuses a
/// call that lacks one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallArgs(BTreeMap<String, ArgValue>);

impl CallArgs {
    /// No arguments.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// These arguments with `name` set to `value`.
    #[must_use]
    pub fn with(mut self, name: &str, value: ArgValue) -> Self {
        self.0.insert(name.to_owned(), value);
        self
    }

    /// The value of the argument `name`, when the call has one.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ArgValue> {
        self.0.get(name)
    }

    /// The text argument `name`.
    ///
    /// # Errors
    ///
    /// [`CallError::BadArguments`] when the call has no text under `name`.
    pub fn text(&self, id: &str, name: &'static str) -> Result<&str, CallError> {
        match self.0.get(name) {
            Some(ArgValue::Text(text)) => Ok(text),
            _ => Err(CallError::bad(id, name)),
        }
    }

    /// The whole number argument `name`, counted from 1 or 0 as the command says.
    ///
    /// # Errors
    ///
    /// [`CallError::BadArguments`] when the call has no number under `name`, or one that is
    /// negative, fractional or not finite.
    pub fn index(&self, id: &str, name: &'static str) -> Result<usize, CallError> {
        match self.0.get(name) {
            Some(ArgValue::Number(n)) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 => {
                Ok(*n as usize)
            }
            _ => Err(CallError::bad(id, name)),
        }
    }

    /// The boolean argument `name`.
    ///
    /// # Errors
    ///
    /// [`CallError::BadArguments`] when the call has no boolean under `name`.
    pub fn flag(&self, id: &str, name: &'static str) -> Result<bool, CallError> {
        match self.0.get(name) {
            Some(ArgValue::Bool(b)) => Ok(*b),
            _ => Err(CallError::bad(id, name)),
        }
    }
}
