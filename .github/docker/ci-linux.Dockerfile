# Pre-built Linux CI image for stremio-lightning.
# Keeps the same ubuntu:questing base as the release workflow while baking in
# system dev libraries, Rust stable (rustfmt + clippy), and cargo-nextest so CI
# never depends on live Ubuntu mirrors or reinstalls toolchains on every commit.
FROM ubuntu:questing

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

RUN set -eux; \
    printf 'Acquire::Retries "5";\nAcquire::http::Timeout "15";\n' > /etc/apt/apt.conf.d/80-retries; \
    if ! apt-get update; then \
      sed -i -E 's|https?://(archive|security)\.ubuntu\.com/ubuntu/?|https://mirrors.edge.kernel.org/ubuntu/|g' /etc/apt/sources.list.d/ubuntu.sources; \
      apt-get update; \
    fi; \
    apt-get install -y --no-install-recommends \
      build-essential \
      ca-certificates \
      clang \
      curl \
      git \
      libegl-dev \
      libfontconfig-dev \
      libgl-dev \
      libmpv-dev \
      librsvg2-dev \
      libudev-dev \
      libwayland-dev \
      libx11-dev \
      libxkbcommon-dev \
      mold \
      pkg-config; \
    rm -rf /var/lib/apt/lists/*; \
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y \
      --default-toolchain stable \
      --profile minimal \
      --component rustfmt,clippy; \
    curl -LsSf https://get.nexte.st/latest/linux | tar zxf - -C /usr/local/cargo/bin; \
    chmod -R a+rX /usr/local/rustup /usr/local/cargo; \
    rustc --version; \
    cargo clippy --version; \
    cargo nextest --version
