# What the proofs run in. The compiler isn't in it: scripts/prove/setup.sh puts that in a volume.
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends curl ca-certificates git procps zstd && rm -rf /var/lib/apt/lists/*
RUN useradd -m b && mkdir /work && chown b /work
USER b
WORKDIR /work
