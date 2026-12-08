// Based on the expression functions in Squirrel 3's `sqcompiler.cpp` (`LogicalOrExp` down to
// `PrefixedExpr`).

/// Table of precedence values for different kinds of expression operators.
///
/// The higher the precedence, the closer that operator will "bind" its directly adjacent
/// expressions.
///
/// For example, the expression `A + B . C` is parsed as `A + (B . C)` because the [Property]
/// precedence is higher than [AddSubtract]. If it was not, the expression could parse as
/// `(A + B) . C`.
///
/// [Property]: Precedence::Property
/// [AddSubtract]: Precedence::AddSubtract
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Eq, Ord)]
pub enum Precedence {
    /// Reserved value for the precedence of the end of the input.
    None = 0,

    /// Comma operator, i.e `A, B, C`.
    Comma = 1,

    /// Binary assignment operators like `A = B`, `A += B`, etc.
    Assignment = 2,

    /// Expressions in a ternary operator, i.e `A ? B : C`.
    Ternary = 3,

    /// `A || B`.
    LogicalOr = 4,

    /// `A && B`.
    ///
    /// The name is historical: `in` and `instanceof` used to share this level, but follow Squirrel 3
    /// and have [`Comparison`](Precedence::Comparison) precedence.
    TestOrLogicalAnd = 5,

    /// `A | B`
    BitwiseOr = 6,

    /// `A ^ B`
    BitwiseXor = 7,

    /// `A & B`
    BitwiseAnd = 8,

    /// Binary equality like `A == B`, `A != B` and `A <=> B`.
    Equality = 9,

    /// Binary comparisons like `A < B`, `A <= B`, `A in B` and `A instanceof B`.
    Comparison = 10,

    /// Bitshift operators like `<<`, `>>`, `>>>`.
    Bitshift = 11,

    /// `A + B` and `A - B`
    AddSubtract = 12,

    /// `A * B`, `A / B` and `A % B`
    MultiplyDivideModulo = 13,

    /// Prefix operators like `-`, `~`, `!`, `typeof`, `++`, `--`, `delegate A : B`.
    Prefix = 14,

    /// `A++`, `A--`, `A(...)`, `A[...]`.
    Postfix = 15,

    /// `A.B`
    Property = 16,
}
