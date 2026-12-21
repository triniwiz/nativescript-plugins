use std::borrow::Cow;

/// Makes the still-streaming tail render as if its open constructs were already closed.
pub fn repair(tail: &str) -> Cow<'_, str> {
    if tail.is_empty() {
        return Cow::Borrowed(tail);
    }
    let (body, partial) = match tail.rfind('\n') {
        Some(i) => tail.split_at(i + 1),
        None => ("", tail),
    };

    if let Some(fence) = open_fence(body) {
        let p = partial.trim_start();
        if !partial.is_empty() && !p.is_empty() && p.bytes().all(|b| b == fence || b == b' ') {
            return Cow::Owned(body.to_string());
        }
        return Cow::Borrowed(tail);
    }

    let mut out: Option<String> = None;
    let mut text: &str = tail;

    if is_marker_only(partial) {
        if is_delimiter_prefix(partial)
            && last_line(body).is_some_and(is_pipe_row)
            && is_lone_header(body)
        {
            let cols = cells(last_line(body).unwrap());
            let mut s = body.to_string();
            push_delimiter(&mut s, cols);
            return Cow::Owned(s);
        }
        text = body;
        out = Some(body.to_string());
    } else if partial.is_empty() && is_lone_header(body) {
        let mut s = body.to_string();
        push_delimiter(&mut s, cells(last_line(body).unwrap()));
        return Cow::Owned(s);
    }

    let para_start = last_paragraph_start(text);
    let fixed = repair_inline(&text[para_start..]);
    if let Cow::Owned(p) = fixed {
        let mut s = String::with_capacity(para_start + p.len());
        s.push_str(&text[..para_start]);
        s.push_str(&p);
        return Cow::Owned(s);
    }
    match out {
        Some(s) => Cow::Owned(s),
        None => Cow::Borrowed(tail),
    }
}

fn open_fence(body: &str) -> Option<u8> {
    let mut open: Option<(u8, usize)> = None;
    for line in body.lines() {
        let t = line.trim_start_matches(' ');
        if line.len() - t.len() > 3 {
            continue;
        }
        let b = t.as_bytes();
        let Some(&c) = b.first() else { continue };
        if c != b'`' && c != b'~' {
            continue;
        }
        let n = b.iter().take_while(|&&x| x == c).count();
        if n < 3 {
            continue;
        }
        match open {
            None => {
                if c == b'`' && t[n..].contains('`') {
                    continue;
                }
                open = Some((c, n));
            }
            Some((oc, on)) => {
                if c == oc && n >= on && t[n..].trim().is_empty() {
                    open = None;
                }
            }
        }
    }
    open.map(|(c, _)| c)
}

fn is_marker_only(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    if t.bytes().all(|b| b"-=*_+#>`~|: ".contains(&b)) {
        return true;
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && digits <= 9 && matches!(&t[digits..], "" | "." | ")")
}

fn is_delimiter_prefix(line: &str) -> bool {
    let t = line.trim();
    t.contains('-') && t.bytes().all(|b| b"|:- ".contains(&b))
}

fn last_line(body: &str) -> Option<&str> {
    body.strip_suffix('\n').map(|b| match b.rfind('\n') {
        Some(i) => &b[i + 1..],
        None => b,
    })
}

fn is_pipe_row(line: &str) -> bool {
    let t = line.trim();
    t.len() > 1 && t.starts_with('|') && t.ends_with('|')
}

fn is_lone_header(body: &str) -> bool {
    let trimmed = body.trim_start_matches('\n');
    trimmed.ends_with('\n') && trimmed.matches('\n').count() == 1 && is_pipe_row(trimmed.trim_end())
}

fn cells(row: &str) -> usize {
    let t = row.trim().trim_start_matches('|').trim_end_matches('|');
    t.split('|').count().max(1)
}

fn push_delimiter(s: &mut String, cols: usize) {
    s.push('|');
    for _ in 0..cols {
        s.push_str(" --- |");
    }
    s.push('\n');
}

fn last_paragraph_start(text: &str) -> usize {
    let b = text.as_bytes();
    let mut end = b.len();
    while let Some(i) = memchr::memrchr(b'\n', &b[..end]) {
        let line = &text[i + 1..end];
        if line.trim().is_empty() && end != b.len() {
            return end.min(b.len());
        }
        end = i;
    }
    0
}

#[derive(Clone, Copy)]
struct Delim {
    c: u8,
    len: usize,
    pos: usize,
}

fn is_punct(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace()))
}

