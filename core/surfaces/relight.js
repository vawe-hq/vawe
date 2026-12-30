// core/surfaces/relight.js: a light that travels over a flat picture, so its relief shows. The picture's
// own brightness is the height: bright is near. Works best on a picture that was lit softly from the front.
//
//   const scene = relight(img, { centre: [0.64, 0.5], size: 1 });
//   vawe.onFrame((t) => scene.draw(t, { light: [x, y, z], power: 1 }));
//
// light: x and y are in picture widths from the picture's top left, z is the height above it.

import { shaderField } from './shader-field.js';

function boxBlur(values, w, h, radius) {
  const pass = (src, step, lines, length, stride) => {
    const out = new Float32Array(src.length);
    for (let line = 0; line < lines; line++) {
      const at = (i) => src[line * stride + Math.max(0, Math.min(length - 1, i)) * step];
      let sum = 0;
      for (let i = -radius; i <= radius; i++) sum += at(i);
      for (let i = 0; i < length; i++) {
        out[line * stride + i * step] = sum / (radius * 2 + 1);
        sum += at(i + radius + 1) - at(i - radius);
      }
    }
    return out;
  };
  return pass(pass(values, 1, h, w, w), w, w, h, 1);
}

// The map holds the normal in red and green and the height in blue. Two blurs: the wide one gives the
// round form of the thing, the narrow one its fine relief.
export function normalMap(gray, w, h, { form = 18, detail = 2, depth = 46, grain = 9 } = {}) {
  const wide = boxBlur(boxBlur(gray, w, h, form), w, h, form), fine = boxBlur(gray, w, h, detail);
  const out = new Uint8ClampedArray(w * h * 4);
  const slope = (map, x, y, dx, dy) => (map[Math.min(h - 1, y + dy) * w + Math.min(w - 1, x + dx)] - map[Math.max(0, y - dy) * w + Math.max(0, x - dx)]) / 2;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const nx = -(slope(wide, x, y, 1, 0) * depth + slope(fine, x, y, 1, 0) * grain);
      const ny = -(slope(wide, x, y, 0, 1) * depth + slope(fine, x, y, 0, 1) * grain);
      const length = Math.hypot(nx, ny, 1), i = (y * w + x) * 4;
      out[i] = 127.5 + (nx / length) * 127.5;
      out[i + 1] = 127.5 + (ny / length) * 127.5;
      out[i + 2] = wide[y * w + x] * 255;
      out[i + 3] = 255;
    }
  }
  return out;
}

const FRAG = `
uniform sampler2D u_picture;
uniform sampler2D u_normals;
uniform vec3 u_light;
uniform vec2 u_centre;
uniform float u_size;
uniform float u_power;
uniform vec3 u_tint;
void main() {
  float side = u_size * u_res.y;
  vec2 px = vec2(gl_FragCoord.x, u_res.y - gl_FragCoord.y);
  vec2 uv = (px - u_centre * u_res) / side + 0.5;
  vec2 inside = step(vec2(0.0), uv) * step(uv, vec2(1.0));
  float on = inside.x * inside.y;
  vec3 map = texture2D(u_normals, uv).rgb;
  vec2 nxy = (map.rg * 2.0 - 1.0) * on;
  vec3 n = vec3(nxy, sqrt(max(0.0, 1.0 - dot(nxy, nxy))));
  float height = map.b * on;
  vec3 to = u_light - vec3(uv, height * 0.3);
  vec3 l = normalize(to);
  float shadow = 1.0;
  for (int i = 1; i <= 24; i++) {
    float k = float(i) / 64.0;
    float ground = texture2D(u_normals, uv + to.xy * k).b * 0.3;
    float ray = height * 0.3 + to.z * k;
    shadow = min(shadow, 1.0 - clamp((ground - ray) * 14.0, 0.0, 0.85) * on);
  }
  float diffuse = max(0.0, dot(n, l));
  float shine = pow(max(0.0, dot(n, normalize(l + vec3(0.0, 0.0, 1.0)))), 28.0);
  float falloff = 1.0 / (1.0 + dot(to.xy, to.xy) * 1.6);
  float tone = dot(texture2D(u_picture, uv).rgb, vec3(0.3333));
  float albedo = mix(0.035, pow(tone, 0.6), on * smoothstep(0.07, 0.17, tone));
  float wall = 1.0 - smoothstep(0.07, 0.17, tone * on);
  float lit = diffuse * shadow * falloff * u_power * 2.1;
  vec3 col = albedo * (0.07 + lit * u_tint) + shine * shadow * falloff * u_power * 0.22 * u_tint * (1.0 - wall);
  col += u_tint * wall * falloff * falloff * u_power * 0.035;
  gl_FragColor = vec4(col * smoothstep(0.0, 0.25, u_power), 1.0);
}`;

export function relight(image, { centre = [0.5, 0.5], size = 1, tint = [1, 0.86, 0.68], parent, pixelRatio = 1, ...map } = {}) {
  const w = image.naturalWidth || image.width, h = image.naturalHeight || image.height;
  const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h });
  const ctx = canvas.getContext('2d');
  ctx.drawImage(image, 0, 0);
  const data = ctx.getImageData(0, 0, w, h);
  const gray = Float32Array.from({ length: w * h }, (_, i) => (data.data[i * 4] + data.data[i * 4 + 1] + data.data[i * 4 + 2]) / 765);
  data.data.set(normalMap(gray, w, h, map));
  ctx.putImageData(data, 0, 0);
  const field = shaderField(FRAG, { parent, pixelRatio, textures: { u_picture: image, u_normals: canvas }, uniforms: { u_centre: centre, u_size: size, u_tint: tint } });
  return { canvas: field.canvas, draw: (t, { light, power = 1 }) => field.draw(t, { u_light: light, u_power: power }) };
}
