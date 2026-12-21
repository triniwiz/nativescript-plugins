//! Small lexers that color code blocks by token kind. A `u32` state carries open comments and
//! strings across lines and chunks, so a chunk lexes the same whether or not earlier ones were.

use std::sync::OnceLock;

use crate::model::Run;
use crate::schema::{style, token};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Family {
    Code,
    Json,
    Yaml,
    Toml,
    Markup,
    Css,
    Diff,
}

#[derive(Debug)]
pub struct Lang {
    family: Family,
    line_comments: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    quotes: &'static [u8],
    /// `"""` and `'''` strings.
    triple: bool,
    /// Backtick strings may span lines.
    backtick_lines: bool,
    /// Sorted.
    keywords: &'static [&'static str],
    /// Sorted.
    types: &'static [&'static str],
    /// Sorted.
    constants: &'static [&'static str],
    caps_are_types: bool,
    ignore_case: bool,
    at_attributes: bool,
    rust: bool,
    dollar_vars: bool,
    hash_preprocessor: bool,
    /// Index into `WORDS`.
    id: usize,
}

const fn lang(family: Family) -> Lang {
    Lang {
        family,
        line_comments: &[],
        block_comment: None,
        quotes: b"\"'",
        triple: false,
        backtick_lines: false,
        keywords: &[],
        types: &[],
        constants: &[],
        caps_are_types: false,
        ignore_case: false,
        at_attributes: false,
        rust: false,
        dollar_vars: false,
        hash_preprocessor: false,
        id: 0,
    }
}

const C_COMMENTS: (&str, &str) = ("/*", "*/");

static TS: Lang = Lang {
    id: 1,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    quotes: b"\"'`",
    backtick_lines: true,
    keywords: &[
        "abstract", "as", "async", "await", "break", "case", "catch", "class", "const",
        "constructor", "continue", "debugger", "declare", "default", "delete", "do", "else",
        "enum", "export", "extends", "finally", "for", "from", "function", "get", "if",
        "implements", "import", "in", "instanceof", "interface", "is", "keyof", "let", "module",
        "namespace", "new", "of", "private", "protected", "public", "readonly", "return",
        "satisfies", "set", "static", "super", "switch", "this", "throw", "try", "type",
        "typeof", "var", "void", "while", "with", "yield",
    ],
    types: &[
        "any", "bigint", "boolean", "never", "number", "object", "string", "symbol", "unknown",
    ],
    constants: &["Infinity", "NaN", "false", "null", "true", "undefined"],
    caps_are_types: true,
    at_attributes: true,
    ..lang(Family::Code)
};

static RUST: Lang = Lang {
    id: 2,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    quotes: b"\"",
    keywords: &[
        "Self", "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
        "enum", "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "type",
        "unsafe", "use", "where", "while",
    ],
    types: &[
        "bool", "char", "f32", "f64", "i128", "i16", "i32", "i64", "i8", "isize", "str", "u128",
        "u16", "u32", "u64", "u8", "usize",
    ],
    constants: &["None", "false", "true"],
    caps_are_types: true,
    rust: true,
    ..lang(Family::Code)
};

static SWIFT: Lang = Lang {
    id: 3,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    quotes: b"\"",
    triple: true,
    keywords: &[
        "Self", "actor", "any", "as", "associatedtype", "async", "await", "break", "case",
        "catch", "class", "continue", "convenience", "default", "defer", "deinit", "do", "else",
        "enum", "extension", "fallthrough", "fileprivate", "final", "for", "func", "guard", "if",
        "import", "in", "init", "inout", "internal", "is", "lazy", "let", "mutating",
        "nonisolated", "open", "operator", "override", "private", "protocol", "public", "repeat",
        "required", "rethrows", "return", "self", "some", "static", "struct", "subscript",
        "super", "switch", "throw", "throws", "try", "typealias", "var", "weak", "where", "while",
    ],
    constants: &["false", "nil", "true"],
    caps_are_types: true,
    at_attributes: true,
    hash_preprocessor: true,
    ..lang(Family::Code)
};

static KOTLIN: Lang = Lang {
    id: 4,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    quotes: b"\"'",
    triple: true,
    keywords: &[
        "abstract", "as", "break", "by", "catch", "class", "companion", "const", "constructor",
        "continue", "data", "do", "else", "enum", "external", "final", "finally", "for", "fun",
        "get", "if", "import", "in", "init", "inline", "interface", "internal", "is", "lateinit",
        "object", "open", "operator", "out", "override", "package", "private", "protected",
        "public", "reified", "return", "sealed", "set", "super", "suspend", "this", "throw",
        "try", "typealias", "val", "var", "vararg", "when", "where", "while",
    ],
    constants: &["false", "null", "true"],
    caps_are_types: true,
    at_attributes: true,
    ..lang(Family::Code)
};

static JAVA: Lang = Lang {
    id: 5,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    triple: true,
    keywords: &[
        "abstract", "assert", "break", "case", "catch", "class", "const", "continue", "default",
        "do", "else", "enum", "extends", "final", "finally", "for", "goto", "if", "implements",
        "import", "instanceof", "interface", "native", "new", "package", "permits", "private",
        "protected", "public", "record", "return", "sealed", "static", "strictfp", "super",
        "switch", "synchronized", "this", "throw", "throws", "transient", "try", "var", "void",
        "volatile", "while", "yield",
    ],
    types: &["boolean", "byte", "char", "double", "float", "int", "long", "short"],
    constants: &["false", "null", "true"],
    caps_are_types: true,
    at_attributes: true,
    ..lang(Family::Code)
};

static CSHARP: Lang = Lang {
    id: 6,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    keywords: &[
        "abstract", "as", "async", "await", "base", "break", "case", "catch", "class", "const",
        "continue", "default", "delegate", "do", "else", "enum", "event", "explicit", "extern",
        "finally", "fixed", "for", "foreach", "get", "goto", "if", "implicit", "in", "init",
        "interface", "internal", "is", "lock", "namespace", "new", "operator", "out", "override",
        "params", "partial", "private", "protected", "public", "readonly", "record", "ref",
        "return", "sealed", "set", "sizeof", "static", "struct", "switch", "this", "throw", "try",
        "typeof", "unsafe", "using", "var", "virtual", "void", "volatile", "when", "where",
        "while", "yield",
    ],
    types: &[
        "bool", "byte", "char", "decimal", "double", "dynamic", "float", "int", "long", "object",
        "sbyte", "short", "string", "uint", "ulong", "ushort",
    ],
    constants: &["false", "null", "true"],
    caps_are_types: true,
    hash_preprocessor: true,
    ..lang(Family::Code)
};