fn is_space(c: Option<char>) -> bool {
    c.is_none_or(char::is_whitespace)
}

fn repair_inline(p: &str) -> Cow<'_, str> {
    let b = p.as_bytes();
    let mut i = 0;
    let mut stack: Vec<Delim> = Vec::new();
    let mut bracket: Option<usize> = None;
    let mut open_code: Option<usize> = None;
    let mut line_start = true;

    while i < b.len() {
        let c = b[i];
        match c {
            b'\\' => {
                i += 2;
                line_start = false;
                continue;
            }
            b'\n' => {
                line_start = true;
                i += 1;
                continue;
            }
            b'`' => {
                let n = run(b, i, c);
                match find_run(b, i + n, b'`', n) {
                    Some(close) => i = close + n,
                    None => {
                        open_code = Some(n);
                        break;
                    }
                }
                line_start = false;
                continue;
            }
            b'[' => {
                bracket = Some(i);
            }
            b']' => {
                if let Some(s) = bracket {
                    if b.get(i + 1) == Some(&b'(') {
                        match memchr::memchr(b')', &b[i..]) {
                            Some(close) => {
                                stack.retain(|d| d.pos < s);
                                bracket = None;
                                i += close + 1;
                                line_start = false;
                                continue;
                            }
                            None => {
                                let image = s > 0 && b[s - 1] == b'!';
                                let mut out = String::with_capacity(p.len());
                                out.push_str(&p[..if image { s - 1 } else { s }]);
                                if !image {
                                    out.push_str(&p[s + 1..i]);
                                }
                                return Cow::Owned(close_emphasis(out, &stack, None));
                            }
                        }
                    }
                    bracket = None;
                }
            }
            b'*' | b'_' | b'~' => {
                let n = run(b, i, c);
                let prev = p[..i].chars().next_back();
                let next = p[i + n..].chars().next();
                if i + n == b.len() && is_space(prev) && open_code.is_none() {
                    let kept = p[..i].trim_end();
                    return Cow::Owned(close_emphasis(kept.to_string(), &stack, None));
                }
                if line_start && c == b'*' && next == Some(' ') {
                    i += n;
                    line_start = false;
                    continue;
                }
                let left = !is_space(next) && (!is_punct(next) || is_space(prev) || is_punct(prev));
                let right =
                    !is_space(prev) && (!is_punct(prev) || is_space(next) || is_punct(next));
                let (can_open, can_close) = if c == b'_' {
                    (
                        left && (!right || is_punct(prev)),
                        right && (!left || is_punct(next)),
                    )
                } else {
                    (left, right)
                };
                if can_close && let Some(k) = stack.iter().rposition(|d| d.c == c) {
                    stack.truncate(k);
                } else if can_open && !(left && right && c == b'*') && !(c == b'~' && n < 2) {
                    stack.push(Delim {
                        c,
                        len: n.min(3),
                        pos: i,
                    });
                }
                i += n;
                line_start = false;
                continue;
            }
            _ => {}
        }
        if !c.is_ascii_whitespace() {
            line_start = false;
        }
        i += 1;
    }

    if let Some(s) = bracket
        && open_code.is_none()
    {
        let image = s > 0 && b[s - 1] == b'!';
        let mut out = String::with_capacity(p.len());
        if image {
            out.push_str(&p[..s - 1]);
        } else {
            out.push_str(&p[..s]);
            out.push_str(&p[s + 1..]);
        }
        return Cow::Owned(close_emphasis(out, &stack, None));
    }
    if open_code.is_none() && stack.is_empty() {
        return Cow::Borrowed(p);
    }
    Cow::Owned(close_emphasis(p.to_string(), &stack, open_code))
}

