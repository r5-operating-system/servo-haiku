// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 R5 Operating System Contributors
//
// The content blocker: network rules in the Adblock Plus list syntax that
// EasyList and EasyPrivacy use. Only network rules are read; element hiding
// (##), scriptlets, regular expressions and rules with options this file does
// not know (domain=, redirect=, csp=, ...) are skipped, so a rule is never
// applied wider than it was written. A page itself (the main frame) is never
// blocked.

use std::collections::HashMap;

const TYPE_SCRIPT: u32 = 1;
const TYPE_IMAGE: u32 = 2;
const TYPE_STYLESHEET: u32 = 4;
const TYPE_XHR: u32 = 8;
const TYPE_SUBDOCUMENT: u32 = 16;
const TYPE_MEDIA: u32 = 32;
const TYPE_FONT: u32 = 64;
const TYPE_PING: u32 = 128;
const TYPE_OBJECT: u32 = 256;
const TYPE_WEBSOCKET: u32 = 512;
const TYPE_OTHER: u32 = 1024;

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Byte(u8),
    // '*': any run of characters.
    Star,
    // '^': one separator character, or the end of the address.
    Separator,
}

struct Rule {
    parts: Vec<Part>,
    // '|' at the start: the match starts at the start of the address.
    start: bool,
    // '|' at the end: the match ends at the end of the address.
    end: bool,
    // Some(true): third-party loads only; Some(false): first-party only.
    third_party: Option<bool>,
    // 0: every type.
    types: u32,
    not_types: u32,
}

#[derive(Default)]
struct RuleSet {
    // "||host^..." rules by host: the match starts where that host starts
    // in the address.
    by_host: HashMap<String, Vec<Rule>>,
    // Other rules by one whole word of their text.
    by_word: HashMap<String, Vec<Rule>>,
    // Rules without such a word.
    rest: Vec<Rule>,
}

#[derive(Default)]
pub struct Blocker {
    block: RuleSet,
    allow: RuleSet,
    pub rules: usize,
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'%'
}

fn is_separator(byte: u8) -> bool {
    !(byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'%'))
}

fn type_bit(name: &str) -> Option<u32> {
    Some(match name {
        "script" => TYPE_SCRIPT,
        "image" => TYPE_IMAGE,
        "stylesheet" | "css" => TYPE_STYLESHEET,
        "xmlhttprequest" | "xhr" => TYPE_XHR,
        "subdocument" | "frame" => TYPE_SUBDOCUMENT,
        "media" => TYPE_MEDIA,
        "font" => TYPE_FONT,
        "ping" | "beacon" => TYPE_PING,
        "object" | "object-subrequest" => TYPE_OBJECT,
        "websocket" => TYPE_WEBSOCKET,
        "other" => TYPE_OTHER,
        _ => return None,
    })
}

// The type of a load, from Servo's fetch destination (its Debug name).
pub fn type_of_destination(destination: &str) -> u32 {
    match destination {
        "Script" | "ServiceWorker" | "SharedWorker" | "Worker" | "AudioWorklet"
        | "PaintWorklet" | "Json" => TYPE_SCRIPT,
        "Image" => TYPE_IMAGE,
        "Style" | "Xslt" => TYPE_STYLESHEET,
        "None" => TYPE_XHR,
        "IFrame" | "Frame" | "Document" => TYPE_SUBDOCUMENT,
        "Audio" | "Video" | "Track" => TYPE_MEDIA,
        "Font" => TYPE_FONT,
        "Report" => TYPE_PING,
        "Embed" | "Object" => TYPE_OBJECT,
        _ => TYPE_OTHER,
    }
}

fn parse_parts(text: &str) -> Vec<Part> {
    let mut parts = Vec::with_capacity(text.len());
    for byte in text.bytes() {
        let part = match byte {
            b'*' => Part::Star,
            b'^' => Part::Separator,
            other => Part::Byte(other.to_ascii_lowercase()),
        };
        // "**" is the same as "*".
        if part == Part::Star && parts.last() == Some(&Part::Star) {
            continue;
        }
        parts.push(part);
    }
    parts
}

// Whether parts match address from its start; `end`: up to its end too.
fn match_here(parts: &[Part], address: &[u8], end: bool) -> bool {
    match parts.first() {
        None => !end || address.is_empty(),
        Some(Part::Star) => {
            let rest = &parts[1..];
            if rest.is_empty() {
                return true;
            }
            (0..=address.len()).any(|skip| match_here(rest, &address[skip..], end))
        }
        Some(Part::Separator) => match address.first() {
            None => parts[1..].iter().all(|part| *part == Part::Star),
            Some(&byte) => is_separator(byte) && match_here(&parts[1..], &address[1..], end),
        },
        Some(Part::Byte(wanted)) => match address.first() {
            Some(&byte) if byte == *wanted => match_here(&parts[1..], &address[1..], end),
            _ => false,
        },
    }
}

