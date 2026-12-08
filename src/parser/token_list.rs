use crate::Flavor;
use crate::lexer::TokenItem;

#[derive(Debug, Clone, Copy)]
pub struct TokenList<'s> {
    flavor: Flavor,
    tokens: &'s [TokenItem<'s>],
    index: usize,
}

impl<'s> TokenList<'s> {
    pub fn new(flavor: Flavor, tokens: &'s [TokenItem<'s>]) -> Self {
        Self::at(flavor, tokens, 0)
    }

    pub fn at(flavor: Flavor, tokens: &'s [TokenItem<'s>], index: usize) -> Self {
        assert!(index <= tokens.len());
        TokenList {
            flavor,
            tokens,
            index,
        }
    }

    pub fn flavor(self) -> Flavor {
        self.flavor
    }

    pub fn previous(self) -> Option<&'s TokenItem<'s>> {
        if self.index > 0 {
            self.tokens.get(self.index - 1)
        } else {
            None
        }
    }

    pub fn next(self) -> Option<&'s TokenItem<'s>> {
        self.tokens.get(self.index)
    }

    pub fn is_ended(self) -> bool {
        self.index == self.tokens.len()
    }

    pub fn start_index(self) -> usize {
        self.index
    }

    pub fn is_newline(self) -> bool {
        self.previous()
            .map(|item| item.token.new_line.is_some())
            .unwrap_or(false)
    }

    pub fn split_first(self) -> Option<(TokenList<'s>, &'s TokenItem<'s>)> {
        self.next().map(|first| {
            (
                TokenList {
                    flavor: self.flavor,
                    tokens: self.tokens,
                    index: self.index + 1,
                },
                first,
            )
        })
    }

    /// Index one past the last token in this list.
    pub fn end_index(self) -> usize {
        self.tokens.len()
    }

    /// Returns a list starting at `index`, if it is between the current position and the end.
    pub fn skip_to(self, index: usize) -> Option<TokenList<'s>> {
        (index >= self.index && index <= self.tokens.len()).then_some(TokenList {
            flavor: self.flavor,
            tokens: self.tokens,
            index,
        })
    }

    pub fn split_at(self, index: usize) -> (TokenList<'s>, TokenList<'s>) {
        assert!(index >= self.index);
        (
            TokenList {
                flavor: self.flavor,
                tokens: &self.tokens[..index],
                index: self.index,
            },
            TokenList {
                flavor: self.flavor,
                tokens: self.tokens,
                index,
            },
        )
    }
}
