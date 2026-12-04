FROM node:22-bookworm-slim

ENV PUPPETEER_CACHE_DIR=/opt/puppeteer \
    HOME=/tmp

RUN apt-get update \
 && apt-get install -y --no-install-recommends ffmpeg unzip fonts-liberation fonts-noto-color-emoji fontconfig ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --create-home --uid 1001 vawe

WORKDIR /vawe
COPY package.json package-lock.json .puppeteerrc.cjs ./
RUN PUPPETEER_SKIP_DOWNLOAD=1 npm ci --ignore-scripts \
 && apt-get update \
 && npx puppeteer browsers install chrome --install-deps \
 && rm -rf /var/lib/apt/lists/*

COPY --chown=vawe:vawe . .
RUN node generators/media/fonts.mjs
USER vawe

# Films and output live in the mounted work directory. On Linux add --user "$(id -u):$(id -g)" so the mount is writable.
WORKDIR /work
ENTRYPOINT ["/vawe/bin/vawe"]
