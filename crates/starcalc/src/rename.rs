//! Renaming names in StarCalc source text, for a pin renamed after its source (D43).
//!
//! It reads the text loosely, not through the lexer, so a formula with an error in it is still
//! renamed: only whole names change, never `engram.<name>` or `kinesis.<name>`, a name inside quoted text, the digits
//! and letters of a number, or a `#` colour.

use crate::lexer::{FieldOwner, is_name_char, is_name_start};

/// `source` with every whole name in `renames` replaced by its new name. All renames happen at
/// once, so two names can be swapped. Returns `None` when nothing changed.
pub fn rename_names(source: &str, renames: &[(&str, &str)]) -> Option<String> {
    let mut out = String::with_capacity(source.len());
    let mut changed = false;
    let mut rest = source;
    // WHY: a name straight after `engram.`, `kinesis.` or `glia.` is a field, not one of the
    // Synapse's names.
    let mut after_owner_dot = false;
    while let Some(c) = rest.chars().next() {
        let taken = if c == '"' {
            quoted(rest)
        } else if c == '#' || c.is_ascii_digit() {
            // WHY: a number such as `1e5` or a colour such as `#AB12CD` holds letters that are
            // not names.
            1 + word_length(&rest[1..])
        } else if is_name_start(c) {
            let length = word_length(rest);
            let name = &rest[..length];
            let new = renames
                .iter()
                .find(|(old, _)| *old == name)
                .map(|(_, new)| *new);
            match new {
                Some(new) if !after_owner_dot && new != name => {
                    out.push_str(new);
                    changed = true;
                }
                _ => out.push_str(name),
            }
            after_owner_dot = FieldOwner::named(name).is_some() && rest[length..].starts_with('.');
            rest = &rest[length..];
            continue;
        } else {
            c.len_utf8()
        };
        if c != '.' {
            after_owner_dot = false;
        }
        out.push_str(&rest[..taken]);
        rest = &rest[taken..];
    }
    changed.then_some(out)
}

/// The length of the quoted text at the start of `text`, closing quote included, or all of it
/// when the quote is never closed.
fn quoted(text: &str) -> usize {
    let mut escaped = false;
    for (at, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return at + 1,
            _ => {}
        }
    }
    text.len()
}

/// The length of the run of name characters at the start of `text`.
fn word_length(text: &str) -> usize {
    text.find(|c: char| !is_name_char(c)).unwrap_or(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renamed(source: &str, renames: &[(&str, &str)]) -> String {
        rename_names(source, renames).unwrap_or_else(|| source.to_owned())
    }

    #[test]
    fn only_whole_names_change() {
        let renames = [("Axis1", "Roll")];
        assert_eq!(renamed("Axis1 * 2", &renames), "Roll * 2");
        assert_eq!(renamed("Axis10 + MyAxis1", &renames), "Axis10 + MyAxis1");
        assert_eq!(renamed("max(Axis1,Axis1)", &renames), "max(Roll,Roll)");
    }

    #[test]
    fn an_engram_field_quoted_text_numbers_and_colours_stay() {
        let renames = [("X", "Side"), ("e5", "Five"), ("AB", "Ab")];
        assert_eq!(renamed("engram.X + X", &renames), "engram.X + Side");
        assert_eq!(renamed("kinesis.X + X", &renames), "kinesis.X + Side");
        assert_eq!(
            renamed("\"X is \\\"X\\\"\" + X", &renames),
            "\"X is \\\"X\\\"\" + Side"
        );
        assert_eq!(renamed("1e5 + #AB12CD", &renames), "1e5 + #AB12CD");
    }

    #[test]
    fn a_formula_with_an_error_is_still_renamed() {
        let renames = [("Axis1", "Roll")];
        assert_eq!(renamed("Axis1 * (", &renames), "Roll * (");
        assert_eq!(renamed("Axis1 + \"open", &renames), "Roll + \"open");
        assert_eq!(renamed("Axis1 $ 3", &renames), "Roll $ 3");
    }

    #[test]
    fn two_names_can_be_swapped() {
        let renames = [("A", "B"), ("B", "A")];
        assert_eq!(renamed("A - B", &renames), "B - A");
    }

    #[test]
    fn nothing_to_rename_is_none() {
        assert_eq!(rename_names("x + 1", &[("y", "z")]), None);
        assert_eq!(rename_names("x", &[("x", "x")]), None);
    }
}
