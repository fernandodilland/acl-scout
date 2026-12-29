//! The pattern language of ACL rules: `*`, `?` and `\` as an escape.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Token {
    Literal(u8),
    /// Any single byte.
    One,
    /// Any number of bytes.
    Any,
}

/// Reads a pattern as this crate writes them. Character classes such as `[ab]`
/// are never written, so an unescaped bracket stands for itself.
pub(crate) fn tokens(pattern: &str) -> Vec<Token> {
    let mut bytes = pattern.bytes();
    let mut tokens = Vec::with_capacity(pattern.len());
    while let Some(byte) = bytes.next() {
        tokens.push(match byte {
            b'*' => Token::Any,
            b'?' => Token::One,
            b'\\' => Token::Literal(bytes.next().unwrap_or(b'\\')),
            byte => Token::Literal(byte),
        });
    }
    tokens
}

/// The tokens of a text that contains no wildcards.
pub(crate) fn literal(text: &[u8]) -> Vec<Token> {
    text.iter().copied().map(Token::Literal).collect()
}

/// Writes text so that it only matches itself.
///
/// Rules are separated by spaces and stored as text, so bytes that would break
/// them are replaced by `?`, which matches any single byte.
pub(crate) fn escape(text: &[u8], out: &mut String) {
    for byte in text {
        match byte {
            b'*' | b'?' | b'[' | b']' | b'\\' => out.extend(['\\', char::from(*byte)]),
            b'!'..=b'~' => out.push(char::from(*byte)),
            _ => out.push('?'),
        }
    }
}

/// Whether everything that `narrow` matches is also matched by `wide`.
///
/// May say no when the answer is yes, but never the reverse.
pub(crate) fn covers(wide: &[Token], narrow: &[Token]) -> bool {
    // The classic wildcard match with a single point to backtrack to. A `*` in
    // `narrow` can only be absorbed by a `*` in `wide`.
    let (mut w, mut n) = (0, 0);
    let mut retry = None;
    while n < narrow.len() {
        match (wide.get(w), narrow[n]) {
            (Some(Token::Any), _) => {
                retry = Some((w, n));
                w += 1;
            }
            (Some(Token::One), Token::One | Token::Literal(_)) => (w, n) = (w + 1, n + 1),
            (Some(a), b) if *a == b => (w, n) = (w + 1, n + 1),
            _ => {
                let Some((star, from)) = retry else {
                    return false;
                };
                retry = Some((star, from + 1));
                (w, n) = (star + 1, from + 1);
            }
        }
    }
    wide[w..].iter().all(|t| *t == Token::Any)
}

#[cfg(test)]
mod tests {
    use super::{covers, escape, literal, tokens};

    #[test]
    fn matches_like_the_server() {
        let matches =
            |pattern: &str, text: &str| covers(&tokens(pattern), &literal(text.as_bytes()));
        assert!(matches("a:*", "a:"));
        assert!(matches("a:*:z", "a:b:z:c:z"));
        assert!(!matches("a:*:z", "a:b:z:c"));
        assert!(matches("a?c", "abc"));
        assert!(!matches("a?c", "ac"));
        assert!(matches(r"a\*", "a*"));
        assert!(!matches(r"a\*", "ab"));
    }

    #[test]
    fn compares_patterns_with_each_other() {
        let covers = |wide: &str, narrow: &str| covers(&tokens(wide), &tokens(narrow));
        assert!(covers("a:*", "a:*:b"));
        assert!(covers("*", "a?"));
        assert!(!covers("a:*:b", "a:*"));
        assert!(!covers("a?", "a*"));
        assert!(!covers("ab", "a?"));
    }

    #[test]
    fn escaping_keeps_rules_in_one_piece() {
        let mut out = String::new();
        escape("a *[b]\n\u{f1}".as_bytes(), &mut out);
        assert_eq!(out, r"a?\*\[b\]???");
    }
}
