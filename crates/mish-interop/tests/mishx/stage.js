// SPDX-License-Identifier: GPL-3.0-only
// What mish-export.jsx finds in After Effects, as far as the scripting guide describes it:
// https://ae-scripting.docsforadobe.dev. Lists count from 1, and what the guide says to end in an
// exception does so here. It shows that the script and its reader fit together, not how After
// Effects behaves: that only After Effects can show.
(function (G) {
'use strict';

// The engine there knows ECMAScript 3 and nothing newer.
delete G.JSON;
for (const k of ['forEach', 'map', 'filter', 'some', 'every', 'reduce', 'reduceRight', 'indexOf', 'lastIndexOf',
  'find', 'findIndex', 'includes', 'fill', 'from', 'of', 'flat', 'flatMap', 'keys', 'entries', 'values']) {
  delete Array.prototype[k];
}
delete Array.isArray;
for (const k of ['trim', 'includes', 'startsWith', 'endsWith', 'repeat', 'padStart', 'padEnd']) delete String.prototype[k];
for (const k of ['keys', 'entries', 'values', 'assign', 'create']) delete Object[k];
delete Date.now;
delete Function.prototype.bind;

// Numbers that say nothing by themselves, as there.
let number = 4000;
const names = (list) => {
  const all = {};
  for (const n of list.split(' ')) all[n] = ++number;
  return all;
};
G.PropertyType = names('PROPERTY INDEXED_GROUP NAMED_GROUP');
G.PropertyValueType = names('NO_VALUE ThreeD_SPATIAL ThreeD TwoD_SPATIAL TwoD OneD COLOR CUSTOM_VALUE MARKER LAYER_INDEX MASK_INDEX SHAPE TEXT_DOCUMENT');
G.KeyframeInterpolationType = names('LINEAR BEZIER HOLD');
G.BlendingMode = names('ADD ALPHA_ADD CLASSIC_COLOR_BURN CLASSIC_COLOR_DODGE CLASSIC_DIFFERENCE COLOR COLOR_BURN COLOR_DODGE DANCING_DISSOLVE DARKEN DARKER_COLOR DIFFERENCE DISSOLVE DIVIDE EXCLUSION HARD_LIGHT HARD_MIX HUE LIGHTEN LIGHTER_COLOR LINEAR_BURN LINEAR_DODGE LINEAR_LIGHT LUMINESCENT_PREMUL LUMINOSITY MULTIPLY NORMAL OVERLAY PIN_LIGHT SATURATION SCREEN SILHOUETE_ALPHA SILHOUETTE_LUMA SOFT_LIGHT STENCIL_ALPHA STENCIL_LUMA SUBTRACT VIVID_LIGHT');
G.FrameBlendingType = names('FRAME_MIX NO_FRAME_BLEND PIXEL_MOTION');
G.AutoOrientType = names('ALONG_PATH CAMERA_OR_POINT_OF_INTEREST CHARACTERS_TOWARD_CAMERA NO_AUTO_ORIENT');
G.TrackMatteType = names('ALPHA ALPHA_INVERTED LUMA LUMA_INVERTED NO_TRACK_MATTE');
G.LayerQuality = names('BEST DRAFT WIREFRAME');
G.LightType = names('PARALLEL SPOT POINT AMBIENT ENVIRONMENT');
G.MaskMode = names('NONE ADD SUBTRACT INTERSECT LIGHTEN DARKEN DIFFERENCE');
G.MaskFeatherFalloff = names('FFO_LINEAR FFO_SMOOTH');
G.MaskMotionBlur = names('SAME_AS_LAYER ON OFF');
G.AlphaMode = names('IGNORE STRAIGHT PREMULTIPLIED');
G.FieldSeparationType = names('OFF UPPER_FIELD_FIRST LOWER_FIELD_FIRST');
G.PulldownPhase = names('OFF WSSWW SSWWW SWWWS WWWSS WWSSW WSSWW_24P_ADVANCE SSWWW_24P_ADVANCE SWWWS_24P_ADVANCE WWWSS_24P_ADVANCE WWSSW_24P_ADVANCE');

// An object that says of what it is not asked what it has: the script may only ask for what the
// guide names, or it has to expect an exception.
const fail = (what) => { throw new Error('After Effects error: ' + what); };
const strict = (o, what) => new Proxy(o, {
  get: (t, k) => k in t || typeof k === 'symbol' ? t[k] : undefined,
  set: (t, k) => fail(`${what}.${String(k)} is written: the script only reads`),
});

// ---- Properties ----

const SPATIAL = /_SPATIAL$/;

// A property. `o`: value, keys [{t, v, in, out, easeIn, easeOut, tin, tout, roving}], x for an
// expression, at(t) for what After Effects would make of it at a time.
const prop = (matchName, name, kind, o = {}) => {
  const keys = o.keys || [];
  const key = (i) => keys[i - 1] || fail(`there is no key ${i}`);
  const spatial = (i) => SPATIAL.test(kind) ? key(i) : fail('the property is not spatial');
  const way = (w) => G.KeyframeInterpolationType[w || 'LINEAR'];
  const p = {
    matchName, name,
    propertyType: G.PropertyType.PROPERTY,
    propertyValueType: G.PropertyValueType[kind],
    isModified: o.changed !== undefined ? o.changed : keys.length > 0 || o.x !== undefined,
    numKeys: keys.length,
    canSetExpression: kind !== 'MARKER' && kind !== 'NO_VALUE' && kind !== 'CUSTOM_VALUE',
    expression: o.x || '',
    expressionEnabled: o.x !== undefined && o.on !== false,
    isSpatial: SPATIAL.test(kind),
    dimensionsSeparated: !!o.separated,
    get value() {
      if (kind === 'CUSTOM_VALUE' || kind === 'NO_VALUE') fail('the value cannot be read');
      return o.x !== undefined ? fail('the value with its expression is not wanted') : o.value;
    },
    valueAtTime: (t, pre) => {
      if (pre !== true) fail('the value with its expression is not wanted');
      return keys.length ? (o.at || fail('no value is known between the keys'))(t) : o.value;
    },
    keyTime: (i) => key(i).t,
    keyValue: (i) => key(i).v,
    keyInInterpolationType: (i) => way(key(i).in),
    keyOutInterpolationType: (i) => way(key(i).out),
    keyInTemporalEase: (i) => key(i).easeIn || fail('an ease of a key without one'),
    keyOutTemporalEase: (i) => key(i).easeOut || fail('an ease of a key without one'),
    keyTemporalContinuous: () => false,
    keyInSpatialTangent: (i) => spatial(i).tin || [0, 0, 0],
    keyOutSpatialTangent: (i) => spatial(i).tout || [0, 0, 0],
    keyRoving: (i) => !!spatial(i).roving,
  };
  return strict(p, matchName);
};

const group = (matchName, name, all = [], o = {}) => {
  let changed = o.changed;
  if (changed === undefined) {
    changed = false;
    for (const p of all) changed = changed || p.isModified;
  }
  return strict({
    matchName, name,
    propertyType: G.PropertyType.NAMED_GROUP,
    isModified: changed,
    canSetEnabled: o.enabled !== undefined,
    enabled: o.enabled !== false,
    isMask: !!o.mask,
    numProperties: all.length,
    property: (i) => {
      if (typeof i === 'number') return all[i - 1] || fail(`there is no property ${i}`);
      for (const p of all) if (p.matchName === i) return p;
      return null;
    },
    ...o.mask,
  }, matchName);
};

const mask = (name, path, o = {}) => group('ADBE Mask Atom', name, [
  path,
  o.feather || prop('ADBE Mask Feather', 'Mask Feather', 'TwoD', { value: [0, 0] }),
  o.opacity || prop('ADBE Mask Opacity', 'Mask Opacity', 'OneD', { value: 100 }),
  o.expansion || prop('ADBE Mask Offset', 'Mask Expansion', 'OneD', { value: 0 }),
], {
  changed: true,
  mask: {
    maskMode: G.MaskMode[o.mode || 'ADD'],
    inverted: !!o.inverted,
    locked: false,
    maskFeatherFalloff: G.MaskFeatherFalloff[o.falloff || 'FFO_SMOOTH'],
    maskMotionBlur: G.MaskMotionBlur[o.blur || 'SAME_AS_LAYER'],
  },
});

const shape = (vertices, o = {}) => ({
  closed: o.closed !== false,
  vertices,
  inTangents: o.in || zeros(vertices),
  outTangents: o.out || zeros(vertices),
  featherRadii: o.radii || [],
  featherSegLocs: o.segments || [],
  featherRelSegLocs: o.along || [],
});
const zeros = (of) => { const all = []; for (const _ of of) all.push([0, 0]); return all; };

const markers = (all) => {
  const keys = [];
  for (const m of all) keys.push({ t: m.t, v: { comment: '', duration: 0, label: 0, chapter: '', url: '', cuePointName: '', ...m } });
  return prop('ADBE Marker', 'Marker', 'MARKER', { keys });
};

// ---- Items ----

let ids = 0;
function FolderItem() {}
function CompItem() {}
function FootageItem() {}
function SolidSource() {}
function FileSource() {}
function PlaceholderSource() {}
Object.defineProperties(G, Object.getOwnPropertyDescriptors({ FolderItem, CompItem, FootageItem, SolidSource, FileSource, PlaceholderSource }));
const made = (kind, o) => Object.defineProperties(new kind(), Object.getOwnPropertyDescriptors(o));

const root = made(FolderItem, { id: ++ids, name: 'Root' });
const items = [];
const item = (kind, o) => {
  const it = made(kind, { id: ++ids, comment: '', parentFolder: root, ...o });
  items.push(it);
  return it;
};
const folder = (name, o = {}) => item(FolderItem, { name, ...o });
const solid = (name, color, width, height) => item(FootageItem, {
  name, width, height, pixelAspect: 1, duration: 0, frameRate: 0, hasVideo: true, hasAudio: false,
  useProxy: false, proxySource: null, mainSource: made(SolidSource, { color, isStill: true }),
});
const source = (file, o) => {
  const s = {
    file: o.missing ? null : { fsName: file },
    missingFootagePath: o.missing ? file : '',
    isStill: false, hasAlpha: false, invertAlpha: false, premulColor: [0, 0, 0],
    conformFrameRate: 0, loop: 1,
    alphaMode: G.AlphaMode.STRAIGHT,
    fieldSeparationType: G.FieldSeparationType.OFF,
    removePulldown: G.PulldownPhase.OFF,
    ...o.source,
  };
  return made(FileSource, s);
};
const footage = (name, file, o = {}) => item(FootageItem, {
  name, width: 1920, height: 1080, pixelAspect: 1, duration: 10, frameRate: 25, hasVideo: true,
  hasAudio: false, useProxy: !!o.proxy, proxySource: o.proxy ? source(o.proxy, {}) : null,
  mainSource: source(file, o), ...o.item,
});

const comp = (name, layers, o = {}) => {
  const c = item(CompItem, {
    name, width: 1920, height: 1080, pixelAspect: 1, frameDuration: 1 / 25, duration: 10, displayStartTime: 0,
    bgColor: [0, 0, 0], motionBlur: false, shutterAngle: 180, shutterPhase: -90, motionBlurSamplesPerFrame: 16,
    workAreaStart: 0, workAreaDuration: 10, frameBlending: false, preserveNestedFrameRate: false,
    useProxy: false, numLayers: layers.length, markerProperty: markers([]), guides: [],
    layer: (i) => layers[i - 1] || fail(`there is no layer ${i}`),
    ...o,
  });
  for (let i = 0; i < layers.length; i++) layers[i].index = i + 1;
  return c;
};

// ---- Layers ----

const transform = (o = {}) => group('ADBE Transform Group', 'Transform', [
  o.anchor || prop('ADBE Anchor Point', 'Anchor Point', 'ThreeD_SPATIAL', { value: [960, 540, 0] }),
  o.position || prop('ADBE Position', 'Position', 'ThreeD_SPATIAL', { value: [960, 540, 0] }),
  o.x || prop('ADBE Position_0', 'X Position', 'OneD', { value: 0 }),
  o.y || prop('ADBE Position_1', 'Y Position', 'OneD', { value: 0 }),
  o.z || prop('ADBE Position_2', 'Z Position', 'OneD', { value: 0 }),
  o.scale || prop('ADBE Scale', 'Scale', 'ThreeD', { value: [100, 100, 100] }),
  o.orientation || prop('ADBE Orientation', 'Orientation', 'ThreeD_SPATIAL', { value: [0, 0, 0] }),
  o.rotationX || prop('ADBE Rotate X', 'X Rotation', 'OneD', { value: 0 }),
  o.rotationY || prop('ADBE Rotate Y', 'Y Rotation', 'OneD', { value: 0 }),
  o.rotation || prop('ADBE Rotate Z', 'Rotation', 'OneD', { value: 0 }),
  o.opacity || prop('ADBE Opacity', 'Opacity', 'OneD', { value: 100 }),
]);

const layer = (name, o = {}) => {
  const groups = [o.transform || transform(), ...(o.groups || [])];
  const visual = {
    source: null, nullLayer: false, adjustmentLayer: false, threeDLayer: false, collapseTransformation: false,
    motionBlur: false, guideLayer: false, effectsActive: true, preserveTransparency: false, audioEnabled: true,
    timeRemapEnabled: false, hasTrackMatte: false, trackMatteLayer: null,
    trackMatteType: G.TrackMatteType.NO_TRACK_MATTE,
    blendingMode: G.BlendingMode.NORMAL,
    frameBlendingType: G.FrameBlendingType.NO_FRAME_BLEND,
    quality: G.LayerQuality.BEST,
  };
  const matchName = o.matchName || 'ADBE AV Layer';
  const flat = matchName === 'ADBE Camera Layer' || matchName === 'ADBE Light Layer';
  return {
    name, matchName, index: 0, hasVideo: true, enabled: true, solo: false, shy: false, locked: false, label: 1, comment: '',
    inPoint: 0, outPoint: 10, startTime: 0, stretch: 100, parent: null,
    autoOrient: G.AutoOrientType.NO_AUTO_ORIENT,
    marker: markers([]),
    numProperties: groups.length,
    property: (i) => {
      if (typeof i === 'number') return groups[i - 1] || fail(`there is no property ${i}`);
      for (const p of groups) if (p.matchName === i) return p;
      return null;
    },
    ...(flat ? {} : visual),
    ...o.is,
  };
};

// ---- The program ----

// What was shown, what was written, and how often the program got its turn.
const stage = { said: [], text: null, name: null, turns: 0, closed: false, removed: false, refuse: false, each: null };

function File(path) { this.fsName = path; this.name = encodeURI(path.split('/').pop()); this.error = ''; }
File.decode = (s) => decodeURI(s);
File.prototype.saveDlg = function () { return stage.cancel ? null : this; };
File.prototype.open = function (mode) {
  if (mode !== 'w' || stage.refuse) return false;
  stage.name = this.fsName;
  stage.text = '';
  return true;
};
File.prototype.write = function (s) {
  for (let i = 0; i < s.length; i++) if (s.charCodeAt(i) > 126) fail('a letter that is not ASCII');
  stage.text += s;
  return true;
};
File.prototype.close = function () { stage.closed = true; return true; };
File.prototype.remove = function () { stage.removed = true; stage.text = null; return true; };
G.File = File;
G.Folder = { desktop: { fsName: '/Users/somebody/Desktop' } };

function Window() {}
Window.prototype.add = function (kind) {
  const it = { kind, value: 0 };
  if (kind === 'button') stage.button = it;
  return it;
};
Window.prototype.show = function () {};
Window.prototype.close = function () { if (this.onClose) this.onClose(); };
G.Window = Window;
G.alert = (s) => { stage.said.push(s); };
G.$ = { global: G };

let tasks = [];
G.app = {
  version: '26.0x50', isoLanguage: 'en_US',
  scheduleTask: (text) => { tasks.push(text); return tasks.length; },
  project: {
    revision: 7, rootFolder: root, bitsPerChannel: 8, linearBlending: false, workingSpace: '',
    file: { name: 'My%20film.aep', fsName: '/work/My film.aep', parent: { fsName: '/work' } },
    get numItems() { return items.length; },
    item: (i) => items[i - 1] || fail(`there is no item ${i}`),
  },
};

// Everything the script has asked to be run later, one after the other.
stage.play = () => {
  while (tasks.length) {
    const text = tasks.shift();
    stage.turns++;
    if (stage.each) stage.each(stage.turns);
    (0, eval)(text);
  }
  return stage.text;
};

G.make = { prop, group, mask, shape, markers, folder, solid, footage, comp, transform, layer };
G.stage = stage;
})(globalThis);
