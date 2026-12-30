// core/surfaces/gradient-looks.js: ready descriptions for gradientField(). Spread one, then change what the film needs:
//   gradientField({ ...GRADIENT_LOOKS['kiln'], loop: 6, calm: { side: 'right', size: 0.4 } })
// LOOK_NOTES says which ink reads on each look and when to use it.

export const GRADIENT_LOOKS = {
  'kiln': {
    ramp: [[0, '#170b0a'], [0.35, '#3d120f'], [0.6, '#a62f14'], [0.8, '#f08a2c'], [1, '#ffe2a6']],
    across: [[0, 0.02], [0.42, 0.12], [0.84, 1], [1, 0.72]], down: [[0, 0.05], [0.4, 0.22], [0.82, 0.96], [1, 0.8]],
    warp: { kind: 'soft', amount: 0.12, scale: 1.3 }, drift: { across: 0.04, down: 0.03 },
    calm: { side: 'left', size: 0.48 }, grain: 0.03,
  },
  'harbour': {
    ramp: [[0, '#04141c'], [0.3, '#08384a'], [0.55, '#0f7f8c'], [0.74, '#7fe0c4'], [0.86, '#1f8fa3'], [1, '#062636']],
    across: [[0, 0.9], [0.35, 0.3], [0.7, 0.75], [1, 0.1]], down: [[0, 0.15], [0.5, 0.7], [1, 0.25]], join: 'gap',
    warp: { kind: 'soft', amount: 0.3, scale: 1.2, evolve: 0.35 }, relief: 0.6, grain: 0.02,
  },
  'brass': {
    ramp: [[0, '#1d130b'], [0.24, '#6a4520'], [0.42, '#d9a653'], [0.5, '#fff3cf'], [0.58, '#c08a3c'], [0.78, '#4c2f17'], [1, '#e8bf78']],
    across: [[0, 0.1], [1, 0.95]], down: [[0, 0.6], [0.55, 0.2], [1, 0.75]],
    warp: { kind: 'waves', amount: 0.16, scale: 0.9, angle: 24, evolve: 0.25 }, relief: 1, grain: 0.012,
  },
  'night-lamp': {
    ramp: [[0, '#070a18'], [0.3, '#0d1a48'], [0.56, '#2b46b8'], [0.78, '#7fa0f5'], [0.92, '#ffd9a0'], [1, '#fff6e2']],
    across: [[0, 0], [0.42, 0.18], [0.8, 1], [1, 0.62]], down: [[0, 0.3], [0.44, 1], [0.8, 0.35], [1, 0.16]], join: 'product',
    warp: { kind: 'folds', amount: 0.16, scale: 0.8, angle: 70 }, drift: { down: 0.05 }, sparkle: { amount: 1, size: 0.003, gap: 0.045 },
    calm: { side: 'left', size: 0.44 }, grain: 0.025,
  },
  'signal': {
    ramp: [[0, '#0a0c14'], [1, '#131a2c']], across: [[0, 0], [1, 0.7]],
    ribbons: [
      { points: [[-0.1, 0.92], [0.28, 0.7], [0.55, 0.78], [0.82, 0.42], [1.1, 0.5]], width: 0.34, strength: 0.75, ramp: [[0, '#101a3d'], [0.5, '#4a1f7d'], [1, '#0f3f52']], sway: 0.03 },
      { points: [[-0.1, 0.86], [0.26, 0.62], [0.55, 0.74], [0.8, 0.36], [1.1, 0.44]], width: 0.075, travel: 1, sway: 0.03, ramp: [[0, '#27308f'], [0.3, '#7d3cff'], [0.52, '#ff5f8a'], [0.68, '#ffd08a'], [0.82, '#38d6c4'], [1, '#1b3f8f']] },
    ],
    warp: { kind: 'soft', amount: 0.05, scale: 1.4 }, grain: 0.022,
  },
  'risograph': {
    ramp: [[0, '#1f2a6b'], [0.3, '#3b49b0'], [0.52, '#ee5a64'], [0.76, '#ff9f7a'], [1, '#fff1d6']],
    across: [[0, 0.15], [0.55, 0.85], [1, 0.3]], down: [[0, 0.95], [0.6, 0.55], [1, 0.05]],
    screen: { kind: 'dots', gap: 0.0135, size: 0.33, color: '#fff1d6', opacity: 0.28, angle: 22 },
    drift: { across: 0.14, down: 0.12, rise: 0.05 }, paper: 0.09, grain: 0.05,
  },
  'milk': {
    ramp: [[0, '#fbfaf7'], [0.4, '#f1e9ee'], [0.65, '#d9cdf0'], [0.84, '#b7cdf6'], [1, '#ffd9c7']],
    across: [[0, 0.02], [0.5, 0.2], [0.85, 0.95], [1, 0.8]], down: [[0, 0.1], [0.6, 0.6], [1, 0.95]],
    warp: { kind: 'soft', amount: 0.3, scale: 1.1, evolve: 0.5 }, drift: { across: 0.08, down: 0.12, rise: 0.05 }, calm: { side: 'left', size: 0.44 }, grain: 0.012,
  },
  'moss': {
    ramp: [[0, '#0c1a10'], [0.34, '#1f4326'], [0.6, '#5d8a35'], [0.82, '#c9d767'], [1, '#fbf7cf']],
    across: [[0, 0.1], [0.6, 0.75], [1, 0.35]], down: [[0, 0.75], [0.5, 0.3], [1, 0.85]],
    warp: { kind: 'cells', amount: 0.13, scale: 3.2 }, relief: 0.7, grain: 0.025,
  },
  'bristle': {
    ramp: [[0, '#241033'], [0.3, '#5b1f6e'], [0.55, '#d6418f'], [0.78, '#ff8f6b'], [1, '#ffe7c2']],
    across: [[0, 0.05], [0.5, 0.5], [1, 0.95]], down: [[0, 0.35], [0.5, 0.75], [1, 0.3]],
    warp: { kind: 'brush', amount: 0.42, scale: 2.4, angle: -18, evolve: 0.6 }, drift: { across: 0.06, down: 0.08 }, paper: 0.05, grain: 0.03,
  },
  'graphite': {
    ramp: [[0, '#0b0c0e'], [0.36, '#1c1f24'], [0.58, '#4b515b'], [0.72, '#c4c9d1'], [0.8, '#6b727d'], [1, '#15171b']],
    across: [[0, 0], [0.45, 0.25], [1, 0.95]], down: [[0, 0.35], [0.5, 0.7], [1, 0.3]],
    warp: { kind: 'folds', amount: 0.24, scale: 0.9, angle: 60, evolve: 0.3 }, relief: 0.9,
    calm: { side: 'left', size: 0.42 }, grain: 0.018,
  },
  'last-flight': {
    ramp: [[0, '#07070b'], [0.1, '#120e18'], [0.32, '#0f1f45'], [0.58, '#4a6f9f'], [0.76, '#e9d2a8'], [0.88, '#ffa050'], [1, '#ff4d1a']],
    across: [[0, 0.74], [0.7, 1], [1, 0.84]], down: [[0, 0.24], [0.34, 0.4], [0.58, 0.7], [0.715, 1], [0.72, 0.06], [1, 0]],
    join: 'min', warp: { kind: 'soft', amount: 0.012, scale: 0.6 }, drift: { down: 0.02 }, grain: 0.02,
  },
  'soap-ring': {
    ramp: [[0, '#0a090e'], [0.12, '#1d1a1e'], [0.24, '#8f8460'], [0.32, '#efe3ae'], [0.42, '#d4659b'], [0.52, '#2f9c86'], [0.61, '#e9da86'], [0.69, '#e0669c'], [0.77, '#46b192'], [0.84, '#efd98c'], [0.91, '#dc74a4'], [1, '#6dbfa6']],
    across: [[0, 0], [0.6, 0.02], [1, 0.07]], down: [[0, 0], [0.42, 0.14], [0.7, 0.5], [1, 1]],
    join: 'screen', warp: { kind: 'waves', amount: 0.06, scale: 0.55, angle: 78 }, drift: { rise: 0.05 }, grain: 0.015,
  },
  'polar-cloud': {
    ramp: [[0, '#1a1f2b'], [0.35, '#414a5a'], [0.55, '#a08a92'], [0.7, '#f2bfae'], [0.82, '#f8f0d2'], [0.91, '#aee3d2'], [1, '#cdb8ea']],
    across: [[0, 0.3], [0.34, 1], [0.7, 0.7], [1, 0.4]], down: [[0, 0.72], [0.2, 1], [0.44, 0.42], [0.62, 0.1], [1, 0]],
    warp: { kind: 'brush', amount: 0.4, scale: 2.2, angle: 7, evolve: 0.6 }, calm: { side: 'bottom', size: 0.42, level: 0.12, strength: 0.75 }, grain: 0.02,
  },
  'drum-sand': {
    ramp: [[0, '#1c1108'], [0.2, '#2f1e0e'], [0.34, '#8c6330'], [0.44, '#2f1d0e'], [0.55, '#b5853f'], [0.64, '#3a2411'], [0.74, '#dcb165'], [0.82, '#50341a'], [0.91, '#ffedbf'], [1, '#8d6230']],
    across: [[0, 0.12], [0.6, 0.6], [1, 1]], down: [[0, 0.3], [0.55, 0.72], [1, 1]],
    join: 'product', warp: { kind: 'soft', amount: 0.05, scale: 1.2 }, relief: 0.8, grain: 0.03,
  },
  'cold-pink': {
    ramp: [[0, '#f1f2f5'], [0.3, '#d5dbe9'], [0.5, '#f0c3c2'], [0.62, '#f08f8a'], [0.74, '#8b8fc0'], [1, '#1f3a68']],
    across: [[0, 0], [0.7, 0.24], [1, 0.3]], down: [[0, 0], [0.5, 0.16], [0.75, 0.5], [1, 1]],
    join: 'screen', warp: { kind: 'soft', amount: 0.08, scale: 0.7 }, drift: { down: 0.05 }, paper: 0.04, grain: 0.03,
  },
};

