use std::env;
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

use tinylogic::compiler::compile;
use tinylogic::evaluator::finite as finite_evaluator;
use tinylogic::evaluator::scalar::evaluate;
use tinylogic::logic::builtins::builtin_logic;
use tinylogic::logic::{FiniteLogic, TruthValueId};
use tinylogic::parser::{parse, ParseError};
use tinylogic::query::{
    boolean as boolean_query, finite as finite_query, prepare_equivalence,
    EquivalencePreparationError, EquivalenceResult, FormulaSide, QueryError, QueryPolicy,
    ValidityResult, VariableLayout, DEFAULT_MAX_DISPLAY_ROWS, DEFAULT_MAX_EXHAUSTIVE_ROWS,
    DEFAULT_MAX_TABLE_PAGE_ROWS,
};
use tinylogic::symbols::SymbolTable;

const CLASSICAL_MAX_VARIABLES_AT_ROW_BUDGET: usize = 20;

const HELP: &str = "TinyLogic - classical and finite truth-functional propositional logic\n\
\n\
USAGE:\n\
    tinylogic eval FORMULA [--logic LOGIC] NAME=VALUE...\n\
    tinylogic table FORMULA [--logic LOGIC] [--limit ROWS]\n\
    tinylogic valid FORMULA [--logic LOGIC]\n\
    tinylogic equivalent FORMULA_A FORMULA_B [--logic LOGIC]\n\
    tinylogic inspect-logic LOGIC\n\
\n\
Without --logic, commands preserve the classical Boolean CLI and accept\n\
VALUE as one of: true, false, 1, 0. With --logic, VALUE must be one of\n\
the selected logic's case-sensitive names. Built-ins: classical, k3, lp, l3.\n\
Truth tables show at most 1000 rows by default; --limit requests another\n\
positive display limit without changing the exhaustive compute budget.\n\
Operators, from highest to lowest precedence: !, &, |, ->, <->\n\
Quote formulas so that the shell does not interpret their operators.";

