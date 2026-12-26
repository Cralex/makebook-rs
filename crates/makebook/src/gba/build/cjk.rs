//! Makebook 4.92b's layout for Chinese, Japanese and Korean text (code
//! pages 932, 936, 949 and 950; 4.92b: 0x416160). Lines are filled a
//! character at a time, with no words: any character can end a line, Latin
//! letters included, and no hyphen is added. A few punctuation marks may
//! not start or end a line (kinsoku); for them Makebook moves a character
//! or two down to the next line.

use super::{tag_at, Error, Item, Layout};
use crate::Writing;

/// May not start a line: closing brackets and quotes, sentence marks,
/// small kana (4.92b: 0x416e80).
fn no_start(c: char) -> bool {
    matches!(
        c,
        '’' | '”' | '、' | '。' | '〉' | '》' | '」' | '』' | '】' | '〕'
            | 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ゎ'
            | 'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ' | 'ッ' | 'ャ' | 'ュ' | 'ョ' | 'ヮ' | 'ヵ' | 'ヶ'
            | '！' | '）' | '，' | '．' | '：' | '；' | '？' | '］' | '｝'
    )
}

/// May not end a line: opening brackets and quotes (4.92b: 0x417080).
fn no_end(c: char) -> bool {
    matches!(c, '‘' | '“' | '〈' | '《' | '「' | '『' | '【' | '〔' | '（' | '［' | '｛')
}

/// What the source reader gives.
#[derive(Clone, Debug, PartialEq)]
enum Token {
    Char(char),
    /// A run of this many newlines.
    Newlines(usize),
    Code(Item),
    End,
}

fn tokens(source: &str) -> Vec<Token> {
    let text = source.replace("\r\n", "\n");
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            let run = chars[i..].iter().take_while(|&&c| c == '\n').count();
            out.push(Token::Newlines(run));
            i += run;
            continue;
        }
        if c == '~' {
            if let Some((item, end)) = tag_at(&chars, i) {
                out.push(Token::Code(item));
                i = end;
                continue;
            }
        }
        out.push(Token::Char(c));
        i += 1;
    }
    out.push(Token::End);
    out
}

#[derive(Clone)]
enum Piece {
    Char(char),
    Code(Vec<u8>),
}

/// What a call of the line maker gives back.
enum Made {
    Line(Vec<Piece>),
    /// A marker, picture or the end of the text, read when the line was
    /// still empty.
    Code(Token),
}

struct State {
    /// The text runs to the end of the book.
    last: bool,
    tokens: Vec<Token>,
    at: usize,
    /// Newlines read but not yet acted on.
    pending: usize,
    /// The next line starts a paragraph (indented).
    new_paragraph: bool,
    /// Characters moved down by the line-break rules, in the order moved.
    carry: Vec<char>,
    carry_width: u32,
}

