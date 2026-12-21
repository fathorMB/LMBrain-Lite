//! The writing contract (0.2.3) and a small checker for its mechanical rules.
//!
//! The agents talk to the operator in Italian or English. All text that they
//! write into the brain, the code and its comments is in ASD-STE100
//! Simplified Technical English. A full STE check needs the STE dictionary,
//! so this module checks only the rules that a program can find without it.
//! The checker gives warnings. It never stops a write.

use serde::{Deserialize, Serialize};

/// The two sentences that every session receives in the digest.
pub const WRITING_RULES: &str = "Talk to the operator in Italian or English: use the language of the operator's last message, or English for other languages. Write all brain text, code, code comments, documentation, commit messages and pull requests in ASD-STE100 Simplified Technical English, as .lmbrain-lite/WRITING.md tells.";

/// The sentence that the sidecar adds to the description of each free-text parameter.
pub const PARAMETER_RULE: &str =
    "Write in ASD-STE100 Simplified Technical English (see .lmbrain-lite/WRITING.md).";

/// Maximum words in a descriptive sentence.
pub const MAX_DESCRIPTIVE_WORDS: usize = 25;
/// Maximum words in a procedural sentence (an instruction, a task line).
pub const MAX_PROCEDURAL_WORDS: usize = 20;
/// Maximum sentences in one paragraph.
pub const MAX_PARAGRAPH_SENTENCES: usize = 6;

/// Words that show Italian text. The list contains no word that is also a
/// usual English word.
const ITALIAN_MARKERS: &[&str] = &[
    "il", "lo", "gli", "di", "del", "della", "delle", "dei", "degli", "che", "non", "per", "sono",
    "questo", "questa", "questi", "anche", "nel", "nella", "alla", "alle", "dal", "dalla", "sulla",
    "sul", "una", "uno", "quando", "dove", "perché", "perche", "però", "fatto", "fatta",
    "aggiunto", "aggiunta", "corretto", "ancora", "dopo", "prima", "tutti", "tutte", "ogni",
    "essere", "viene", "vengono", "deve", "devono", "può", "puo",
];

/// Past participles that are not regular (`-ed`) and are frequent in technical text.
const IRREGULAR_PARTICIPLES: &[&str] = &[
    "built",
    "done",
    "made",
    "written",
    "given",
    "taken",
    "found",
    "sent",
    "set",
    "run",
    "known",
    "shown",
    "seen",
    "kept",
    "left",
    "put",
    "read",
    "held",
    "begun",
    "broken",
    "chosen",
    "driven",
    "frozen",
    "hidden",
    "split",
    "spent",
    "thrown",
    "rebuilt",
    "rewritten",
    "reset",
    "rerun",
    "built-in",
];

/// Words that end in `-ed` but are not participles after `is` or `are`.
const NOT_PARTICIPLES: &[&str] = &["red", "need", "feed", "seed", "speed", "bed", "shed"];

/// The kind of text, which sets the sentence limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextKind {
    /// Descriptions, notes, findings, log lines.
    Descriptive,
    /// Instructions and task lines.
    Procedural,
}

/// The rule that a warning is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WritingRule {
    /// The text is not in English. This is a violation of the contract.
    NotEnglish,
    /// A sentence has too many words.
    LongSentence,
    /// A paragraph has too many sentences.
    LongParagraph,
    /// A sentence can be in the passive voice.
    PassiveVoice,
}

/// One warning from the checker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WritingWarning {
    pub rule: WritingRule,
    /// The argument that contains the text, for example `message` or `tasks[2]`.
    pub field: String,
    /// The start of the text that has the problem.
    pub excerpt: String,
    pub hint: String,
}

