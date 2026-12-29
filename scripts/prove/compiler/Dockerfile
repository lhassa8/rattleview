FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends bash coreutils findutils grep sed gawk diffutils git curl ca-certificates xz-utils procps util-linux time file gcc libc6-dev && rm -rf /var/lib/apt/lists/*
RUN useradd -m b && mkdir /work && chown b /work
USER b
RUN curl --proto '=https' -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain nightly-2026-08-15 -t x86_64-unknown-linux-musl
ENV PATH=/home/b/.cargo/bin:/usr/local/bin:/usr/bin:/bin
WORKDIR /work