static C: Lang = Lang {
    id: 7,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    keywords: &[
        "alignas", "auto", "break", "case", "catch", "class", "const", "constexpr", "continue",
        "default", "delete", "do", "else", "enum", "explicit", "extern", "for", "friend", "goto",
        "if", "inline", "mutable", "namespace", "new", "noexcept", "operator", "private",
        "protected", "public", "register", "return", "sizeof", "static", "struct", "switch",
        "template", "this", "throw", "try", "typedef", "typename", "union", "using", "virtual",
        "volatile", "while",
    ],
    types: &[
        "bool", "char", "double", "float", "int", "int16_t", "int32_t", "int64_t", "int8_t",
        "long", "short", "signed", "size_t", "uint16_t", "uint32_t", "uint64_t", "uint8_t",
        "unsigned", "void",
    ],
    constants: &["NULL", "false", "nullptr", "true"],
    caps_are_types: true,
    at_attributes: true,
    hash_preprocessor: true,
    ..lang(Family::Code)
};

static GO: Lang = Lang {
    id: 8,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    quotes: b"\"'`",
    backtick_lines: true,
    keywords: &[
        "break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough",
        "for", "func", "go", "goto", "if", "import", "interface", "map", "package", "range",
        "return", "select", "struct", "switch", "type", "var",
    ],
    types: &[
        "any", "bool", "byte", "complex128", "complex64", "error", "float32", "float64", "int",
        "int16", "int32", "int64", "int8", "rune", "string", "uint", "uint16", "uint32", "uint64",
        "uint8", "uintptr",
    ],
    constants: &["false", "iota", "nil", "true"],
    ..lang(Family::Code)
};

static DART: Lang = Lang {
    id: 9,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    triple: true,
    keywords: &[
        "abstract", "as", "async", "await", "break", "case", "catch", "class", "const",
        "continue", "default", "do", "else", "enum", "export", "extends", "extension", "factory",
        "final", "finally", "for", "get", "if", "implements", "import", "in", "is", "late",
        "library", "mixin", "new", "on", "part", "required", "return", "set", "static", "super",
        "switch", "this", "throw", "try", "typedef", "var", "void", "while", "with", "yield",
    ],
    types: &["bool", "double", "dynamic", "int", "num"],
    constants: &["false", "null", "true"],
    caps_are_types: true,
    at_attributes: true,
    ..lang(Family::Code)
};

static PYTHON: Lang = Lang {
    id: 10,
    line_comments: &["#"],
    triple: true,
    keywords: &[
        "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
        "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is",
        "lambda", "match", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
        "with", "yield",
    ],
    types: &["bool", "bytes", "dict", "float", "int", "list", "object", "set", "str", "tuple"],
    constants: &["False", "None", "True", "self"],
    caps_are_types: true,
    at_attributes: true,
    ..lang(Family::Code)
};

static RUBY: Lang = Lang {
    id: 11,
    line_comments: &["#"],
    keywords: &[
        "alias", "and", "begin", "break", "case", "class", "def", "defined?", "do", "else",
        "elsif", "end", "ensure", "for", "if", "in", "module", "next", "not", "or", "redo",
        "rescue", "retry", "return", "self", "super", "then", "undef", "unless", "until", "when",
        "while", "yield",
    ],
    constants: &["false", "nil", "true"],
    caps_are_types: true,
    ..lang(Family::Code)
};

static PHP: Lang = Lang {
    id: 12,
    line_comments: &["//", "#"],
    block_comment: Some(C_COMMENTS),
    keywords: &[
        "abstract", "as", "break", "case", "catch", "class", "const", "continue", "default",
        "do", "echo", "else", "elseif", "enum", "extends", "final", "finally", "fn", "for",
        "foreach", "function", "global", "if", "implements", "include", "interface", "match",
        "namespace", "new", "private", "protected", "public", "readonly", "require", "return",
        "static", "switch", "throw", "trait", "try", "use", "while", "yield",
    ],
    constants: &["false", "null", "true"],
    caps_are_types: true,
    dollar_vars: true,
    ..lang(Family::Code)
};

static SHELL: Lang = Lang {
    id: 13,
    line_comments: &["#"],
    keywords: &[
        "case", "do", "done", "elif", "else", "esac", "exit", "export", "fi", "for", "function",
        "if", "in", "local", "return", "select", "then", "until", "while",
    ],
    dollar_vars: true,
    ..lang(Family::Code)
};

static POWERSHELL: Lang = Lang {
    id: 14,
    line_comments: &["#"],
    block_comment: Some(("<#", "#>")),
    keywords: &[
        "begin", "break", "catch", "class", "continue", "do", "else", "elseif", "end", "enum",
        "exit", "filter", "finally", "for", "foreach", "function", "if", "in", "param", "process",
        "return", "switch", "throw", "trap", "try", "until", "while",
    ],
    constants: &["$false", "$null", "$true"],
    ignore_case: true,
    dollar_vars: true,
    ..lang(Family::Code)
};

static SQL: Lang = Lang {
    id: 15,
    line_comments: &["--"],
    block_comment: Some(C_COMMENTS),
    keywords: &[
        "add", "all", "alter", "and", "as", "asc", "begin", "between", "by", "case", "check",
        "commit", "constraint", "create", "cross", "database", "default", "delete", "desc",
        "distinct", "drop", "else", "end", "exists", "foreign", "from", "full", "group", "having",
        "if", "in", "index", "inner", "insert", "into", "is", "join", "key", "left", "like",
        "limit", "not", "offset", "on", "or", "order", "outer", "primary", "references",
        "returning", "right", "rollback", "select", "set", "table", "then", "union", "unique",
        "update", "values", "view", "when", "where", "with",
    ],
    types: &[
        "bigint", "blob", "boolean", "char", "date", "decimal", "double", "float", "int",
        "integer", "json", "real", "serial", "smallint", "text", "time", "timestamp", "uuid",
        "varchar",
    ],
    constants: &["false", "null", "true"],
    ignore_case: true,
    ..lang(Family::Code)
};

static LUA: Lang = Lang {
    id: 16,
    line_comments: &["--"],
    block_comment: Some(("--[[", "]]")),
    keywords: &[
        "and", "break", "do", "else", "elseif", "end", "for", "function", "goto", "if", "in",
        "local", "not", "or", "repeat", "return", "then", "until", "while",
    ],
    constants: &["false", "nil", "true"],
    ..lang(Family::Code)
};