fn main() -> ExitCode {
    let stdout = io::stdout();
    let mut output = BufWriter::new(stdout.lock());

    let result = run(env::args().skip(1).collect(), &mut output).and_then(|()| {
        output
            .flush()
            .map_err(|error| format!("could not write output: {error}"))
    });

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

fn run(arguments: Vec<String>, output: &mut impl Write) -> Result<(), String> {
    let Some((command, rest)) = arguments.split_first() else {
        return Err(format!("missing command\n\n{HELP}"));
    };

    match command.as_str() {
        "-h" | "--help" | "help" => {
            if !rest.is_empty() {
                return Err("the help command does not accept arguments".to_owned());
            }
            writeln!(output, "{HELP}").map_err(write_error)
        }
        "eval" => command_eval(rest, output),
        "table" => command_table(rest, output),
        "valid" => command_valid(rest, output),
        "equivalent" => command_equivalent(rest, output),
        "inspect-logic" => command_inspect_logic(rest, output),
        unknown => Err(format!("unknown command '{unknown}'\n\n{HELP}")),
    }
}

fn command_eval(arguments: &[String], output: &mut impl Write) -> Result<(), String> {
    let selected = select_logic(arguments)?;
    match selected.logic {
        None => command_eval_boolean(&selected.positional, output),
        Some(logic) => command_eval_finite(&selected.positional, logic, output),
    }
}

fn command_eval_boolean(arguments: &[&str], output: &mut impl Write) -> Result<(), String> {
    let Some((formula, raw_assignments)) = arguments.split_first() else {
        return Err("usage: tinylogic eval FORMULA NAME=BOOL...".to_owned());
    };

    let mut symbols = SymbolTable::new();
    let expression = parse_formula(formula, &mut symbols)?;
    let program = compile(&expression, symbols.len())
        .map_err(|error| format!("could not compile formula: {error}"))?;
    let assignment = parse_boolean_assignments(raw_assignments, &symbols)?;
    let result = evaluate(&program, &assignment)
        .map_err(|error| format!("could not evaluate formula: {error}"))?;

    writeln!(output, "{result}").map_err(write_error)
}

fn command_eval_finite(
    arguments: &[&str],
    logic: &FiniteLogic,
    output: &mut impl Write,
) -> Result<(), String> {
    let Some((formula, raw_assignments)) = arguments.split_first() else {
        return Err("usage: tinylogic eval FORMULA --logic LOGIC NAME=VALUE...".to_owned());
    };

    let mut symbols = SymbolTable::new();
    let expression = parse_formula(formula, &mut symbols)?;
    let program = compile(&expression, symbols.len())
        .map_err(|error| format!("could not compile formula: {error}"))?;
    let assignment = parse_finite_assignments(raw_assignments, &symbols, logic)?;
    let result = finite_evaluator::evaluate(&program, logic, &assignment)
        .map_err(|error| format!("could not evaluate formula: {error}"))?;

    writeln!(output, "{}", value_name(logic, result)?).map_err(write_error)
}

fn command_table(arguments: &[String], output: &mut impl Write) -> Result<(), String> {
    let selected = select_table_arguments(arguments)?;
    let policy = QueryPolicy::new(
        DEFAULT_MAX_EXHAUSTIVE_ROWS,
        DEFAULT_MAX_TABLE_PAGE_ROWS,
        selected.limit.unwrap_or(DEFAULT_MAX_DISPLAY_ROWS),
    );
    match selected.logic {
        None => command_table_boolean(&selected.positional, policy, output),
        Some(logic) => command_table_finite(&selected.positional, logic, policy, output),
    }
}

fn command_table_boolean(
    arguments: &[&str],
    policy: QueryPolicy,
    output: &mut impl Write,
) -> Result<(), String> {
    let formula = exactly_one(arguments, "usage: tinylogic table FORMULA [--limit ROWS]")?;
    let mut symbols = SymbolTable::new();
    let expression = parse_formula(formula, &mut symbols)?;
    let program = compile(&expression, symbols.len())
        .map_err(|error| format!("could not compile formula: {error}"))?;
    let mut table = boolean_query::truth_table(&program, policy)
        .map_err(|error| format_query_error(error, 2, symbols.len()))?;
    let total_rows = table.total_rows();
    let shown_rows = table.selected_range().len();

    write_table_header(output, &symbols)?;
    while let Some(row) = table
        .next_row()
        .map_err(|error| format_query_error(error, 2, symbols.len()))?
    {
        write_boolean_table_row(output, row.assignment, row.result)?;
    }
    write_table_truncation(output, shown_rows, total_rows, policy.max_table_page_rows)?;

    Ok(())
}

fn command_table_finite(
    arguments: &[&str],
    logic: &FiniteLogic,
    policy: QueryPolicy,
    output: &mut impl Write,
) -> Result<(), String> {
    let formula = exactly_one(
        arguments,
        "usage: tinylogic table FORMULA --logic LOGIC [--limit ROWS]",
    )?;
    let mut symbols = SymbolTable::new();
    let expression = parse_formula(formula, &mut symbols)?;
    let program = compile(&expression, symbols.len())
        .map_err(|error| format!("could not compile formula: {error}"))?;
    let mut table = finite_query::truth_table(&program, logic, policy)
        .map_err(|error| format_query_error(error, logic.value_count(), symbols.len()))?;
    let total_rows = table.total_rows();
    let shown_rows = table.selected_range().len();

    write_table_header(output, &symbols)?;
    while let Some(row) = table
        .next_row()
        .map_err(|error| format_query_error(error, logic.value_count(), symbols.len()))?
    {
        write_finite_table_row(output, logic, row.assignment, row.result)?;
    }
    write_table_truncation(output, shown_rows, total_rows, policy.max_table_page_rows)?;

    Ok(())
}

fn command_valid(arguments: &[String], output: &mut impl Write) -> Result<(), String> {
    let selected = select_logic(arguments)?;
    match selected.logic {
        None => command_valid_boolean(&selected.positional, output),
        Some(logic) => command_valid_finite(&selected.positional, logic, output),
    }
}

fn command_valid_boolean(arguments: &[&str], output: &mut impl Write) -> Result<(), String> {
    let formula = exactly_one(arguments, "usage: tinylogic valid FORMULA")?;
    let mut symbols = SymbolTable::new();
    let expression = parse_formula(formula, &mut symbols)?;
    let program = compile(&expression, symbols.len())
        .map_err(|error| format!("could not compile formula: {error}"))?;
    let result = boolean_query::valid(&program, QueryPolicy::default())
        .map_err(|error| format_query_error(error, 2, symbols.len()))?;

    match result {
        ValidityResult::Valid => writeln!(output, "VALID").map_err(write_error),
        ValidityResult::Invalid { assignment, .. } => {
            writeln!(output, "NOT VALID\n\nCounterexample:").map_err(write_error)?;
            write_boolean_witness(output, &symbols, &assignment)?;
            Ok(())
        }
    }
}

fn command_valid_finite(
    arguments: &[&str],
    logic: &FiniteLogic,
    output: &mut impl Write,
) -> Result<(), String> {
    let formula = exactly_one(arguments, "usage: tinylogic valid FORMULA --logic LOGIC")?;
    let mut symbols = SymbolTable::new();
    let expression = parse_formula(formula, &mut symbols)?;
    let program = compile(&expression, symbols.len())
        .map_err(|error| format!("could not compile formula: {error}"))?;
    let result = finite_query::valid(&program, logic, QueryPolicy::default())
        .map_err(|error| format_query_error(error, logic.value_count(), symbols.len()))?;

    match result {
        ValidityResult::Valid => writeln!(output, "VALID").map_err(write_error),
        ValidityResult::Invalid { assignment, result } => {
            writeln!(output, "NOT VALID\n\nCounterexample:").map_err(write_error)?;
            write_finite_witness(output, &symbols, logic, &assignment)?;
            writeln!(output, "\nResult: {}", value_name(logic, result)?).map_err(write_error)?;
            writeln!(output, "Designated: no").map_err(write_error)?;
            Ok(())
        }
    }
}

fn command_equivalent(arguments: &[String], output: &mut impl Write) -> Result<(), String> {
    let selected = select_logic(arguments)?;
    match selected.logic {
        None => command_equivalent_boolean(&selected.positional, output),
        Some(logic) => command_equivalent_finite(&selected.positional, logic, output),
    }
}

fn command_equivalent_boolean(arguments: &[&str], output: &mut impl Write) -> Result<(), String> {
    if arguments.len() != 2 {
        return Err("usage: tinylogic equivalent FORMULA_A FORMULA_B".to_owned());
    }

    let prepared = prepare_equivalence(arguments[0], arguments[1])
        .map_err(|error| format_equivalence_preparation_error(error, arguments[0], arguments[1]))?;
    let result = boolean_query::equivalent(&prepared, QueryPolicy::default())
        .map_err(|error| format_query_error(error, 2, prepared.variable_count()))?;

    match result {
        EquivalenceResult::Equivalent => writeln!(output, "EQUIVALENT").map_err(write_error),
        EquivalenceResult::Different {
            assignment,
            left,
            right,
        } => {
            writeln!(output, "NOT EQUIVALENT\n\nCounterexample:").map_err(write_error)?;
            write_boolean_layout_witness(output, prepared.variable_layout(), &assignment)?;
            writeln!(output, "First formula = {left}").map_err(write_error)?;
            writeln!(output, "Second formula = {right}").map_err(write_error)?;
            Ok(())
        }
    }
}

fn command_equivalent_finite(
    arguments: &[&str],
    logic: &FiniteLogic,
    output: &mut impl Write,
) -> Result<(), String> {
    if arguments.len() != 2 {
        return Err("usage: tinylogic equivalent FORMULA_A FORMULA_B --logic LOGIC".to_owned());
    }

    let prepared = prepare_equivalence(arguments[0], arguments[1])
        .map_err(|error| format_equivalence_preparation_error(error, arguments[0], arguments[1]))?;
    let result =
        finite_query::equivalent(&prepared, logic, QueryPolicy::default()).map_err(|error| {
            format_query_error(error, logic.value_count(), prepared.variable_count())
        })?;

    match result {
        EquivalenceResult::Equivalent => writeln!(output, "EQUIVALENT").map_err(write_error),
        EquivalenceResult::Different {
            assignment,
            left,
            right,
        } => {
            writeln!(output, "NOT EQUIVALENT\n\nWitness:").map_err(write_error)?;
            write_finite_layout_witness(output, prepared.variable_layout(), logic, &assignment)?;
            writeln!(output, "\nleft  = {}", value_name(logic, left)?).map_err(write_error)?;
            writeln!(output, "right = {}", value_name(logic, right)?).map_err(write_error)?;
            Ok(())
        }
    }
}

fn command_inspect_logic(arguments: &[String], output: &mut impl Write) -> Result<(), String> {
    let logic_id = exactly_one_strings(arguments, "usage: tinylogic inspect-logic LOGIC")?;
    let logic = resolve_logic(logic_id)?;

    writeln!(output, "Logic: {}", logic.name()).map_err(write_error)?;
    writeln!(output, "ID: {}\n", logic.id()).map_err(write_error)?;
    writeln!(output, "Values:").map_err(write_error)?;
    writeln!(output, "ID  Name  Designated").map_err(write_error)?;
    for raw in 0..logic.value_count() {
        let value = TruthValueId(raw as u8);
        writeln!(
            output,
            "{}   {}     {}",
            raw,
            value_name(logic, value)?,
            yes_no(logic.is_designated(value))
        )
        .map_err(write_error)?;
    }

    writeln!(output, "\nConstants:").map_err(write_error)?;
    writeln!(
        output,
        "false -> {}",
        value_name(logic, logic.false_value())?
    )
    .map_err(write_error)?;
    writeln!(
        output,
        "true  -> {}",
        value_name(logic, logic.true_value())?
    )
    .map_err(write_error)?;

    write_unary_matrix(output, "NOT", logic, logic.not_table().entries())?;
    write_binary_matrix(output, "AND", logic, logic.and_table().entries())?;
    write_binary_matrix(output, "OR", logic, logic.or_table().entries())?;
    write_binary_matrix(output, "IMPLIES", logic, logic.implies_table().entries())?;
    write_binary_matrix(output, "IFF", logic, logic.iff_table().entries())
}

struct SelectedArguments<'a> {
    positional: Vec<&'a str>,
    logic: Option<&'static FiniteLogic>,
}