/** ink: the text colour that reads on `side` ('light' or 'dark'), or null for a look that is not for words. */
export const LOOK_NOTES = {
  'kiln': { ink: 'light', side: 'left', use: 'a warm opening or a result; heat low on the right' },
  'harbour': { ink: null, use: 'a full-frame pause between two scenes; glassy water' },
  'brass': { ink: null, use: 'an award, a price, a premium reveal; hard glints' },
  'night-lamp': { ink: 'light', side: 'left', use: 'a quiet title; one lamp in the dark' },
  'signal': { ink: null, use: 'data, sound or speed; light runs along a line' },
  'risograph': { ink: null, use: 'a poster, a gig, a zine; printed dots on paper' },
  'milk': { ink: 'dark', side: 'left', use: 'a light product film; soft and clean' },
  'moss': { ink: null, use: 'nature, food, slow growth; soft cells' },
  'bristle': { ink: null, use: 'art, beauty, music; dry brush strokes' },
  'graphite': { ink: 'light', side: 'left', use: 'hardware and tools; dark metal folds' },
  'last-flight': { ink: 'light', side: 'top', use: 'an opening or an end; the last sun behind a hard horizon' },
  'soap-ring': { ink: 'light', side: 'top', use: 'music, play, colour; thin bands of a soap film under a black top' },
  'polar-cloud': { ink: 'light', side: 'bottom', use: 'calm wonder; long pale streaks in a dull sky' },
  'drum-sand': { ink: 'light', side: 'left', use: 'sound and rhythm; ring waves on sand that move with the bass' },
  'cold-pink': { ink: 'dark', side: 'top', use: 'a light, quiet film; the pink band opposite a sunset' },
};
