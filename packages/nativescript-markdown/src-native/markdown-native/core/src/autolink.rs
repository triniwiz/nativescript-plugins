//! GFM extended autolinks (www., http(s)://, ftp://, emails) over plain text runs.

use crate::model::*;
use crate::walk::split_insert_run;

const BLOCKING: u32 = style::LINK
    | style::CODE
    | style::MATH
    | style::MATH_DISPLAY
    | style::IMAGE
    | style::FOOTNOTE_REF;

pub fn mark(c: &mut Content) {
    let b = c.text.as_bytes();
    let has = memchr::memmem::find(b, b"://").is_some()
        || memchr::memmem::find(b, b"www.").is_some()
        || memchr::memchr(b'@', b).is_some();
    if !has {
        return;
    }
    let mut found: Vec<(usize, usize, String)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let boundary =
            i == 0 || matches!(b[i - 1], b' ' | b'\t' | b'\n' | b'*' | b'_' | b'~' | b'(');
        if boundary
            && !blocked(c, i)
            && let Some((e, url)) = url_at(b, i)
        {
            found.push((i, e, url));
            i = e;
            continue;
        }
        if b[i] == b'@'
            && let Some((s, e)) = email_around(b, i)
            && !blocked(c, s)
            && found.last().is_none_or(|f| f.1 <= s)
        {
            found.push((s, e, format!("mailto:{}", &c.text[s..e])));
            i = e;
            continue;
        }
        i += 1;
    }
    for (s, e, url) in found {
        let idx = c.links.len() as u32;
        c.links.push(LinkTarget {
            url,
            title: String::new(),
        });
        split_insert_run(
            &mut c.runs,
            Run {
                start: s as u32,
                end: e as u32,
                style: style::LINK,
                payload: idx,
            },
        );
    }
}

fn blocked(c: &Content, at: usize) -> bool {
    let at = at as u32;
    c.runs
        .iter()
        .any(|r| r.start <= at && at < r.end && r.style & BLOCKING != 0)
}

fn url_at(b: &[u8], i: usize) -> Option<(usize, String)> {
    let rest = &b[i..];
    let (scheme_len, prefix) = if rest.starts_with(b"https://") {
        (8, "")
    } else if rest.starts_with(b"http://") {
        (7, "")
    } else if rest.starts_with(b"ftp://") {
        (6, "")
    } else if rest.len() > 4 && rest[..4].eq_ignore_ascii_case(b"www.") {
        (0, "http://")
    } else {
        return None;
    };
    let d = i + scheme_len;
    let dend = domain_end(b, d)?;
    let mut e = dend;
    while e < b.len() && !b[e].is_ascii_whitespace() && b[e] != b'<' {
        e += 1;
    }
    e = trim_trailing(b, i, dend, e);
    let text = std::str::from_utf8(&b[i..e]).ok()?;
    Some((e, format!("{prefix}{text}")))
}

fn domain_end(b: &[u8], d: usize) -> Option<usize> {
    let mut e = d;
    let mut segs: Vec<(usize, usize)> = Vec::new();
    let mut seg_start = d;
    while e < b.len()
        && (b[e].is_ascii_alphanumeric() || matches!(b[e], b'-' | b'_' | b'.') || b[e] >= 0x80)
    {
        if b[e] == b'.' {
            segs.push((seg_start, e));
            seg_start = e + 1;
        }
        e += 1;
    }
    if seg_start < e {
        segs.push((seg_start, e));
    }
    if segs.len() < 2 && !(e > d && b[d..e].starts_with(b"localhost")) {
        return None;
    }
    for &(s, t) in segs.iter().rev().take(2) {
        if b[s..t].contains(&b'_') {
            return None;
        }
    }
    if e == d { None } else { Some(e) }
}

fn trim_trailing(b: &[u8], start: usize, min: usize, mut e: usize) -> usize {
    loop {
        if e <= min {
            return e;
        }
        let c = b[e - 1];
        if matches!(
            c,
            b'?' | b'!' | b'.' | b',' | b':' | b'*' | b'_' | b'~' | b'\'' | b'"'
        ) {
            e -= 1;
        } else if c == b')' {
            let open = b[start..e].iter().filter(|&&x| x == b'(').count();
            let close = b[start..e].iter().filter(|&&x| x == b')').count();
            if close > open {
                e -= 1;
            } else {
                return e;
            }
        } else if c == b';' {
            let mut k = e - 1;
            while k > min && b[k - 1].is_ascii_alphanumeric() {
                k -= 1;
            }
            if k > min && b[k - 1] == b'&' {
                e = k - 1;
            } else {
                return e;
            }
        } else {
            return e;
        }
    }
}

fn email_around(b: &[u8], at: usize) -> Option<(usize, usize)> {
    let mut s = at;
    while s > 0
        && (b[s - 1].is_ascii_alphanumeric() || matches!(b[s - 1], b'.' | b'-' | b'_' | b'+'))
    {
        s -= 1;
    }
    if s == at {
        return None;
    }
    let mut e = at + 1;
    let mut dots = 0;
    while e < b.len() && (b[e].is_ascii_alphanumeric() || matches!(b[e], b'.' | b'-' | b'_')) {
        if b[e] == b'.' {
            dots += 1;
        }
        e += 1;
    }
    while e > at + 1 && b[e - 1] == b'.' {
        e -= 1;
        dots -= 1;
    }
    if dots == 0 || matches!(b[e - 1], b'-' | b'_') {
        return None;
    }
    Some((s, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(t: &str) -> Vec<(String, String)> {
        let mut c = Content {
            text: t.to_string(),
            ..Default::default()
        };
        mark(&mut c);
        c.runs
            .iter()
            .filter(|r| r.style & style::LINK != 0)
            .map(|r| {
                (
                    t[r.start as usize..r.end as usize].to_string(),
                    c.links[r.payload as usize].url.clone(),
                )
            })
            .collect()
    }

    #[test]
    fn finds_gfm_autolinks() {
        assert_eq!(
            links("see www.example.com/a."),
            vec![(
                "www.example.com/a".into(),
                "http://www.example.com/a".into()
            )]
        );
        assert_eq!(
            links("(https://x.org/a_(b))"),
            vec![("https://x.org/a_(b)".into(), "https://x.org/a_(b)".into())]
        );
        assert_eq!(
            links("go https://a.b/c?q=1&amp; now"),
            vec![("https://a.b/c?q=1".into(), "https://a.b/c?q=1".into())]
        );
        assert_eq!(
            links("mail me@ex.com."),
            vec![("me@ex.com".into(), "mailto:me@ex.com".into())]
        );
        assert!(links("not a link: foo.bar and a@b").is_empty());
        assert!(links("www.a_b.c_d").is_empty());
    }
}