/// Check one text. The result is sorted: the `not-english` warning is first.
pub fn check_text(field: &str, text: &str, kind: TextKind) -> Vec<WritingWarning> {
    let prose = strip_non_prose(text);
    let mut out = Vec::new();

    let words = words(&prose);
    let markers = words
        .iter()
        .filter(|word| {
            let lower = word.to_lowercase();
            ITALIAN_MARKERS.contains(&lower.as_str())
                || lower
                    .chars()
                    .any(|c| matches!(c, 'à' | 'è' | 'é' | 'ì' | 'ò' | 'ù'))
        })
        .count();
    if words.len() >= 3 && markers >= 2 && markers * 100 >= words.len() * 12 {
        out.push(WritingWarning {
            rule: WritingRule::NotEnglish,
            field: field.into(),
            excerpt: excerpt(&prose),
            hint: "This text is not in English. The contract is mandatory: write it again in ASD-STE100 Simplified Technical English with a follow-up write.".into(),
        });
    }

    let limit = match kind {
        TextKind::Descriptive => MAX_DESCRIPTIVE_WORDS,
        TextKind::Procedural => MAX_PROCEDURAL_WORDS,
    };
    for paragraph in paragraphs(&prose) {
        let sentences = sentences(&paragraph);
        // The paragraph rule is for descriptive paragraphs. A list or a
        // table is the form that the rule asks for, so it is not counted.
        let first_line = paragraph.lines().next().unwrap_or_default().trim_start();
        let is_list_or_table = is_list_item(first_line) || first_line.starts_with('|');
        let prose_sentences = if is_list_or_table { 0 } else { sentences.len() };
        if prose_sentences > MAX_PARAGRAPH_SENTENCES {
            out.push(WritingWarning {
                rule: WritingRule::LongParagraph,
                field: field.into(),
                excerpt: excerpt(&paragraph),
                hint: format!(
                    "This paragraph has {prose_sentences} sentences. Use a maximum of {MAX_PARAGRAPH_SENTENCES}, or use a vertical list."
                ),
            });
        }
        for sentence in &sentences {
            let count = words_of(sentence);
            if count > limit {
                out.push(WritingWarning {
                    rule: WritingRule::LongSentence,
                    field: field.into(),
                    excerpt: excerpt(sentence),
                    hint: format!(
                        "This sentence has {count} words. Use a maximum of {limit}: one topic or one instruction in each sentence."
                    ),
                });
            }
            if is_passive(sentence) {
                out.push(WritingWarning {
                    rule: WritingRule::PassiveVoice,
                    field: field.into(),
                    excerpt: excerpt(sentence),
                    hint: "This sentence can be in the passive voice. Use the active voice when you know who does the action.".into(),
                });
            }
        }
    }

    out.sort_by_key(|warning| warning.rule);
    out
}

/// Remove the parts of a text that are not prose: fenced code, inline code,
/// URLs, paths, identifiers with `::`, and Markdown link targets.
fn strip_non_prose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            out.push('\n');
            continue;
        }
        if in_fence {
            out.push('\n');
            continue;
        }
        let mut cleaned = String::new();
        let mut in_code = false;
        for c in line.chars() {
            if c == '`' {
                in_code = !in_code;
                if !in_code {
                    cleaned.push_str(" CODE ");
                }
                continue;
            }
            if !in_code {
                cleaned.push(c);
            }
        }
        let tokens = cleaned
            .split_whitespace()
            .map(|token| {
                let core = token.trim_matches(|c: char| !c.is_alphanumeric());
                let version_core = core.strip_prefix('v').unwrap_or(core);
                let version = version_core.contains('.')
                    && version_core
                        .split('.')
                        .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
                let technical = token.contains("://")
                    || token.contains('/')
                    || token.contains('\\')
                    || token.contains("::")
                    || token.contains('_')
                    || (core.contains('.') && !core.ends_with('.') && !version);
                if technical {
                    let trailing: String = token
                        .chars()
                        .rev()
                        .take_while(|c| matches!(c, '.' | '!' | '?' | ',' | ';' | ':'))
                        .collect();
                    format!("PATH{}", trailing.chars().rev().collect::<String>())
                } else {
                    token.to_string()
                }
            })
            .collect::<Vec<_>>();
        out.push_str(&tokens.join(" "));
        out.push('\n');
    }
    out
}

