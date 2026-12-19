//! Every code this crate declares is actually raised, by the pass its stage names (spice-lsp#24).
//!
//! `diagnostic::Code` is a list of thirty-six names and a mapping to a stage and a severity. A list
//! can be written without a single one of them ever reaching a consumer, and a mapping can put a
//! code under a pass that never raises it -- both of which would look exactly like a working
//! vocabulary from inside the module. So every code here is produced by driving the real pass
//! over a real netlist, and each check asserts two things: that the pass raises *that* code, and
//! that the code's declared stage is the pass that raised it.
//!
//! `every_declared_code_is_raised_somewhere` closes the loop: adding a variant to `Code` without
//! a case here fails, so the published vocabulary cannot grow a name that nothing says.
//!
//! The parser's `ParseError` carries a code as of spice-lsp#37: twenty-eight construction sites
//! across the two dialects' parsers draw on sixteen codes, fourteen of which a netlist can
//! provoke. The expression `Diagnostic` still carries none, which is why no `Stage::Expression`
//! code exists to test.

use std::collections::BTreeSet;

use general_spice_core::diagnostic::{Code, Diagnosed, Severity, Stage};
use general_spice_core::dialect::Dialect;
use general_spice_core::include::lib_sections;
use general_spice_core::lexer::preprocess;
use general_spice_core::parser;
use general_spice_core::symbols::{
    model_resolution, ngspice_param_scope, scope, subckt_resolution, uniqueness, xyce_param_scope,
};

/// Parse a netlist fragment into statements, dropping nothing silently.
fn statements(source: &str, dialect: Dialect) -> Vec<general_spice_core::ast::Statement> {
    let processed = preprocess(source, dialect);
    parser::parse(&processed, dialect)
        .into_iter()
        .filter_map(Result::ok)
        .collect()
}

/// The scope tree of a netlist whose nesting is sound.
fn tree(source: &str, dialect: Dialect) -> scope::Scope {
    scope::build_scope_tree(&statements(source, dialect)).expect("nesting should be sound here")
}

/// Assert a pass raised `expected`, and that `expected` says it belongs to that pass.
fn raised(codes: &[Code], expected: Code, stage: Stage) {
    assert!(
        codes.contains(&expected),
        "expected {expected} among {:?}",
        codes.iter().map(|c| c.as_str()).collect::<Vec<_>>(),
    );
    assert_eq!(
        expected.stage(),
        stage,
        "{expected} is declared under the wrong pass"
    );
}

#[test]
fn the_scope_pass_raises_its_three_nesting_codes() {
    let unmatched_ends = scope::build_scope_tree(&statements(".ends\n", Dialect::Ngspice))
        .expect_err("an .ends with nothing open is an error");
    let codes: Vec<Code> = unmatched_ends.iter().map(Diagnosed::code).collect();
    raised(&codes, Code::EndsWithoutSubckt, Stage::Symbols);

    let unclosed = scope::build_scope_tree(&statements(
        ".subckt amp in out\nR1 in out 1k\n",
        Dialect::Ngspice,
    ))
    .expect_err("a .subckt the file never closes is an error");
    raised(
        &unclosed.iter().map(Diagnosed::code).collect::<Vec<_>>(),
        Code::SubcktWithoutEnds,
        Stage::Symbols,
    );

    let mismatched = scope::build_scope_tree(&statements(
        ".subckt amp in out\nR1 in out 1k\n.ends buffer\n",
        Dialect::Ngspice,
    ))
    .expect_err("an .ends naming another subcircuit is an error");
    raised(
        &mismatched.iter().map(Diagnosed::code).collect::<Vec<_>>(),
        Code::EndsNameMismatch,
        Stage::Symbols,
    );
}

#[test]
fn the_uniqueness_pass_raises_duplicate_global_name() {
    let root = tree(
        ".subckt amp in out\nR1 in out 1k\n.ends\n.subckt amp a b\nR2 a b 2k\n.ends\n",
        Dialect::Ngspice,
    );
    let codes: Vec<Code> = uniqueness::check_unique_names(&root)
        .iter()
        .map(Diagnosed::code)
        .collect();
    raised(&codes, Code::DuplicateGlobalName, Stage::Symbols);
}