struct SelectedTableArguments<'a> {
    positional: Vec<&'a str>,
    logic: Option<&'static FiniteLogic>,
    limit: Option<usize>,
}

fn select_table_arguments(arguments: &[String]) -> Result<SelectedTableArguments<'_>, String> {
    let mut positional = Vec::with_capacity(arguments.len());
    let mut logic = None;
    let mut limit = None;
    let mut cursor = 0usize;

    while cursor < arguments.len() {
        match arguments[cursor].as_str() {
            "--logic" => {
                if logic.is_some() {
                    return Err("--logic may be provided only once".to_owned());
                }
                let name = arguments
                    .get(cursor + 1)
                    .ok_or_else(|| "--logic requires one of: classical, k3, lp, l3".to_owned())?;
                if name.starts_with("--") {
                    return Err("--logic requires one of: classical, k3, lp, l3".to_owned());
                }
                logic = Some(resolve_logic(name)?);
                cursor += 2;
            }
            "--limit" => {
                if limit.is_some() {
                    return Err("--limit may be provided only once".to_owned());
                }
                let raw_limit = arguments
                    .get(cursor + 1)
                    .ok_or_else(|| "--limit requires a positive integer".to_owned())?;
                if raw_limit.starts_with("--") {
                    return Err("--limit requires a positive integer".to_owned());
                }
                let parsed = raw_limit.parse::<usize>().map_err(|_| {
                    format!("invalid --limit value '{raw_limit}'; expected a positive integer")
                })?;
                if parsed == 0 {
                    return Err("--limit must be greater than zero".to_owned());
                }
                limit = Some(parsed);
                cursor += 2;
            }
            option if option.starts_with("--") => {
                return Err(format!("unknown option '{option}'"));
            }
            _ => {
                positional.push(arguments[cursor].as_str());
                cursor += 1;
            }
        }
    }

    Ok(SelectedTableArguments {
        positional,
        logic,
        limit,
    })
}

