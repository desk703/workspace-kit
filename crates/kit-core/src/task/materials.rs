//! Check visible inline links without applying the stricter rules for extracting
//! task facts. Only fences and HTML comments can hide text on subsequent lines.

enum Block {
    Text,
    Comment,
    Fence(char, usize),
}

pub(super) fn visit<'a>(body: &'a str, mut emit: impl FnMut(&'a str)) {
    let mut block = Block::Text;
    for line in body.lines() {
        let text = line.trim_start_matches(' ');
        let indented = line.len() - text.len() >= 4 || text.starts_with('\t');
        match block {
            Block::Fence(mark, width) => {
                let end = text.trim_end_matches([' ', '\t']);
                if !indented && end.len() >= width && end.trim_start_matches(mark).is_empty() {
                    block = Block::Text;
                }
                continue;
            }
            Block::Comment => {}
            Block::Text if indented || text.starts_with('>') => continue,
            Block::Text => {
                if let Some(mark @ ('`' | '~')) = text.chars().next() {
                    let tail = text.trim_start_matches(mark);
                    let width = text.len() - tail.len();
                    if width >= 3 && (mark == '~' || !tail.contains('`')) {
                        block = Block::Fence(mark, width);
                        continue;
                    }
                }
            }
        }
        block = inline(text, block, &mut emit);
    }
}

// Only ASCII delimiters are sliced by byte. Never concatenate text across
// hidden spans or carry an unfinished label into another line.
fn inline<'a>(mut text: &'a str, mut block: Block, emit: &mut impl FnMut(&'a str)) -> Block {
    let mut label = false;
    let mut destinations = Destinations::default();
    loop {
        if matches!(block, Block::Comment) {
            let Some((_, rest)) = text.split_once("-->") else {
                return Block::Comment;
            };
            text = rest;
            block = Block::Text;
        }
        let Some(at) = text.find(['\\', '`', '<', '[', ']']) else {
            return Block::Text;
        };
        let token = &text[at..];
        text = &token[1..];
        match token.as_bytes()[0] {
            b'\\' if text.starts_with(|ch: char| ch.is_ascii_punctuation()) => {
                text = &text[1..];
            }
            b'`' => text = after_code(token),
            b'<' if token.starts_with("<!--") => {
                block = Block::Comment;
                text = &token[4..];
            }
            b'[' => label = true,
            b']' => {
                if label && let Some(rest) = text.strip_prefix('(') {
                    text = rest;
                    if let Some(path) = destinations.take(&mut text) {
                        emit(path);
                    }
                }
                label = false;
            }
            _ => {}
        }
    }
}

// Backslashes are literal inside code. A run must match the opening width.
fn after_code(start: &str) -> &str {
    let mut text = start.trim_start_matches('`');
    let width = start.len() - text.len();
    while let Some(at) = text.find('`') {
        let run = &text[at..];
        text = run.trim_start_matches('`');
        if run.len() - text.len() == width {
            return text;
        }
    }
    ""
}

// Keep complete destinations intact, including brackets and balanced parentheses
// in filenames and URLs. Only an incomplete destination needs another look.
#[derive(Default)]
struct Destinations {
    unclosed: Vec<u8>,
}

fn boundary(b: u8) -> bool {
    b.is_ascii_whitespace() || matches!(b, b'<' | b'`' | b'\\')
}

impl Destinations {
    fn take<'a>(&mut self, text: &mut &'a str) -> Option<&'a str> {
        let input = *text;
        // Index from the end of the line, by bytes following the opening '('.
        let offset = input.len();
        if self
            .unclosed
            .get(offset / 8)
            .is_some_and(|bits| bits & (1 << (offset % 8)) != 0)
        {
            return None;
        }

        let mut nested = 0usize;
        for (at, b) in input.bytes().enumerate() {
            match b {
                b'(' => nested += 1,
                b')' if nested == 0 => {
                    *text = &input[at + 1..];
                    return material(&input[..at]);
                }
                b')' => nested -= 1,
                _ if boundary(b) => break,
                _ => {}
            }
        }
        // Leave the cursor just after the failed opener. Another link may
        // follow without whitespace. Mark all remaining unmatched openers
        // once, so even a long chain of broken links takes linear time.
        if self.unclosed.is_empty() {
            self.mark_unclosed(input);
        }
        None
    }

    // One bit per remaining byte, at most 2 MiB for a 16 MiB card. Count
    // available closing parentheses backwards within each literal run.
    fn mark_unclosed(&mut self, text: &str) {
        self.unclosed.resize(text.len().div_ceil(8), 0);
        let mut closers = 0usize;
        for (offset, b) in text.bytes().rev().enumerate() {
            match b {
                b')' => closers += 1,
                b'(' if closers > 0 => closers -= 1,
                b'(' => self.unclosed[offset / 8] |= 1 << (offset % 8),
                _ if boundary(b) => closers = 0,
                _ => {}
            }
        }
    }
}

fn material(target: &str) -> Option<&str> {
    let target = target.strip_prefix("./").unwrap_or(target);
    let path = target.split('#').next()?;
    let (area, _) = path.split_once('/')?;
    if !matches!(area, "docs" | "test" | "local" | "output")
        || path.contains(['?', ':', '\0'])
        || path.split('/').any(|name| matches!(name, "" | "." | ".."))
    {
        return None;
    }
    Some(path)
}
