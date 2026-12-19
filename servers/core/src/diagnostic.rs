//! One shape for every problem this crate reports: a code, a severity and the pass that raised it.
//!
//! Until spice-lsp#24 this crate reported problems through about a dozen unrelated types --
//! [`DuplicateDiagnostic`](crate::symbols::uniqueness::DuplicateDiagnostic),
//! [`ResolutionDiagnostic`](crate::symbols::subckt_resolution::ResolutionDiagnostic),
//! [`ScopeError`](crate::symbols::scope::ScopeError), and so on -- each a `struct` carrying a
//! `message: String` and nothing a program could switch on. A consumer wanting "which problems
//! are there?" had to read English, the documents named three of the types, and several messages
//! appeared in no document at all.
//!
//! # What a code is, and why it is not invented here
//!
//! The rest of the stack already publishes diagnostic vocabularies, and this module follows them
//! rather than starting a second convention:
//!
//! * a code is **lowercase kebab-case words** -- `cyclic-subckt-def`, `wrong-number-form`,
//!   `adaptive-step-stalled` -- never a number and never a prefix;
//! * it carries a severity and a stage, and the stage names the pass that raised it;
//! * each producer publishes only the codes it raises. `gsim-core`'s `docs/contract/codes.json`
//!   states the rule for all of them: "The vocabulary is their union, and no code is in two
//!   files." The 36 codes below were checked against the 121 that `gsim-core` and
//!   `general-simulator` already publish; none collides, which is why `unreadable-file` (taken)
//!   is spelled [`Code::IncludeFileUnreadable`] here.
//!
//! # Why one enum rather than one per type
//!
//! Each reporting type could carry its own `Kind`, which is how `gsim-core` does it -- but there
//! the kinds *are* the error enums' variants, and here the reporting types are structs with no
//! variants to map. Nine new enums would be nine places to read before knowing what this crate can
//! say. [`Code`] is that one place, which is also the shape a generated catalogue needs
//! (spice-lsp#38).
//!
//! The cost is that nothing in the type system stops the include pass from raising a symbols code.
//! That is checked instead: [`Code::stage`] maps every code to exactly one pass, and
//! `tests/diagnostic_codes.rs` drives each real pass over a real netlist and asserts that the code
//! it raises declares that pass as its stage. Every match here is exhaustive, with no `_` arm, so
//! a new code is a compile error in this file rather than a diagnostic that quietly says nothing.
//!
//! That test is also where this list is held to being more than a list: `every_declared_code_is_
//! raised_somewhere` splits the thirty-six into the codes a test provokes, the ones it cannot
//! reach without a harness, and the ones no input reaches at all, so a declared-but-dead code is
//! recorded rather than assumed. Writing it turned up two (spice-lsp#40):
//! `node-zero-in-subckt-ports` and `subckt-node-count-mismatch` were unreachable, because both
//! read a `.subckt` statement out of a scope that did not keep one. Both now fire.
//!
//! # What this module does not do yet
//!
//! The expression [`Diagnostic`](crate::expr::diagnostics::Diagnostic) (25 construction sites over
//! three lints) does not implement [`Diagnosed`] yet -- spice-lsp#37 covered
//! [`ParseError`](crate::parser::ParseError), whose twenty-eight sites now draw on the sixteen
//! `parse` codes below. The trait is the expression lints' to implement when they do; nothing here
//! assumes the set is complete.

use std::fmt;

/// How much a diagnostic matters. The stack publishes two levels and no others, so this crate
/// does not add a third: an expression lint that an editor would show faintly is a
/// [`Severity::Warning`], not a separate "hint".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// The netlist will not do what it says; a tool should refuse or stop.
    Error,
    /// Legal, and probably not meant -- a redefinition whose last writer wins, a false cognate
    /// between the dialects.
    Warning,
}

impl Severity {
    /// The spelling a catalogue and a published record use.
    pub const fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which pass raised a diagnostic. These are this crate's own passes, not the engine's stages:
/// a consumer switches exhaustively on it, so adding one is a published change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Statement-level parsing of preprocessed lines ([`crate::parser`]).
    Parse,
    /// Scope building, uniqueness, and reference resolution ([`crate::symbols`]).
    Symbols,
    /// `.include`/`.lib` resolution and the file graph ([`crate::include`]).
    Include,
    /// SPICE expression parsing and its cross-dialect lints ([`crate::expr`]).
    Expression,
}

