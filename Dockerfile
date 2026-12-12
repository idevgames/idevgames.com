# Both stages use the server's distro release. The binary links against the
# build image's glibc, so building and running on the same AlmaLinux release
# keeps it runnable on the host; the runtime stage also guarantees every shared
# library the binary needs exists in the image.

FROM public.ecr.aws/docker/library/almalinux:10 AS BUILD

RUN dnf group install -y "Development Tools"
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.100.1
ENV PATH="/root/.cargo/bin:$PATH"
RUN cargo install topcoat-cli --version '^0.12' --locked

WORKDIR /src
# The build is locked and self-contained: sources, assets, and migrations are
# all present before Cargo runs.
COPY Cargo.toml Cargo.lock rust-toolchain.toml build.rs ./
COPY src ./src
COPY toasty ./toasty
COPY rustfmt.toml Justfile ./

RUN cargo build --release --locked
RUN topcoat asset bundle --release --bin idevgames

FROM public.ecr.aws/docker/library/almalinux:10-minimal

# The minimal image carries a passwd file but no useradd; add the service user
# by appending to it so the runtime can run unprivileged. The mount unit maps
# the host account's uid onto this one.
RUN printf 'idevgames:x:999:999:idevgames:/srv/idevgames:/sbin/nologin\n' >> /etc/passwd \
    && printf 'idevgames:x:999:\n' >> /etc/group \
    && mkdir -p /srv/idevgames/db \
    && chown -R 999:999 /srv/idevgames
WORKDIR /srv/idevgames

# The asset bundle is part of the release artifact: rendering an asset that is
# missing from the bundle panics at request time.
COPY --from=BUILD /src/target/release/idevgames /srv/idevgames/idevgames
COPY --from=BUILD /src/target/release/assets ./assets

# Defaults a container needs to start. dotenvy only fills variables that are
# unset, so the mounted .env supplies secrets and cannot silently redirect the
# database path.
ENV IDG_ADDRESS=0.0.0.0 \
    IDG_PORT=4000 \
    IDG_MAXDBCONNS=4 \
    DATABASE_URL=sqlite:/srv/idevgames/db/app.sqlite \
    RUST_LOG=info

USER 999:999
VOLUME ["/srv/idevgames/db"]
EXPOSE 4000

CMD ["/srv/idevgames/idevgames", "serve"]