static GRAPHQL: Lang = Lang {
    id: 17,
    line_comments: &["#"],
    triple: true,
    quotes: b"\"",
    keywords: &[
        "enum", "extend", "fragment", "implements", "input", "interface", "mutation", "on",
        "query", "scalar", "schema", "subscription", "type", "union",
    ],
    constants: &["false", "null", "true"],
    caps_are_types: true,
    at_attributes: true,
    dollar_vars: true,
    ..lang(Family::Code)
};

static DOCKERFILE: Lang = Lang {
    id: 18,
    line_comments: &["#"],
    keywords: &[
        "ADD", "ARG", "CMD", "COPY", "ENTRYPOINT", "ENV", "EXPOSE", "FROM", "HEALTHCHECK",
        "LABEL", "ONBUILD", "RUN", "SHELL", "STOPSIGNAL", "USER", "VOLUME", "WORKDIR",
    ],
    ignore_case: true,
    dollar_vars: true,
    ..lang(Family::Code)
};

static MAKE: Lang = Lang {
    id: 19,
    line_comments: &["#"],
    keywords: &["define", "else", "endef", "endif", "export", "ifdef", "ifeq", "ifndef", "ifneq", "include"],
    dollar_vars: true,
    ..lang(Family::Code)
};

static JSON: Lang = Lang {
    id: 20,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    quotes: b"\"",
    constants: &["false", "null", "true"],
    ..lang(Family::Json)
};

static YAML: Lang = Lang {
    id: 21,
    line_comments: &["#"],
    constants: &["False", "No", "Null", "True", "Yes", "false", "no", "null", "true", "yes", "~"],
    ..lang(Family::Yaml)
};

static TOML: Lang = Lang {
    id: 22,
    line_comments: &["#", ";"],
    triple: true,
    constants: &["false", "true"],
    ..lang(Family::Toml)
};

static MARKUP: Lang = Lang {
    id: 23,
    block_comment: Some(("<!--", "-->")),
    ..lang(Family::Markup)
};

static CSS: Lang = Lang {
    id: 24,
    line_comments: &["//"],
    block_comment: Some(C_COMMENTS),
    constants: &["!important", "auto", "inherit", "initial", "none", "unset"],
    ..lang(Family::Css)
};

static DIFF: Lang = lang(Family::Diff);

/// Keywords, constants and types of each language.
static WORDS: [OnceLock<Words>; 25] = [const { OnceLock::new() }; 25];

/// The lexer for a fence info string such as `ts` or `rust,ignore`, if there is one.
pub fn lang_for(info: &str) -> Option<&'static Lang> {
    let name = info
        .split(|c: char| c.is_whitespace() || c == ',' || c == '{')
        .next()?
        .trim_start_matches('.');
    let mut buf = [0u8; 16];
    if name.is_empty() || name.len() > buf.len() {
        return None;
    }
    for (d, s) in buf.iter_mut().zip(name.bytes()) {
        *d = s.to_ascii_lowercase();
    }
    Some(match &buf[..name.len()] {
        b"ts" | b"typescript" | b"tsx" | b"js" | b"javascript" | b"jsx" | b"mjs" | b"cjs"
        | b"mts" | b"cts" => &TS,
        b"rust" | b"rs" => &RUST,
        b"swift" => &SWIFT,
        b"kotlin" | b"kt" | b"kts" | b"groovy" | b"gradle" => &KOTLIN,
        b"java" | b"scala" => &JAVA,
        b"cs" | b"csharp" | b"c#" => &CSHARP,
        b"c" | b"h" | b"cpp" | b"c++" | b"cc" | b"cxx" | b"hpp" | b"objc" | b"objective-c"
        | b"objectivec" | b"m" | b"mm" => &C,
        b"go" | b"golang" => &GO,
        b"dart" => &DART,
        b"python" | b"py" | b"python3" => &PYTHON,
        b"ruby" | b"rb" => &RUBY,
        b"php" => &PHP,
        b"sh" | b"bash" | b"zsh" | b"shell" | b"console" | b"shellsession" | b"fish" => &SHELL,
        b"powershell" | b"ps1" | b"pwsh" => &POWERSHELL,
        b"sql" | b"postgresql" | b"postgres" | b"mysql" | b"sqlite" => &SQL,
        b"lua" => &LUA,
        b"graphql" | b"gql" => &GRAPHQL,
        b"dockerfile" | b"docker" => &DOCKERFILE,
        b"make" | b"makefile" | b"mk" => &MAKE,
        b"json" | b"jsonc" | b"json5" => &JSON,
        b"yaml" | b"yml" => &YAML,
        b"toml" | b"ini" | b"cfg" | b"conf" | b"properties" => &TOML,
        b"html" | b"xml" | b"svg" | b"vue" | b"svelte" | b"xhtml" | b"plist" => &MARKUP,
        b"css" | b"scss" | b"sass" | b"less" => &CSS,
        b"diff" | b"patch" => &DIFF,
        _ => return None,
    })
}

const NORMAL: u32 = 0;
const COMMENT: u32 = 1;
const TRIPLE_DQ: u32 = 2;
const TRIPLE_SQ: u32 = 3;
const BACKTICK: u32 = 4;
const TAG: u32 = 5;
/// Rust raw strings: `RAW + hashes`.
const RAW: u32 = 16;
/// CSS keeps its brace depth above the mode.
const DEPTH_SHIFT: u32 = 8;

struct Out<'a> {
    runs: Option<&'a mut Vec<Run>>,
    base: u32,
}

impl Out<'_> {
    #[inline]
    fn emit(&mut self, start: usize, end: usize, kind: u8) {
        let Some(runs) = self.runs.as_deref_mut() else {
            return;
        };
        if end <= start {
            return;
        }
        let (start, end) = (self.base + start as u32, self.base + end as u32);
        if let Some(last) = runs.last_mut()
            && last.end == start
            && last.style == style::TOKEN
            && last.payload == kind as u32
        {
            last.end = end;
            return;
        }
        runs.push(Run {
            start,
            end,
            style: style::TOKEN,
            payload: kind as u32,
        });
    }
}