fn select_logic(arguments: &[String]) -> Result<SelectedArguments<'_>, String> {
    let mut positional = Vec::with_capacity(arguments.len());
    let mut logic = None;
    let mut cursor = 0usize;

    while cursor < arguments.len() {
        if arguments[cursor] == "--logic" {
            if logic.is_some() {
                return Err("--logic may be provided only once".to_owned());
            }
            let name = arguments
                .get(cursor + 1)
                .ok_or_else(|| "--logic requires one of: classical, k3, lp, l3".to_owned())?;
            if name.starts_with("--") {
                return Err("--logic requires one of: classical, k3, lp, l3".to_owned());
            }
            logic = Some(resolve_logic(name)?);
            cursor += 2;
        } else {
            if arguments[cursor].starts_with("--") {
                return Err(format!("unknown option '{}'", arguments[cursor]));
            }
            positional.push(arguments[cursor].as_str());
            cursor += 1;
        }
    }

    Ok(SelectedArguments { positional, logic })
}

fn resolve_logic(name: &str) -> Result<&'static FiniteLogic, String> {
    builtin_logic(name)
        .ok_or_else(|| format!("unknown logic '{name}'; expected one of: classical, k3, lp, l3"))
}

fn parse_formula(source: &str, symbols: &mut SymbolTable) -> Result<tinylogic::ast::Expr, String> {
    parse(source, symbols).map_err(|error| format_parse_error(source, &error))
}

