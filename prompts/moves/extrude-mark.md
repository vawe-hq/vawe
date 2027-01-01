# Extrude mark

**Use when** a logo has to become an object for a moment, at the open or the close of a film, and end as itself.
A flat SVG mark gains real sides, turns under studio light and goes back to flat colour. The parts gain their depth one after the other. Clip:
[extrude-mark.mp4](clips/extrude-mark.mp4). Demo: [demo/extrude-mark.html](demo/extrude-mark.html).

```js
// three.js page: see films/examples/three-star for the import map and renderer setup
vawe.three.studio(renderer, scene, { colors: ['#ffffff', '#ffd2a8'], kind: 'metal' });
const geometry = vawe.three.extrude('M-60 -6 C-60 -39 -33 -66 0 -66 C33 -66 60 -39 60 -6 Z', { depth: 0.42, bevel: 0.022 });
const mesh = new THREE.Mesh(geometry, [face, side]);   // group 0 is the two faces, group 1 the sides and bevel
vawe.onFrame((t) => {
  const k = carry(run(t, 1.1, 0.9)) * (1 - carry(run(t, 3.9, 0.8)));   // run(t, start, seconds) is 0..1
  mesh.scale.z = 0.02 + k * 0.98;                                       // depth, not a swap of models
  // flat: emissive colour that ignores the lights. solid: diffuse colour that takes them
  face.color.copy(cream).multiplyScalar(k * 0.7);
  face.emissive.copy(cream).multiplyScalar(1 - k * 0.6);
  mark.rotation.set(k * (0.3 - turn * 0.12), k * (-0.78 + turn * 1.45), 0);
  renderer.render(scene, camera);
});
```

Sound: no sound in the demo. In a film, one low soft hit at 1.1 s.

`extrude` reads M, L, H, V, C, Q and Z only, takes SVG coordinates (y down) and centres each part, so give each mesh the middle of its own path. A long lens (22 degrees) keeps the flat mark undistorted. The sides have their own colour: that is what makes the depth read.

Looks (ground, type, radius, accent) live in `demo/demo.css`; this snippet keeps neutral tokens.