/// Lexes `text`, starting in `state`, and returns the state at its end. Runs are offset by `base`;
/// with no `runs` only the state is tracked.
pub fn lex(lang: &Lang, text: &str, state: u32, base: u32, runs: Option<&mut Vec<Run>>) -> u32 {
    let mut out = Out { runs, base };
    let b = text.as_bytes();
    let mut state = state;
    let mut line = 0;
    while line < b.len() {
        let end = memchr::memchr(b'\n', &b[line..]).map_or(b.len(), |i| line + i);
        state = match lang.family {
            Family::Diff => diff_line(b, line, end, &mut out),
            Family::Yaml => yaml_line(lang, b, line, end, state, &mut out),
            Family::Toml => toml_line(lang, b, line, end, state, &mut out),
            Family::Markup => markup_line(lang, b, line, end, state, &mut out),
            Family::Css => css_line(lang, b, line, end, state, &mut out),
            Family::Code | Family::Json => code_line(lang, b, line, end, state, &mut out),
        };
        line = end + 1;
    }
    state
}

#[inline]
fn ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}

#[inline]
fn ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

fn find(b: &[u8], from: usize, end: usize, pat: &str) -> Option<usize> {
    memchr::memmem::find(&b[from..end], pat.as_bytes()).map(|i| from + i)
}

/// Words of up to 16 bytes packed big-endian; `b[i..i + len]` is the word.
#[inline]
fn key(b: &[u8], i: usize, len: usize, lower: bool) -> Option<u128> {
    if len == 0 || len > 16 {
        return None;
    }
    let k = if b.len() - i >= 16 {
        let w = u128::from_be_bytes(b[i..i + 16].try_into().unwrap());
        if len == 16 { w } else { w & !(u128::MAX >> (len * 8)) }
    } else {
        let mut k = [0u8; 16];
        k[..len].copy_from_slice(&b[i..i + len]);
        u128::from_be_bytes(k)
    };
    Some(if lower { k | (lowercase_bits(k)) } else { k })
}

/// The 0x20 bit of every ASCII uppercase byte in `k`.
#[inline]
fn lowercase_bits(k: u128) -> u128 {
    let mut out = 0u128;
    let mut x = k;
    let mut shift = 0;
    while x != 0 {
        let c = (x & 0xFF) as u8;
        if c.is_ascii_uppercase() {
            out |= 0x20u128 << shift;
        }
        x >>= 8;
        shift += 8;
    }
    out
}

/// Open-addressed table of packed words; key 0 marks an empty slot.
struct Words {
    slots: Box<[(u128, u8)]>,
    shift: u32,
}

