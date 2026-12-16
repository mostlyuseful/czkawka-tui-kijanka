FROM rust:1.100.1-slim-trixie@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578 AS rust
WORKDIR /build
COPY Cargo.toml Cargo.lock LICENSE mise.toml ./
COPY src src
COPY patches patches
COPY packaging/notices.sh packaging/
RUN mkdir .cargo && cargo vendor --locked --versioned-dirs vendor > .cargo/config.toml && \
    bash packaging/notices.sh > THIRD-PARTY.txt

FROM rust AS deb
ENV CARGO_BUILD_JOBS=4
RUN --network=none cargo build --frozen --release --bin kijanka
COPY . .
ARG VERSION
RUN --network=none \
    mkdir /out && bash packaging/debian/build.sh "$VERSION" /out && \
    dpkg -i /out/*.deb && test "$(kijanka --version)" = "kijanka $VERSION" && \
    kijanka --help >/dev/null && dpkg -r kijanka

FROM archlinux:base-devel@sha256:77c25013573c376b92eb96021aa0e2920d7430c0cb81c44dcfe98838d4b05b4a AS arch
COPY --from=rust /usr/local/rustup /usr/local/rustup
COPY --from=rust /usr/local/cargo/bin /usr/local/cargo/bin
ENV PATH="/usr/local/cargo/bin:${PATH}" RUSTUP_HOME=/usr/local/rustup CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
RUN useradd -m builder && mkdir /out && chown builder /out
COPY --from=rust --chown=builder /build /build
USER builder
ENV HOME=/home/builder
WORKDIR /build
RUN --network=none cargo build --frozen --release --bin kijanka --target-dir packaging/arch/src/target
COPY --chown=builder . .
WORKDIR /build/packaging/arch
# Cargo comes from the same pinned toolchain as Debian, outside pacman.
# Repackage the native release built above; normal standalone makepkg
# runs build() and check() itself. The installed binary is tested below.
RUN --network=none PKGDEST=/out PKGEXT=.pkg.tar.zst makepkg --repackage --nodeps --noconfirm
USER root
ARG VERSION
RUN --network=none pacman -U --noconfirm /out/*.pkg.tar.zst && \
    test "$(kijanka --version)" = "kijanka $VERSION" && kijanka --help >/dev/null && \
    pacman -R --noconfirm kijanka

FROM rust AS sources
COPY . .
ARG VERSION
RUN mkdir /out && tar -czf "/out/kijanka-$VERSION-source.tar.gz" --transform="s,^,kijanka-$VERSION/," .

FROM scratch AS packages
COPY --from=deb /out/ /
COPY --from=arch /out/ /
COPY --from=sources /out/ /
