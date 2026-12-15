//! What an image's parser makes of a command header: the node it
//! resolves to, through the default children, as
//! `scpi_tree_node_find_with_defaults` and `scpi_tree_header_resolve`
//! do (`third_party/firmware/rewritten/common/scpi_tree.h`;
//! docs/scpi/README.md, "How it is read").

use std::collections::BTreeMap;

use super::COMMON;
use super::Entry;
use super::MAIN;

/// The main tree's root list, by the path of its node: none.
const ROOT: &str = "";

/// The numeric suffix the parser lets a keyword drop: `SER1` for `SER`
/// (`scpi_tree_node_find_numbered`).
const PLAIN_SUFFIX: u32 = 1;

/// A tree's paths, each alias node kept, by the list that holds them.
pub(super) struct Tree<'a> {
    /// Each child list's nodes, by the path of the node whose list it
    /// is: `ROOT` for the main tree's, `COMMON` for the common
    /// commands'.  A list several parents share is here once for each.
    lists: BTreeMap<&'a str, Vec<&'a Entry>>,
}

/// A header resolved: the node whose handler it reaches, and the
/// default children the parser went through to reach it.
#[derive(Debug)]
pub(super) struct Resolved<'a> {
    /// The node, with the handler of the kind asked for.
    pub(super) entry: &'a Entry,
    /// The default children taken, in order: keywords the header left
    /// out.
    pub(super) defaults: Vec<&'a Entry>,
}

impl Resolved<'_> {
    /// Whether it took a default child below the root list: the header
    /// left out a keyword other than `[:SOURce]`, which the manuals
    /// write as optional themselves.
    pub(super) fn through_default(&self) -> bool {
        self.defaults
            .iter()
            .any(|entry| parent(&entry.path) != ROOT)
    }
}

/// The path of the node whose list holds the node at `path`.
fn parent(path: &str) -> &str {
    path.rsplit_once(MAIN).map_or(COMMON, |(parent, _)| parent)
}

/// Whether `token`, upper case, is the keyword of the node at `path`:
/// its short form or its long, and nothing between
/// (`scpi_tree_keyword_compare`).  A path keeps each keyword as the
/// image holds it, the short form upper case and the rest lower.
fn names(token: &str, path: &str) -> bool {
    let keyword = path.rsplit(MAIN).next().unwrap_or_default();
    let short = keyword
        .find(|letter: char| letter.is_ascii_lowercase())
        .map_or(keyword, |end| &keyword[..end]);
    token == short || token == keyword.to_ascii_uppercase()
}

impl<'a> Tree<'a> {
    /// The tree `entries` hold, each alias node kept, as `entries()`
    /// gives them.
    pub(super) fn new(entries: &'a [Entry]) -> Self {
        let mut lists: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
        for entry in entries {
            lists.entry(parent(&entry.path)).or_default().push(entry);
        }
        Tree { lists }
    }

