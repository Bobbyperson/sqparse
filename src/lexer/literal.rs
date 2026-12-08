use crate::lexer::error::{LexerError, LexerErrorType};
use crate::lexer::parse_str::ParseStr;
use crate::token::{LiteralBase, LiteralToken, StringToken};

pub fn try_literal(val: ParseStr) -> Result<Option<(LiteralToken, ParseStr)>, LexerError> {
    if let Some((num_val, remaining)) = try_number(val)? {
        return Ok(Some((num_val, remaining)));
    }
    if let Some((char_val, remaining)) = try_string_val(val, '\'', false)? {
        if !is_single_char_literal(char_val) {
            return Err(LexerError::new(
                LexerErrorType::InvalidCharLiteral,
                val.start_offset()..remaining.start_offset(),
            ));
        }
        return Ok(Some((LiteralToken::Char(char_val), remaining)));
    }
    if let Some((str_val, remaining)) = try_string(val)? {
        return Ok(Some((LiteralToken::String(str_val), remaining)));
    }
    Ok(None)
}

/// Returns true if the contents of a `'...'` literal are a single character or escape sequence.
fn is_single_char_literal(contents: &str) -> bool {
    let mut chars = contents.chars();
    match chars.next() {
        None => false,
        Some('\\') => match chars.next() {
            Some(escape @ ('x' | 'u' | 'U')) => {
                let max_digits = if escape == 'U' { 8 } else { 4 };
                let digits = chars.as_str();
                !digits.is_empty()
                    && digits.len() <= max_digits
                    && digits.chars().all(|c| c.is_ascii_hexdigit())
            }
            Some(_) => chars.next().is_none(),
            None => false,
        },
        Some(_) => chars.next().is_none(),
    }
}

/// Maximum number of digits in a hexadecimal literal, matching Squirrel's `MAX_HEX_DIGITS` for a
/// 64-bit `SQInteger`.
const MAX_HEX_DIGITS: usize = 16;

/// Builds an [`InvalidNumber`] error covering the number and any identifier characters stuck to it.
///
/// [`InvalidNumber`]: LexerErrorType::InvalidNumber
fn invalid_number(val: ParseStr, end: usize) -> LexerError {
    let tail = val.as_str()[end..]
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(val.len() - end);
    LexerError::new(
        LexerErrorType::InvalidNumber,
        val.start_offset()..val.start_offset() + end + tail,
    )
}

/// Accumulates digits in the given radix with wrapping overflow, like Squirrel's `LexInteger`,
/// `LexOctal` and `LexHexadecimal`.
fn wrapping_integer(digits: &str, radix: u32) -> i64 {
    digits.chars().fold(0u64, |acc, digit| {
        acc.wrapping_mul(u64::from(radix))
            .wrapping_add(u64::from(digit.to_digit(radix).unwrap_or(0)))
    }) as i64
}

/// Lexes a number literal, following Squirrel's `SQLexer::ReadNumber`.
///
/// - `0x`/`0X` followed by up to 16 hex digits is a hexadecimal integer.
/// - `0` followed by `0-7` is an octal integer; a trailing `8` or `9` is an error.
/// - Anything else (including `08`, `09` and `.5`) is decimal. A `.` or an exponent
///   (`e`/`E`, optional sign, digits) makes it a float.
///
/// Hexadecimal and octal literals never become floats, so `0xFF.tofloat()` is an integer followed
/// by a property access. Integers that overflow wrap around like they do in Squirrel.
fn try_number(val: ParseStr) -> Result<Option<(LiteralToken, ParseStr)>, LexerError> {
    let text = val.as_str();
    let bytes = text.as_bytes();
    let Some(&first) = bytes.first() else {
        return Ok(None);
    };
    let starts_with_dot_digit = first == b'.' && bytes.get(1).is_some_and(u8::is_ascii_digit);
    if !first.is_ascii_digit() && !starts_with_dot_digit {
        return Ok(None);
    }

    if first == b'0' {
        match bytes.get(1) {
            Some(b'x' | b'X') => {
                let digit_count = bytes[2..]
                    .iter()
                    .take_while(|b| b.is_ascii_hexdigit())
                    .count();
                let end = 2 + digit_count;
                if digit_count == 0 || digit_count > MAX_HEX_DIGITS {
                    return Err(invalid_number(val, end));
                }
                let value = wrapping_integer(&text[2..end], 16);
                return Ok(Some((
                    LiteralToken::Int(value, LiteralBase::Hexadecimal),
                    val.from(end),
                )));
            }
            Some(b'0'..=b'7') => {
                let digit_count = bytes[1..]
                    .iter()
                    .take_while(|b| (b'0'..=b'7').contains(*b))
                    .count();
                let end = 1 + digit_count;
                if bytes.get(end).is_some_and(u8::is_ascii_digit) {
                    return Err(invalid_number(val, end));
                }
                let value = wrapping_integer(&text[1..end], 8);
                return Ok(Some((
                    LiteralToken::Int(value, LiteralBase::Octal),
                    val.from(end),
                )));
            }
            _ => {}
        }
    }

    // Decimal. Like Squirrel, keep consuming `.`, digits and a single exponent, so that e.g.
    // `1.5.3` is one (cursed) token whose value is the longest valid float prefix.
    let mut end = 0;
    let mut is_float = false;
    let mut has_exponent = false;
    while let Some(&byte) = bytes.get(end) {
        match byte {
            b'0'..=b'9' => end += 1,
            b'.' => {
                is_float = true;
                end += 1;
            }
            b'e' | b'E' => {
                if has_exponent {
                    return Err(invalid_number(val, end));
                }
                is_float = true;
                has_exponent = true;
                end += 1;
                if matches!(bytes.get(end), Some(b'+' | b'-')) {
                    end += 1;
                }
                if !bytes.get(end).is_some_and(u8::is_ascii_digit) {
                    return Err(invalid_number(val, end));
                }
            }
            _ => break,
        }
    }

    let number_text = &text[..end];
    if !is_float {
        let value = wrapping_integer(number_text, 10);
        return Ok(Some((
            LiteralToken::Int(value, LiteralBase::Decimal),
            val.from(end),
        )));
    }

    match lexical::parse_partial::<f64, _>(number_text) {
        Ok((value, len)) if len > 0 => Ok(Some((LiteralToken::Float(value), val.from(end)))),
        _ => Err(invalid_number(val, end)),
    }
}

