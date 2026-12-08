use crate::lexer::error::{LexerError, LexerErrorType};
use crate::lexer::parse_str::ParseStr;
use crate::token::Comment;

pub fn try_comment(val: ParseStr) -> Result<Option<(Comment, ParseStr)>, LexerError> {
    if let Some(inner) = val.strip_prefix("/*") {
        return match inner.as_str().find("*/") {
            Some(end_index) => Ok(Some((
                Comment::MultiLine(&inner.as_str()[..end_index]),
                inner.from(end_index + 2),
            ))),
            // Squirrel rejects a block comment that is never closed ("missing */ in comment").
            None => Err(LexerError::new(
                LexerErrorType::EndOfInputInsideComment,
                val.start_offset()..val.start_offset() + 2,
            )),
        };
    }

    if let Some(remaining) = val.strip_prefix("#") {
        let (comment_val, remaining) = get_rest_of_line(remaining);
        return Ok(Some((Comment::ScriptStyle(comment_val), remaining)));
    }

    if let Some(remaining) = val.strip_prefix("//") {
        let (comment_val, remaining) = get_rest_of_line(remaining);
        return Ok(Some((Comment::SingleLine(comment_val), remaining)));
    }

    Ok(None)
}

/// Returns the rest of the line, excluding the `\n` and any `\r` immediately before it, so CRLF
/// sources produce the same comment text as LF sources. The `\r` stays in the remaining input
/// where it is skipped as whitespace.
fn get_rest_of_line(val: ParseStr<'_>) -> (&str, ParseStr<'_>) {
    let line_end = val.as_str().find('\n').unwrap_or(val.len());
    let text_end = if val.as_str()[..line_end].ends_with('\r') {
        line_end - 1
    } else {
        line_end
    };
    val.split_at(text_end)
}