#[inline]
fn slot(k: u128, shift: u32) -> usize {
    (((k as u64) ^ ((k >> 64) as u64).rotate_left(29)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> shift) as usize
}

impl Lang {
    fn words(&self) -> &Words {
        WORDS[self.id].get_or_init(|| {
            let n = self.keywords.len() + self.constants.len() + self.types.len();
            let bits = (n * 2).max(8).next_power_of_two().trailing_zeros();
            let mut slots = vec![(0u128, 0u8); 1 << bits].into_boxed_slice();
            let shift = 64 - bits;
            for (list, kind) in [
                (self.keywords, token::KEYWORD),
                (self.constants, token::CONSTANT),
                (self.types, token::TYPE),
            ] {
                for w in list {
                    let k = key(w.as_bytes(), 0, w.len(), self.ignore_case).expect("word over 16 bytes");
                    let mut i = slot(k, shift);
                    while slots[i].0 != 0 && slots[i].0 != k {
                        i = (i + 1) & (slots.len() - 1);
                    }
                    if slots[i].0 == 0 {
                        slots[i] = (k, kind);
                    }
                }
            }
            Words { slots, shift }
        })
    }

    #[inline]
    fn word(&self, b: &[u8], i: usize, len: usize) -> Option<u8> {
        let k = key(b, i, len, self.ignore_case)?;
        let w = self.words();
        let mut s = slot(k, w.shift);
        loop {
            let e = w.slots[s];
            if e.0 == k {
                return Some(e.1);
            }
            if e.0 == 0 {
                return None;
            }
            s = (s + 1) & (w.slots.len() - 1);
        }
    }
}

#[inline]
fn at(b: &[u8], i: usize, end: usize, m: &str) -> bool {
    let m = m.as_bytes();
    end - i >= m.len() && m.iter().enumerate().all(|(k, &c)| b[i + k] == c)
}

fn in_list(list: &[&str], word: &[u8], ignore_case: bool) -> bool {
    list.iter().any(|w| if ignore_case { w.as_bytes().eq_ignore_ascii_case(word) } else { w.as_bytes() == word })
}

/// Continues an open comment or string; returns where normal lexing resumes and the state.
/// Emission starts at `from`, which lets callers fold an opening delimiter into the token.
fn resume(lang: &Lang, b: &[u8], from: usize, i: usize, end: usize, state: u32, out: &mut Out) -> (usize, u32) {
    let close = match state & 0xFF {
        COMMENT => lang.block_comment.map_or("*/", |c| c.1),
        TRIPLE_DQ => "\"\"\"",
        TRIPLE_SQ => "'''",
        BACKTICK => "`",
        s if s >= RAW => {
            let hashes = (s - RAW) as usize;
            let mut i = i;
            while let Some(q) = memchr::memchr(b'"', &b[i..end]).map(|q| i + q) {
                if b[q + 1..end].len() >= hashes && b[q + 1..q + 1 + hashes].iter().all(|&c| c == b'#') {
                    out.emit(from, q + 1 + hashes, token::STRING);
                    return (q + 1 + hashes, NORMAL);
                }
                i = q + 1;
            }
            out.emit(from, end, token::STRING);
            return (end, state);
        }
        _ => return (i, state),
    };
    let kind = if state & 0xFF == COMMENT { token::COMMENT } else { token::STRING };
    let mut j = i;
    loop {
        match find(b, j, end, close) {
            Some(p) if kind == token::STRING && p > 0 && b[p - 1] == b'\\' && close.len() == 1 => j = p + 1,
            Some(p) => {
                out.emit(from, p + close.len(), kind);
                return (p + close.len(), state & !0xFF);
            }
            None => {
                out.emit(from, end, kind);
                return (end, state);
            }
        }
    }
}

fn code_line(lang: &Lang, b: &[u8], start: usize, end: usize, state: u32, out: &mut Out) -> u32 {
    let (mut i, state) = resume(lang, b, start, start, end, state, out);
    if state != NORMAL {
        return state;
    }
    let first = b[start..end].iter().position(|c| !c.is_ascii_whitespace()).map(|p| start + p);
    while i < end {
        let c = b[i];
        if c == b' ' || c == b'\t' || c == b'\r' {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let j = number_end(b, i, end);
            out.emit(i, j, token::NUMBER);
            i = j;
            continue;
        }
        let raw = lang.rust && c == b'r' && i + 1 < end && (b[i + 1] == b'"' || b[i + 1] == b'#');
        if (ident_start(c) && !raw) || (c == b'$' && !lang.dollar_vars) {
            let mut j = i + 1;
            while j < end && (ident_char(b[j]) || b[j] == b'$') {
                j += 1;
            }
            if lang.ignore_case && j < end && b[j] == b'?' {
                j += 1;
            }
            let word = &b[i..j];
            let mut k = j;
            while k < end && b[k] == b' ' {
                k += 1;
            }
            let next = if k < end { b[k] } else { 0 };
            let kind = if let Some(k) = lang.word(b, i, j - i) {
                Some(k)
            } else if lang.family == Family::Json {
                None
            } else if lang.rust && j < end && b[j] == b'!' {
                Some(token::ATTRIBUTE)
            } else if next == b'(' {
                Some(token::FUNCTION)
            } else if lang.caps_are_types && word[0].is_ascii_uppercase() {
                Some(if word.iter().all(|c| !c.is_ascii_lowercase()) && word.len() > 1 { token::CONSTANT } else { token::TYPE })
            } else {
                None
            };
            if let Some(kind) = kind {
                let to = if kind == token::ATTRIBUTE { j + 1 } else { j };
                out.emit(i, to, kind);
                i = to;
            } else {
                i = j;
            }
            continue;
        }
        if let Some((open, _)) = lang.block_comment
            && at(b, i, end, open)
        {
            let (j, s) = resume(lang, b, i, i + open.len(), end, COMMENT, out);
            if s != NORMAL {
                return s;
            }
            i = j;
            continue;
        }
        if lang.line_comments.iter().any(|m| at(b, i, end, m))
            && !(lang.hash_preprocessor && c == b'#' && Some(i) == first)
            && !(lang.dollar_vars && i > 0 && b[i - 1] == b'$')
        {
            out.emit(i, end, token::COMMENT);
            return NORMAL;
        }
        if lang.hash_preprocessor && c == b'#' && Some(i) == first {
            let mut j = i + 1;
            while j < end && ident_char(b[j]) {
                j += 1;
            }
            out.emit(i, j, token::ATTRIBUTE);
            i = j;
            continue;
        }
        if lang.rust && c == b'r' && i + 1 < end && (b[i + 1] == b'"' || b[i + 1] == b'#') {
            let mut j = i + 1;
            while j < end && b[j] == b'#' {
                j += 1;
            }
            if j < end && b[j] == b'"' {
                let hashes = (j - i - 1) as u32;
                let (k, s) = resume(lang, b, i, j + 1, end, RAW + hashes, out);
                if s != NORMAL {
                    return s;
                }
                i = k;
                continue;
            }
        }
        if lang.rust && c == b'#' && i + 1 < end && (b[i + 1] == b'[' || b[i + 1] == b'!') {
            let close = memchr::memchr(b']', &b[i..end]).map_or(end, |p| i + p + 1);
            out.emit(i, close, token::ATTRIBUTE);
            i = close;
            continue;
        }
        if lang.rust && c == b'\'' {
            i = rust_quote(b, i, end, out);
            continue;
        }
        if lang.quotes.contains(&c) {
            if lang.triple && i + 2 < end && b[i + 1] == c && b[i + 2] == c && c != b'`' {
                let mode = if c == b'"' { TRIPLE_DQ } else { TRIPLE_SQ };
                let (j, s) = resume(lang, b, i, i + 3, end, mode, out);
                if s != NORMAL {
                    return s;
                }
                i = j;
                continue;
            }
            if c == b'`' && lang.backtick_lines {
                let (j, s) = resume(lang, b, i, i + 1, end, BACKTICK, out);
                if s != NORMAL {
                    return s;
                }
                i = j;
                continue;
            }
            let j = string_end(b, i, end, c);
            let mut kind = token::STRING;
            if lang.family == Family::Json {
                let mut k = j;
                while k < end && (b[k] == b' ' || b[k] == b'\t') {
                    k += 1;
                }
                if k < end && b[k] == b':' {
                    kind = token::PROPERTY;
                }
            }
            out.emit(i, j, kind);
            i = j;
            continue;
        }
        if c == b'.' && i + 1 < end && b[i + 1].is_ascii_digit() {
            let j = number_end(b, i, end);
            out.emit(i, j, token::NUMBER);
            i = j;
            continue;
        }
        if lang.at_attributes && c == b'@' && i + 1 < end && ident_start(b[i + 1]) {
            let mut j = i + 1;
            while j < end && (ident_char(b[j]) || b[j] == b'.') {
                j += 1;
            }
            out.emit(i, j, token::ATTRIBUTE);
            i = j;
            continue;
        }
        if lang.dollar_vars && c == b'$' && i + 1 < end {
            let mut j = i + 1;
            if b[j] == b'{' {
                j = memchr::memchr(b'}', &b[j..end]).map_or(end, |p| j + p + 1);
            } else {
                while j < end && (ident_char(b[j]) || (j == i + 1 && matches!(b[j], b'@' | b'#' | b'?' | b'!' | b'*'))) {
                    j += 1;
                }
            }
            if j > i + 1 {
                let kind = if lang.word(b, i, j - i) == Some(token::CONSTANT) { token::CONSTANT } else { token::VARIABLE };
                out.emit(i, j, kind);
                i = j;
                continue;
            }
        }
        i += if c >= 0x80 { utf8_len(c) } else { 1 };
    }
    state
}

#[inline]
fn utf8_len(c: u8) -> usize {
    match c {
        0xF0.. => 4,
        0xE0.. => 3,
        0xC0.. => 2,
        _ => 1,
    }
}

fn string_end(b: &[u8], i: usize, end: usize, q: u8) -> usize {
    let mut j = i + 1;
    while j < end {
        match b[j] {
            b'\\' => j += 2,
            c if c == q => return j + 1,
            _ => j += 1,
        }
    }
    end
}

fn number_end(b: &[u8], i: usize, end: usize) -> usize {
    let mut j = i;
    while j < end {
        let c = b[j];
        if c.is_ascii_alphanumeric() || c == b'_' {
            j += 1;
        } else if c == b'.' && j + 1 < end && b[j + 1].is_ascii_digit() {
            j += 1;
        } else if (c == b'+' || c == b'-') && j > i && matches!(b[j - 1], b'e' | b'E') && !b[i..j].starts_with(b"0x") {
            j += 1;
        } else {
            break;
        }
    }
    j
}

/// A char literal (`'a'`, `'\n'`) or a lifetime (`'a`).
fn rust_quote(b: &[u8], i: usize, end: usize, out: &mut Out) -> usize {
    if i + 2 < end && b[i + 1] == b'\\' {
        let j = string_end(b, i, end, b'\'');
        out.emit(i, j, token::STRING);
        return j;
    }
    let ch = if i + 1 < end { utf8_len(b[i + 1]) } else { 1 };
    if i + 1 + ch < end && b[i + 1 + ch] == b'\'' {
        out.emit(i, i + 2 + ch, token::STRING);
        return i + 2 + ch;
    }
    let mut j = i + 1;
    while j < end && ident_char(b[j]) {
        j += 1;
    }
    out.emit(i, j, token::KEYWORD);
    j.max(i + 1)
}

fn diff_line(b: &[u8], start: usize, end: usize, out: &mut Out) -> u32 {
    let line = &b[start..end];
    let kind = if line.starts_with(b"+++") || line.starts_with(b"---") || line.starts_with(b"diff ") || line.starts_with(b"index ") {
        Some(token::COMMENT)
    } else if line.starts_with(b"@@") {
        Some(token::ATTRIBUTE)
    } else if line.starts_with(b"+") || line.starts_with(b">") {
        Some(token::INSERTED)
    } else if line.starts_with(b"-") || line.starts_with(b"<") {
        Some(token::DELETED)
    } else {
        None
    };
    if let Some(k) = kind {
        out.emit(start, end, k);
    }
    NORMAL
}

/// Scalars after `key:` or `- ` in YAML, and values after `=` in TOML.
fn value(lang: &Lang, b: &[u8], i: usize, end: usize, out: &mut Out) -> u32 {
    let mut i = i;
    while i < end && b[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= end {
        return NORMAL;
    }
    let c = b[i];
    if lang.line_comments.iter().any(|m| at(b, i, end, m)) {
        out.emit(i, end, token::COMMENT);
        return NORMAL;
    }
    if lang.triple && i + 2 < end && (c == b'"' || c == b'\'') && b[i + 1] == c && b[i + 2] == c {
        let mode = if c == b'"' { TRIPLE_DQ } else { TRIPLE_SQ };
        let (j, s) = resume(lang, b, i, i + 3, end, mode, out);
        return if s != NORMAL { s } else { value_rest(lang, b, j, end, out) };
    }
    if c == b'"' || c == b'\'' {
        let j = string_end(b, i, end, c);
        out.emit(i, j, token::STRING);
        return value_rest(lang, b, j, end, out);
    }
    if c == b'&' || c == b'*' {
        let mut j = i + 1;
        while j < end && !b[j].is_ascii_whitespace() {
            j += 1;
        }
        out.emit(i, j, token::VARIABLE);
        return value(lang, b, j, end, out);
    }
    if c == b'[' || c == b'{' || c == b'|' || c == b'>' {
        return code_line(&JSON, b, i, end, NORMAL, out);
    }
    let stop = trailing_comment(lang, b, i, end);
    let mut e = stop;
    while e > i && b[e - 1].is_ascii_whitespace() {
        e -= 1;
    }
    let word = &b[i..e];
    let numeric = word.first().is_some_and(|c| c.is_ascii_digit() || *c == b'-' || *c == b'+' || *c == b'.')
        && word.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'+' | b':'));
    if in_list(lang.constants, word, false) {
        out.emit(i, e, token::CONSTANT);
    } else if numeric {
        out.emit(i, e, token::NUMBER);
    } else if lang.family == Family::Toml {
        out.emit(i, e, token::STRING);
    }
    if stop < end {
        out.emit(stop, end, token::COMMENT);
    }
    NORMAL
}

