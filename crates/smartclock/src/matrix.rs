//! Rendering the command table as documentation.
//!
//! Generated rather than written, so it cannot drift from the table it
//! describes.  A test compares the checked-in file against what this
//! produces, so a command added without regenerating fails CI.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::command::COMPLETE_MODELS;
use crate::command::Class;
use crate::command::CommandId;
use crate::command::Dialect;
use crate::command::Evidence;
use crate::device::dialect_for;
use crate::device::spec_for;

/// Every dialect, in the order the columns appear.
const DIALECTS: [(Dialect, &str); 2] = [
    (Dialect::Hp58503, "58503A/B, 59551A"),
    (Dialect::Z3801, "Z3801A, Z3816A"),
];

/// How far an entry is confirmed, as a one-letter marker.
fn mark(evidence: Evidence) -> char {
    match evidence {
        Evidence::Hardware => 'H',
        Evidence::Firmware => 'F',
        Evidence::Manual => 'M',
    }
}

/// Render the whole matrix as Markdown.
pub fn markdown() -> String {
    let mut out = String::new();
    out.push_str(
        "# Command matrix\n\n\
         Generated from `crates/smartclock/commands.toml`.  Run `make docs`\n\
         to regenerate; a test fails if this file and the table disagree.\n\n",
    );
    summary(&mut out);
    binding(&mut out);
    not_asked(&mut out);
    bulk(&mut out);
    undocumented(&mut out);
    table(&mut out);
    out
}

fn summary(out: &mut String) {
    out.push_str("## What is in the table\n\n");
    out.push_str("| Tree | Commands | Hardware | Firmware | Manual |\n");
    out.push_str("| ---- | -------- | -------- | -------- | ------ |\n");
    for (dialect, models) in DIALECTS {
        let specs = dialect.specs();
        let count = |e: Evidence| specs.iter().filter(|s| s.evidence == e).count();
        let _ = writeln!(
            out,
            "| {models} | {} | {} | {} | {} |",
            specs.len(),
            count(Evidence::Hardware),
            count(Evidence::Firmware),
            count(Evidence::Manual),
        );
    }

    out.push_str(
        "\n**H** means the receiver answered it.  **F** means every keyword\n\
         appears in the firmware's own keyword table, so the spelling is\n\
         right, though no receiver has answered it yet.  **M** means\n\
         it was transcribed from a manual and nothing more.\n\n",
    );

    out.push_str("| Class | Commands | Gate |\n| ----- | -------- | ---- |\n");
    for (class, gate) in [
        (Class::Query, "none"),
        (Class::Control, "`--allow-control` or `--allow-raw`"),
        (
            Class::Dangerous,
            "refused by the daemon; reachable only through `--allow-raw` passthrough or direct mode",
        ),
    ] {
        let count = Dialect::Hp58503
            .specs()
            .iter()
            .filter(|s| s.class == class)
            .count();
        let _ = writeln!(out, "| {class:?} | {count} | {gate} |");
    }
    out.push('\n');
}

/// The models whose lists bind, and what each is asked.
fn binding(out: &mut String) {
    out.push_str("## Lists that bind\n\n");
    out.push_str(
        "An entry's models are binding only for the models here, whose\n\
         lists have been audited against a receiver.  One of these is polled\n\
         only for the queries that name it; a typed read of any other\n\
         returns `NotListed` without anything reaching the receiver.  Any\n\
         other model is asked every query its tree has, except one naming\n\
         none but these and one whose `not_asked` names it.\n\n",
    );
    for model in COMPLETE_MODELS {
        let dialect = dialect_for(model);
        let queries: Vec<_> = dialect
            .specs()
            .iter()
            .filter(|s| s.class == Class::Query)
            .collect();
        let asked: Vec<String> = queries
            .iter()
            .filter(|s| spec_for(dialect, model, s.id).is_some())
            .map(|s| name(s.id))
            .collect();
        let _ = writeln!(
            out,
            "The {model} is asked {} of the `{}` tree's {} queries: {}.\n",
            asked.len(),
            dialect.name(),
            queries.len(),
            asked.join(", ")
        );
    }
}

