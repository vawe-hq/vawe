FROM node:22-bookworm-slim

ENV VAWE_ENGINE_CACHE=/opt/vawe-engine \
    HOME=/tmp

WORKDIR /vawe
COPY package.json package-lock.json ./
RUN apt-get update \
 && apt-get install -y --no-install-recommends ffmpeg fonts-liberation fonts-noto-color-emoji fontconfig ca-certificates \
 && npm ci --omit=dev --ignore-scripts \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --create-home --uid 1001 vawe

COPY --chown=vawe:vawe . .
RUN node harness/lib/engine-install.mjs && node generators/media/fonts.mjs
USER vawe

# Films and output live in the mounted work directory. On Linux add --user "$(id -u):$(id -g)" so the mount is writable.
WORKDIR /work
ENTRYPOINT ["/vawe/bin/vawe"]
