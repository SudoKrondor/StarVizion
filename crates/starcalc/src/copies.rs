//! The text of a Synapse's Multiplier box (D73): blocks of an Engram and how many copies of it to
//! draw, each with the lines that say what differs from copy to copy.
//!
//! ```text
//! Dot * (5, 3)
//!   OffsetX = spread(column, columns, SynapseWidth)
//! ```
//!
//! What a line may set, and whether its formula is right, is for whoever knows the Engram
//! ([`SynapseBuilder::add_copy_line`](crate::SynapseBuilder::add_copy_line)); here the text is only
//! taken apart. A mistake leaves out as little as it can, so the rest still runs.

use std::fmt;

use crate::shape_formula::{ShapeLine, line_of};

/// The most copies of one Engram a Synapse draws.
pub const MOST_COPIES: u32 = 100;

/// How many copies: 1 to [`MOST_COPIES`] in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyCount {
    columns: u32,
    rows: u32,
}

/// One copy of the copies of an Engram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CopyNumber {
    /// Which it is, from 0.
    pub(crate) index: u32,
    pub(crate) count: CopyCount,
}

/// A word that says which copy a line is worked out for. All count from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CopyWord {
    Copy,
    Copies,
    Column,
    Columns,
    Row,
    Rows,
}

/// An Engram of the box, and the lines under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyBlock<'a> {
    /// Which line of the text it starts on, from 0.
    pub index: usize,
    /// Its place among the names the text was read with.
    pub engram: usize,
    pub count: CopyCount,
    pub lines: Vec<ShapeLine<'a>>,
}

/// Something in the box that cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiesError {
    /// The line it is on, from 0.
    pub index: usize,
    pub kind: CopiesErrorKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopiesErrorKind {
    /// Neither an Engram's name with a count nor `name = formula`.
    NotALine(String),
    /// An Engram's name on its own.
    WithoutCount(String),
    /// A count for something that is not an Engram on the Synapse.
    NotPluggedIn(String),
    /// A count that is not a plain number, nor two in brackets.
    NotACount(String),
    /// None, or more than [`MOST_COPIES`].
    HowMany { engram: String, found: u64 },
    /// An Engram that has a block further up.
    SecondBlock(String),
    /// A line above the first Engram.
    BeforeAnEngram,
}

impl CopyCount {
    /// `columns` across and `rows` down; `None` if that is no copy or more than [`MOST_COPIES`].
    pub fn new(columns: u32, rows: u32) -> Option<CopyCount> {
        let total = columns.checked_mul(rows)?;
        (1..=MOST_COPIES)
            .contains(&total)
            .then_some(CopyCount { columns, rows })
    }

    /// How many copies there are in all.
    pub fn total(self) -> u32 {
        self.columns * self.rows
    }

    pub fn columns(self) -> u32 {
        self.columns
    }

    pub fn rows(self) -> u32 {
        self.rows
    }
}

impl CopyNumber {
    pub(crate) fn word(self, word: CopyWord) -> f64 {
        let CopyCount { columns, rows } = self.count;
        f64::from(match word {
            CopyWord::Copy => self.index + 1,
            CopyWord::Copies => self.count.total(),
            CopyWord::Column => self.index % columns + 1,
            CopyWord::Columns => columns,
            CopyWord::Row => self.index / columns + 1,
            CopyWord::Rows => rows,
        })
    }
}

impl CopyWord {
    pub(crate) fn named(name: &str) -> Option<CopyWord> {
        Some(match name {
            "copy" => CopyWord::Copy,
            "copies" => CopyWord::Copies,
            "column" => CopyWord::Column,
            "columns" => CopyWord::Columns,
            "row" => CopyWord::Row,
            "rows" => CopyWord::Rows,
            _ => return None,
        })
    }
}

impl fmt::Display for CopyCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.rows {
            1 => write!(f, "{}", self.columns),
            rows => write!(f, "{} × {rows}", self.columns),
        }
    }
}

impl fmt::Display for CopiesErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotALine(line) => write!(
                f,
                "`{line}` is not a line I know; write `Name = formula`, or an Engram's name `* 4`"
            ),
            Self::WithoutCount(engram) => write!(f, "write how many: `{engram} * 4`"),
            Self::NotPluggedIn(name) => {
                write!(f, "`{name}` is not an Engram plugged into this Synapse")
            }
            Self::NotACount(engram) => write!(
                f,
                "how many is a plain number, as in `{engram} * 4`, or a grid, as in \
                 `{engram} * (5, 3)`"
            ),
            Self::HowMany { engram, found } => {
                write!(
                    f,
                    "{found} copies of {engram}: it can be 1 to {MOST_COPIES}"
                )
            }
            Self::SecondBlock(engram) => write!(f, "{engram} has a block already"),
            Self::BeforeAnEngram => {
                write!(f, "start with an Engram and how many, such as `Circle * 4`")
            }
        }
    }
}

/// The block that lines belong to while the text is read.
enum Under {
    Nothing,
    /// An Engram that could not be read: its lines are left out, without more errors.
    Mistake,
    Block,
}