fn format_parse_error(source: &str, error: &ParseError) -> String {
    let start = error.span.start.min(source.len());
    let end = error.span.end.min(source.len()).max(start);
    let line_start = source[..start].rfind('\n').map_or(0, |newline| newline + 1);
    let line_end = source[end..]
        .find('\n')
        .map_or(source.len(), |newline| end + newline);
    let line = &source[line_start..line_end];
    let caret_offset = source[line_start..start].chars().count();
    let caret_width = source[start..end].chars().count().max(1);

    format!(
        "could not parse formula: {error}\n{line}\n{}{}",
        " ".repeat(caret_offset),
        "^".repeat(caret_width)
    )
}

fn format_equivalence_preparation_error(
    error: EquivalencePreparationError,
    left_source: &str,
    right_source: &str,
) -> String {
    match error {
        EquivalencePreparationError::Parse { side, error } => {
            let (ordinal, source) = match side {
                FormulaSide::Left => ("first", left_source),
                FormulaSide::Right => ("second", right_source),
            };
            format!("{ordinal} formula: {}", format_parse_error(source, &error))
        }
        EquivalencePreparationError::Compile { side, error } => {
            let ordinal = match side {
                FormulaSide::Left => "first",
                FormulaSide::Right => "second",
            };
            format!("could not compile {ordinal} formula: {error}")
        }
    }
}