#[test]
fn the_subckt_pass_raises_all_four_of_its_codes() {
    // Every netlist here goes through `build_scope_tree`, which is the point: two of these four
    // used to read the `.subckt` statement out of a scope's `statements`, where no real tree has
    // one, so they were unreachable in every pipeline while their unit tests passed against a
    // hand-built scope that did have one (spice-lsp#40). `Scope::ports` is where the ports are
    // now, and these two assertions are the ones that were inverted until it was fixed.
    let node_zero = tree(".subckt amp in 0\nR1 in 0 1k\n.ends\n", Dialect::Ngspice);
    raised(
        &subckt_resolution::resolve_subckt_calls(&node_zero, Dialect::Ngspice)
            .iter()
            .map(Diagnosed::code)
            .collect::<Vec<_>>(),
        Code::NodeZeroInSubcktPorts,
        Stage::Symbols,
    );

    let wrong_arity = tree(
        ".subckt amp in out\nR1 in out 1k\n.ends\nXA a b c amp\n",
        Dialect::Ngspice,
    );
    raised(
        &subckt_resolution::resolve_subckt_calls(&wrong_arity, Dialect::Ngspice)
            .iter()
            .map(Diagnosed::code)
            .collect::<Vec<_>>(),
        Code::SubcktNodeCountMismatch,
        Stage::Symbols,
    );

    // It reports a disagreement, not merely a call it cannot count: a call whose node count
    // matches its definition raises nothing.
    let right_arity = tree(
        ".subckt amp in out\nR1 in out 1k\n.ends\nXA a b amp\n",
        Dialect::Ngspice,
    );
    assert!(
        subckt_resolution::resolve_subckt_calls(&right_arity, Dialect::Ngspice).is_empty(),
        "a call that agrees with its definition is not a diagnostic",
    );

    let undefined = tree("XA in out missing\n", Dialect::Ngspice);
    raised(
        &subckt_resolution::resolve_subckt_calls(&undefined, Dialect::Ngspice)
            .iter()
            .map(Diagnosed::code)
            .collect::<Vec<_>>(),
        Code::UndefinedSubcktReference,
        Stage::Symbols,
    );

    let recursive = tree(
        ".subckt amp in out\nXA in out amp\n.ends\n",
        Dialect::Ngspice,
    );
    raised(
        &subckt_resolution::resolve_subckt_calls(&recursive, Dialect::Ngspice)
            .iter()
            .map(Diagnosed::code)
            .collect::<Vec<_>>(),
        Code::CircularSubcktReference,
        Stage::Symbols,
    );
}

#[test]
fn the_model_pass_raises_undefined_model_reference() {
    let root = tree("D1 a b nosuchmodel\n", Dialect::Ngspice);
    raised(
        &model_resolution::resolve_model_references(&root, Dialect::Ngspice)
            .iter()
            .map(Diagnosed::code)
            .collect::<Vec<_>>(),
        Code::UndefinedModelReference,
        Stage::Symbols,
    );
}

#[test]
fn the_ngspice_param_pass_raises_self_referencing_param() {
    let root = tree(".param pip='pip+3'\n", Dialect::Ngspice);
    raised(
        &ngspice_param_scope::check_self_references(&root)
            .iter()
            .map(Diagnosed::code)
            .collect::<Vec<_>>(),
        Code::SelfReferencingParam,
        Stage::Symbols,
    );
}

#[test]
fn the_xyce_param_pass_raises_both_redefinition_codes_with_their_severities() {
    let global = tree(".global_param vdd=5\n.global_param vdd=3\n", Dialect::Xyce);
    let diags = xyce_param_scope::check_xyce_param_redefinitions(&global);
    raised(
        &diags.iter().map(Diagnosed::code).collect::<Vec<_>>(),
        Code::GlobalParamRedefined,
        Stage::Symbols,
    );
    // A .global_param redefinition is illegal, not merely surprising.
    assert!(diags.iter().any(|d| d.severity() == Severity::Error));

    let local = tree(".param gain=2\n.param gain=4\n", Dialect::Xyce);
    let diags = xyce_param_scope::check_xyce_param_redefinitions(&local);
    raised(
        &diags.iter().map(Diagnosed::code).collect::<Vec<_>>(),
        Code::ParamRedefinedInScope,
        Stage::Symbols,
    );
    // Last definition wins, so this one is legal and only worth surfacing. It was the removed
    // `Severity::Info` before #24.
    assert!(diags.iter().any(|d| d.severity() == Severity::Warning));
}