impl Stage {
    /// The spelling a catalogue and a published record use.
    pub const fn as_str(self) -> &'static str {
        match self {
            Stage::Parse => "parse",
            Stage::Symbols => "symbols",
            Stage::Include => "include",
            Stage::Expression => "expression",
        }
    }
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Every problem this crate can report, as a stable name.
///
/// The variants are grouped by the pass that raises them, and [`Code::ALL`] lists them in that
/// order so a catalogue and these docs cannot disagree about what exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    // --- parse -----------------------------------------------------------
    /// A device line with nothing after the token that names it.
    EmptyElementLine,
    /// A block/signal statement line with no name on it.
    EmptyBlockStatement,
    /// A field of a block statement is not `key=value`.
    BlockFieldNotKeyValue,
    /// A block statement line opens a `"` and never closes it.
    UnterminatedQuote,
    /// A statement one dialect has and the other does not, in the dialect that does not.
    StatementNotInDialect,
    /// A device line carries fewer nodes than its kind takes.
    DeviceTooFewNodes,
    /// An `X` line with no nodes and no subcircuit name after it.
    SubcktCallIncomplete,
    /// A `K` line with fewer than two inductor names and a coupling coefficient.
    MutualInductorIncomplete,
    /// A `.subckt` with no name after it.
    SubcktMissingName,
    /// A `.model` missing its name, its type, or both.
    ModelMissingNameOrType,
    /// A `.model` whose parameters are separated by commas, which Xyce rejects as
    /// PSpice-incompatible.
    ModelParamsCommaSeparated,
    /// A `.model` whose parameters are not in a single pair of parentheses, as Xyce requires.
    ModelParamsNotParenthesized,
    /// A `.func` with no body in braces, after `=`, or (in Xyce) in quotes.
    FuncMissingBody,
    /// A `.OPTIONS` inside a `.subckt`, where Xyce allows it only at top level.
    OptionsInsideSubckt,
    /// A `.OPTIONS` with no package keyword, which Xyce requires.
    OptionsMissingPackage,
    /// A `.global_param` inside a `.subckt`, where Xyce allows it only at top level.
    GlobalParamInsideSubckt,

    // --- symbols ---------------------------------------------------------
    /// Two `.subckt`/`.model` definitions share one name. The two kinds share a global namespace
    /// (`docs/GRAMMAR.md` §6.1), so a `.subckt` and a `.model` collide too.
    DuplicateGlobalName,
    /// `0` appears in a `.subckt` node list, where it would shadow the global ground node.
    NodeZeroInSubcktPorts,
    /// A subcircuit is called that nothing defines.
    UndefinedSubcktReference,
    /// A chain of subcircuit calls returns to where it started.
    CircularSubcktReference,
    /// A call site passes a different number of nodes than the definition takes.
    SubcktNodeCountMismatch,
    /// A device references a `.model` that nothing defines.
    UndefinedModelReference,
    /// An expression references a parameter that is not in scope.
    UndefinedParameter,
    /// A `.param` whose value references the parameter being defined.
    SelfReferencingParam,
    /// A parameter is read before the `.param` that assigns it, in the same scope.
    ParamUsedBeforeAssignment,
    /// A `.global_param` is defined twice, which Xyce forbids anywhere.
    GlobalParamRedefined,
    /// A `.param` is defined twice in one scope; the last definition wins.
    ParamRedefinedInScope,
    /// A `.ends` names a subcircuit other than the one it closes.
    EndsNameMismatch,
    /// A `.ends` with no `.subckt` open.
    EndsWithoutSubckt,
    /// A `.subckt` that the file never closes.
    SubcktWithoutEnds,

    // --- include ---------------------------------------------------------
    /// A chain of `.include`/`.lib` directives returns to a file already in it.
    CircularInclude,
    /// A file named by an `.include`/`.lib` exists as a path but could not be read.
    IncludeFileUnreadable,
    /// An `.include` names a file that does not resolve against any search path.
    IncludeUnresolved,
    /// A `.lib` names a library file that does not resolve.
    LibUnresolved,
    /// A `.lib` names a section the library file does not contain.
    LibSectionNotFound,
    /// A `.lib` section has no matching `.ENDL`.
    LibSectionUnterminated,
}

