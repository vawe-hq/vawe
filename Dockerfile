FROM node:22-bookworm-slim

ENV PUPPETEER_CACHE_DIR=/opt/puppeteer \
    VAWE_UNATTENDED=1

RUN apt-get update \
 && apt-get install -y --no-install-recommends ffmpeg unzip fonts-liberation fonts-noto-color-emoji fontconfig ca-certificates \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /vawe
COPY package.json package-lock.json .puppeteerrc.cjs ./
RUN PUPPETEER_SKIP_DOWNLOAD=1 npm ci --ignore-scripts \
 && apt-get update \
 && npx puppeteer browsers install chrome --install-deps \
 && rm -rf /var/lib/apt/lists/*

COPY . .
RUN useradd --create-home --uid 1001 vawe \
 && chown -R vawe:vawe /vawe /opt/puppeteer
USER vawe

# Films and output live in the mounted work directory: docker run --init -v "$PWD:/work" vawe batch films/x/page.html --data-dir rows
WORKDIR /work
ENTRYPOINT ["/vawe/bin/vawe"]