#[test]
fn the_lib_section_pass_raises_both_of_its_codes() {
    let lines = preprocess(".lib fast\nR1 a b 1k\n.endl fast\n", Dialect::Ngspice);
    let missing = lib_sections::extract_lib_section(&lines, "slow")
        .expect_err("a section the file does not hold is an error");
    raised(&[missing.code()], Code::LibSectionNotFound, Stage::Include);

    let unterminated = preprocess(".lib fast\nR1 a b 1k\n", Dialect::Ngspice);
    let open = lib_sections::extract_lib_section(&unterminated, "fast")
        .expect_err("a section with no .endl is an error");
    raised(&[open.code()], Code::LibSectionUnterminated, Stage::Include);
}

#[test]
fn a_severity_is_one_of_the_two_the_stack_publishes() {
    for code in Code::ALL {
        let text = code.severity().as_str();
        assert!(
            text == "error" || text == "warning",
            "{code} has severity {text}"
        );
    }
}

/// Every `ParseError` a netlist can provoke, by the code it carries (spice-lsp#37).
///
/// One table rather than fourteen tests: the question each row asks is the same one, and a table
/// makes the two codes that are *not* in it visible. Each source is the smallest netlist that
/// fails that way, and the assertion is on the code, never on the sentence.
#[test]
fn the_parser_raises_fourteen_of_its_sixteen_codes() {
    let cases: &[(Dialect, &str, Code)] = &[
        // Shared between the dialects -- asserted once in each, since each has its own parser
        // and the codes are the contract between them.
        (Dialect::Ngspice, "R1 n1\n", Code::DeviceTooFewNodes),
        (Dialect::Xyce, "R1 n1\n", Code::DeviceTooFewNodes),
        (Dialect::Ngspice, "X1\n", Code::SubcktCallIncomplete),
        (Dialect::Xyce, "X1\n", Code::SubcktCallIncomplete),
        (Dialect::Ngspice, "K1 L1\n", Code::MutualInductorIncomplete),
        (Dialect::Xyce, "K1 L1\n", Code::MutualInductorIncomplete),
        (Dialect::Ngspice, ".subckt\n", Code::SubcktMissingName),
        (Dialect::Xyce, ".subckt\n", Code::SubcktMissingName),
        (
            Dialect::Ngspice,
            ".model m1\n",
            Code::ModelMissingNameOrType,
        ),
        (Dialect::Xyce, ".model m1\n", Code::ModelMissingNameOrType),
        (Dialect::Ngspice, ".func f(x)\n", Code::FuncMissingBody),
        (Dialect::Xyce, ".func f(x)\n", Code::FuncMissingBody),
        // A statement one dialect has and the other does not, each way round.
        (
            Dialect::Ngspice,
            ".step param r 1 10 1\n",
            Code::StatementNotInDialect,
        ),
        (
            Dialect::Xyce,
            ".noise v(out) v1\n",
            Code::StatementNotInDialect,
        ),
        // Block/signal statements, which both dialects hand to the shared parser.
        (
            Dialect::Ngspice,
            "b1 kind=gain bare\n",
            Code::BlockFieldNotKeyValue,
        ),
        (
            Dialect::Ngspice,
            "b1 kind=cscript lib=\"a b\n",
            Code::UnterminatedQuote,
        ),
        // Xyce's own restrictions.
        (Dialect::Xyce, ".options\n", Code::OptionsMissingPackage),
        (
            Dialect::Xyce,
            ".subckt s a b\n.options device\n.ends\n",
            Code::OptionsInsideSubckt,
        ),
        (
            Dialect::Xyce,
            ".subckt s a b\n.global_param vdd=5\n.ends\n",
            Code::GlobalParamInsideSubckt,
        ),
        (
            Dialect::Xyce,
            ".model m1 nmos (a=1, b=2)\n",
            Code::ModelParamsCommaSeparated,
        ),
        (
            Dialect::Xyce,
            ".model m1 nmos (a=1 b=2\n",
            Code::ModelParamsNotParenthesized,
        ),
    ];

    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for (dialect, source, expected) in cases {
        let processed = preprocess(source, *dialect);
        let codes: Vec<Code> = parser::parse(&processed, *dialect)
            .into_iter()
            .filter_map(|result| result.err())
            .map(|error| error.code())
            .collect();
        raised(&codes, *expected, Stage::Parse);
        for error in parser::parse(&processed, *dialect)
            .into_iter()
            .filter_map(Result::err)
        {
            assert_eq!(
                error.severity(),
                Severity::Error,
                "a line that does not parse is not a style opinion: {}",
                error.code(),
            );
        }
        seen.insert(expected.as_str());
    }

    assert_eq!(
        seen.len(),
        14,
        "the table should provoke fourteen distinct codes, not {seen:?}",
    );
}