fn parse_boolean_assignments(raw: &[&str], symbols: &SymbolTable) -> Result<Vec<bool>, String> {
    let mut assignment = vec![false; symbols.len()];
    let mut assigned = vec![false; symbols.len()];

    for item in raw {
        let (name, raw_value) = split_assignment(item, "NAME=BOOL")?;
        let index = assignment_index(name, symbols, &mut assigned)?;

        assignment[index] = match raw_value {
            "true" | "1" => true,
            "false" | "0" => false,
            _ => {
                return Err(format!(
                    "invalid Boolean value '{raw_value}' for '{name}'; expected true, false, 1, or 0"
                ));
            }
        };
        assigned[index] = true;
    }

    reject_missing_assignments(symbols, &assigned)?;
    Ok(assignment)
}

fn parse_finite_assignments(
    raw: &[&str],
    symbols: &SymbolTable,
    logic: &FiniteLogic,
) -> Result<Vec<TruthValueId>, String> {
    let mut assignment = vec![logic.false_value(); symbols.len()];
    let mut assigned = vec![false; symbols.len()];

    for item in raw {
        let (name, raw_value) = split_assignment(item, "NAME=VALUE")?;
        let index = assignment_index(name, symbols, &mut assigned)?;
        let value = logic.value_by_name(raw_value).ok_or_else(|| {
            format!(
                "unknown truth value '{raw_value}' for logic {}; expected one of: {}",
                logic.name(),
                logic
                    .value_names()
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;

        assignment[index] = value;
        assigned[index] = true;
    }

    reject_missing_assignments(symbols, &assigned)?;
    Ok(assignment)
}

fn split_assignment<'a>(item: &'a str, expected: &str) -> Result<(&'a str, &'a str), String> {
    let Some((name, raw_value)) = item.split_once('=') else {
        return Err(format!("invalid assignment '{item}'; expected {expected}"));
    };
    if name.is_empty() || raw_value.is_empty() || raw_value.contains('=') {
        return Err(format!("invalid assignment '{item}'; expected {expected}"));
    }
    Ok((name, raw_value))
}

fn assignment_index(
    name: &str,
    symbols: &SymbolTable,
    assigned: &mut [bool],
) -> Result<usize, String> {
    let symbol = symbols
        .lookup(name)
        .ok_or_else(|| format!("assignment provided for unknown variable '{name}'"))?;
    let index = symbol.index();
    if assigned[index] {
        return Err(format!("duplicate assignment for variable '{name}'"));
    }
    Ok(index)
}

fn reject_missing_assignments(symbols: &SymbolTable, assigned: &[bool]) -> Result<(), String> {
    let missing: Vec<&str> = symbols
        .iter()
        .filter_map(|(symbol, name)| (!assigned[symbol.index()]).then_some(name))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("missing assignment(s): {}", missing.join(", ")))
    }
}

fn exactly_one<'a>(arguments: &'a [&str], usage: &str) -> Result<&'a str, String> {
    if arguments.len() == 1 {
        Ok(arguments[0])
    } else {
        Err(usage.to_owned())
    }
}

fn exactly_one_strings<'a>(arguments: &'a [String], usage: &str) -> Result<&'a str, String> {
    if arguments.len() == 1 {
        Ok(&arguments[0])
    } else {
        Err(usage.to_owned())
    }
}

fn format_query_error(error: QueryError, value_count: usize, variable_count: usize) -> String {
    match error {
        QueryError::ComputeBudgetExceeded {
            required_rows,
            max_exhaustive_rows,
        } if value_count == 2 => format!(
            "exhaustive commands support at most {CLASSICAL_MAX_VARIABLES_AT_ROW_BUDGET} variables under two-valued logic; formula has {variable_count} and requires {required_rows} rows (row budget: {max_exhaustive_rows})"
        ),
        QueryError::ComputeBudgetExceeded {
            required_rows,
            max_exhaustive_rows,
        } => format!(
            "exhaustive query requires {required_rows} rows ({value_count}^{variable_count}), exceeding the row budget of {max_exhaustive_rows}"
        ),
        QueryError::AssignmentSpace(error) => {
            format!("cannot enumerate assignments: {error}")
        }
        QueryError::BooleanEvaluation(error) => {
            format!("could not evaluate formula: {error}")
        }
        error => format!("could not execute query: {error}"),
    }
}

