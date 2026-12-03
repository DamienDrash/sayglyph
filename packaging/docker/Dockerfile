# Sayglyph's MCP server in a container: for the official MCP Registry (ghcr.io image),
# registries that test MCP servers automatically (Glama) and people who prefer containers.
# It installs the command line program and the model host from the released Linux .deb,
# after checking the .deb against the release's SHA256SUMS. Nothing is compiled here.
#
#   docker build -t sayglyph packaging/docker
#   docker run -i --rm -v sayglyph-data:/data -e SAYGLYPH_DB_KEY=<64 hex> sayglyph
#
# What works in a container: clean_text (rules; with the local model after
# `sayglyph models download qwen3-4b` into the volume), transcribe_file on files mounted
# into the container (after downloading a Whisper model), dictionary, snippets, stats.
# The microphone and typing into apps are not part of the MCP server anyway.
# There is no keychain in a container: the database key comes from SAYGLYPH_DB_KEY. The image
# has a throwaway demo key and an empty data folder so automated checks can start the server;
# for real use pass your own key and keep /data in a volume.
FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0

ARG VERSION=v1.0.0

LABEL io.modelcontextprotocol.server.name="io.github.DamienDrash/sayglyph" \
      org.opencontainers.image.title="Sayglyph MCP server" \
      org.opencontainers.image.description="Local dictation tools for AI assistants: clean up text, transcribe audio files, dictionary and snippets. No network, no microphone." \
      org.opencontainers.image.source="https://github.com/DamienDrash/sayglyph" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0"

RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl \
      libasound2t64 libdbus-1-3 libgomp1 libxkbcommon0 \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /tmp/sayglyph
RUN set -eu; v="${VERSION#v}"; deb="Sayglyph_${v}_amd64.deb"; \
    curl -fsSLO "https://github.com/DamienDrash/sayglyph/releases/download/${VERSION}/${deb}"; \
    curl -fsSLO "https://github.com/DamienDrash/sayglyph/releases/download/${VERSION}/SHA256SUMS"; \
    grep " ${deb}\$" SHA256SUMS | sha256sum -c -; \
    dpkg-deb -x "${deb}" root; \
    install -m 0755 root/usr/bin/sayglyph-cli /usr/local/bin/sayglyph; \
    install -m 0755 root/usr/bin/sayglyph-llm /usr/local/bin/sayglyph-llm; \
    if ldd /usr/local/bin/sayglyph /usr/local/bin/sayglyph-llm | grep 'not found'; then exit 1; fi; \
    rm -rf /tmp/sayglyph

RUN useradd --create-home --uid 10001 app && mkdir /data && chown app /data
USER app
WORKDIR /home/app

# The model host is found next to the program (/usr/local/bin), not through a variable.
# Demo key for automated checks only (not a secret: the data folder starts empty).
ENV SAYGLYPH_HOME=/data \
    SAYGLYPH_DB_KEY=0000000000000000000000000000000000000000000000000000000000000000

ENTRYPOINT ["sayglyph"]
CMD ["mcp"]