/// Reads `text`, the box of a Synapse whose Engrams are called `engrams`: its blocks, and every
/// line that cannot be read.
pub fn copy_blocks<'a>(
    text: &'a str,
    engrams: &[String],
) -> (Vec<CopyBlock<'a>>, Vec<CopiesError>) {
    let mut blocks: Vec<CopyBlock> = Vec::new();
    let mut errors = Vec::new();
    let mut under = Under::Nothing;
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        let mut wrong = |kind| errors.push(CopiesError { index, kind });
        if line.is_empty() {
            continue;
        }
        if let Some((engram, count)) = engram_line(line, engrams) {
            let taken = blocks.iter().any(|block| block.engram == engram);
            let name = &engrams[engram];
            let count = match taken {
                true => Err(CopiesErrorKind::SecondBlock(name.clone())),
                false => read_count(count, name),
            };
            under = match count {
                Ok(count) => {
                    blocks.push(CopyBlock {
                        index,
                        engram,
                        count,
                        lines: Vec::new(),
                    });
                    Under::Block
                }
                Err(kind) => {
                    wrong(kind);
                    Under::Mistake
                }
            };
        } else if let Some(line) = line_of(index, line) {
            match (&under, blocks.last_mut()) {
                (Under::Block, Some(block)) => block.lines.push(line),
                (Under::Mistake, _) => {}
                _ => {
                    wrong(CopiesErrorKind::BeforeAnEngram);
                    under = Under::Mistake;
                }
            }
        } else if engrams.iter().any(|name| name == line) {
            wrong(CopiesErrorKind::WithoutCount(line.to_owned()));
            under = Under::Mistake;
        } else if let Some((name, _)) = line.rsplit_once('*') {
            wrong(CopiesErrorKind::NotPluggedIn(name.trim().to_owned()));
            under = Under::Mistake;
        } else {
            // WHY: a line being typed does not take the lines below it away from their Engram.
            wrong(CopiesErrorKind::NotALine(line.to_owned()));
        }
    }
    (blocks, errors)
}

/// The Engram `line` starts with and what follows its `*`. A name may have spaces and signs, so the
/// longest that fits is taken.
fn engram_line<'a>(line: &'a str, engrams: &[String]) -> Option<(usize, &'a str)> {
    let fits = engrams.iter().enumerate().filter_map(|(at, name)| {
        let count = line.strip_prefix(name.as_str())?.trim_start();
        Some((at, count.strip_prefix('*')?, name.len()))
    });
    fits.max_by_key(|(.., length)| *length)
        .map(|(at, count, _)| (at, count.trim()))
}

fn read_count(count: &str, engram: &str) -> Result<CopyCount, CopiesErrorKind> {
    let number = |text: &str| -> Option<u64> {
        let text = text.trim();
        let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        // WHY: digits that do not fit are only too many.
        digits.then(|| text.parse().unwrap_or(u64::MAX))
    };
    let grid = count
        .strip_prefix('(')
        .and_then(|count| count.strip_suffix(')')?.split_once(','));
    let read = match grid {
        Some((columns, rows)) => number(columns).zip(number(rows)),
        None => number(count).map(|columns| (columns, 1)),
    };
    let (columns, rows) = read.ok_or_else(|| CopiesErrorKind::NotACount(engram.to_owned()))?;
    let fits = u32::try_from(columns).ok().zip(u32::try_from(rows).ok());
    fits.and_then(|(columns, rows)| CopyCount::new(columns, rows))
        .ok_or_else(|| CopiesErrorKind::HowMany {
            engram: engram.to_owned(),
            found: columns.saturating_mul(rows),
        })
}

/// `text` with the Engrams in `renames`, old name first, called by their new names where a block
/// starts; all at once, so two can trade names. `None` when nothing changed.
pub fn rename_copied(text: &str, renames: &[(String, String)]) -> Option<String> {
    let old: Vec<String> = renames.iter().map(|(old, _)| old.clone()).collect();
    each_line(text, |line| {
        let start = line.len() - line.trim_start().len();
        let words = &line[start..];
        let on_its_own = old.iter().position(|name| name == words.trim_end());
        let at = on_its_own.or_else(|| Some(engram_line(words.trim_end(), &old)?.0))?;
        let (old, new) = &renames[at];
        (old != new).then(|| format!("{}{new}{}", &line[..start], &words[old.len()..]))
    })
}

/// `text` with every formula in it that `renamed` gives something for replaced by that, and the
/// property or value of a line in `renames` by its new name. `None` when nothing changed.
pub fn rename_in_copies(
    text: &str,
    renames: &[(&str, &str)],
    renamed: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    each_line(text, |line| {
        line_of(0, line.trim())?;
        let (name, formula) = line.split_once('=')?;
        let new_name = renames.iter().find(|(old, _)| *old == name.trim());
        let new_name = new_name.map(|(old, new)| name.replacen(old, new, 1));
        let new_formula = renamed(formula);
        if new_name.is_none() && new_formula.is_none() {
            return None;
        }
        let name = new_name.as_deref().unwrap_or(name);
        Some(format!(
            "{name}={}",
            new_formula.as_deref().unwrap_or(formula)
        ))
    })
}

