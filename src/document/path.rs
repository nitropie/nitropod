//! Engine-neutral selection paths parsed against a grammar supplied by the caller.

use std::fmt;

pub(crate) const SYSTEM_FILES_HEAD: &str = "systemFiles";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PathRule {
    pub(crate) head: &'static str,
    pub(crate) params: &'static [&'static str],
}

pub(crate) const CORE_PATH_RULES: [PathRule; 2] = [
    PathRule {
        head: SYSTEM_FILES_HEAD,
        params: &["slot"],
    },
    PathRule {
        head: super::display::DISPLAY_PATH,
        params: &[],
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PathGrammar {
    rules: Vec<PathRule>,
}

impl PathGrammar {
    pub(crate) fn new(rules: Vec<PathRule>) -> Self {
        PathGrammar { rules }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionPath {
    head: &'static str,
    args: Vec<String>,
}

fn expected_shape(rule: &PathRule) -> String {
    let mut shape = rule.head.to_string();
    for param in rule.params {
        shape.push_str(".<");
        shape.push_str(param);
        shape.push('>');
    }
    shape
}

impl SelectionPath {
    pub(crate) fn parse(text: &str, grammar: &PathGrammar) -> Result<Self, String> {
        for rule in &grammar.rules {
            if rule.params.is_empty() {
                if text == rule.head {
                    return Ok(SelectionPath {
                        head: rule.head,
                        args: Vec::new(),
                    });
                }
                continue;
            }
            let Some(rest) = text
                .strip_prefix(rule.head)
                .and_then(|rest| rest.strip_prefix('.'))
            else {
                continue;
            };
            let args: Vec<&str> = rest.split('.').collect();
            if args.len() != rule.params.len() || args.iter().any(|arg| arg.is_empty()) {
                return Err(format!(
                    "invalid selection path \"{}\": expected {}",
                    text,
                    expected_shape(rule)
                ));
            }
            return Ok(SelectionPath {
                head: rule.head,
                args: args.into_iter().map(str::to_string).collect(),
            });
        }
        Err(format!("unknown selection path \"{}\"", text))
    }

    pub fn head(&self) -> &'static str {
        self.head
    }

    pub fn args(&self) -> &[String] {
        &self.args
    }

    pub fn is_system_file(&self) -> bool {
        self.head == SYSTEM_FILES_HEAD
    }

    pub fn as_string(&self) -> String {
        let mut text = self.head.to_string();
        for arg in &self.args {
            text.push('.');
            text.push_str(arg);
        }
        text
    }
}

impl fmt::Display for SelectionPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.as_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: [PathRule; 3] = [
        PathRule {
            head: "plain",
            params: &[],
        },
        PathRule {
            head: "one",
            params: &["key"],
        },
        PathRule {
            head: "two",
            params: &["left", "right"],
        },
    ];

    fn grammar() -> PathGrammar {
        let mut rules = RULES.to_vec();
        rules.extend(CORE_PATH_RULES);
        PathGrammar::new(rules)
    }

    #[test]
    fn parses_every_declared_shape() {
        let grammar = grammar();
        for text in ["plain", "one.a", "two.a.b", "systemFiles.slot"] {
            let parsed = SelectionPath::parse(text, &grammar).expect("declared shape parses");
            assert_eq!(parsed.as_string(), text);
        }
        let parsed = SelectionPath::parse("two.a.b", &grammar).expect("two parses");
        assert_eq!(parsed.head(), "two");
        assert_eq!(parsed.args(), ["a".to_string(), "b".to_string()]);
        assert!(SelectionPath::parse("systemFiles.bios", &grammar)
            .expect("system file")
            .is_system_file());
    }

    #[test]
    fn rejects_malformed_shapes_with_the_expected_message() {
        let grammar = grammar();
        let cases = [
            (
                "one.",
                "invalid selection path \"one.\": expected one.<key>",
            ),
            (
                "one.a.b",
                "invalid selection path \"one.a.b\": expected one.<key>",
            ),
            (
                "two.a",
                "invalid selection path \"two.a\": expected two.<left>.<right>",
            ),
            (
                "two.a.b.c",
                "invalid selection path \"two.a.b.c\": expected two.<left>.<right>",
            ),
            (
                "two..b",
                "invalid selection path \"two..b\": expected two.<left>.<right>",
            ),
            (
                "systemFiles.",
                "invalid selection path \"systemFiles.\": expected systemFiles.<slot>",
            ),
        ];
        for (text, message) in cases {
            assert_eq!(
                SelectionPath::parse(text, &grammar),
                Err(message.to_string())
            );
        }
    }

    #[test]
    fn rejects_unknown_paths_and_undeclared_heads() {
        let grammar = PathGrammar::new(CORE_PATH_RULES.to_vec());
        for text in ["plain", "one.a", "plain.x", "", "systemFiles"] {
            assert_eq!(
                SelectionPath::parse(text, &grammar),
                Err(format!("unknown selection path \"{}\"", text))
            );
        }
    }
}
