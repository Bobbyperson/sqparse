use crate::parser::ParseError;
use crate::parser::error::ParseErrorType;
use crate::parser::token_list::TokenList;
use crate::parser::token_list_ext::TokenListExt;
use std::cell::Cell;

/// Maximum nesting depth of expressions, statements and types accepted by [`parse`] and
/// [`parse_partial`].
///
/// Deeper input produces a [`ParseErrorType::NestingTooDeep`] error instead of overflowing the
/// stack. The limit leaves headroom for parsing on a thread with a 2 MiB stack (the default for
/// spawned threads and test threads) in unoptimized builds. Real scripts nest far less: the
/// deepest Northstar script nests well under 100 levels.
///
/// [`parse`]: crate::parse
/// [`parse_partial`]: crate::parse_partial
pub const MAX_NESTING_DEPTH: usize = 256;

thread_local! {
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// Tracks one level of parser recursion. The level is released when the guard is dropped,
/// including during unwinding.
pub struct DepthGuard(());

impl Drop for DepthGuard {
    fn drop(&mut self) {
        DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

/// Enters a nested parser level, failing with a fatal error if the limit is exceeded.
pub fn enter(tokens: TokenList) -> Result<DepthGuard, ParseError> {
    DEPTH.with(|depth| {
        let current = depth.get();
        if current >= MAX_NESTING_DEPTH {
            return Err(tokens
                .error(ParseErrorType::NestingTooDeep)
                .into_fatal());
        }
        depth.set(current + 1);
        Ok(DepthGuard(()))
    })
}

/// Resets the depth counter for a top-level parse, restoring the previous value afterwards.
pub struct DepthScope(usize);

impl DepthScope {
    pub fn new() -> Self {
        DepthScope(DEPTH.with(|depth| depth.replace(0)))
    }
}

impl Drop for DepthScope {
    fn drop(&mut self) {
        DEPTH.with(|depth| depth.set(self.0));
    }
}