/// `text` with each line `changed` gives something for replaced by that, its line breaks kept;
/// `None` when there is none.
fn each_line(text: &str, changed: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut any = false;
    let mut out = String::with_capacity(text.len());
    for whole in text.split_inclusive('\n') {
        let line = whole.trim_end_matches(['\n', '\r']);
        match changed(line) {
            Some(new) => {
                any = true;
                out.push_str(&new);
                out.push_str(&whole[line.len()..]);
            }
            None => out.push_str(whole),
        }
    }
    any.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    fn messages(text: &str) -> Vec<String> {
        let (_, errors) = copy_blocks(text, &names(&["Dot", "New Circle", "New Circle 2"]));
        let message = |error: CopiesError| format!("{}: {}", error.index + 1, error.kind);
        errors.into_iter().map(message).collect()
    }

    #[test]
    fn blocks_have_their_engram_count_and_lines() {
        let text = "New Circle 2 * 4\n  Width = 10 * copy\n\nDot*( 5 , 3 )\r\n OffsetX = 1\r\n";
        let (blocks, errors) = copy_blocks(text, &names(&["Dot", "New Circle", "New Circle 2"]));
        assert_eq!(errors, []);
        let found: Vec<_> = blocks
            .iter()
            .map(|block| (block.index, block.engram, block.count.to_string()))
            .collect();
        assert_eq!(found, [(0, 2, "4".to_owned()), (3, 0, "5 × 3".to_owned())]);
        let line = blocks[0].lines[0];
        assert_eq!(
            (line.index, line.name, line.expression),
            (1, "Width", "10 * copy")
        );
        assert_eq!(blocks[1].lines[0].expression, "1");
    }

    #[test]
    fn a_mistake_says_what_to_write_and_on_which_line() {
        assert_eq!(messages("Dot"), ["1: write how many: `Dot * 4`"]);
        assert_eq!(
            messages("\nStar * 4\n  Width = 1"),
            ["2: `Star` is not an Engram plugged into this Synapse"]
        );
        assert_eq!(messages("Dot * 2\nDot * 3"), ["2: Dot has a block already"]);
        assert!(messages("Dot * copies")[0].contains("as in `Dot * (5, 3)`"));
        assert!(messages("Width = 1\nHeight = 1")[0].starts_with("1: start with an Engram"));
        assert_eq!(messages("Width = 1\nHeight = 1").len(), 1, "said once");
    }

    #[test]
    fn there_are_1_to_100_copies() {
        for right in ["Dot * 1", "Dot * 100", "Dot * (10, 10)"] {
            assert_eq!(messages(right), [""; 0], "{right}");
        }
        for (wrong, found) in [
            ("Dot * 0", "0"),
            ("Dot * 101", "101"),
            ("Dot * (20, 6)", "120"),
            ("Dot * 99999999999999999999999", "18446744073709551615"),
        ] {
            let expected = format!("1: {found} copies of Dot: it can be 1 to 100");
            assert_eq!(messages(wrong), [expected]);
        }
    }

    #[test]
    fn a_line_being_typed_leaves_the_others_with_their_engram() {
        let text = "Dot * 2\n  Wid\n  Height = 1";
        let (blocks, errors) = copy_blocks(text, &names(&["Dot"]));
        assert_eq!((blocks[0].lines.len(), errors.len()), (1, 1));
    }

    #[test]
    fn words_count_from_1_across_then_down() {
        let count = CopyCount::new(5, 3).unwrap();
        let words = ["copy", "copies", "column", "columns", "row", "rows"];
        let of = |index| {
            let number = CopyNumber { index, count };
            words.map(|word| number.word(CopyWord::named(word).unwrap()))
        };
        assert_eq!(of(0), [1.0, 15.0, 1.0, 5.0, 1.0, 3.0]);
        assert_eq!(of(7), [8.0, 15.0, 3.0, 5.0, 2.0, 3.0]);
    }

    #[test]
    fn engrams_are_renamed_only_where_a_block_starts() {
        let renames = [
            ("Dot".to_owned(), "Star".to_owned()),
            ("Star".to_owned(), "Dot".to_owned()),
        ];
        let text = "Dot * 4\r\n  Dot = 1\n\n  Star *2\nDotted * 3\nDot";
        assert_eq!(
            rename_copied(text, &renames).as_deref(),
            Some("Star * 4\r\n  Dot = 1\n\n  Dot *2\nDotted * 3\nStar")
        );
        assert_eq!(rename_copied("Ring * 4", &renames), None);
    }

    #[test]
    fn formulas_are_renamed_and_blocks_left_alone() {
        let roll = |formula: &str| crate::rename_names(formula, &[("Axis1", "Roll")]);
        let text = "Axis1 * 4\n  P5X = Axis1 * copy\n";
        assert_eq!(
            rename_in_copies(text, &[("P5X", "P6X")], roll).as_deref(),
            Some("Axis1 * 4\n  P6X = Roll * copy\n")
        );
        assert_eq!(rename_in_copies("Axis1 * 4", &[], roll), None);
    }
}