/// A comment marker preceded by whitespace.
fn trailing_comment(lang: &Lang, b: &[u8], i: usize, end: usize) -> usize {
    (i + 1..end)
        .find(|&k| b[k - 1].is_ascii_whitespace() && lang.line_comments.iter().any(|m| at(b, k, end, m)))
        .unwrap_or(end)
}

fn value_rest(lang: &Lang, b: &[u8], i: usize, end: usize, out: &mut Out) -> u32 {
    if let Some(p) = lang.line_comments.iter().filter_map(|m| find(b, i, end, m)).min() {
        out.emit(p, end, token::COMMENT);
    }
    NORMAL
}

fn yaml_line(lang: &Lang, b: &[u8], start: usize, end: usize, state: u32, out: &mut Out) -> u32 {
    let mut i = start;
    while i < end && b[i] == b' ' {
        i += 1;
    }
    if i >= end {
        return state;
    }
    if b[i] == b'#' {
        out.emit(i, end, token::COMMENT);
        return NORMAL;
    }
    if b[i..end].starts_with(b"---") || b[i..end].starts_with(b"...") {
        out.emit(i, end, token::COMMENT);
        return NORMAL;
    }
    while i + 1 < end && b[i] == b'-' && b[i + 1] == b' ' {
        i += 2;
    }
    let mut j = i;
    let quoted = j < end && (b[j] == b'"' || b[j] == b'\'');
    if quoted {
        j = string_end(b, j, end, b[j]);
    } else {
        while j < end && b[j] != b':' && b[j] != b'#' {
            j += 1;
        }
    }
    if j < end && b[j] == b':' && (j + 1 == end || b[j + 1] == b' ') {
        out.emit(i, j, token::PROPERTY);
        return value(lang, b, j + 1, end, out);
    }
    value(lang, b, i, end, out)
}

