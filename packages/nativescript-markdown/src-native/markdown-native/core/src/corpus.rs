//! Deterministic AI-chat-shaped markdown for benchmarks and tests.

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const WORDS: &[&str] = &[
    "the",
    "model",
    "returns",
    "a",
    "stream",
    "of",
    "tokens",
    "which",
    "we",
    "render",
    "natively",
    "on",
    "every",
    "frame",
    "without",
    "touching",
    "JavaScript",
    "layout",
    "is",
    "cached",
    "per",
    "block",
    "so",
    "scrolling",
    "stays",
    "smooth",
    "even",
    "when",
    "conversation",
    "grows",
    "large",
    "this",
    "approach",
    "keeps",
    "memory",
    "bounded",
    "and",
    "latency",
    "low",
    "async",
    "request",
    "response",
    "server",
    "client",
    "value",
    "function",
];
const EMOJI: &[&str] = &["🚀", "✅", "⚠️", "💡", "🔥", "👍", "🙂", "📦", "🧪", "✨"];
const LANGS: &[&str] = &["rust", "ts", "python", "kotlin", "swift", ""];

fn sentence(r: &mut Rng, out: &mut String) {
    let n = 6 + r.below(14);
    for i in 0..n {
        if i > 0 {
            out.push(' ');
        }
        let w = r.pick(WORDS);
        match r.below(40) {
            0 => {
                out.push_str("**");
                out.push_str(w);
                out.push_str("**");
            }
            1 => {
                out.push('*');
                out.push_str(w);
                out.push('*');
            }
            2 => {
                out.push('`');
                out.push_str(w);
                out.push_str("()`");
            }
            3 => {
                out.push('[');
                out.push_str(w);
                out.push_str("](https://example.com/");
                out.push_str(w);
                out.push(')');
            }
            4 => out.push_str(r.pick(EMOJI)),
            5 => {
                out.push_str("$x^");
                out.push_str(&r.below(9).to_string());
                out.push('$');
            }
            6 => out.push_str("[^1]"),
            _ => out.push_str(w),
        }
    }
    out.push_str(". ");
}

fn paragraph(r: &mut Rng, out: &mut String) {
    for _ in 0..1 + r.below(4) {
        sentence(r, out);
    }
    out.push_str("\n\n");
}

fn code(r: &mut Rng, out: &mut String) {
    out.push_str("```");
    out.push_str(r.pick(LANGS));
    out.push('\n');
    for i in 0..4 + r.below(40) {
        let indent = (i % 4) * 4;
        for _ in 0..indent {
            out.push(' ');
        }
        out.push_str("let ");
        out.push_str(r.pick(WORDS));
        out.push_str(" = ");
        out.push_str(r.pick(WORDS));
        out.push('(');
        out.push_str(&r.below(1000).to_string());
        out.push_str(");\n");
    }
    out.push_str("```\n\n");
}

fn list(r: &mut Rng, out: &mut String) {
    let ordered = r.below(2) == 0;
    let task = !ordered && r.below(4) == 0;
    for i in 0..2 + r.below(7) {
        if ordered {
            out.push_str(&(i + 1).to_string());
            out.push_str(". ");
        } else {
            out.push_str("- ");
            if task {
                out.push_str(if r.below(2) == 0 { "[x] " } else { "[ ] " });
            }
        }
        sentence(r, out);
        out.push('\n');
        if r.below(5) == 0 {
            out.push_str("   - ");
            sentence(r, out);
            out.push('\n');
        }
    }
    out.push('\n');
}

fn table(r: &mut Rng, out: &mut String) {
    let cols = 2 + r.below(4);
    out.push('|');
    for _ in 0..cols {
        out.push(' ');
        out.push_str(r.pick(WORDS));
        out.push_str(" |");
    }
    out.push_str("\n|");
    for _ in 0..cols {
        out.push_str(" --- |");
    }
    out.push('\n');
    for _ in 0..2 + r.below(8) {
        out.push('|');
        for _ in 0..cols {
            out.push(' ');
            out.push_str(r.pick(WORDS));
            if r.below(6) == 0 {
                out.push_str(" **");
                out.push_str(r.pick(WORDS));
                out.push_str("**");
            }
            out.push_str(" |");
        }
        out.push('\n');
    }
    out.push('\n');
}

pub fn generate(seed: u64, bytes: usize) -> String {
    let mut r = Rng(seed.max(1));
    let mut out = String::with_capacity(bytes + 4096);
    while out.len() < bytes {
        out.push_str("## ");
        sentence(&mut r, &mut out);
        out.push_str("\n\n");
        for _ in 0..2 + r.below(6) {
            match r.below(10) {
                0..=3 => paragraph(&mut r, &mut out),
                4 | 5 => code(&mut r, &mut out),
                6 | 7 => list(&mut r, &mut out),
                8 => table(&mut r, &mut out),
                _ => {
                    out.push_str("> ");
                    sentence(&mut r, &mut out);
                    out.push_str("\n\n");
                }
            }
        }
        if r.below(3) == 0 {
            out.push_str("$$\n\\int_0^1 x^2 \\, dx = \\frac{1}{3}\n$$\n\n");
        }
        if r.below(4) == 0 {
            out.push_str("---\n\n[^1]: Source: ");
            sentence(&mut r, &mut out);
            out.push_str("\n\n");
        }
    }
    out
}

/// Splits text into token-sized pieces (2..=12 bytes) on char boundaries.
pub fn tokens(text: &str, seed: u64) -> Vec<&str> {
    let mut r = Rng(seed.max(1));
    let mut out = Vec::with_capacity(text.len() / 5);
    let mut i = 0;
    while i < text.len() {
        let mut e = (i + 2 + r.below(11)).min(text.len());
        while !text.is_char_boundary(e) {
            e += 1;
        }
        out.push(&text[i..e]);
        i = e;
    }
    out
}