fn write_table_header(output: &mut impl Write, symbols: &SymbolTable) -> Result<(), String> {
    for (_, name) in symbols.iter() {
        write!(output, "{name} ").map_err(write_error)?;
    }
    writeln!(output, "| result").map_err(write_error)
}

fn write_boolean_table_row(
    output: &mut impl Write,
    assignment: &[bool],
    result: bool,
) -> Result<(), String> {
    for value in assignment {
        write!(output, "{} ", bool_digit(*value)).map_err(write_error)?;
    }
    writeln!(output, "| {}", bool_digit(result)).map_err(write_error)
}

fn write_finite_table_row(
    output: &mut impl Write,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
    result: TruthValueId,
) -> Result<(), String> {
    for value in assignment {
        write!(output, "{} ", value_name(logic, *value)?).map_err(write_error)?;
    }
    writeln!(output, "| {}", value_name(logic, result)?).map_err(write_error)
}

fn write_table_truncation(
    output: &mut impl Write,
    shown_rows: usize,
    total_rows: usize,
    max_table_page_rows: usize,
) -> Result<(), String> {
    if shown_rows < total_rows {
        writeln!(output, "Showing first {shown_rows} of {total_rows} rows.")
            .map_err(write_error)?;
        if total_rows <= max_table_page_rows {
            writeln!(output, "Use --limit {total_rows} to show all rows.").map_err(write_error)?;
        } else {
            writeln!(
                output,
                "A single table request is limited to {max_table_page_rows} rows; use the library range API for other pages."
            )
            .map_err(write_error)?;
        }
    }
    Ok(())
}

fn write_boolean_layout_witness(
    output: &mut impl Write,
    layout: &VariableLayout,
    assignment: &[bool],
) -> Result<(), String> {
    if layout.is_empty() {
        writeln!(output, "(empty valuation)").map_err(write_error)?;
    } else {
        for (name, value) in layout.iter().zip(assignment) {
            writeln!(output, "{name} = {value}").map_err(write_error)?;
        }
    }
    Ok(())
}

fn write_finite_layout_witness(
    output: &mut impl Write,
    layout: &VariableLayout,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
) -> Result<(), String> {
    if layout.is_empty() {
        writeln!(output, "(empty valuation)").map_err(write_error)?;
    } else {
        for (name, value) in layout.iter().zip(assignment) {
            writeln!(output, "{name} = {}", value_name(logic, *value)?).map_err(write_error)?;
        }
    }
    Ok(())
}

fn write_boolean_witness(
    output: &mut impl Write,
    symbols: &SymbolTable,
    assignment: &[bool],
) -> Result<(), String> {
    if symbols.is_empty() {
        writeln!(output, "(empty valuation)").map_err(write_error)?;
    } else {
        for (symbol, name) in symbols.iter() {
            writeln!(output, "{name} = {}", assignment[symbol.index()]).map_err(write_error)?;
        }
    }
    Ok(())
}

fn write_finite_witness(
    output: &mut impl Write,
    symbols: &SymbolTable,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
) -> Result<(), String> {
    if symbols.is_empty() {
        writeln!(output, "(empty valuation)").map_err(write_error)?;
    } else {
        for (symbol, name) in symbols.iter() {
            writeln!(
                output,
                "{name} = {}",
                value_name(logic, assignment[symbol.index()])?
            )
            .map_err(write_error)?;
        }
    }
    Ok(())
}