fn toml_line(lang: &Lang, b: &[u8], start: usize, end: usize, state: u32, out: &mut Out) -> u32 {
    let (i, state) = resume(lang, b, start, start, end, state, out);
    if state != NORMAL {
        return state;
    }
    let mut i = i;
    while i < end && b[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= end {
        return NORMAL;
    }
    if lang.line_comments.iter().any(|m| at(b, i, end, m)) {
        out.emit(i, end, token::COMMENT);
        return NORMAL;
    }
    if b[i] == b'[' {
        let close = memchr::memrchr(b']', &b[i..end]).map_or(end, |p| i + p + 1);
        out.emit(i, close, token::TYPE);
        return value_rest(lang, b, close, end, out);
    }
    match memchr::memchr2(b'=', b':', &b[i..end]) {
        Some(p) if start != i || p > 0 => {
            let mut k = i + p;
            while k > i && b[k - 1].is_ascii_whitespace() {
                k -= 1;
            }
            out.emit(i, k, token::PROPERTY);
            value(lang, b, i + p + 1, end, out)
        }
        _ => value(lang, b, i, end, out),
    }
}

fn markup_line(lang: &Lang, b: &[u8], start: usize, end: usize, state: u32, out: &mut Out) -> u32 {
    let (mut i, mut state) = if state == TAG { (start, TAG) } else { resume(lang, b, start, start, end, state, out) };
    if state == COMMENT {
        return state;
    }
    while i < end {
        if state == TAG {
            let c = b[i];
            if c == b'>' || (c == b'/' && i + 1 < end && b[i + 1] == b'>') {
                let w = if c == b'>' { 1 } else { 2 };
                out.emit(i, i + w, token::TAG);
                i += w;
                state = NORMAL;
            } else if c == b'"' || c == b'\'' {
                let j = string_end(b, i, end, c);
                out.emit(i, j, token::STRING);
                i = j;
            } else if ident_start(c) || c == b':' || c == b'@' || c == b'#' {
                let mut j = i + 1;
                while j < end && (ident_char(b[j]) || matches!(b[j], b'-' | b':' | b'.' | b'@')) {
                    j += 1;
                }
                out.emit(i, j, token::ATTRIBUTE);
                i = j;
            } else {
                i += 1;
            }
            continue;
        }
        let Some(p) = memchr::memchr2(b'<', b'&', &b[i..end]).map(|p| i + p) else {
            break;
        };
        if b[p] == b'&' {
            let close = memchr::memchr(b';', &b[p..end.min(p + 12)]).map(|q| p + q + 1);
            if let Some(q) = close {
                out.emit(p, q, token::CONSTANT);
                i = q;
            } else {
                i = p + 1;
            }
            continue;
        }
        if b[p..end].starts_with(b"<!--") {
            let (j, s) = resume(lang, b, p, p + 4, end, COMMENT, out);
            if s != NORMAL {
                return s;
            }
            i = j;
            continue;
        }
        let mut j = p + 1;
        if j < end && (b[j] == b'/' || b[j] == b'!' || b[j] == b'?') {
            j += 1;
        }
        let name = j;
        while j < end && (ident_char(b[j]) || matches!(b[j], b'-' | b':' | b'.')) {
            j += 1;
        }
        if j == name {
            i = p + 1;
            continue;
        }
        out.emit(p, j, token::TAG);
        i = j;
        state = TAG;
    }
    state
}

fn css_line(lang: &Lang, b: &[u8], start: usize, end: usize, state: u32, out: &mut Out) -> u32 {
    let mut depth = state >> DEPTH_SHIFT;
    let (mut i, mode) = resume(lang, b, start, start, end, state & 0xFF, out);
    if mode != NORMAL {
        return mode | depth << DEPTH_SHIFT;
    }
    while i < end {
        let c = b[i];
        match c {
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'/' if i + 1 < end && b[i + 1] == b'*' => {
                let (j, s) = resume(lang, b, i, i + 2, end, COMMENT, out);
                if s != NORMAL {
                    return s | depth << DEPTH_SHIFT;
                }
                i = j;
            }
            b'/' if i + 1 < end && b[i + 1] == b'/' => {
                out.emit(i, end, token::COMMENT);
                break;
            }
            b'"' | b'\'' => {
                let j = string_end(b, i, end, c);
                out.emit(i, j, token::STRING);
                i = j;
            }
            b'@' => {
                let mut j = i + 1;
                while j < end && (ident_char(b[j]) || b[j] == b'-') {
                    j += 1;
                }
                out.emit(i, j, token::KEYWORD);
                i = j;
            }
            b'#' if depth > 0 => {
                let mut j = i + 1;
                while j < end && b[j].is_ascii_hexdigit() {
                    j += 1;
                }
                out.emit(i, j, token::NUMBER);
                i = j.max(i + 1);
            }
            b'.' | b'#' if depth == 0 => {
                let mut j = i + 1;
                while j < end && (ident_char(b[j]) || b[j] == b'-') {
                    j += 1;
                }
                out.emit(i, j, token::TYPE);
                i = j;
            }
            b'-' | b'.' | b'0'..=b'9' if depth > 0 && (c.is_ascii_digit() || (i + 1 < end && (b[i + 1].is_ascii_digit() || b[i + 1] == b'.'))) => {
                let mut j = i + 1;
                while j < end && (b[j].is_ascii_alphanumeric() || b[j] == b'.' || b[j] == b'%') {
                    j += 1;
                }
                out.emit(i, j, token::NUMBER);
                i = j;
            }
            _ if ident_start(c) || c == b'-' || c == b'!' => {
                let mut j = i + 1;
                while j < end && (ident_char(b[j]) || b[j] == b'-') {
                    j += 1;
                }
                let mut k = j;
                while k < end && b[k] == b' ' {
                    k += 1;
                }
                let word = &b[i..j];
                let kind = if depth == 0 {
                    Some(token::TAG)
                } else if k < end && b[k] == b':' {
                    Some(token::PROPERTY)
                } else if k < end && b[k] == b'(' {
                    Some(token::FUNCTION)
                } else if in_list(lang.constants, word, false) {
                    Some(token::CONSTANT)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    out.emit(i, j, kind);
                }
                i = j;
            }
            _ => i += 1,
        }
    }
    depth << DEPTH_SHIFT
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(lang: &str, src: &str) -> Vec<(String, u8)> {
        let mut runs = Vec::new();
        lex(lang_for(lang).unwrap(), src, 0, 0, Some(&mut runs));
        runs.iter().map(|r| (src[r.start as usize..r.end as usize].to_string(), r.payload as u8)).collect()
    }

    fn has(t: &[(String, u8)], s: &str, k: u8) -> bool {
        t.iter().any(|(a, b)| a == s && *b == k)
    }

    #[test]
    fn word_lists_are_sorted() {
        for l in [&TS, &RUST, &SWIFT, &KOTLIN, &JAVA, &CSHARP, &C, &GO, &DART, &PYTHON, &RUBY, &PHP, &SHELL, &POWERSHELL, &SQL, &LUA, &GRAPHQL, &DOCKERFILE, &MAKE, &JSON, &YAML, &TOML, &CSS] {
            assert!(l.words().slots.iter().any(|s| s.0 != 0) || l.family != Family::Code);
            if l.ignore_case {
                continue;
            }
            for list in [l.keywords, l.types, l.constants] {
                assert!(list.windows(2).all(|w| w[0] < w[1]), "{list:?}");
            }
        }
    }

    #[test]
    fn typescript() {
        let t = toks("ts", "import { a } from 'x';\nconst n: number = 0x1F; // hi\nclass Foo extends Bar { @Input() go() { return `t${1}`; } }");
        assert!(has(&t, "import", token::KEYWORD));
        assert!(has(&t, "'x'", token::STRING));
        assert!(has(&t, "number", token::TYPE));
        assert!(has(&t, "0x1F", token::NUMBER));
        assert!(has(&t, "// hi", token::COMMENT));
        assert!(has(&t, "Foo", token::TYPE));
        assert!(has(&t, "@Input", token::ATTRIBUTE));
        assert!(has(&t, "go", token::FUNCTION));
        assert!(has(&t, "`t${1}`", token::STRING));
    }

    #[test]
    fn rust() {
        let t = toks("rust", "#[derive(Debug)]\nfn f<'a>(s: &'a str) -> u8 { let c = '\\n'; println!(\"{}\", r#\"q\"#); 1_000u8 }");
        assert!(has(&t, "#[derive(Debug)]", token::ATTRIBUTE));
        assert!(has(&t, "fn", token::KEYWORD));
        assert!(has(&t, "'a", token::KEYWORD), "{t:?}");
        assert!(has(&t, "str", token::TYPE));
        assert!(has(&t, "'\\n'", token::STRING));
        assert!(has(&t, "println!", token::ATTRIBUTE));
        assert!(has(&t, "r#\"q\"#", token::STRING));
        assert!(has(&t, "1_000u8", token::NUMBER));
    }

    #[test]
    fn state_carries_across_lines_and_chunks() {
        let src = "let a = 1; /* one\ntwo */ let b = \"s\";\nx = `multi\nline` + 2\n";
        let whole = toks("js", src);
        assert!(has(&whole, "/* one", token::COMMENT));
        assert!(has(&whole, "two */", token::COMMENT));
        assert!(has(&whole, "`multi", token::STRING));
        assert!(has(&whole, "line`", token::STRING));
        let lang = lang_for("js").unwrap();
        let mut runs = Vec::new();
        let mut state = 0;
        let mut base = 0;
        for line in src.split_inclusive('\n') {
            state = lex(lang, line, state, base, Some(&mut runs));
            base += line.len() as u32;
        }
        let mut all = Vec::new();
        lex(lang, src, 0, 0, Some(&mut all));
        assert_eq!(runs, all);
    }

    #[test]
    fn python_triple_strings_and_decorators() {
        let t = toks("python", "@app.get\ndef f():\n    \"\"\"doc\n    more\"\"\"\n    return None  # c");
        assert!(has(&t, "@app.get", token::ATTRIBUTE));
        assert!(has(&t, "def", token::KEYWORD));
        assert!(has(&t, "    more\"\"\"", token::STRING));
        assert!(has(&t, "None", token::CONSTANT));
        assert!(has(&t, "# c", token::COMMENT));
    }

    #[test]
    fn data_formats() {
        let j = toks("json", "{\"a\": \"b\", \"n\": 1.5e3, \"t\": true}");
        assert!(has(&j, "\"a\"", token::PROPERTY));
        assert!(has(&j, "\"b\"", token::STRING));
        assert!(has(&j, "1.5e3", token::NUMBER));
        assert!(has(&j, "true", token::CONSTANT));
        let y = toks("yaml", "name: app # c\nlist:\n  - 3\n  - on: true");
        assert!(has(&y, "name", token::PROPERTY));
        assert!(has(&y, "# c", token::COMMENT));
        assert!(has(&y, "3", token::NUMBER));
        assert!(has(&y, "true", token::CONSTANT));
        let t = toks("toml", "[package]\nname = \"x\"\nedition = 2024");
        assert!(has(&t, "[package]", token::TYPE));
        assert!(has(&t, "name", token::PROPERTY));
        assert!(has(&t, "2024", token::NUMBER));
        let d = toks("diff", "@@ -1 +1 @@\n-old\n+new\n ctx");
        assert!(has(&d, "-old", token::DELETED));
        assert!(has(&d, "+new", token::INSERTED));
    }

    #[test]
    fn markup_and_css() {
        let h = toks("html", "<div class=\"a\"\n  id=x>&amp; <!-- c\n --></div>");
        assert!(has(&h, "<div", token::TAG));
        assert!(has(&h, "class", token::ATTRIBUTE));
        assert!(has(&h, "\"a\"", token::STRING));
        assert!(has(&h, "id", token::ATTRIBUTE));
        assert!(has(&h, "&amp;", token::CONSTANT));
        assert!(has(&h, " -->", token::COMMENT));
        assert!(has(&h, "</div>", token::TAG));
        let c = toks("css", ".btn:hover {\n  color: #fff;\n  margin: -2px auto;\n}\n@media x {}");
        assert!(has(&c, ".btn", token::TYPE));
        assert!(has(&c, "color", token::PROPERTY));
        assert!(has(&c, "#fff", token::NUMBER));
        assert!(has(&c, "-2px", token::NUMBER));
        assert!(has(&c, "auto", token::CONSTANT));
        assert!(has(&c, "@media", token::KEYWORD));
    }

    #[test]
    fn shell_and_sql() {
        let s = toks("bash", "export A=1 # c\nif [ \"$A\" ]; then echo ${B}; fi");
        assert!(has(&s, "export", token::KEYWORD));
        assert!(has(&s, "# c", token::COMMENT));
        assert!(has(&s, "${B}", token::VARIABLE));
        let q = toks("sql", "SELECT id FROM t WHERE x IS NULL -- c");
        assert!(has(&q, "SELECT", token::KEYWORD));
        assert!(has(&q, "NULL", token::CONSTANT));
        assert!(has(&q, "-- c", token::COMMENT));
    }

    #[test]
    fn unknown_languages_are_plain() {
        assert!(lang_for("brainfudge").is_none());
        assert!(lang_for("").is_none());
        assert!(lang_for("TypeScript").is_some());
    }
}