fn paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.trim().is_empty() {
                out.push(std::mem::take(&mut current));
            }
            current.clear();
        } else {
            current.push_str(line);
            current.push('\n');
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

/// Split a paragraph into sentences. A line that is a list item or a
/// heading is a sentence of its own.
fn sentences(paragraph: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in paragraph.lines() {
        let trimmed = line.trim();
        let starts_item =
            is_list_item(trimmed) || trimmed.starts_with('#') || trimmed.starts_with('|');
        if starts_item && !current.trim().is_empty() {
            out.push(std::mem::take(&mut current));
        }
        let chars: Vec<char> = trimmed.chars().collect();
        let mut index = 0;
        while index < chars.len() {
            let c = chars[index];
            current.push(c);
            if matches!(c, '.' | '!' | '?') {
                // Closing marks after the stop stay with the sentence: `**Bold.**`.
                let mut end = index + 1;
                while end < chars.len() && matches!(chars[end], '*' | '_' | ')' | '"' | '\'' | '`')
                {
                    current.push(chars[end]);
                    end += 1;
                }
                if end == chars.len() || chars[end].is_whitespace() {
                    out.push(std::mem::take(&mut current));
                }
                index = end;
                continue;
            }
            index += 1;
        }
        current.push(' ');
        if starts_item && !current.trim().is_empty() {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out.into_iter()
        .map(|sentence| sentence.trim().to_string())
        .filter(|sentence| words_of(sentence) > 0)
        .collect()
}

fn is_list_item(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("- ")
        || trimmed.starts_with("* ")
        || trimmed.starts_with("+ ")
        || trimmed.split_once(". ").is_some_and(|(number, _)| {
            !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
        })
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|token| token.trim_matches(|c: char| !c.is_alphanumeric() && c != '\''))
        .filter(|token| token.chars().any(char::is_alphabetic))
        .map(str::to_string)
        .collect()
}

fn words_of(text: &str) -> usize {
    words(text).len()
}

/// The words after a participle that keep the passive reading: a
/// preposition, a conjunction, or a word of time or manner. When a different
/// word comes after the participle, the participle is an adjective before a
/// noun: "Its types are closed forest and open wood" is not passive (#105).
const PASSIVE_FOLLOWERS: &[&str] = &[
    "by", "to", "in", "on", "at", "for", "with", "from", "into", "onto", "over", "under", "after",
    "before", "during", "through", "without", "within", "via", "of", "as", "and", "or", "but",
    "nor", "so", "yet", "when", "if", "because", "while", "until", "unless", "where", "then",
    "now", "again", "once", "twice", "here", "there", "every", "each", "today", "later", "first",
    "last", "next", "always", "never", "also", "only", "not", "still", "already", "soon", "too",
    "that", "which", "who", "than",
];

fn is_passive(sentence: &str) -> bool {
    // Each token keeps its punctuation, so the end of a clause is visible.
    let tokens: Vec<(String, bool)> = sentence
        .split_whitespace()
        .filter_map(|token| {
            let word = token
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
                .to_lowercase();
            if !word.chars().any(char::is_alphabetic) {
                return None;
            }
            let clause_end = token
                .trim_end_matches(['"', '\'', ')', ']'])
                .ends_with([',', ';', ':', '.', '!', '?']);
            Some((word, clause_end))
        })
        .collect();
    tokens.windows(2).enumerate().any(|(index, pair)| {
        let auxiliary = matches!(
            pair[0].0.as_str(),
            "is" | "are" | "was" | "were" | "be" | "been" | "being"
        );
        let word = pair[1].0.as_str();
        let participle =
            (word.ends_with("ed") && word.len() > 3 && !NOT_PARTICIPLES.contains(&word))
                || IRREGULAR_PARTICIPLES.contains(&word);
        if !(auxiliary && participle) {
            return false;
        }
        let next = tokens.get(index + 2).map(|(word, _)| word.as_str());
        // A bare "is done" describes a completed state. Keep the hint when
        // more words describe the action, such as "is done by the app".
        if word == "done" && next.map_or(true, |next| matches!(next, "and" | "or" | "but")) {
            return false;
        }
        match next {
            None => true,
            Some(_) if pair[1].1 => true,
            Some(next) => {
                PASSIVE_FOLLOWERS.contains(&next) || (next.ends_with("ly") && next.len() > 3)
            }
        }
    })
}

fn excerpt(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= 12 {
        words.join(" ")
    } else {
        format!("{} …", words[..12].join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(text: &str, kind: TextKind) -> Vec<WritingRule> {
        check_text("message", text, kind)
            .into_iter()
            .map(|warning| warning.rule)
            .collect()
    }

    #[test]
    fn compliant_ste_has_no_warnings() {
        let text = "Add the tokensave entry to the MCP file. Run the tests. The tests pass.";
        assert!(rules(text, TextKind::Procedural).is_empty());
        let note = "The index is ready.\n\n- Sync runs when the app opens the workspace.\n- The agent reads the brain documents.";
        assert!(rules(note, TextKind::Descriptive).is_empty());
    }

    #[test]
    fn italian_text_is_flagged_first() {
        let warnings = check_text(
            "message",
            "Ho aggiunto il controllo della lingua e sono stati corretti i test per il sidecar.",
            TextKind::Descriptive,
        );
        assert_eq!(warnings[0].rule, WritingRule::NotEnglish);
        assert_eq!(warnings[0].field, "message");
        assert!(rules(
            "Corretto il bug nella pagina di login",
            TextKind::Descriptive
        )
        .contains(&WritingRule::NotEnglish));
    }

    #[test]
    fn english_with_a_short_word_in_common_is_not_flagged() {
        assert!(!rules(
            "Fix the bug in the login page and add a test.",
            TextKind::Procedural
        )
        .contains(&WritingRule::NotEnglish));
    }

    #[test]
    fn long_sentences_use_the_limit_of_the_kind() {
        let twenty_two = "Add the new check to the sidecar so that every tool that writes text gives a warning when the text is long.";
        assert_eq!(words_of(twenty_two), 22);
        assert!(rules(twenty_two, TextKind::Procedural).contains(&WritingRule::LongSentence));
        assert!(!rules(twenty_two, TextKind::Descriptive).contains(&WritingRule::LongSentence));
    }

    #[test]
    fn long_paragraphs_are_flagged_but_lists_are_not() {
        let paragraph = "One. Two. Three. Four. Five. Six. Seven.";
        assert!(rules(paragraph, TextKind::Descriptive).contains(&WritingRule::LongParagraph));
        let list = "- One.\n- Two.\n- Three.\n- Four.\n- Five.\n- Six.\n- Seven.";
        assert!(!rules(list, TextKind::Descriptive).contains(&WritingRule::LongParagraph));
    }

    #[test]
    fn passive_voice_is_a_hint() {
        assert!(
            rules("The file was written by the app.", TextKind::Descriptive)
                .contains(&WritingRule::PassiveVoice)
        );
        assert!(
            rules("The index is rebuilt on open.", TextKind::Descriptive)
                .contains(&WritingRule::PassiveVoice)
        );
        assert!(!rules("The app writes the file.", TextKind::Descriptive)
            .contains(&WritingRule::PassiveVoice));
        assert!(
            !rules("The LED is red.", TextKind::Descriptive).contains(&WritingRule::PassiveVoice)
        );
        // A participle before a noun is an adjective (#105).
        for text in [
            "Its types are closed forest, open wood, scrub, meadow, dry grass, wet ground, rock and sand.",
            "The two rooms are painted walls with a red floor.",
        ] {
            assert!(
                !rules(text, TextKind::Descriptive).contains(&WritingRule::PassiveVoice),
                "{text}"
            );
        }
        for text in [
            "The file is written by the app.",
            "The files are deleted.",
            "Sub-agents are used for simple tasks.",
            "The cache is cleared automatically.",
            "The values are checked, and the app stops.",
        ] {
            assert!(
                rules(text, TextKind::Descriptive).contains(&WritingRule::PassiveVoice),
                "{text}"
            );
        }
    }

    #[test]
    fn done_status_is_not_passive_but_actions_still_are() {
        for text in [
            "M-01 is done.",
            "All ten tasks are done.",
            "Two tasks are done and the next task is open.",
        ] {
            assert!(
                !rules(text, TextKind::Descriptive).contains(&WritingRule::PassiveVoice),
                "{text}"
            );
        }
        for text in [
            "The work is done by the app.",
            "The work is done every day.",
            "M-01 is done and the file was written by the app.",
        ] {
            assert!(
                rules(text, TextKind::Descriptive).contains(&WritingRule::PassiveVoice),
                "{text}"
            );
        }
    }

    #[test]
    fn code_spans_and_paths_are_not_words() {
        let text = "Read `lmbrain_core::code_index::apply_mcp_entry` and `.lmbrain-lite/knowledge/architecture/overview.md` then src/commands/mcp_registration.rs first.";
        assert!(words_of(&strip_non_prose(text)) < 8);
        assert!(rules(text, TextKind::Procedural).is_empty());
        let fenced =
            "Run this:\n```\nquesto è codice che non conta per il controllo della lingua\n```";
        assert!(rules(fenced, TextKind::Procedural).is_empty());
    }

    #[test]
    fn versions_remain_in_excerpts_and_do_not_split_sentences() {
        let text = "Version 0.5 was tested with 0.2.0 and v1.1.0.";
        let warnings = check_text("text", text, TextKind::Descriptive);
        assert_eq!(
            warnings
                .iter()
                .find(|w| w.rule == WritingRule::PassiveVoice)
                .unwrap()
                .excerpt,
            text
        );
        let long = "Version 0.2.0 has one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty words.";
        let warnings = check_text("text", long, TextKind::Procedural);
        assert!(warnings
            .iter()
            .find(|w| w.rule == WritingRule::LongSentence)
            .unwrap()
            .excerpt
            .contains("0.2.0"));
        let prose = strip_non_prose("One 0.5. Two 0.2.0. Three. Four. Five. Six.");
        assert_eq!(sentences(&prose).len(), 6);
        assert!(!rules(&prose, TextKind::Descriptive).contains(&WritingRule::LongParagraph));
        assert_eq!(
            strip_non_prose("Read src/file.rs and https://example.com/a. Next."),
            "Read PATH and PATH. Next.\n"
        );
    }

    #[test]
    fn excerpts_are_short() {
        let long = "word ".repeat(40);
        let warnings = check_text("brief", &long, TextKind::Descriptive);
        let warning = warnings
            .iter()
            .find(|warning| warning.rule == WritingRule::LongSentence)
            .unwrap();
        assert!(warning.excerpt.ends_with('…'));
        assert_eq!(warning.field, "brief");
    }
}