fn write_unary_matrix(
    output: &mut impl Write,
    title: &str,
    logic: &FiniteLogic,
    entries: &[TruthValueId],
) -> Result<(), String> {
    writeln!(output, "\n{title}").map_err(write_error)?;
    write!(output, "    ").map_err(write_error)?;
    for raw in 0..logic.value_count() {
        write!(output, "{} ", value_name(logic, TruthValueId(raw as u8))?).map_err(write_error)?;
    }
    writeln!(output).map_err(write_error)?;
    write!(output, "    ").map_err(write_error)?;
    for value in entries {
        write!(output, "{} ", value_name(logic, *value)?).map_err(write_error)?;
    }
    writeln!(output).map_err(write_error)
}

fn write_binary_matrix(
    output: &mut impl Write,
    title: &str,
    logic: &FiniteLogic,
    entries: &[TruthValueId],
) -> Result<(), String> {
    writeln!(output, "\n{title}").map_err(write_error)?;
    write!(output, "    ").map_err(write_error)?;
    for raw in 0..logic.value_count() {
        write!(output, "{} ", value_name(logic, TruthValueId(raw as u8))?).map_err(write_error)?;
    }
    writeln!(output).map_err(write_error)?;
    for left in 0..logic.value_count() {
        write!(
            output,
            "{}   ",
            value_name(logic, TruthValueId(left as u8))?
        )
        .map_err(write_error)?;
        let start = left * logic.value_count();
        let end = start + logic.value_count();
        for result in &entries[start..end] {
            write!(output, "{} ", value_name(logic, *result)?).map_err(write_error)?;
        }
        writeln!(output).map_err(write_error)?;
    }
    Ok(())
}

fn value_name(logic: &FiniteLogic, value: TruthValueId) -> Result<&str, String> {
    logic.value_name(value).ok_or_else(|| {
        format!(
            "logic '{}' produced unknown truth-value ID {}",
            logic.id(),
            value.0
        )
    })
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

fn bool_digit(value: bool) -> u8 {
    u8::from(value)
}

fn write_error(error: io::Error) -> String {
    format!("could not write output: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tinylogic::logic::FiniteLogicDefinition;

    #[test]
    fn logic_selection_is_exact_and_position_independent() {
        let arguments = vec![
            "p".to_owned(),
            "p=U".to_owned(),
            "--logic".to_owned(),
            "k3".to_owned(),
        ];
        let selected = select_logic(&arguments).expect("valid selection");
        assert_eq!(selected.logic.map(FiniteLogic::id), Some("k3"));
        assert_eq!(selected.positional, ["p", "p=U"]);
    }

    #[test]
    fn finite_validity_uses_every_designated_value_not_only_true() {
        let logic = FiniteLogic::try_new(FiniteLogicDefinition {
            id: "all-designated-test".to_owned(),
            name: "All designated test logic".to_owned(),
            value_names: vec!["A".to_owned(), "B".to_owned()],
            designated: vec![TruthValueId(0), TruthValueId(1)],
            false_value: TruthValueId(0),
            true_value: TruthValueId(1),
            not: vec![TruthValueId(1), TruthValueId(0)],
            and: vec![
                TruthValueId(0),
                TruthValueId(0),
                TruthValueId(0),
                TruthValueId(1),
            ],
            or: vec![
                TruthValueId(0),
                TruthValueId(1),
                TruthValueId(1),
                TruthValueId(1),
            ],
            implies: vec![
                TruthValueId(1),
                TruthValueId(1),
                TruthValueId(0),
                TruthValueId(1),
            ],
            iff: vec![
                TruthValueId(1),
                TruthValueId(0),
                TruthValueId(0),
                TruthValueId(1),
            ],
        })
        .expect("test logic is valid");
        let mut output = Vec::new();

        command_valid_finite(&["p"], &logic, &mut output)
            .expect("both raw values are designated, so p is valid");

        assert_eq!(String::from_utf8(output).expect("UTF-8 output"), "VALID\n");
        assert_ne!(logic.false_value(), logic.true_value());
        assert!(logic.is_designated(logic.false_value()));
    }
}
