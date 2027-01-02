// SPDX-License-Identifier: GPL-3.0-only
// A small project with one of everything that the reader knows, for stage.js.
(function (make) {
'use strict';
const { prop, group, mask, shape, markers, folder, solid, footage, comp, transform, layer } = make;
const ease = (speed, influence) => ({ speed, influence });

const shots = folder('Shots');
const red = solid('Red Solid 1', [0.9, 0.2, 0.1], 640, 360);
const clip = footage('интервью.mov', '/work/footage/интервью.mov', {
  item: { parentFolder: shots, hasAudio: true, duration: 20 },
  source: { conformFrameRate: 24, loop: 2, hasAlpha: true, alphaMode: AlphaMode.PREMULTIPLIED },
  proxy: '/work/proxies/interview.mov',
});
const row = footage('shot', 'D:\\stock\\shot_0010.png', { missing: true, item: { parentFolder: shots, duration: 2 } });
const film = footage('film.mov', '/work/footage/film.mov', {
  item: { frameRate: 29.97 },
  source: { fieldSeparationType: FieldSeparationType.LOWER_FIELD_FIRST, removePulldown: PulldownPhase.WSSWW },
});

const inner = comp('Inner', [
  layer('Box', {
    is: { source: red },
    transform: transform({
      opacity: prop('ADBE Opacity', 'Opacity', 'OneD', {
        keys: [
          { t: 0, v: 0, out: 'BEZIER', easeOut: [ease(0, 100 / 3)] },
          { t: 1, v: 100, in: 'BEZIER', easeIn: [ease(0, 100 / 3)], out: 'HOLD' },
          { t: 2, v: 40 },
        ],
        // With handles a third long the curve is 3x² - 2x³.
        at: (t) => t < 1 ? 100 * (3 * t * t - 2 * t * t * t) : 100,
      }),
    }),
  }),
], { frameDuration: 1 / 29.97, duration: 300 / 29.97, workAreaStart: 30 / 29.97, workAreaDuration: 60 / 29.97 });

const control = layer('Control', {
  is: { source: red, nullLayer: true, threeDLayer: true, startTime: 1, stretch: 200, autoOrient: AutoOrientType.ALONG_PATH },
  transform: transform({
    position: prop('ADBE Position', 'Position', 'ThreeD_SPATIAL', {
      keys: [
        { t: 1, v: [0, 0, 0], tout: [50, 0, 0] },
        { t: 3, v: [300, 0, 0], tin: [-50, 0, 0], tout: [50, 0, 0], roving: true },
        { t: 5, v: [600, 0, 0], tin: [-50, 0, 0] },
      ],
      // Linear keys go evenly along the way.
      at: (t) => [(t - 1) * 150, 0, 0],
    }),
    rotation: prop('ADBE Rotate Z', 'Rotation', 'OneD', { value: 5, x: 'wiggle(2, 10)' }),
  }),
});
const mov = layer('Interview', {
  is: {
    source: clip, parent: control, timeRemapEnabled: true, label: 11, motionBlur: true, comment: 'keep',
    frameBlendingType: FrameBlendingType.PIXEL_MOTION, blendingMode: BlendingMode.SILHOUETE_ALPHA,
    marker: markers([{ t: 2, comment: 'cut', duration: 1, label: 3 }, { t: 4, chapter: 'One' }]),
  },
  transform: transform({
    position: prop('ADBE Position', 'Position', 'ThreeD_SPATIAL', { separated: true }),
    x: prop('ADBE Position_0', 'X Position', 'OneD', { value: 12 }),
    y: prop('ADBE Position_1', 'Y Position', 'OneD', { value: 34 }),
  }),
  groups: [
    prop('ADBE Time Remapping', 'Time Remap', 'OneD', {
      keys: [{ t: 0, v: 0 }, { t: 10, v: 5 }], at: (t) => t / 2,
    }),
    group('ADBE Mask Parade', 'Masks', [
      mask('Mask 1', prop('ADBE Mask Shape', 'Mask Path', 'SHAPE', {
        value: shape([[0, 0], [100, 0], [100, 100], [0, 100]], { radii: [20], segments: [1], along: [0.5] }),
      }), { mode: 'SUBTRACT', inverted: true, feather: prop('ADBE Mask Feather', 'Mask Feather', 'TwoD', { value: [4, 8] }) }),
      mask('Mask 2', prop('ADBE Mask Shape', 'Mask Path', 'SHAPE', { value: shape([[0, 0], [50, 50]], { closed: false }) }),
        { mode: 'NONE', blur: 'OFF' }),
    ]),
    group('ADBE Effect Parade', 'Effects', [
      group('tc Glow+', 'Star Glow', [
        prop('tc Glow+-0001', 'Strength', 'OneD', { value: 7, changed: true }),
        prop('tc Glow+-0002', 'Source', 'LAYER_INDEX', { value: 1 }),
        prop('tc Glow+-0003', 'Mask', 'MASK_INDEX', { value: 2 }),
        prop('tc Glow+-0004', 'Ramp', 'CUSTOM_VALUE', { changed: true }),
        prop('tc Glow+-0005', 'Centre', 'TwoD_SPATIAL', { value: [3, 4] }),
      ], { enabled: false }),
    ]),
    group('ADBE Audio Group', 'Audio', [prop('ADBE Audio Levels', 'Audio Levels', 'TwoD', { value: [-6, -6] })]),
    group('ADBE Layer Styles', 'Layer Styles', [
      group('ADBE Blend Options Group', 'Blending Options', [prop('ADBE Global Angle2', 'Global Light Angle', 'OneD', { value: 120 })]),
      group('dropShadow/enabled', 'Drop Shadow', [prop('dropShadow/distance', 'Distance', 'OneD', { value: 9, changed: true })], { enabled: true }),
    ]),
    group('ADBE Material Options Group', 'Material Options', [
      prop('ADBE Light Transmission', 'Light Transmission', 'OneD', { value: 50, changed: true }),
      prop('ADBE Ambient Coefficient', 'Ambient', 'OneD', { value: 100 }),
    ]),
  ],
});
const nested = layer('Nested', {
  is: { source: inner, collapseTransformation: true, stretch: -100, startTime: 10, hasTrackMatte: true, trackMatteLayer: mov, trackMatteType: TrackMatteType.LUMA_INVERTED },
});
const words = layer('Words', { matchName: 'ADBE Text Layer', is: { guideLayer: true }, groups: [
  group('ADBE Text Properties', 'Text', [prop('ADBE Text Document', 'Source Text', 'TEXT_DOCUMENT', { value: { text: 'Привет' } })]),
] });
const drawn = layer('Drawn', { matchName: 'ADBE Vector Layer', is: { adjustmentLayer: true }, groups: [
  group('ADBE Root Vectors Group', 'Contents', [group('ADBE Vector Group', 'Group 1', [])]),
] });
const camera = layer('Camera 1', { matchName: 'ADBE Camera Layer', is: { enabled: false, autoOrient: AutoOrientType.CAMERA_OR_POINT_OF_INTEREST },
  transform: transform({ position: prop('ADBE Position', 'Position', 'ThreeD_SPATIAL', { value: [960, 540, -2000] }) }),
  groups: [group('ADBE Camera Options Group', 'Camera Options', [prop('ADBE Camera Zoom', 'Zoom', 'OneD', { value: 2666 })])],
});
const lamp = layer('Light 1', { matchName: 'ADBE Light Layer', is: { lightType: LightType.SPOT },
  groups: [group('ADBE Light Options Group', 'Light Options', [prop('ADBE Light Color', 'Color', 'COLOR', { value: [1, 0.5, 0, 1] })])],
});
const turned = layer('Turned', { is: { source: red, threeDLayer: true },
  transform: transform({ rotationY: prop('ADBE Rotate Y', 'Y Rotation', 'OneD', { value: 30 }) }),
});

comp('Main', [control, mov, nested, words, drawn, camera, lamp, turned], {
  motionBlur: true, frameBlending: true, guides: [{ orientationType: 1, positionType: 0, position: 100 }],
  markerProperty: markers([{ t: 1, comment: 'Начало' }]),
});
})(make);