fn rule_matches(rule: &Rule, address: &[u8], from: Option<usize>) -> bool {
    if let Some(from) = from {
        if from > address.len() {
            return false;
        }
        return match_here(&rule.parts, &address[from..], rule.end);
    }
    if rule.start {
        return match_here(&rule.parts, address, rule.end);
    }
    // A rule that starts with '*' already searches.
    if rule.parts.first() == Some(&Part::Star) {
        return match_here(&rule.parts, address, rule.end);
    }
    let first = rule.parts.first().copied();
    (0..address.len()).any(|at| {
        let fits = match first {
            Some(Part::Byte(byte)) => address[at] == byte,
            _ => true,
        };
        fits && match_here(&rule.parts, &address[at..], rule.end)
    })
}

fn applies(rule: &Rule, kind: u32, third_party: Option<bool>) -> bool {
    if rule.types != 0 && rule.types & kind == 0 {
        return false;
    }
    if rule.not_types & kind != 0 {
        return false;
    }
    match (rule.third_party, third_party) {
        (None, _) => true,
        // Unknown origin: a rule for one side only is not used.
        (Some(_), None) => false,
        (Some(wanted), Some(is)) => wanted == is,
    }
}

// One whole word of the rule's text that every address it matches holds as
// a whole word too, the longest one, or None.
fn rule_word(text: &str, start: bool, end: bool) -> Option<String> {
    let bytes = text.as_bytes();
    let mut best: Option<(usize, usize)> = None;
    let mut at = 0;
    while at < bytes.len() {
        if !is_word_byte(bytes[at]) {
            at += 1;
            continue;
        }
        let from = at;
        while at < bytes.len() && is_word_byte(bytes[at]) {
            at += 1;
        }
        let before = if from == 0 { if start { Some(b'|') } else { None } } else { Some(bytes[from - 1]) };
        let after = if at == bytes.len() { if end { Some(b'|') } else { None } } else { Some(bytes[at]) };
        let bounded = |byte: Option<u8>| matches!(byte, Some(b) if b != b'*');
        if bounded(before) && bounded(after) && at - from >= 3 {
            if best.map_or(true, |(a, b)| at - from > b - a) {
                best = Some((from, at));
            }
        }
    }
    best.map(|(from, to)| text[from..to].to_ascii_lowercase())
}

