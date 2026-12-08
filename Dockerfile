FROM public.ecr.aws/docker/library/almalinux:10-kitten as BUILD

RUN dnf group install -y "Development Tools"
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
ENV PATH="/root/.cargo/bin:$PATH"

FROM BUILD as MOLD

ENV MOLD_VERSION=3.0.0
RUN curl -fsL https://github.com/rui314/mold/archive/refs/tags/v${MOLD_VERSION}.tar.gz -o mold-${MOLD_VERSION}.tar.gz \
    && tar xzvvf mold-${MOLD_VERSION}.tar.gz \
    && cd mold-${MOLD_VERSION} \
    && cargo build --release --locked \
    && ./install-mold.sh \
    && cargo clean

FROM BUILD
COPY --from=MOLD /usr/local/bin/mold /bin/mold

RUN mkdir -p /root/.cargo && \
    printf '%s\n' '[target.x86_64-unknown-linux-gnu]' \
                  'linker = "clang"' \
                  'rustflags = ["-C", "link-arg=-fuse-ld=mold"]' \
    >> /root/.cargo/config.toml

FROM BUILD as TOPCOAT

ENV TOPCOAT_VERSION="^0.10"
RUN cargo install topcoat-cli@${TOPCOAT_VERSION}

FROM BUILD
COPY --from=TOPCOAT /root/.cargo/bin/topcoat /bin/topcoat

RUN cargo build --release --locked && topcoat asset bundle

FROM public.ecr.aws/docker/library/almalinux:10-kitten-minimal
COPY --from=BUILD /src/target/release/idevgames /bin/idevgames
