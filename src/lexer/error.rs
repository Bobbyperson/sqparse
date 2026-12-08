use crate::annotation::{Annotation, Mode, display_annotations};
use crate::token::TokenType;
use std::ops::Range;
use yansi::Paint;

/// Type of [`LexerError`].
///
/// Implements [`std::fmt::Display`] to write a useful error message.
#[derive(Debug, Clone, Copy)]
pub enum LexerErrorType<'s> {
    /// The input string ended in the middle of a string.
    ///
    /// # Example
    /// ```text
    /// "this string never ends
    ///                         ^ error
    /// ```
    EndOfInputInsideString,

    /// The line ended in the middle of a non-verbatim string.
    ///
    /// # Example
    /// ```text
    /// "this text spans multiple
    /// lines"                    ^ error
    /// ```
    EndOfLineInsideString,

    /// The input string ended in the middle of a `/* ... */` comment.
    ///
    /// # Example
    /// ```text
    /// /* this comment never ends
    /// ^ error
    /// ```
    EndOfInputInsideComment,

    /// A numeric literal is malformed.
    ///
    /// # Example
    /// ```text
    /// 0x  078  1e  0x11112222333344445
    /// ^ error
    /// ```
    InvalidNumber,

    /// A character literal is empty or contains more than one character.
    ///
    /// # Example
    /// ```text
    /// ''  'ab'
    /// ^ error
    /// ```
    InvalidCharLiteral,

    /// Something in the input was not recognized as a valid token.
    ///
    /// # Example
    /// ```text
    /// what even is this -> @
    ///                      ^ error
    /// ```
    InvalidInput,

    /// An opener token was not matched by a closing token.
    ///
    /// # Example
    /// ```text
    /// myfunc(1, 2
    ///       ^ error
    /// ```
    UnmatchedOpener {
        open: TokenType<'s>,
        close: TokenType<'s>,
    },

    /// A close delimiter was found but there is no open delimiter to match it.
    ///
    /// # Example
    /// ```text
    /// myfunc 1, 2)
    ///            ^ error
    /// ```
    UnmatchedClose { close: TokenType<'s> },

    /// A close delimiter was found that doesn't match the innermost open delimiter.
    ///
    /// # Example
    /// ```text
    /// myfunc(1, 2]
    ///            ^ error
    /// ```
    MismatchedClose {
        open: TokenType<'s>,
        expected_close: TokenType<'s>,
        actual_close: TokenType<'s>,
    },
}

/// An error emitted while trying to tokenize an input string.
///
/// Each error has a type with more information, and a range indicating where in the source string
/// the error occurred.
#[derive(Debug, Clone)]
pub struct LexerError<'s> {
    /// The type of error.
    pub ty: LexerErrorType<'s>,

    /// The byte range of where the error occurred.
    pub range: Range<usize>,
}

impl<'s> LexerError<'s> {
    /// Creates a new `LexerError`.
    pub fn new(ty: LexerErrorType<'s>, range: Range<usize>) -> Self {
        LexerError { ty, range }
    }

    /// Returns an implementation of [`std::fmt::Display`] that pretty-prints the error with source
    /// context using [`display_annotations`].
    pub fn display<'a>(
        &'a self,
        source: &'a str,
        file_name: Option<&'s str>,
    ) -> impl std::fmt::Display + 'a {
        Display {
            error: self,
            source,
            file_name,
        }
    }
}

impl<'a> LexerErrorType<'a> {
    pub fn inline_display(self) -> impl std::fmt::Display + 'a {
        LexerErrorInlineDisplay(self)
    }
}

impl std::fmt::Display for LexerErrorType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LexerErrorType::EndOfInputInsideString => {
                write!(f, "input ended in the middle of a string")
            }
            LexerErrorType::EndOfLineInsideString => {
                write!(f, "strings cannot span multiple lines")
            }
            LexerErrorType::EndOfInputInsideComment => {
                write!(f, "input ended in the middle of a comment")
            }
            LexerErrorType::InvalidNumber => write!(f, "invalid number literal"),
            LexerErrorType::InvalidCharLiteral => {
                write!(f, "character literals must contain exactly one character")
            }
            LexerErrorType::InvalidInput => write!(f, "unrecognized token"),
            LexerErrorType::UnmatchedOpener { open, .. } => {
                write!(f, "unclosed delimiter {open}")
            }
            LexerErrorType::UnmatchedClose { close } => {
                write!(f, "unexpected closing delimiter {close}")
            }
            LexerErrorType::MismatchedClose {
                open,
                expected_close,
                actual_close,
            } => {
                write!(
                    f,
                    "mismatched delimiter: {open} cannot be closed with {actual_close}, expected {expected_close}"
                )
            }
        }
    }
}

struct LexerErrorInlineDisplay<'a>(LexerErrorType<'a>);

impl std::fmt::Display for LexerErrorInlineDisplay<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            LexerErrorType::EndOfInputInsideString | LexerErrorType::EndOfLineInsideString => {
                write!(f, "help: add a `\"`")
            }
            LexerErrorType::UnmatchedOpener { close, .. } => {
                write!(f, "does not have a matching {close}")
            }
            LexerErrorType::UnmatchedClose { close } => {
                write!(f, "{close} has no matching opener")
            }
            LexerErrorType::MismatchedClose { expected_close, .. } => {
                write!(f, "expected {expected_close}")
            }
            LexerErrorType::EndOfInputInsideComment => write!(f, "help: add a `*/`"),
            LexerErrorType::InvalidNumber => write!(f, "not a valid number"),
            LexerErrorType::InvalidCharLiteral => write!(f, "not a single character"),
            LexerErrorType::InvalidInput => write!(f, "not sure what this is"),
        }
    }
}

struct Display<'s> {
    error: &'s LexerError<'s>,
    source: &'s str,
    file_name: Option<&'s str>,
}

impl std::fmt::Display for Display<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "{}{}{}",
            Paint::red("error").bold(),
            Paint::white(": ").bold(),
            Paint::white(&self.error.ty).bold(),
        )?;

        let annotations = [Annotation {
            mode: Mode::Error,
            text: format!("{}", self.error.ty.inline_display()),
            note: "".to_string(),
            highlight: self.error.range.clone(),
            visible: self.error.range.clone(),
        }];

        write!(
            f,
            "{}",
            display_annotations(self.file_name, self.source, &annotations)
        )?;
        Ok(())
    }
}
