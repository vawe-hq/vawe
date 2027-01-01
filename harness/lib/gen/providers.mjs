// The five services `vawe gen` can call. Each field name comes from the service's own docs (the `docs` URL), checked on CHECKED.
export const CHECKED = '2027-01-01';

const HIGGSFIELD_RATIO = { '16:9': '16:9', '9:16': '9:16', '1:1': '1:1' };
const FAL_SIZE = { '16:9': 'landscape_16_9', '9:16': 'portrait_16_9', '1:1': 'square_hd' };
const OPENAI_SIZE = { '16:9': '1536x864', '9:16': '864x1536', '1:1': '1024x1024' };

const urls = (list) => (list ?? []).filter((x) => x?.url).map((x) => ({ url: x.url }));
const done = (files) => (files.length ? { state: 'done', files } : { state: 'failed', why: 'the service said done but sent no file' });
const failed = (why) => ({ state: 'failed', why: why || 'no reason given' });
const refused = (why) => ({ state: 'refused', why });
const WAIT = { state: 'wait' };
const withIf = (key, value) => (value ? { [key]: value } : {});

const higgsfield = {
  label: 'Higgsfield',
  env: ['HF_API_KEY_ID', 'HF_API_KEY_SECRET'],
  auth: ([id, secret]) => ({ Authorization: `Key ${id}:${secret}` }),
  base: 'https://api.higgsfield.ai',
  docs: 'https://docs.higgsfield.ai/docs/',
  pricing: 'https://docs.higgsfield.ai/docs/llms.txt',
  terms: 'https://higgsfield.ai/terms-of-use-agreement',
  idempotent: true,
  image: { model: (from) => (from ? 'meta/muse-image-2.0/edit' : 'meta/muse-image-2.0/text-to-image') },
  video: { model: (from) => `alibaba/happy-wan/${from ? 'image' : 'text'}-to-video`, seconds: { min: 2, max: 45 } },
  request: ({ kind, model, prompt, source, seconds, ratio }) => ({
    path: `/${model}`,
    body: kind === 'image'
      ? { prompt, aspect_ratio: HIGGSFIELD_RATIO[ratio], resolution: '2k', ...withIf('image_urls', source && [source]) }
      : { prompt, duration: seconds, resolution: '1080p', aspect_ratio: HIGGSFIELD_RATIO[ratio], generate_audio: true, ...withIf('image_url', source) },
  }),
  async upload(http, { bytes, mime }) {
    const slot = await http.api('/files/generate-upload-url', { content_type: mime });
    await http.put(slot.upload_url, slot.upload_headers, bytes);
    return slot.public_url;
  },
  started: (j) => j.status_url && { statusUrl: j.status_url },
  read(j) {
    if (j.status === 'queued' || j.status === 'in_progress') return WAIT;
    if (j.status === 'completed') return done(urls(j.video ? [j.video] : j.images));
    if (j.status === 'nsfw') return refused('the service marked it nsfw');
    return failed(j.error ?? `status ${j.status}`);
  },
};

const fal = {
  label: 'fal',
  env: ['FAL_KEY'],
  auth: ([key]) => ({ Authorization: `Key ${key}` }),
  base: 'https://queue.fal.run',
  docs: 'https://fal.ai/docs/model-endpoints/queue.md',
  pricing: 'https://fal.ai/pricing',
  terms: 'https://fal.ai/legal/terms-of-service',
  image: { model: () => 'fal-ai/flux/schnell', noFrom: true },
  video: { model: (from) => `fal-ai/kling-video/v2.5-turbo/pro/${from ? 'image' : 'text'}-to-video`, seconds: { only: [5, 10] } },
  request: ({ kind, model, prompt, source, seconds, ratio }) => ({
    path: `/${model}`,
    body: kind === 'image'
      ? { prompt, image_size: FAL_SIZE[ratio], num_images: 1, output_format: 'png', ...withIf('image_url', source) }
      : { prompt, duration: String(seconds), ...(source ? { image_url: source } : { aspect_ratio: ratio }) },
  }),
  inline: (mime, data) => `data:${mime};base64,${data}`,
  started: (j) => j.status_url && j.response_url && { statusUrl: j.status_url, resultUrl: j.response_url },
  read(j) {
    if (j.status === 'IN_QUEUE' || j.status === 'IN_PROGRESS') return WAIT;
    if (j.status !== 'COMPLETED' || j.error) return failed(j.error ?? `status ${j.status}`);
    return { state: 'fetch' };
  },
  result(j) {
    if (j.has_nsfw_concepts?.[0]) return refused('the safety checker flagged the picture');
    return done(urls(j.video ? [j.video] : j.images));
  },
};

