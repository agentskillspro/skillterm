# Recording environment for the README and website demos.
# Built and run by scripts/record-demos.sh; not part of the product.
FROM ghcr.io/charmbracelet/vhs:latest

# Keep man pages (Debian's docker images strip them) so `generate` reads real docs.
RUN rm -f /etc/dpkg/dpkg.cfg.d/docker /etc/dpkg/dpkg.cfg.d/excludes \
 && apt-get update \
 && apt-get install -y --no-install-recommends zsh jq man-db less ca-certificates \
 && apt-get install -y --reinstall --no-install-recommends jq \
 && rm -rf /var/lib/apt/lists/*

COPY skillterm /usr/local/bin/skillterm
COPY fixtures /demo/fixtures
COPY claude-replay.sh /usr/local/bin/claude
COPY zshrc /root/.zshrc

ENV HOME=/root \
    SKILLTERM_HOME=/root/.skillterm \
    SHELL=/usr/bin/zsh \
    TERM=xterm-256color
RUN mkdir -p /root/.claude /root/.skillterm \
 && chmod +x /usr/local/bin/claude /usr/local/bin/skillterm
COPY config.toml /root/.skillterm/config.toml
WORKDIR /root