/// The entries some model is never asked: its firmware stubs them,
/// its tree lacks them, or they answer what is not a reading.
fn not_asked(out: &mut String) {
    let excluded: Vec<_> = DIALECTS
        .iter()
        .flat_map(|(dialect, _)| dialect.specs().iter().map(move |s| (dialect, s)))
        .filter(|(_, s)| !s.not_asked.is_empty())
        .collect();
    if excluded.is_empty() {
        return;
    }
    out.push_str("## Not asked\n\n");
    out.push_str(
        "An entry's `not_asked` models are never asked it, whatever its\n\
         `models` say: their firmware's handler is a stub, their tree\n\
         lacks the path, or it answers what is not a reading.  This is\n\
         not an audit of the model.  The table cites the evidence beside each.\n\n",
    );
    out.push_str("| Command | Tree | Not asked of |\n| ------- | ---- | ------------ |\n");
    for (dialect, spec) in excluded {
        let _ = writeln!(
            out,
            "| `{}` | `{}` | {} |",
            spec.scpi,
            dialect.name(),
            spec.not_asked.join(", ")
        );
    }
    out.push('\n');
}

/// The queries marked `bulk`, whose answers outlast one exchange.
fn bulk(out: &mut String) {
    let marked: Vec<_> = DIALECTS
        .iter()
        .flat_map(|(dialect, _)| dialect.specs())
        .filter(|s| s.bulk)
        .map(|s| s.scpi)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|scpi| format!("`{scpi}`"))
        .collect();
    if marked.is_empty() {
        return;
    }
    out.push_str("## Too long for one exchange\n\n");
    let _ = writeln!(
        out,
        "Marked `bulk`: the answer can run far past the status screen, the\n\
         longest reply one exchange's deadline is sized for.  `smartclock-cli\n\
         probe` skips these and the daemon refuses them:\n{}.\n",
        marked.join(", ")
    );
}

/// Commands that appear in no manual, found by sweeping a receiver.
fn undocumented(out: &mut String) {
    let found: Vec<_> = Dialect::Hp58503
        .specs()
        .iter()
        .filter(|s| s.cite.starts_with("discovered on "))
        .collect();
    if found.is_empty() {
        return;
    }
    out.push_str("## Undocumented\n\n");
    let _ = writeln!(
        out,
        "{} commands appear in none of the manuals here.  They were found\n\
         by building candidate paths from the firmware's keyword table and\n\
         sending them to a receiver: an unknown header returns -113 and\n\
         changes nothing, so a sweep is safe and settles the question.\n",
        found.len()
    );
    out.push_str("| Command | Operation | Found on |\n| ------- | --------- | -------- |\n");
    for spec in found {
        let _ = writeln!(
            out,
            "| `{}` | {} | {} |",
            spec.scpi,
            name(spec.id),
            spec.cite.trim_start_matches("discovered on ")
        );
    }
    out.push('\n');
}

fn table(out: &mut String) {
    out.push_str("## Every command\n\n");
    out.push_str(
        "One row per logical operation.  A blank cell means that tree has\n\
         no spelling for it, and the library returns `Unsupported` without\n\
         anything reaching the receiver.\n\n",
    );
    out.push_str("| Operation | Class | 58503A/B, 59551A | Z3801A, Z3816A |\n");
    out.push_str("| --------- | ----- | ---------------- | -------------- |\n");

    // Ordered by the primary tree, since that is the one with an entry
    // for everything.
    for spec in Dialect::Hp58503.specs() {
        let other = Dialect::Z3801.spec(spec.id).map_or_else(String::new, |s| {
            format!("`{}` {}", s.scpi, mark(s.evidence))
        });
        let models = if spec.models.len() == 1 {
            format!(" ({})", spec.models[0])
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "| {} | {:?} | `{}` {}{} | {} |",
            name(spec.id),
            spec.class,
            spec.scpi,
            mark(spec.evidence),
            models,
            other
        );
    }
    // Then the few the primary tree has no spelling for at all, with
    // that cell blank, so the table still shows every operation.
    for spec in Dialect::Z3801.specs() {
        if Dialect::Hp58503.spec(spec.id).is_some() {
            continue;
        }
        let models = if spec.models.len() == 1 {
            format!(" ({})", spec.models[0])
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "| {} | {:?} |  | `{}` {}{} |",
            name(spec.id),
            spec.class,
            spec.scpi,
            mark(spec.evidence),
            models
        );
    }
}

/// The operation's name as a reader would say it.
fn name(id: CommandId) -> String {
    let debug = format!("{id:?}");
    let mut out = String::with_capacity(debug.len() + 4);
    for (n, c) in debug.char_indices() {
        if c.is_uppercase() && n > 0 {
            out.push(' ');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}
