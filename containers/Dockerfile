# syntax=docker/dockerfile:1.7

# ============================================================================
# Base Rust + Linux desktop/media toolchain (Debian Bookworm for wide glibc compatibility)
# ============================================================================
FROM rust:1-bookworm AS base

ENV DEBIAN_FRONTEND=noninteractive \
    CARGO_TERM_COLOR=always

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        pkg-config \
        binutils \
        ffmpeg \
        fonts-dejavu-core \
        libfontconfig1-dev \
        libxkbcommon-dev \
        libwayland-dev \
        libx11-dev \
        libgl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /workspace

# ============================================================================
# Test container: runs unit, integration, SRT, protocol & FFmpeg render tests
# ============================================================================
FROM base AS test

CMD ["cargo", "test", "--workspace"]

# ============================================================================
# Package builder container: builds .deb, .rpm and .AppImage into /workspace/dist
# ============================================================================
FROM base AS package

ARG TARGETARCH

ENV APPIMAGE_EXTRACT_AND_RUN=1 \
    AUTO_DOWNLOAD_APPIMAGETOOL=0

RUN apt-get update && apt-get install -y --no-install-recommends \
        dpkg-dev \
        fakeroot \
        file \
        rpm \
        squashfs-tools \
    && rm -rf /var/lib/apt/lists/* \
    && case "${TARGETARCH:-amd64}" in \
        amd64) AI_ARCH="x86_64" ;; \
        arm64) AI_ARCH="aarch64" ;; \
        *) AI_ARCH="$(uname -m)" ;; \
       esac \
    && curl -fsSL "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${AI_ARCH}.AppImage" \
        -o /usr/local/bin/appimagetool \
    && chmod +x /usr/local/bin/appimagetool

CMD ["sh", "packaging/build-all.sh", "--deb", "--rpm", "--appimage"]