impl Layout<'_> {
    /// Lay out text the CJK way. `last`: the text runs to the end of the
    /// book (if not, more paragraphs follow in another writing).
    pub(super) fn cjk(&mut self, source: &str, newlines_per_paragraph: usize, last: bool) -> Result<(), Error> {
        let mut st = State {
            last,
            tokens: tokens(source),
            at: 0,
            pending: 0,
            new_paragraph: true,
            carry: Vec::new(),
            carry_width: 0,
        };
        let reduce = newlines_per_paragraph >= 2;
        let mut dropped = false;
        loop {
            match self.cjk_line(&mut st, reduce, &mut dropped)? {
                Made::Line(pieces) => {
                    let mut out = Vec::new();
                    for p in pieces {
                        match p {
                            Piece::Char(c) => self.glyphs.encode(c, &mut out)?,
                            Piece::Code(code) => out.extend(code),
                        }
                    }
                    self.lines.push(out);
                }
                Made::Code(Token::End) => break,
                Made::Code(Token::Code(Item::Picture(path))) => {
                    if self.gb {
                        if let Some(why) = self.gb_picture(&path)? {
                            for _ in 0..2 {
                                let blank = self.blank_line(true);
                                self.lines.push(blank);
                            }
                            let w = format!("{why}; left out as blank lines");
                            if !self.warnings.contains(&w) {
                                self.warnings.push(w);
                            }
                        }
                    } else {
                        self.picture(&path)?;
                    }
                }
                Made::Code(Token::Code(marker)) => {
                    // `~v`, `~c`, `~i`: they apply to the next line.
                    let line_no = self.lines.len() as u32;
                    self.emit_code(&marker, &mut Vec::new(), line_no);
                }
                Made::Code(_) => unreachable!("only codes and the end are returned"),
            }
        }
        let w = "links and songs are left out: the GB reader has none".to_owned();
        if dropped && !self.warnings.contains(&w) {
            self.warnings.push(w);
        }
        Ok(())
    }

    /// Makebook's line maker: fill one line, or return a marker read
    /// while the line was empty.
    fn cjk_line(&mut self, st: &mut State, reduce: bool, dropped: &mut bool) -> Result<Made, Error> {
        let mut line: Vec<Piece> = Vec::new();
        let mut width;
        if st.new_paragraph {
            st.new_paragraph = false;
            line.push(Piece::Code(vec![0x01, self.indent]));
            width = u32::from(self.indent);
        } else {
            width = 1;
        }
        line.extend(st.carry.drain(..).map(Piece::Char));
        width += std::mem::take(&mut st.carry_width);

        // Newlines beyond those that end a paragraph: empty lines. With
        // one newline a paragraph, each is an empty paragraph, indented.
        if reduce && st.pending >= 2 {
            st.pending = if st.pending == 2 { 0 } else { st.pending - 1 };
            st.new_paragraph = true;
            return Ok(Made::Line(Vec::new()));
        }
        if !reduce && st.pending > 0 {
            st.pending -= 1;
            st.new_paragraph = true;
            return Ok(Made::Line(line));
        }

        let limit = self.screen.width - 1;
        let korean = self.writing == Writing::Korean;
        loop {
            let token = st.tokens[st.at].clone();
            st.at += 1;
            match token {
                Token::Newlines(n) => {
                    st.pending += n;
                    if reduce && st.pending == 1 {
                        st.pending = 0;
                        continue;
                    }
                    st.pending = if reduce && st.pending == 2 { 0 } else { st.pending - 1 };
                    st.new_paragraph = true;
                    return Ok(Made::Line(line));
                }
                Token::End | Token::Code(Item::Volume | Item::NoIndent | Item::Index | Item::Picture(_)) => {
                    // At the end of the book, a line with only the indent
                    // is still written (after a final newline); where
                    // another writing takes over, it isn't.
                    let only_codes = !line.iter().any(|p| matches!(p, Piece::Char(_)));
                    if line.is_empty() || token == Token::End && !st.last && only_codes {
                        return Ok(Made::Code(token));
                    }
                    // The line ends first; the code is read again.
                    self.cjk_break(st, &mut line, &mut width, None);
                    st.at -= 1;
                    return Ok(Made::Line(line));
                }
                Token::Code(item) => {
                    if self.gb {
                        *dropped = true;
                        continue;
                    }
                    let mut code = Vec::new();
                    let line_no = self.lines.len() as u32;
                    self.emit_code(&item, &mut code, line_no);
                    if !code.is_empty() {
                        line.push(Piece::Code(code));
                    }
                }
                Token::Char(c @ (' ' | '\u{3000}')) => {
                    // Spaces fit whatever the width. Korean keeps each one;
                    // otherwise a run of them is one ideographic space.
                    let c = if korean {
                        c
                    } else {
                        while matches!(st.tokens[st.at], Token::Char(' ' | '\u{3000}')) {
                            st.at += 1;
                        }
                        '\u{3000}'
                    };
                    line.push(Piece::Char(c));
                    width += self.width(c);
                }
                Token::Char(c) => {
                    let w = self.width(c);
                    if width + w >= limit {
                        self.cjk_break(st, &mut line, &mut width, Some(c));
                        st.at -= 1;
                        return Ok(Made::Line(line));
                    }
                    line.push(Piece::Char(c));
                    width += w;
                }
            }
        }
    }

    /// The line-break rules (4.92b: 0x416050), where `next` would have
    /// started the next line: a last character that may not end a line
    /// moves down; and if `next` may not start one, so does the character
    /// then last. Moved characters go to the next line in the order moved.
    fn cjk_break(&self, st: &mut State, line: &mut Vec<Piece>, width: &mut u32, next: Option<char>) {
        let mut move_last = |line: &mut Vec<Piece>| {
            if let Some(Piece::Char(c)) = line.last().cloned() {
                line.pop();
                let w = self.width(c);
                *width -= w;
                st.carry.push(c);
                st.carry_width += w;
            }
        };
        if matches!(line.last(), Some(Piece::Char(c)) if no_end(*c)) {
            move_last(line);
        }
        if next.is_some_and(no_start) {
            move_last(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{lay_out, GBA_SCREEN};
    use crate::font::Font;
    use crate::Writing::{self, Japanese, Korean};

    /// Lines of `text` laid out as `writing`, each as text: a glyph
    /// `80 nn` shown as the character it was made from, `01 x` as `|x|`.
    fn lines(text: &str, writing: Writing) -> Vec<String> {
        lines_with(text, writing, false)
    }

    /// As `lines`, with the writing chosen paragraph by paragraph if
    /// `mixed`.
    fn lines_with(text: &str, writing: Writing, mixed: bool) -> Vec<String> {
        let mut font = Font::new("test", 12);
        for (i, g) in font.glyphs.iter_mut().enumerate() {
            g.width = if i < 0x80 { 6 } else { 13 };
            g.rows[0] = 1;
        }
        let typesetting = crate::Typesetting { mixed_writing: mixed, ..Default::default() };
        let layout = lay_out(&font, text, 2, 13, std::path::Path::new("."), GBA_SCREEN, false, false, writing, &typesetting, Default::default()).unwrap();
        layout
            .lines
            .iter()
            .map(|l| {
                let mut s = String::new();
                let mut i = 0;
                while i < l.len() {
                    match l[i] {
                        0x01 => s += &format!("|{}|", l[i + 1]),
                        0x80 => s.push(layout.glyphs.extra.get(usize::from(l[i + 1])).copied().unwrap_or('?')),
                        b => s.push(char::from(b)),
                    }
                    i += if matches!(l[i], 0x01 | 0x80) { 2 } else { 1 };
                }
                s
            })
            .collect()
    }

    #[test]
    fn breaks_by_character_with_kinsoku() {
        // An indented line holds 17 characters (13 + 17 × 13 < 239). "。"
        // may not start a line, so "い" goes down with it.
        let a16 = "あ".repeat(16);
        assert_eq!(lines(&format!("{a16}い。"), Japanese), [format!("|13|{a16}"), "い。".into()]);
        // "「" may not end a line.
        assert_eq!(lines(&format!("{a16}「い"), Japanese), [format!("|13|{a16}"), "「い".into()]);
        // Latin words break anywhere, without a hyphen.
        let l = lines(&"x".repeat(50), Japanese);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0], format!("|13|{}", "x".repeat(37)));
    }

    #[test]
    fn spaces_newlines_and_markers() {
        // Spaces become one ideographic space (Korean keeps them); a single
        // newline is nothing; extra newlines are empty lines.
        assert_eq!(lines("あ  い\nう\n\n\nえ", Japanese), ["|13|あ\u{3000}いう", "", "|13|え"]);
        assert_eq!(lines("가  나", Korean), ["|13|가  나"]);
        // A marker at a paragraph's start leaves the indent on a line of
        // its own; the text after it isn't indented.
        assert_eq!(lines("~cあ", Japanese), ["|13|", "あ"]);
    }

    #[test]
    fn mixed_writing_by_paragraph() {
        let text = "あい\n\nHello there\n\n~c12\n\nうえ\n";
        // One writing for the book: Latin letters broken like kana.
        assert_eq!(lines_with(text, Japanese, false), ["|13|あい", "|13|Hello\u{3000}there", "|13|", "12", "|13|うえ"]);
        // Mixed: the English paragraph is laid out as English (closing
        // space), and the run of Japanese before it doesn't end with an
        // indent-only line; "12" has no letters and stays Japanese.
        assert_eq!(lines_with(text, Japanese, true), ["|13|あい", "|13|Hello there ", "|13|", "12", "|13|うえ"]);
        // Hebrew in an English book is right to left.
        let l = lines_with("One two.\n\nאבג דה.\n\nThree.", Writing::Western, true);
        assert_eq!(l[0], "|13|One two. ");
        assert!(l[1].starts_with('|') && l[1].ends_with("גבא"), "{}", l[1]);
        assert_eq!(l[2], lines_with("Three.", Writing::Western, false)[0]);
    }
}