fn close_emphasis(mut out: String, stack: &[Delim], open_code: Option<usize>) -> String {
    if let Some(n) = open_code {
        for _ in 0..n {
            out.push('`');
        }
    }
    let mut stack = stack.to_vec();
    while let Some(d) = stack.last() {
        if d.pos + d.len <= out.len()
            && out[d.pos + d.len..].trim().is_empty()
            && open_code.is_none()
        {
            out.truncate(d.pos);
            let trimmed = out.trim_end().len();
            out.truncate(trimmed);
            stack.pop();
        } else {
            break;
        }
    }
    let trailing = out.len() - out.trim_end().len();
    let ws: String = out[out.len() - trailing..].to_string();
    out.truncate(out.len() - trailing);
    for d in stack.iter().rev() {
        for _ in 0..d.len {
            out.push(d.c as char);
        }
    }
    out.push_str(&ws);
    out
}

#[inline]
fn run(b: &[u8], i: usize, c: u8) -> usize {
    b[i..].iter().take_while(|&&x| x == c).count()
}

fn find_run(b: &[u8], mut from: usize, c: u8, n: usize) -> Option<usize> {
    while let Some(off) = memchr::memchr(c, &b[from..]) {
        let s = from + off;
        let len = run(b, s, c);
        if len == n {
            return Some(s);
        }
        from = s + len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::repair;

    #[track_caller]
    fn r(s: &str) -> String {
        repair(s).into_owned()
    }

    #[test]
    fn closes_emphasis() {
        assert_eq!(r("hello **wor"), "hello **wor**");
        assert_eq!(r("a *b* and _c"), "a *b* and _c_");
        assert_eq!(r("**bold *both"), "**bold *both***");
        assert_eq!(r("~~gone"), "~~gone~~");
    }

    #[test]
    fn drops_dangling_opener() {
        assert_eq!(r("hello **"), "hello");
    }

    #[test]
    fn leaves_non_emphasis_alone() {
        assert_eq!(r("5 * 3 = 15"), "5 * 3 = 15");
        assert_eq!(r("snake_case_name"), "snake_case_name");
        assert_eq!(r("about ~5 min"), "about ~5 min");
        assert_eq!(r("2*3"), "2*3");
    }

    #[test]
    fn closes_code_span() {
        assert_eq!(r("run `cargo bu"), "run `cargo bu`");
        assert_eq!(r("**see `x"), "**see `x`**");
        assert_eq!(r("`a` and *b"), "`a` and *b*");
        assert_eq!(r("`*` star"), "`*` star");
    }

    #[test]
    fn hides_partial_links() {
        assert_eq!(r("see [the docs](https://exa"), "see the docs");
        assert_eq!(r("see [the do"), "see the do");
        assert_eq!(r("img ![alt](http"), "img ");
        assert_eq!(r("[a](b) done"), "[a](b) done");
    }

    #[test]
    fn holds_ambiguous_last_line() {
        assert_eq!(r("Title\n-"), "Title\n");
        assert_eq!(r("para\n\n1"), "para\n\n");
        assert_eq!(r("para\n- item"), "para\n- item");
    }

    #[test]
    fn completes_table_header() {
        assert_eq!(r("| a | b |\n| --- | -"), "| a | b |\n| --- | --- |\n");
        assert_eq!(r("| a | b |\n"), "| a | b |\n| --- | --- |\n");
    }

    #[test]
    fn open_fence_untouched() {
        assert_eq!(r("```rust\nlet x = **a"), "```rust\nlet x = **a");
        assert_eq!(r("```rust\nlet x = 1;\n``"), "```rust\nlet x = 1;\n");
    }

    #[test]
    fn only_last_paragraph() {
        assert_eq!(r("**a**\n\nnext *b"), "**a**\n\nnext *b*");
    }
}