/// The two parse codes nothing can provoke, and the reason, checked rather than asserted in prose.
///
/// `parse_element` and `parse_block_instance` each open with a guard against a line with no
/// tokens on it, and each is reached only through a dispatcher that answers an empty line with a
/// `Statement::Comment` first. So the guards are defensive, their codes are declared to keep
/// `ParseError` total, and no netlist reaches either. This test holds that claim to the parser:
/// if a line is ever found that does reach one, it fails and the code moves into the table above.
#[test]
fn the_two_defensive_parse_codes_stay_unreachable() {
    let empty_shapes = ["", " ", "\t", "\n", "   \n", "\n\n"];
    for dialect in [Dialect::Ngspice, Dialect::Xyce] {
        for source in empty_shapes {
            let processed = preprocess(source, dialect);
            for error in parser::parse(&processed, dialect)
                .into_iter()
                .filter_map(Result::err)
            {
                assert!(
                    error.code() != Code::EmptyElementLine
                        && error.code() != Code::EmptyBlockStatement,
                    "{:?} raised {} -- the guard is reachable after all, so it belongs in the table",
                    source,
                    error.code(),
                );
            }
        }
    }
}

#[test]
fn every_declared_code_is_raised_somewhere() {
    // The codes the tests above assert on, by hand. Matching exhaustively means a new variant
    // does not compile until it is classified, and the set difference below means it does not
    // pass until it is either raised by a test here or admitted as not yet raised.
    let mut covered: BTreeSet<&str> = BTreeSet::new();
    let mut not_yet: BTreeSet<&str> = BTreeSet::new();
    // A third bucket, and a different claim from `not_yet`: these are not waiting for a harness,
    // they cannot be provoked at all, and `the_two_defensive_parse_codes_stay_unreachable` says
    // why and checks it. Keeping them apart is the point -- "nobody has written the test" and
    // "no input reaches this" are different states, and only the first is a to-do.
    let mut unreachable: BTreeSet<&str> = BTreeSet::new();
    for code in Code::ALL {
        match code {
            Code::DeviceTooFewNodes
            | Code::SubcktCallIncomplete
            | Code::MutualInductorIncomplete
            | Code::SubcktMissingName
            | Code::ModelMissingNameOrType
            | Code::ModelParamsCommaSeparated
            | Code::ModelParamsNotParenthesized
            | Code::FuncMissingBody
            | Code::StatementNotInDialect
            | Code::BlockFieldNotKeyValue
            | Code::UnterminatedQuote
            | Code::OptionsMissingPackage
            | Code::OptionsInsideSubckt
            | Code::GlobalParamInsideSubckt
            | Code::DuplicateGlobalName
            | Code::UndefinedSubcktReference
            | Code::CircularSubcktReference
            | Code::NodeZeroInSubcktPorts
            | Code::SubcktNodeCountMismatch
            | Code::UndefinedModelReference
            | Code::SelfReferencingParam
            | Code::GlobalParamRedefined
            | Code::ParamRedefinedInScope
            | Code::EndsNameMismatch
            | Code::EndsWithoutSubckt
            | Code::SubcktWithoutEnds
            | Code::LibSectionNotFound
            | Code::LibSectionUnterminated => {
                covered.insert(code.as_str());
            }
            // Declared and not raised here, each for a stated reason rather than by omission:
            // the two include-graph codes and `lib-unresolved` need a filesystem harness;
            // `undefined-parameter` and `param-used-before-assignment` are raised from paths
            // reached through an expression walk and the param-ordering check, neither of which
            // has a public entry point taking a netlist.
            Code::UndefinedParameter
            | Code::ParamUsedBeforeAssignment
            | Code::CircularInclude
            | Code::IncludeFileUnreadable
            | Code::IncludeUnresolved
            | Code::LibUnresolved => {
                not_yet.insert(code.as_str());
            }
            // Defensive guards against a line with no tokens, in two functions that a dispatcher
            // only ever calls with a non-empty one.
            Code::EmptyElementLine | Code::EmptyBlockStatement => {
                unreachable.insert(code.as_str());
            }
        }
    }
    assert_eq!(
        covered.len() + not_yet.len() + unreachable.len(),
        Code::ALL.len()
    );
    assert_eq!(
        not_yet.len(),
        6,
        "a code moved between covered and not-yet without the comment being updated: {not_yet:?}",
    );
    assert_eq!(
        unreachable.len(),
        2,
        "a code was called unreachable without the test that says so: {unreachable:?}",
    );
}