    /// The node `token` names in the list of the node at `list`
    /// (`scpi_tree_node_find`).
    fn find(&self, list: &str, token: &str) -> Option<&'a Entry> {
        self.lists
            .get(list)?
            .iter()
            .copied()
            .find(|entry| names(token, &entry.path))
    }

    /// The default child of the list of the node at `list`, if it has
    /// that list and the list a default.
    fn default_child(&self, list: &str) -> Option<&'a Entry> {
        self.lists
            .get(list)?
            .iter()
            .copied()
            .find(|entry| entry.omissible)
    }

    /// The node `token` names in the list of the node at `list`, or
    /// else down its default children, and the defaults taken
    /// (`scpi_tree_node_find_with_defaults`).
    fn find_with_defaults(&self, list: &str, token: &str) -> Option<(&'a Entry, Vec<&'a Entry>)> {
        let mut defaults = Vec::new();
        let mut list = list;
        loop {
            if let Some(found) = self.find(list, token) {
                return Some((found, defaults));
            }
            let child = self.default_child(list)?;
            defaults.push(child);
            list = &child.path;
        }
    }

    /// As `find_with_defaults`, and failing that, for a keyword ending in
    /// the suffix 1, the keyword without it (`scpi_tree_node_find_numbered`).
    /// That routine first tries the stem ending in `*`, a numbered
    /// node's keyword; no image here holds one, and `dump-scpi` would
    /// refuse a keyword holding `*`.
    fn find_keyword(&self, list: &str, token: &str) -> Option<(&'a Entry, Vec<&'a Entry>)> {
        self.find_with_defaults(list, token).or_else(|| {
            let stem = token.trim_end_matches(|c: char| c.is_ascii_digit());
            let suffix: u32 = token[stem.len()..].parse().ok()?;
            (suffix == PLAIN_SUFFIX)
                .then(|| self.find_with_defaults(list, stem))
                .flatten()
        })
    }

    /// What the parser makes of `written`, a command as the command
    /// table writes it, from the root: its query's node where it ends
    /// in `?`, else its setter's, if it resolves to one
    /// (`scpi_tree_header_resolve`, and for a common command
    /// `scpi_tree_common_header_resolve`, which takes no defaults).
    pub(super) fn resolve(&self, written: &str) -> Option<Resolved<'a>> {
        let header = written.split_whitespace().next().unwrap_or_default();
        let query = header.ends_with('?');
        let header = header.trim_end_matches('?').to_ascii_uppercase();
        let handler = |entry: &Entry| {
            if query {
                entry.query.is_some()
            } else {
                entry.setter.is_some()
            }
        };
        if header.starts_with(COMMON) {
            return self
                .find(COMMON, &header)
                .filter(|entry| handler(entry))
                .map(|entry| Resolved {
                    entry,
                    defaults: Vec::new(),
                });
        }
        let mut defaults = Vec::new();
        let mut list = ROOT;
        let mut node: Option<&'a Entry> = None;
        for token in header.trim_start_matches(MAIN).split(MAIN) {
            if let Some(above) = node {
                list = &above.path;
                if !self.lists.contains_key(list) {
                    return None;
                }
            }
            let (found, taken) = self.find_keyword(list, token)?;
            defaults.extend(taken);
            node = Some(found);
        }
        let mut entry = node?;
        while !handler(entry) {
            entry = self.default_child(&entry.path)?;
            defaults.push(entry);
        }
        Some(Resolved { entry, defaults })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Entry;
    use super::super::entries;
    use super::Tree;

    /// Where a synthetic entry's handler is.
    const HANDLER: u32 = 0x1800;

    /// A synthetic tree's path, whether it is its list's default child,
    /// and whether it has a query handler and a setter.
    type Line = (&'static str, bool, bool, bool);

    /// The tree: the common `*IDN?`; `SOURce` at the root, the default,
    /// beside `STATus`; under `SOURce`, `PTIMe`, the default, and
    /// `GPSystem`; under `PTIMe`, `DATE` and `TIME`, the default; under
    /// `STATus`, `OPERation`, a branch with no handler, holding
    /// `CONDition` and `EVENt`, the default, which has a query and no
    /// setter.
    const LINES: [Line; 10] = [
        ("*IDN", false, true, false),
        (":SOURce", true, false, false),
        (":SOURce:GPSystem", false, true, true),
        (":SOURce:PTIMe", true, false, false),
        (":SOURce:PTIMe:DATE", false, true, true),
        (":SOURce:PTIMe:TIME", true, true, false),
        (":STATus", false, false, false),
        (":STATus:OPERation", false, false, false),
        (":STATus:OPERation:CONDition", false, true, false),
        (":STATus:OPERation:EVENt", true, true, false),
    ];

    fn synthetic() -> Vec<Entry> {
        LINES
            .iter()
            .map(|&(path, omissible, query, setter)| Entry {
                path: path.to_owned(),
                listed: path.to_owned(),
                omissible,
                node: 0,
                query: query.then_some(HANDLER),
                setter: setter.then_some(HANDLER),
                refuses: false,
            })
            .collect()
    }

    /// The path `written` reaches in `tree` and whether through a
    /// default below the root, if it resolves.
    fn reaches(tree: &Tree, written: &str) -> Option<(String, bool)> {
        tree.resolve(written)
            .map(|resolved| (resolved.entry.path.clone(), resolved.through_default()))
    }

    #[test]
    fn a_header_resolves_as_the_parser_resolves_it() {
        let entries = synthetic();
        let tree = Tree::new(&entries);
        let reached = |path: &str, through: bool| Some((path.to_owned(), through));
        for (written, wanted) in [
            ("*IDN?", reached("*IDN", false)),
            ("*idn?", reached("*IDN", false)),
            (":SOURce:PTIMe:DATE?", reached(":SOURce:PTIMe:DATE", false)),
            (":PTIMe:DATE?", reached(":SOURce:PTIMe:DATE", false)),
            (":GPS 1", reached(":SOURce:GPSystem", false)),
            // A keyword found down two defaults, the second below the
            // root.
            (":DATE?", reached(":SOURce:PTIMe:DATE", true)),
            // A node without the handler asked for, down its defaults.
            (":PTIMe?", reached(":SOURce:PTIMe:TIME", true)),
            (":STAT:OPER?", reached(":STATus:OPERation:EVENt", true)),
            (
                ":STATus:OPERation:CONDition?",
                reached(":STATus:OPERation:CONDition", false),
            ),
            // The suffix 1 is dropped when no node holds it.
            (":PTIMe1:DATE?", reached(":SOURce:PTIMe:DATE", false)),
            (":PTIMe2:DATE?", None),
            // Short or long form, nothing between.
            (":STATU:OPER?", None),
            // No setter down the defaults.
            (":STATus:OPERation", None),
            // Past a leaf.
            (":PTIMe:DATE:TIME?", None),
            (":SOURce:STATus?", None),
        ] {
            assert_eq!(reaches(&tree, written), wanted, "{written}");
        }
    }

    /// In the Z3801A 3543 the list under `:HOLDover:DURation` is
    /// `MEASurement` and `STATus`, `STATus` the default: the table's
    /// `:DURation:THReshold` is the `STATus` threshold, which a bench
    /// Z3801A answered as such on 2026-12-15 (`docs/scpi/z3801a.md`).
    #[test]
    fn the_duration_threshold_is_the_status_one() {
        let root = format!("{}/../..", env!("CARGO_MANIFEST_DIR"));
        let image = std::fs::read(format!(
            "{root}/third_party/firmware/images/z3801a-3543.bin"
        ))
        .expect("the image is in the repository");
        let entries = entries(&image).expect("the image has a tree");
        let tree = Tree::new(&entries);
        let status = ":SOURce:ROSCillator:HOLDover:DURation:STATus:THReshold";
        for (written, wanted) in [
            (":ROSCillator:HOLDover:DURation:THReshold?", (status, true)),
            (":ROSCillator:HOLDover:DURation:THReshold", (status, true)),
            (
                ":SYNChronization:HOLDover:DURation:THReshold?",
                (
                    ":SOURce:SYNChronization:HOLDover:DURation:STATus:THReshold",
                    true,
                ),
            ),
            (":ROSC:HOLD:DUR:STAT:THR?", (status, false)),
            (
                ":ROSCillator:HOLDover:DURation:THReshold:EXCeeded?",
                (
                    ":SOURce:ROSCillator:HOLDover:DURation:STATus:THReshold:EXCeeded",
                    true,
                ),
            ),
            (
                ":ROSC:HOLD:DUR:MEAS:THR?",
                (
                    ":SOURce:ROSCillator:HOLDover:DURation:MEASurement:THReshold",
                    false,
                ),
            ),
        ] {
            assert_eq!(
                reaches(&tree, written),
                Some((wanted.0.to_owned(), wanted.1)),
                "{written}"
            );
        }
    }
}
