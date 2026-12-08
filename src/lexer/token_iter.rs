use crate::Flavor;
use crate::lexer::comment::try_comment;
use crate::lexer::error::{LexerError, LexerErrorType};
use crate::lexer::identifier::try_identifier;
use crate::lexer::literal::try_literal;
use crate::lexer::parse_str::ParseStr;
use crate::lexer::symbol::try_symbol;
use crate::token::{Comment, Token, TokenLine, TokenType};

pub struct TokenIter<'s> {
    val: ParseStr<'s>,
    flavor: Flavor,
    current_token: Option<Token<'s>>,
    pending_error: Option<LexerError<'s>>,
    before_lines: Vec<TokenLine<'s>>,
    current_line_comments: Vec<Comment<'s>>,
}

impl<'s> TokenIter<'s> {
    pub fn new(val: &'s str, flavor: Flavor) -> TokenIter<'s> {
        // Skip a leading UTF-8 byte order mark. Token ranges still index the original string, so
        // the first token after the BOM starts at byte 3.
        let parse_str = ParseStr::new(val);
        let parse_str = parse_str.strip_prefix("\u{feff}").unwrap_or(parse_str);
        TokenIter {
            val: parse_str,
            flavor,
            current_token: None,
            pending_error: None,
            before_lines: Vec::new(),
            current_line_comments: Vec::new(),
        }
    }

    fn recover_error(
        &mut self,
        mut error: LexerError<'s>,
    ) -> Option<Result<Token<'s>, LexerError<'s>>> {
        let start = self.val.start_offset();
        let end = match error.ty {
            LexerErrorType::InvalidInput => self
                .val
                .as_str()
                .chars()
                .next()
                .map_or(start, |character| start + character.len_utf8()),
            LexerErrorType::EndOfLineInsideString => error.range.start,
            LexerErrorType::EndOfInputInsideString | LexerErrorType::EndOfInputInsideComment => {
                self.val.end_offset()
            }
            LexerErrorType::InvalidNumber | LexerErrorType::InvalidCharLiteral => {
                error.range.end.max(start + 1)
            }
            LexerErrorType::UnmatchedOpener { .. }
            | LexerErrorType::UnmatchedClose { .. }
            | LexerErrorType::MismatchedClose { .. } => {
                unreachable!("delimiter errors are indexed after tokenization")
            }
        };

        if matches!(error.ty, LexerErrorType::InvalidInput) {
            error.range = start..end;
        }
        self.val = self.val.from(end - start);
        self.before_lines.clear();
        self.current_line_comments.clear();

        if let Some(token) = self.current_token.take() {
            self.pending_error = Some(error);
            Some(Ok(token))
        } else {
            Some(Err(error))
        }
    }
}

impl<'s> Iterator for TokenIter<'s> {
    type Item = Result<Token<'s>, LexerError<'s>>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(error) = self.pending_error.take() {
            return Some(Err(error));
        }

        // Scan through any newlines and comments.
        while !self.val.is_ended() {
            // Note that trim_start does not trim newlines.
            self.val = self.val.trim_start();

            // Input could now have ended if it only contained whitespace.
            if self.val.is_ended() {
                break;
            }

            if let Some(remaining) = self.val.strip_prefix("\n") {
                self.val = remaining;

                let line = TokenLine {
                    comments: std::mem::take(&mut self.current_line_comments),
                };

                // If there is an existing token, a newline indicates no more comment information
                // can be added to it, so it can be yielded.
                if let Some(mut current_token) = self.current_token.take() {
                    debug_assert!(current_token.new_line.is_none());
                    current_token.new_line = Some(line);
                    return Some(Ok(current_token));
                }

                // Add the previous line of comments to the next tokens `before_lines` list.
                self.before_lines.push(line);
            } else if let Some((comment, remaining)) = match try_comment(self.val) {
                Ok(result) => result,
                Err(error) => return self.recover_error(error),
            } {
                self.val = remaining;
                self.current_line_comments.push(comment);
            } else if let Some((token_ty, remaining)) = match try_token_ty(self.val, self.flavor) {
                Ok(result) => result,
                Err(error) => return self.recover_error(error),
            } {
                let token = Token {
                    ty: token_ty,
                    range: self.val.start_offset()..remaining.start_offset(),

                    comments: std::mem::take(&mut self.current_line_comments),
                    before_lines: std::mem::take(&mut self.before_lines),

                    // May be filled later if a \n is encountered.
                    new_line: None,
                };
                self.val = remaining;

                // Store the new token, so continuing comments can be attached to it before either
                // a newline or another token is encountered.
                // If there is an existing token stored, that existing token can now be yielded.
                let existing_token = self.current_token.replace(token);

                if let Some(token) = existing_token {
                    return Some(Ok(token));
                }
            } else {
                // Not a newline, not a comment, not a token.
                return self.recover_error(LexerError::new(
                    LexerErrorType::InvalidInput,
                    self.val.start_offset()..self.val.start_offset(),
                ));
            }
        }

        // End of input.
        if let Some(token) = self.current_token.take() {
            return Some(Ok(token));
        }
        if !self.current_line_comments.is_empty() || !self.before_lines.is_empty() {
            return Some(Ok(Token {
                ty: TokenType::Empty,
                range: self.val.end_offset()..self.val.end_offset(),
                comments: std::mem::take(&mut self.current_line_comments),
                before_lines: std::mem::take(&mut self.before_lines),
                new_line: None,
            }));
        }

        None
    }
}

fn try_token_ty(
    val: ParseStr,
    flavor: Flavor,
) -> Result<Option<(TokenType, ParseStr)>, LexerError> {
    if let Some((literal, remaining)) = try_literal(val)? {
        return Ok(Some((TokenType::Literal(literal), remaining)));
    }
    if let Some((symbol, remaining)) = try_symbol(val, flavor) {
        return Ok(Some((TokenType::Terminal(symbol), remaining)));
    }
    if let Some((identifier, remaining)) = try_identifier(val, flavor) {
        return Ok(Some((identifier, remaining)));
    }

    Ok(None)
}