const KIE_UPLOAD = 'https://kieai.redpandaai.co';
const kie = {
  label: 'kie.ai',
  env: ['KIE_API_KEY'],
  auth: ([key]) => ({ Authorization: `Bearer ${key}` }),
  base: 'https://api.kie.ai',
  alsoKeyed: [KIE_UPLOAD],
  docs: 'https://docs.kie.ai/market/common/get-task-detail',
  pricing: 'https://kie.ai/pricing',
  terms: 'https://kie.ai/terms-of-use',
  // kie.ai answers HTTP 200 and puts the real status in `code`.
  status: (j, http) => (typeof j.code === 'number' && j.code !== 200 ? j.code : http),
  image: { model: (from) => `google/nano-banana${from ? '-edit' : ''}` },
  video: { model: () => 'kling-3.0/video', seconds: { min: 3, max: 15 } },
  request: ({ kind, model, prompt, source, seconds, ratio }) => ({
    path: '/api/v1/jobs/createTask',
    body: {
      model,
      input: kind === 'image'
        ? { prompt, output_format: 'png', aspect_ratio: ratio, ...withIf('image_urls', source && [source]) }
        : { prompt, sound: false, duration: String(seconds), mode: 'std', multi_shots: false, aspect_ratio: ratio, ...withIf('image_urls', source && [source]) },
    },
  }),
  async upload(http, { bytes, mime, name }) {
    const res = await http.api(`${KIE_UPLOAD}/api/file-base64-upload`, { base64Data: fal.inline(mime, bytes.toString('base64')), uploadPath: 'vawe', fileName: name });
    return res.data?.downloadUrl;
  },
  started: (j) => j.data?.taskId && { statusUrl: `https://api.kie.ai/api/v1/jobs/recordInfo?taskId=${encodeURIComponent(j.data.taskId)}` },
  read(j) {
    const d = j.data ?? {};
    if (['waiting', 'queuing', 'generating'].includes(d.state)) return WAIT;
    if (d.state !== 'success') return failed(d.failMsg || d.failCode || `state ${d.state}`);
    return done((JSON.parse(d.resultJson || '{}').resultUrls ?? []).map((url) => ({ url })));
  },
};

const openai = {
  label: 'OpenAI',
  env: ['OPENAI_API_KEY'],
  auth: ([key]) => ({ Authorization: `Bearer ${key}` }),
  base: 'https://api.openai.com',
  docs: 'https://developers.openai.com/api/docs/guides/image-generation',
  pricing: 'https://developers.openai.com/api/docs/pricing',
  terms: 'https://openai.com/policies/services-agreement/',
  sync: true,
  refusal: (j) => j.error?.code === 'moderation_blocked',
  image: { model: () => 'gpt-image-2.6-sunburst' },
  request: ({ model, prompt, source, ratio }) => ({
    path: source ? '/v1/images/edits' : '/v1/images/generations',
    body: { model, prompt, size: OPENAI_SIZE[ratio], output_format: 'png', ...withIf('images', source && [{ image_url: source }]) },
  }),
  inline: fal.inline,
  read: (j) => done((j.data ?? []).filter((x) => x.b64_json).map((x) => ({ b64: x.b64_json }))),
};

const gemini = {
  label: 'Gemini',
  env: ['GEMINI_API_KEY'],
  auth: ([key]) => ({ 'x-goog-api-key': key, 'Api-Revision': '2026-05-20' }),
  base: 'https://generativelanguage.googleapis.com',
  docs: 'https://ai.google.dev/gemini-api/docs/image-generation',
  pricing: 'https://ai.google.dev/gemini-api/docs/pricing',
  terms: 'https://ai.google.dev/gemini-api/terms',
  sync: true,
  image: { model: () => 'gemini-nano-banana-3' },
  video: { model: () => 'gemini-omni-1.2-flash', seconds: { min: 3, max: 15 } },
  request: ({ kind, model, prompt, source, seconds, ratio }) => ({
    path: '/v1beta/interactions',
    body: {
      model,
      input: [...(source ? [{ type: 'image', ...source }] : []), { type: 'text', text: prompt }],
      response_format: kind === 'image'
        ? { type: 'image', mime_type: 'image/png', aspect_ratio: ratio, image_size: '2K' }
        : { type: 'video', aspect_ratio: ratio === '9:16' ? '9:16' : '16:9', duration: `${seconds}s` },
    },
  }),
  inline: (mime, data) => ({ mime_type: mime, data }),
  read(j) {
    if (j.status !== 'completed') return failed(j.errors?.[0]?.message ?? `status ${j.status}`);
    const parts = (j.steps ?? []).filter((s) => s.type === 'model_output').flatMap((s) => s.content ?? []);
    const files = parts.filter((c) => (c.type === 'image' || c.type === 'video') && (c.data || c.uri)).map((c) => (c.data ? { b64: c.data } : { url: c.uri }));
    if (files.length) return done(files);
    return failed(parts.find((c) => c.text)?.text ?? 'the answer holds no picture or clip');
  },
};

export const PROVIDERS = { higgsfield, fal, kie, openai, gemini };
