fn main() {
    let dir = std::env::args().nth(1).expect("dir");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, size) in [("1mb", 1usize << 20), ("10mb", 10 << 20)] {
        std::fs::write(
            format!("{dir}/chat-{name}.md"),
            markdown_core::corpus::generate(42, size),
        )
        .unwrap();
    }
    std::fs::write(
        format!("{dir}/chat-stream-1mb.md"),
        markdown_core::corpus::generate(5, 1 << 20),
    )
    .unwrap();
}