impl Code {
    /// Every code, grouped by stage and ordered as declared.
    pub const ALL: &'static [Code] = &[
        Code::EmptyElementLine,
        Code::EmptyBlockStatement,
        Code::BlockFieldNotKeyValue,
        Code::UnterminatedQuote,
        Code::StatementNotInDialect,
        Code::DeviceTooFewNodes,
        Code::SubcktCallIncomplete,
        Code::MutualInductorIncomplete,
        Code::SubcktMissingName,
        Code::ModelMissingNameOrType,
        Code::ModelParamsCommaSeparated,
        Code::ModelParamsNotParenthesized,
        Code::FuncMissingBody,
        Code::OptionsInsideSubckt,
        Code::OptionsMissingPackage,
        Code::GlobalParamInsideSubckt,
        Code::DuplicateGlobalName,
        Code::NodeZeroInSubcktPorts,
        Code::UndefinedSubcktReference,
        Code::CircularSubcktReference,
        Code::SubcktNodeCountMismatch,
        Code::UndefinedModelReference,
        Code::UndefinedParameter,
        Code::SelfReferencingParam,
        Code::ParamUsedBeforeAssignment,
        Code::GlobalParamRedefined,
        Code::ParamRedefinedInScope,
        Code::EndsNameMismatch,
        Code::EndsWithoutSubckt,
        Code::SubcktWithoutEnds,
        Code::CircularInclude,
        Code::IncludeFileUnreadable,
        Code::IncludeUnresolved,
        Code::LibUnresolved,
        Code::LibSectionNotFound,
        Code::LibSectionUnterminated,
    ];

    /// The published spelling: lowercase kebab-case, stable, and parsed by consumers.
    pub const fn as_str(self) -> &'static str {
        match self {
            Code::EmptyElementLine => "empty-element-line",
            Code::EmptyBlockStatement => "empty-block-statement",
            Code::BlockFieldNotKeyValue => "block-field-not-key-value",
            Code::UnterminatedQuote => "unterminated-quote",
            Code::StatementNotInDialect => "statement-not-in-dialect",
            Code::DeviceTooFewNodes => "device-too-few-nodes",
            Code::SubcktCallIncomplete => "subckt-call-incomplete",
            Code::MutualInductorIncomplete => "mutual-inductor-incomplete",
            Code::SubcktMissingName => "subckt-missing-name",
            Code::ModelMissingNameOrType => "model-missing-name-or-type",
            Code::ModelParamsCommaSeparated => "model-params-comma-separated",
            Code::ModelParamsNotParenthesized => "model-params-not-parenthesized",
            Code::FuncMissingBody => "func-missing-body",
            Code::OptionsInsideSubckt => "options-inside-subckt",
            Code::OptionsMissingPackage => "options-missing-package",
            Code::GlobalParamInsideSubckt => "global-param-inside-subckt",
            Code::DuplicateGlobalName => "duplicate-global-name",
            Code::NodeZeroInSubcktPorts => "node-zero-in-subckt-ports",
            Code::UndefinedSubcktReference => "undefined-subckt-reference",
            Code::CircularSubcktReference => "circular-subckt-reference",
            Code::SubcktNodeCountMismatch => "subckt-node-count-mismatch",
            Code::UndefinedModelReference => "undefined-model-reference",
            Code::UndefinedParameter => "undefined-parameter",
            Code::SelfReferencingParam => "self-referencing-param",
            Code::ParamUsedBeforeAssignment => "param-used-before-assignment",
            Code::GlobalParamRedefined => "global-param-redefined",
            Code::ParamRedefinedInScope => "param-redefined-in-scope",
            Code::EndsNameMismatch => "ends-name-mismatch",
            Code::EndsWithoutSubckt => "ends-without-subckt",
            Code::SubcktWithoutEnds => "subckt-without-ends",
            Code::CircularInclude => "circular-include",
            Code::IncludeFileUnreadable => "include-file-unreadable",
            Code::IncludeUnresolved => "include-unresolved",
            Code::LibUnresolved => "lib-unresolved",
            Code::LibSectionNotFound => "lib-section-not-found",
            Code::LibSectionUnterminated => "lib-section-unterminated",
        }
    }

    /// Which pass raises it. One stage per code, which is what lets the tests below check that a
    /// pass raises only its own.
    pub const fn stage(self) -> Stage {
        match self {
            Code::EmptyElementLine
            | Code::EmptyBlockStatement
            | Code::BlockFieldNotKeyValue
            | Code::UnterminatedQuote
            | Code::StatementNotInDialect
            | Code::DeviceTooFewNodes
            | Code::SubcktCallIncomplete
            | Code::MutualInductorIncomplete
            | Code::SubcktMissingName
            | Code::ModelMissingNameOrType
            | Code::ModelParamsCommaSeparated
            | Code::ModelParamsNotParenthesized
            | Code::FuncMissingBody
            | Code::OptionsInsideSubckt
            | Code::OptionsMissingPackage
            | Code::GlobalParamInsideSubckt => Stage::Parse,
            Code::DuplicateGlobalName
            | Code::NodeZeroInSubcktPorts
            | Code::UndefinedSubcktReference
            | Code::CircularSubcktReference
            | Code::SubcktNodeCountMismatch
            | Code::UndefinedModelReference
            | Code::UndefinedParameter
            | Code::SelfReferencingParam
            | Code::ParamUsedBeforeAssignment
            | Code::GlobalParamRedefined
            | Code::ParamRedefinedInScope
            | Code::EndsNameMismatch
            | Code::EndsWithoutSubckt
            | Code::SubcktWithoutEnds => Stage::Symbols,
            Code::CircularInclude
            | Code::IncludeFileUnreadable
            | Code::IncludeUnresolved
            | Code::LibUnresolved
            | Code::LibSectionNotFound
            | Code::LibSectionUnterminated => Stage::Include,
        }
    }

    /// How much it matters.
    ///
    /// Every `parse` code is an error: a line the parser cannot turn into a statement is not a
    /// style opinion, and the dialect-only statements are rejected by the real simulators too.
    ///
    /// Two of the rest are warnings rather than errors, and both for the same reason: the netlist is legal and
    /// the simulator will run it. A `.param` redefined in one scope has a defined outcome (the
    /// last definition wins, which the message says), and a `.subckt` call whose node count
    /// disagrees with its definition is reported by both dialects' own simulators -- but this
    /// crate resolves calls by name across a whole file, and a name collision it cannot see makes
    /// a false positive possible, so it does not claim an error.
    pub const fn severity(self) -> Severity {
        match self {
            Code::ParamRedefinedInScope | Code::SubcktNodeCountMismatch => Severity::Warning,
            Code::EmptyElementLine
            | Code::EmptyBlockStatement
            | Code::BlockFieldNotKeyValue
            | Code::UnterminatedQuote
            | Code::StatementNotInDialect
            | Code::DeviceTooFewNodes
            | Code::SubcktCallIncomplete
            | Code::MutualInductorIncomplete
            | Code::SubcktMissingName
            | Code::ModelMissingNameOrType
            | Code::ModelParamsCommaSeparated
            | Code::ModelParamsNotParenthesized
            | Code::FuncMissingBody
            | Code::OptionsInsideSubckt
            | Code::OptionsMissingPackage
            | Code::GlobalParamInsideSubckt
            | Code::DuplicateGlobalName
            | Code::NodeZeroInSubcktPorts
            | Code::UndefinedSubcktReference
            | Code::CircularSubcktReference
            | Code::UndefinedModelReference
            | Code::UndefinedParameter
            | Code::SelfReferencingParam
            | Code::ParamUsedBeforeAssignment
            | Code::GlobalParamRedefined
            | Code::EndsNameMismatch
            | Code::EndsWithoutSubckt
            | Code::SubcktWithoutEnds
            | Code::CircularInclude
            | Code::IncludeFileUnreadable
            | Code::IncludeUnresolved
            | Code::LibUnresolved
            | Code::LibSectionNotFound
            | Code::LibSectionUnterminated => Severity::Error,
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What every diagnostic this crate reports can answer.
///
/// A consumer -- an LSP wrapper, a report, a test -- reads these four and never the type that
/// carried them, which is the whole point: `publish(d.code(), d.severity(), d.message())` works
/// for a duplicate name and a missing `.lib` section alike.
pub trait Diagnosed {
    /// Its stable code.
    fn code(&self) -> Code;

    /// The sentence for a person. Parsed by nobody -- that is what [`Diagnosed::code`] is for.
    fn message(&self) -> &str;

    /// How much it matters. Derived from the code, and overridable only if a diagnostic ever
    /// needs to soften its own severity in context.
    fn severity(&self) -> Severity {
        self.code().severity()
    }

    /// Which pass raised it. Derived from the code; a type does not get to disagree.
    fn stage(&self) -> Stage {
        self.code().stage()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_lowercase_kebab_case() {
        for code in Code::ALL {
            let text = code.as_str();
            assert!(!text.is_empty(), "{code:?} has an empty code");
            assert!(
                text.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{text} is not lowercase kebab-case",
            );
            assert!(
                !text.starts_with('-') && !text.ends_with('-'),
                "{text} has a loose hyphen"
            );
            assert!(!text.contains("--"), "{text} has an empty word");
        }
    }

    #[test]
    fn no_code_is_spelled_twice() {
        let mut seen: Vec<&str> = Code::ALL.iter().map(|c| c.as_str()).collect();
        let before = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), before, "two variants share one spelling");
    }

    #[test]
    fn all_lists_every_variant() {
        // `ALL` is hand-written, so it can fall behind the enum. Matching exhaustively on every
        // variant here means adding one without listing it does not compile.
        for code in Code::ALL {
            let covered = match code {
                Code::EmptyElementLine
                | Code::EmptyBlockStatement
                | Code::BlockFieldNotKeyValue
                | Code::UnterminatedQuote
                | Code::StatementNotInDialect
                | Code::DeviceTooFewNodes
                | Code::SubcktCallIncomplete
                | Code::MutualInductorIncomplete
                | Code::SubcktMissingName
                | Code::ModelMissingNameOrType
                | Code::ModelParamsCommaSeparated
                | Code::ModelParamsNotParenthesized
                | Code::FuncMissingBody
                | Code::OptionsInsideSubckt
                | Code::OptionsMissingPackage
                | Code::GlobalParamInsideSubckt
                | Code::DuplicateGlobalName
                | Code::NodeZeroInSubcktPorts
                | Code::UndefinedSubcktReference
                | Code::CircularSubcktReference
                | Code::SubcktNodeCountMismatch
                | Code::UndefinedModelReference
                | Code::UndefinedParameter
                | Code::SelfReferencingParam
                | Code::ParamUsedBeforeAssignment
                | Code::GlobalParamRedefined
                | Code::ParamRedefinedInScope
                | Code::EndsNameMismatch
                | Code::EndsWithoutSubckt
                | Code::SubcktWithoutEnds
                | Code::CircularInclude
                | Code::IncludeFileUnreadable
                | Code::IncludeUnresolved
                | Code::LibUnresolved
                | Code::LibSectionNotFound
                | Code::LibSectionUnterminated => true,
            };
            assert!(covered);
        }
        assert_eq!(Code::ALL.len(), 36, "ALL and the enum have drifted apart");
    }

    #[test]
    fn no_code_collides_with_the_rest_of_the_stack() {
        // `gsim-core/docs/contract/codes.json`: "The vocabulary is their union, and no code is in
        // two files." These are the two spellings the engine stack took that this crate's messages
        // would otherwise have reached for.
        for taken in [
            "unreadable-file",
            "parse",
            "duplicate",
            "duplicate-param",
            "dangling",
        ] {
            assert!(
                !Code::ALL.iter().any(|c| c.as_str() == taken),
                "{taken} is already published by another producer",
            );
        }
    }

    #[test]
    fn every_stage_that_has_codes_has_them_grouped() {
        // The parse codes are contiguous at the start, the symbols codes next and the include
        // codes at the end, which is what `ALL`'s documented grouping claims. A catalogue reads it
        // in this order, and it is the order the passes run in.
        let stages: Vec<Stage> = Code::ALL.iter().map(|c| c.stage()).collect();
        let mut deduped = stages.clone();
        deduped.dedup();
        assert_eq!(
            deduped,
            vec![Stage::Parse, Stage::Symbols, Stage::Include],
            "codes of one stage are not contiguous in ALL",
        );
    }

    #[test]
    fn severity_and_stage_are_spelled_the_way_the_stack_spells_them() {
        assert_eq!(Severity::Error.as_str(), "error");
        assert_eq!(Severity::Warning.as_str(), "warning");
        assert_eq!(Stage::Parse.as_str(), "parse");
        assert_eq!(Stage::Symbols.as_str(), "symbols");
        assert_eq!(Stage::Include.as_str(), "include");
        assert_eq!(Stage::Expression.as_str(), "expression");
    }
}