fn try_string_val(
    val: ParseStr<'_>,
    delimiter: char,
    is_verbatim: bool,
) -> Result<Option<(&str, ParseStr<'_>)>, LexerError<'_>> {
    if !val.as_str().starts_with(delimiter) {
        return Ok(None);
    }

    let val = val.from(1);

    // Scan the string looking for an escape sequence or end of string
    let mut char_indices = val.as_str().char_indices().peekable();
    loop {
        let (next_index, next_char) = match char_indices.next() {
            Some(val) => val,
            None => {
                return Err(LexerError::new(
                    LexerErrorType::EndOfInputInsideString,
                    val.end_offset()..val.end_offset(),
                ));
            }
        };

        // Strings are not allowed to span multiple lines, unless they are verbatim.
        if !is_verbatim && next_char == '\n' {
            let newline_offset = val.start_offset() + next_index;
            return Err(LexerError::new(
                LexerErrorType::EndOfLineInsideString,
                newline_offset..newline_offset,
            ));
        }

        // Non-verbatim strings can use escape sequences to include newlines or delimiter chars.
        if !is_verbatim && next_char == '\\' {
            if let Some((_, escaped_char)) = char_indices.next()
                && escaped_char == '\r'
                && char_indices
                    .peek()
                    .is_some_and(|(_, next_char)| *next_char == '\n')
            {
                char_indices.next();
            }
            continue;
        }

        // Verbatim strings can include a double delimiter
        if is_verbatim
            && next_char == delimiter
            && let Some((_, skip_char)) = char_indices.peek()
            && *skip_char == delimiter
        {
            char_indices.next();
            continue;
        }

        if next_char == delimiter {
            return Ok(Some((
                &val.as_str()[..next_index],
                val.from(next_index + 1),
            )));
        }
    }
}

fn try_string(val: ParseStr) -> Result<Option<(StringToken, ParseStr)>, LexerError> {
    if let Some(remaining) = val.strip_prefix("@") {
        Ok(try_string_val(remaining, '"', true)?
            .map(|(val, remaining)| (StringToken::Verbatim(val), remaining)))
    } else if let Some(remaining) = val.strip_prefix("$") {
        Ok(try_string_val(remaining, '"', false)?
            .map(|(val, remaining)| (StringToken::Asset(val), remaining)))
    } else {
        Ok(try_string_val(val, '"', false)?
            .map(|(val, remaining)| (StringToken::Literal(val), remaining)))
    }
}

#[cfg(test)]
mod test {
    use crate::token::{LiteralToken, StringToken, TokenType};
    use crate::{Flavor, LexerErrorType, tokenize};

    fn string_token(source: &str) -> StringToken<'_> {
        let tokens = tokenize(source, Flavor::SquirrelRespawn).unwrap();
        assert_eq!(tokens.len(), 1);

        match tokens[0].token.ty {
            TokenType::Literal(LiteralToken::String(string)) => string,
            token => panic!("expected a string literal, got {token}"),
        }
    }

    #[test]
    fn single_line_literal_string() {
        assert_eq!(
            string_token(r#""this is a literal string""#),
            StringToken::Literal("this is a literal string")
        );
    }

    #[test]
    fn single_line_escaped_literal_string() {
        assert_eq!(
            string_token(r#""this literal string includes \" a delimiter""#),
            StringToken::Literal(r#"this literal string includes \" a delimiter"#)
        );
    }

    #[test]
    fn escaped_linebreak_literal_string() {
        assert_eq!(
            string_token(
                r#""this literal string includes \
a newline \
or two""#,
            ),
            StringToken::Literal(
                r#"this literal string includes \
a newline \
or two"#
            )
        );
    }

    #[test]
    fn escaped_crlf_linebreak_literal_string() {
        let (token, _) = super::try_string(crate::lexer::parse_str::ParseStr::new(
            "\"this literal string includes \\\r\na newline\"",
        ))
        .unwrap()
        .unwrap();
        assert_eq!(
            token,
            StringToken::Literal("this literal string includes \\\r\na newline")
        );
    }

    #[test]
    fn unescaped_linebreak_literal_string() {
        let error = tokenize(
            r#""this literal string includes
a newline""#,
            Flavor::SquirrelRespawn,
        )
        .unwrap_err();

        assert!(matches!(error.ty, LexerErrorType::EndOfLineInsideString));
    }

    #[test]
    fn single_line_verbatim_string() {
        assert_eq!(
            string_token(r#"@"this is a verbatim string""#),
            StringToken::Verbatim("this is a verbatim string")
        );
    }

    #[test]
    fn single_line_delimiter_verbatim_string() {
        assert_eq!(
            string_token(r#"@"this verbatim string includes a "" delimiter""#),
            StringToken::Verbatim(r#"this verbatim string includes a "" delimiter"#)
        );
    }

    #[test]
    fn linebreak_verbatim_string() {
        assert_eq!(
            string_token(
                r#"@"this verbatim string includes
a newline
or two""#,
            ),
            StringToken::Verbatim(
                r#"this verbatim string includes
a newline
or two"#
            )
        );
    }
}
