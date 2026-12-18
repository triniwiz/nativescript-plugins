# glibc 2.28 builds for x64 and arm64: zig supplies the glibc 2.28 link stubs, Ubuntu 22.04
# supplies GTK 4.6 (headers, .pc files and libraries) per architecture.
FROM ubuntu:22.04
ENV DEBIAN_FRONTEND=noninteractive
RUN dpkg --add-architecture arm64 \
 && sed -i "s|^deb http|deb [arch=amd64] http|" /etc/apt/sources.list \
 && for s in jammy jammy-updates jammy-security; do echo "deb [arch=arm64] http://ports.ubuntu.com/ubuntu-ports $s main restricted universe multiverse"; done > /etc/apt/sources.list.d/arm64.list \
 && apt-get update && apt-get install -y --no-install-recommends build-essential pkg-config curl ca-certificates git python3-pip xz-utils
RUN pip3 install -q ziglang==0.13.0.post1
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --target x86_64-unknown-linux-gnu,aarch64-unknown-linux-gnu
ENV PATH=/root/.cargo/bin:$PATH
RUN cargo install -q --locked cargo-zigbuild
COPY sysroot.sh /usr/local/bin/sysroot.sh
RUN sysroot.sh amd64 x86_64-linux-gnu && sysroot.sh arm64 aarch64-linux-gnu && rm -rf /var/lib/apt/lists/*
