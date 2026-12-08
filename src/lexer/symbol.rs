use crate::Flavor;
use crate::lexer::parse_str::ParseStr;
use crate::token::TerminalToken;

pub fn try_symbol(val: ParseStr, flavor: Flavor) -> Option<(TerminalToken, ParseStr)> {
    // `</*` and `<//` are a `<` followed by a comment, not an attribute opener.
    let starts_comment_after_less =
        val.as_str().starts_with("</*") || val.as_str().starts_with("<//");

    TerminalToken::SYMBOLS
        .iter()
        .filter(|(token, _)| token.is_supported(flavor))
        .filter(|(token, _)| !(starts_comment_after_less && *token == TerminalToken::OpenAttributes))
        .find(|(_, token_val)| val.as_str().starts_with(token_val))
        .map(|(token, token_val)| (*token, val.from(token_val.len())))
}
