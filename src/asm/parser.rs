use crate::*;
use crate::asm::{*, lexer::*};
use std::process::exit;
use lalrpop_util::ParseError;
use lalrpop_util::lalrpop_mod;
use lazy_static::lazy_static;

lalrpop_mod!(asm_grammar);

#[derive(Clone, Debug)]
pub(crate) enum Line {
    Label(Symbol),
    Var(Symbol, Constant),
    Op(Op)
}

lazy_static!{
    static ref PROGRAM_PARSER: asm_grammar::ProgramParser = asm_grammar::ProgramParser::new();
    static ref LINE_PARSER: asm_grammar::LinesParser = asm_grammar::LinesParser::new();
}

pub fn parse(filename: &str, input: impl ToString) -> anyhow::Result<Program> {
    // Strip the user's code of all comments
    let mut code = input.to_string();
    code += "\n";

    // Parse the users code and return the resulting TIR
    match PROGRAM_PARSER.parse(filename, &code, Lexer::new(&code)) {
        // if the parser succeeds, build will succeed
        Ok(parsed) => Ok(parsed),
        // if the parser succeeds, annotate code with comments
        Err(e) => {
            // eprintln!("{}", format_error(&code, e));
            // return Err()
            Err(anyhow::anyhow!("{}", format_error(&code, lex_error(e)))
                .context("Failed to parse assembly"))
        }
    }
}

pub(crate) fn parse_lines(filename: &str, input: impl ToString) -> anyhow::Result<Vec<Line>> {
    // Strip the user's code of all comments
    let mut code = input.to_string();
    code += "\n";

    // Parse the users code and return the resulting TIR
    match LINE_PARSER.parse(filename, &code, Lexer::new(&code)) {
        // if the parser succeeds, build will succeed
        Ok(parsed) => Ok(parsed),
        // if the parser succeeds, annotate code with comments
        Err(e) => {
            // eprintln!("{}", format_error(&code, e));
            Err(anyhow::anyhow!("{}", format_error(&code, lex_error(e)))
                .context("Failed to parse assembly"))
        }
    }
}

type Error<'a, T> = ParseError<usize, T, &'a str>;

fn lex_error<'a, T>(e: ParseError<usize, T, LexError>) -> Error<'a, T> {
    match e {
        ParseError::User { error } => ParseError::InvalidToken { location: error.location },
        other => other.map_error(|_| ""),
    }
}

/// This formats an error properly given the line, the `unexpected` token as a string,
/// the line number, and the column number of the unexpected token.
fn make_error(line: &str, unexpected: &str, line_number: usize, column_number: usize) -> String {
    // The string used to underline the unexpected token
    let underline = format!(
        "{}^{}",
        " ".repeat(column_number),
        "-".repeat(unexpected.len() - 1)
    );

    // Format string properly and return
    format!(
        "{WS} |
{line_number} | {line}
{WS} | {underline}
{WS} |
{WS} = unexpected `{unexpected}`",
        WS = " ".repeat(line_number.to_string().len()),
        line_number = line_number,
        line = line,
        underline = underline,
        unexpected = unexpected
    )
}

// Gets the line number, the line, and the column number of the error
pub fn get_line(script: &str, location: usize) -> (usize, String, usize) {
    // Get the line number from the character location
    let line_number = script[..location + 1].lines().count();
    // Get the line from the line number
    let line = match script.lines().nth(line_number - 1) {
        Some(line) => line,
        None => {
            if let Some(line) = script.lines().last() {
                line
            } else {
                ""
            }
        }
    }
    .replace("\t", "    ");

    // Get the column number from the location
    let mut column = {
        let mut current_column = 0;
        // For every character in the script until the location of the error,
        // keep track of the column location
        for ch in script[..location].chars() {
            if ch == '\n' {
                current_column = 0;
            } else if ch == '\t' {
                current_column += 4;
            } else {
                current_column += 1;
            }
        }
        current_column
    };

    // Trim the beginning of the line and subtract the number of spaces from the column
    let trimmed_line = line.trim_start();
    column -= (line.len() - trimmed_line.len()) as i32;

    (line_number, String::from(trimmed_line), column as usize)
}

/// This is used to take an LALRPOP error and convert
/// it into a nicely formatted error message
fn format_error<T: core::fmt::Debug>(script: &str, err: Error<T>) -> String {
    match err {
        Error::InvalidToken { location } => {
            let (line_number, line, column) = get_line(script, location);
            make_error(
                &line,
                &(script.as_bytes()[location] as char).to_string(),
                line_number,
                column,
            )
        }
        Error::UnrecognizedEof { location, .. } => {
            let (line_number, line, _) = get_line(script, location);
            make_error(&line, "EOF", line_number, line.len())
        }
        Error::UnrecognizedToken { token, .. } => {
            // The start and end of the unrecognized token
            let start = token.0;
            let end = token.2;

            let (line_number, line, column) = get_line(script, start);
            let unexpected = &script[start..end];
            make_error(&line, unexpected, line_number, column)
        }
        Error::ExtraToken { token } => {
            // The start and end of the extra token
            let start = token.0;
            let end = token.2;

            let (line_number, line, column) = get_line(script, start);
            let unexpected = &script[start..end];

            make_error(&line, unexpected, line_number, column)
        }
        Error::User { error } => format!(
            "  |\n? | {}\n  | {}\n  |\n  = unexpected compiling error",
            error,
            format!("^{}", "-".repeat(error.len() - 1))
        ),
    }
}