// Whether text after a '$' is an option list, as Adblock Plus reads it:
// options separated by commas, each "name" or "~name" (letters, digits, '-'
// and '_'), optionally followed by "=value" (anything but a comma).
fn is_option_list(text: &str) -> bool {
    !text.is_empty()
        && text.split(',').all(|option| {
            let option = option.trim();
            let name = option.split('=').next().unwrap_or("");
            let name = name.strip_prefix('~').unwrap_or(name);
            // An empty option ("$script,") is ignored, as in Adblock Plus.
            option.is_empty()
                || (!name.is_empty()
                    && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
        })
}

fn add_rule(set: &mut RuleSet, line: &str) -> bool {
    // The last '$' starts the options when an option list follows it, as in
    // Adblock Plus; otherwise the '$' is part of the address pattern.
    let (pattern, options) = match line.rfind('$') {
        Some(at) if is_option_list(&line[at + 1..]) => (&line[..at], Some(&line[at + 1..])),
        _ => (line, None),
    };
    let mut third_party = None;
    let mut types = 0;
    let mut not_types = 0;
    if let Some(options) = options {
        for option in options.split(',') {
            let option = option.trim().to_ascii_lowercase();
            if option.is_empty() {
                continue;
            }
            // An option with a value (domain=, redirect=, csp=, rewrite=,
            // removeparam=, ...) is not understood: the rule is left out.
            if option.contains('=') {
                return false;
            }
            match option.as_str() {
                "third-party" | "3p" => third_party = Some(true),
                "~third-party" | "~3p" | "first-party" | "1p" => third_party = Some(false),
                "important" => {}
                // Addresses are compared without case; a rule that needs
                // the case would apply wider than written.
                "match-case" => return false,
                _ => {
                    if let Some(name) = option.strip_prefix('~') {
                        match type_bit(name) {
                            Some(bit) => not_types |= bit,
                            None => return false,
                        }
                    } else {
                        match type_bit(&option) {
                            Some(bit) => types |= bit,
                            // document, popup, domain=, redirect=, ...
                            None => return false,
                        }
                    }
                }
            }
        }
    }
    if pattern.is_empty() || pattern.len() > 512 {
        return false;
    }
    // A regular expression.
    if pattern.len() > 1 && pattern.starts_with('/') && pattern.ends_with('/') {
        return false;
    }
    let (host_anchor, rest) = match pattern.strip_prefix("||") {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    let (start, rest) = match rest.strip_prefix('|') {
        Some(rest) if !host_anchor => (true, rest),
        _ => (false, rest),
    };
    let (end, rest) = match rest.strip_suffix('|') {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    if rest.is_empty() {
        return false;
    }
    let rule = Rule {
        parts: parse_parts(rest),
        start,
        end,
        third_party,
        types,
        not_types,
    };
    if host_anchor {
        let host_end = rest
            .find(|c: char| matches!(c, '^' | '/' | '*' | '|' | ':' | '?'))
            .unwrap_or(rest.len());
        let host = rest[..host_end].to_ascii_lowercase();
        // A wildcard in or right after the host ("||ads.*.com^"): skipped,
        // so the rule is not applied wider than written.
        if host.is_empty() || rest[host_end..].starts_with('*') {
            return false;
        }
        set.by_host.entry(host).or_default().push(rule);
        return true;
    }
    match rule_word(rest, start, end) {
        Some(word) => set.by_word.entry(word).or_default().push(rule),
        None => set.rest.push(rule),
    }
    true
}

impl Blocker {
    // Lists in the Adblock Plus syntax, one after the other.
    pub fn parse(text: &str) -> Blocker {
        let mut blocker = Blocker::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
                continue;
            }
            // Element hiding and scriptlets: not network rules.
            if ["##", "#?#", "#$#", "#%#", "#@#", "#@?#", "#@$#", "#@%#"]
                .iter()
                .any(|marker| line.contains(marker))
            {
                continue;
            }
            let added = match line.strip_prefix("@@") {
                Some(rule) => add_rule(&mut blocker.allow, rule),
                None => add_rule(&mut blocker.block, line),
            };
            if added {
                blocker.rules += 1;
            }
        }
        blocker
    }

    // Whether a load of `address` of `kind` is blocked. host_at is where
    // the host starts in the address, host the host. third_party is None
    // when the page that loads it is not known.
    pub fn blocks(
        &self,
        address: &str,
        host_at: usize,
        host: &str,
        kind: u32,
        third_party: Option<bool>,
    ) -> bool {
        let address = address.to_ascii_lowercase();
        let host = host.to_ascii_lowercase();
        let bytes = address.as_bytes();
        if host_at > bytes.len() {
            return false;
        }
        let words: Vec<&str> = address
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '%'))
            .filter(|word| word.len() >= 3)
            .collect();
        let hit = |set: &RuleSet| -> bool {
            // The host and each host it is under.
            let mut offset = 0;
            let mut suffix = host.as_str();
            loop {
                if let Some(rules) = set.by_host.get(suffix) {
                    if rules.iter().any(|rule| {
                        applies(rule, kind, third_party) && rule_matches(rule, bytes, Some(host_at + offset))
                    }) {
                        return true;
                    }
                }
                match suffix.find('.') {
                    Some(dot) => {
                        offset += dot + 1;
                        suffix = &suffix[dot + 1..];
                    }
                    None => break,
                }
            }
            for word in &words {
                if let Some(rules) = set.by_word.get(*word) {
                    if rules.iter().any(|rule| applies(rule, kind, third_party) && rule_matches(rule, bytes, None)) {
                        return true;
                    }
                }
            }
            set.rest
                .iter()
                .any(|rule| applies(rule, kind, third_party) && rule_matches(rule, bytes, None))
        };
        hit(&self.block) && !hit(&self.allow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANY: u32 = TYPE_SCRIPT;

    #[test]
    fn host_rules() {
        let blocker = Blocker::parse("||ads.example.com^\n||tracker.net/pixel\n");
        assert!(blocker.blocks("https://ads.example.com/x.js", 8, "ads.example.com", ANY, None));
        assert!(blocker.blocks("https://a.ads.example.com/x.js", 8, "a.ads.example.com", ANY, None));
        assert!(!blocker.blocks("https://bads.example.com/x.js", 8, "bads.example.com", ANY, None));
        assert!(blocker.blocks("https://tracker.net/pixel.gif", 8, "tracker.net", TYPE_IMAGE, None));
        assert!(!blocker.blocks("https://tracker.net/page", 8, "tracker.net", TYPE_IMAGE, None));
    }

    #[test]
    fn words_options_and_exceptions() {
        let blocker = Blocker::parse(
            "/banner/*/ad_\n&adtype=\n||cdn.net^$third-party,script\n@@||cdn.net/ok.js\n||x.com^$domain=y.com\nexample.org##.ad\n",
        );
        assert!(blocker.blocks("https://a.com/banner/1/ad_2.png", 8, "a.com", TYPE_IMAGE, None));
        assert!(blocker.blocks("https://a.com/q?x=1&adtype=3", 8, "a.com", TYPE_XHR, None));
        assert!(blocker.blocks("https://cdn.net/a.js", 8, "cdn.net", TYPE_SCRIPT, Some(true)));
        assert!(!blocker.blocks("https://cdn.net/a.js", 8, "cdn.net", TYPE_SCRIPT, Some(false)));
        assert!(!blocker.blocks("https://cdn.net/a.css", 8, "cdn.net", TYPE_STYLESHEET, Some(true)));
        assert!(!blocker.blocks("https://cdn.net/ok.js", 8, "cdn.net", TYPE_SCRIPT, Some(true)));
        // domain= is not understood: the rule is skipped.
        assert!(!blocker.blocks("https://x.com/a", 8, "x.com", ANY, Some(true)));
        assert_eq!(blocker.rules, 4);
    }

    #[test]
    fn options_with_values_are_left_out() {
        let blocker = Blocker::parse(
            "||ads.net^$script,domain=a.com|~b.com\n||cdn.org/x.js$script,redirect=noop.js\n/price$12.html\n||case.com/Ad$match-case\nexample.com#@#.ad\nexample.com#@?#.ad\n",
        );
        // Kept: only "/price$12.html", whose '$' is part of the pattern.
        assert_eq!(blocker.rules, 1);
        assert!(blocker.block.by_word.contains_key("price"));
        assert!(!blocker.blocks("https://ads.net/a.js", 8, "ads.net", TYPE_SCRIPT, Some(true)));
        assert!(!blocker.blocks("https://cdn.org/x.js", 8, "cdn.org", TYPE_SCRIPT, None));
        assert!(blocker.blocks("https://shop.com/price$12.html", 8, "shop.com", TYPE_OTHER, None));
        assert!(!blocker.blocks("https://shop.com/price12.html", 8, "shop.com", TYPE_OTHER, None));
        assert!(!blocker.blocks("https://case.com/Ad", 8, "case.com", TYPE_OTHER, None));

        // Other separator bytes taken literally in a pattern.
        let literal = Blocker::parse("/ad=banner&\n/x/(promo)\n/~track,\n");
        assert_eq!(literal.rules, 3);
        assert!(literal.blocks("https://a.com/ad=banner&b=1", 8, "a.com", TYPE_OTHER, None));
        assert!(!literal.blocks("https://a.com/ad=bannerx", 8, "a.com", TYPE_OTHER, None));
        assert!(literal.blocks("https://a.com/x/(promo)/1", 8, "a.com", TYPE_OTHER, None));
        assert!(literal.blocks("https://a.com/~track,1", 8, "a.com", TYPE_OTHER, None));

        // An empty option is ignored.
        let empty_option = Blocker::parse("||ads.org^$script,\n");
        assert_eq!(empty_option.rules, 1);
        assert!(empty_option.blocks("https://ads.org/a.js", 8, "ads.org", TYPE_SCRIPT, None));
        assert!(!empty_option.blocks("https://ads.org/a.png", 8, "ads.org", TYPE_IMAGE, None));
    }

    #[test]
    fn separator_and_anchors() {
        let blocker = Blocker::parse("|https://ad.\n.gif^\n");
        assert!(blocker.blocks("https://ad.foo.com/", 8, "ad.foo.com", ANY, None));
        assert!(!blocker.blocks("http://x.com/https://ad.", 7, "x.com", ANY, None));
        assert!(blocker.blocks("https://a.com/b.gif", 8, "a.com", TYPE_IMAGE, None));
        assert!(blocker.blocks("https://a.com/b.gif?x", 8, "a.com", TYPE_IMAGE, None));
        assert!(!blocker.blocks("https://a.com/b.gifx", 8, "a.com", TYPE_IMAGE, None));
    }
}
