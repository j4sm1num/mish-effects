// SPDX-License-Identifier: GPL-3.0-only
// What an expression can use, on top of plain JavaScript: layers, properties, time and
// vectors. `host` is the Rust side, see engine.rs; it knows layers, compositions and
// properties by numbers, and times in seconds of their composition.
(function (host) {
'use strict';

const G = globalThis;

// The expression that runs: `h` its property, `l` its layer, `t` its time.
let cur = null;
// The compiled expressions by the number of their text.
let code = [];
// What an expression has put in the place of a name of ours, until it ends.
let shadow = null;
// It may have left something in the global object.
let untidy = false;

const fail = (what) => { throw new Error(what); };
const isArray = Array.isArray;
const number = (v) => typeof v === 'number' ? v : Number(plain(v));

// The time, for whoever asks: what does not is worked out once and not for every frame.
const now = () => { host.varying(); return cur.t; };
const at = (t) => t === undefined ? now() : number(t);

// ---- Values ----

class Path {
  constructor(p, i, o, c) { this.p = p; this.i = i; this.o = o; this.c = c; }
  points() { return this.p; }
  inTangents() { return this.i; }
  outTangents() { return this.o; }
  isClosed() { return this.c; }
}

const createPath = (points = [[0, 0], [100, 0], [100, 100], [0, 100]], i = [], o = [], closed = true) => {
  const all = points.map((p) => plain(p));
  const same = (v) => all.map((_, k) => plain(v[k]) || [0, 0]);
  return new Path(all, same(i), same(o), !!closed);
};

const wrap = (v) => {
  if (typeof v !== 'object' || isArray(v) || v === null) return v;
  if (v.p) return new Path(v.p, v.i, v.o, v.c);
  return v.layer < 0 ? null : layerOf(v.layer);
};

const raw = (h, t) => wrap(host.raw(h, t));

// The value of a property with its expression.
const valueOf = (h, t) => {
  if (cur !== null && cur.h === h) return raw(h, t);
  const known = host.look(h, t);
  return known === undefined ? run(h, t) : wrap(known);
};

const run = (h, t) => {
  const [outer, shadowed, left] = [cur, shadow, untidy];
  const layer = host.layerOf(h);
  // As it is kept, or the last digit would depend on who asked first.
  t = host.time();
  cur = { h, l: layer, t, start: t, seed: 0, still: false, n: 0 };
  shadow = null;
  untidy = false;
  try {
    const c = host.code(h);
    let f = code[c];
    if (f === undefined) f = code[c] = host.compile(c);
    untidy = f.untidy;
    const l = layerOf(layer);
    return wrap(host.done(h, plain(f.run.call(G, t, raw(h, t), propOf(h), l, l.comp))));
  } catch (e) {
    throw new Error(host.fail(h, describe(e), e instanceof Error ? String(e.stack) : ''));
  } finally {
    if (untidy) tidy();
    cur = outer;
    shadow = shadowed;
    untidy = left;
  }
};

const describe = (e) => {
  try {
    return e instanceof Error ? (e.name === 'Error' ? '' : e.name + ': ') + e.message : String(e);
  } catch (_) {
    return 'error';
  }
};

// The names that belong here. Everything else in the global object is left by an expression.
let ours = null;
const tidy = () => { for (const k of ownKeys(G)) if (!ours.has(k)) delete G[k]; };
const ownKeys = Reflect.ownKeys;

// Without the property or the layer it comes from.
const plain = (v) => v instanceof Property ? v.value : v;

// ---- Arithmetic ----

const vector = (name, f, both) => (a, b) => {
  if (typeof a === 'number' && typeof b === 'number') return f(a, b);
  a = plain(a);
  b = plain(b);
  const [x, y] = [isArray(a), isArray(b)];
  if (x && y && both) {
    const n = Math.max(a.length, b.length);
    const out = new Array(n);
    for (let i = 0; i < n; i++) out[i] = pair(f, i < a.length ? a[i] : 0, i < b.length ? b[i] : 0);
    return out;
  }
  if (x && y) return fail(`${name}: both sides are vectors`);
  if (x && typeof b === 'number') {
    return both ? a.map((v, i) => i === 0 ? pair(f, v, b) : v) : a.map((v) => pair(f, v, b));
  }
  if (y && typeof a === 'number' && name !== 'div' && name !== 'mod') {
    return both ? b.map((v, i) => i === 0 ? pair(f, a, v) : pair(f, 0, v)) : b.map((v) => pair(f, a, v));
  }
  return f(a, b);
};
const pair = (f, a, b) => f(plain(a), plain(b));

const add = vector('add', (a, b) => a + b, true);
const sub = vector('sub', (a, b) => a - b, true);
const mul = vector('mul', (a, b) => a * b, false);
const div = vector('div', (a, b) => a / b, false);
const mod = vector('mod', (a, b) => a % b, false);
const neg = (a) => {
  if (typeof a === 'number') return -a;
  a = plain(a);
  return isArray(a) ? a.map((v) => -v) : -a;
};

const list = (v) => { v = plain(v); return isArray(v) ? v : [v]; };
const dot = (a, b) => { b = list(b); return list(a).reduce((s, v, i) => s + v * (b[i] || 0), 0); };
const length = (a, b) => {
  const d = list(b === undefined ? a : sub(a, b));
  return Math.sqrt(dot(d, d));
};
const normalize = (a) => { const n = length(a); return n === 0 ? list(a) : div(list(a), n); };
const cross = (a, b) => {
  const [[x, y, z = 0], [u, v, w = 0]] = [list(a), list(b)];
  return [y * w - z * v, z * u - x * w, x * v - y * u];
};
const clamp = (v, a, b) => {
  const one = (x, lo, hi) => Math.min(Math.max(x, Math.min(lo, hi)), Math.max(lo, hi));
  [v, a, b] = [plain(v), plain(a), plain(b)];
  const k = (l, i) => isArray(l) ? l[i] : l;
  return isArray(v) ? v.map((x, i) => one(x, k(a, i), k(b, i))) : one(v, a, b);
};
const lookAt = (from, to) => {
  const [x, y, z = 0] = sub(to, from);
  const flat = Math.hypot(x, z);
  const deg = 180 / Math.PI;
  return [Math.atan2(y, flat) * -deg, Math.atan2(x, z) * deg, 0];
};

// ---- Between two values ----

const between = (curve) => (t, a, b, c, d) => {
  t = number(t);
  let [lo, hi, from, to] = [0, 1, a, b];
  if (d !== undefined || c !== undefined) [lo, hi, from, to] = [number(a), number(b), c, d];
  [from, to] = [plain(from), plain(to)];
  if (from === undefined || to === undefined) fail('two values are needed to go between');
  if (t <= lo) return from;
  if (t >= hi) return to;
  return add(from, mul(sub(to, from), curve((t - lo) / (hi - lo))));
};
const linear = between((x) => x);
const ease = between((x) => x * x * (3 - 2 * x));
const easeIn = between((x) => x * x * (2 - x));
const easeOut = between((x) => x * (1 + x * (1 - x)));

// ---- Chance ----

const seedRandom = (seed, timeless = false) => {
  cur.seed = number(seed);
  cur.still = !!timeless;
  cur.n = 0;
};
const chance = () => host.random(cur.h, cur.seed, cur.still ? 0 : now(), cur.n++);
const spread = (one) => (a, b) => {
  [a, b] = [plain(a), plain(b)];
  if (a === undefined) return one(0, 1);
  if (b === undefined) [a, b] = [isArray(a) ? a.map(() => 0) : 0, a];
  if (!isArray(a) && !isArray(b)) return one(a, b);
  const k = (l, i) => isArray(l) ? l[i] || 0 : l;
  return (isArray(a) ? a : b).map((_, i) => one(k(a, i), k(b, i)));
};
const random = spread((a, b) => a + (b - a) * chance());
// Nine in ten are between the two.
const gaussRandom = spread((a, b) => {
  const r = Math.sqrt(-2 * Math.log(1 - chance())) * Math.cos(2 * Math.PI * chance());
  return (a + b) / 2 + (b - a) / 2 * r / 1.645;
});
const noise = (v) => { const [x, y = 0, z = 0] = list(v); return host.noise(x, y, z); };

// ---- Properties ----

class Key {
  constructor(index, time, value) { this.index = index; this.time = time; this.value = value; }
  get 0() { return this.value[0]; }
  get 1() { return this.value[1]; }
  get 2() { return this.value[2]; }
}

const props = [];
const propOf = (h) => props[h] || (props[h] = Object.freeze(new Property(h)));

class Property {
  #h;
  constructor(h) { this.#h = h; }
  static of(p) { return p instanceof Property ? p.#h : fail('this is not a property'); }
  get value() { return valueOf(this.#h, cur.t); }
  get name() { return host.propName(this.#h); }
  get numKeys() { return host.numKeys(this.#h); }
  valueAtTime(t) { return valueOf(this.#h, at(t)); }
  velocityAtTime(t) {
    t = at(t);
    const h = 0.001;
    return div(sub(valueOf(this.#h, t + h), valueOf(this.#h, t - h)), 2 * h);
  }
  get velocity() { return this.velocityAtTime(now()); }
  speedAtTime(t) { return length(this.velocityAtTime(t)); }
  get speed() { return this.speedAtTime(now()); }
  key(i) {
    i = number(i);
    const k = host.key(this.#h, i);
    if (!k) fail(`there is no key ${i}`);
    return new Key(i, k[0], wrap(k[1]));
  }
  nearestKey(t) {
    t = at(t);
    const n = this.numKeys;
    if (n === 0) fail('there are no keys');
    let best = this.key(1);
    for (let i = 2; i <= n; i++) {
      const k = this.key(i);
      if (Math.abs(k.time - t) < Math.abs(best.time - t)) best = k;
    }
    return best;
  }
  wiggle(freq, amp, octaves = 1, mult = 0.5, t) {
    t = at(t);
    return host.wiggle(this.#h, cur.seed, number(freq), plain(amp), number(octaves), number(mult), t, valueOf(this.#h, t));
  }
  temporalWiggle(freq, amp, octaves = 1, mult = 0.5, t) {
    t = at(t);
    return valueOf(this.#h, host.wiggle(this.#h, cur.seed, number(freq), number(amp), number(octaves), number(mult), t, t));
  }
  smooth(width = 0.2, samples = 5, t) {
    t = at(t);
    samples = Math.max(1, Math.min(1000, Math.round(number(samples))));
    let sum = valueOf(this.#h, samples > 1 ? t - width / 2 : t);
    for (let i = 1; i < samples; i++) sum = add(sum, valueOf(this.#h, t + width * (i / (samples - 1) - 0.5)));
    return div(sum, samples);
  }
  loopOut(type = 'cycle', keys = 0) { return wrap(host.loop(this.#h, now(), true, String(type), number(keys), -1)); }
  loopIn(type = 'cycle', keys = 0) { return wrap(host.loop(this.#h, now(), false, String(type), number(keys), -1)); }
  loopOutDuration(type = 'cycle', d = 0) { return wrap(host.loop(this.#h, now(), true, String(type), 0, number(d))); }
  loopInDuration(type = 'cycle', d = 0) { return wrap(host.loop(this.#h, now(), false, String(type), 0, number(d))); }
  points(t) { return this.valueAtTime(t).points(); }
  inTangents(t) { return this.valueAtTime(t).inTangents(); }
  outTangents(t) { return this.valueAtTime(t).outTangents(); }
  isClosed() { return this.value.isClosed(); }
  get length() { return this.value.length; }
  get 0() { return this.value[0]; }
  get 1() { return this.value[1]; }
  get 2() { return this.value[2]; }
  get 3() { return this.value[3]; }
  [Symbol.iterator]() { return list(this)[Symbol.iterator](); }
  valueOf() { return this.value; }
  toString() { return String(this.value); }
  toJSON() { return this.value; }
}

// ---- Layers ----

const camel = (n) => n.replace(/[A-Z]/g, (c) => '_' + c.toLowerCase());

const TRANSFORM = {
  anchorPoint: 'anchor_point', position: 'position', xPosition: 'position_x', yPosition: 'position_y',
  zPosition: 'position_z', scale: 'scale', orientation: 'orientation', rotation: 'rotation',
  rotationX: 'rotation_x', xRotation: 'rotation_x', rotationY: 'rotation_y', yRotation: 'rotation_y',
  rotationZ: 'rotation', zRotation: 'rotation', opacity: 'opacity',
};
const SHAPE = [
  'anchorPoint', 'position', 'scale', 'rotation', 'skew', 'skewAxis', 'opacity', 'size', 'roundness', 'points',
  'outerRadius', 'innerRadius', 'outerRoundness', 'innerRoundness', 'path', 'color', 'start', 'end',
  'strokeWidth', 'miterLimit', 'offset', 'copies', 'amount', 'radius', 'angle', 'dash', 'gap', 'dashOffset',
  'gradient', 'taperStart', 'taperStartWidth', 'taperStartEase', 'taperEnd', 'taperEndWidth', 'taperEndEase',
  'waveAmount', 'waveLength', 'wavePhase', 'trimStart', 'trimEnd', 'trimOffset', 'waveSize', 'ridges', 'pucker',
  'center', 'detail', 'wigglesPerSecond', 'correlation', 'temporalPhase', 'spatialPhase', 'seed', 'copyOffset',
  'startOpacity', 'endOpacity',
];
const TEXT = [
  'fontSize', 'fillColor', 'tracking', 'leading', 'baselineShift', 'characterWidth', 'characterHeight',
  'indentLeft', 'indentRight', 'indentFirst', 'spaceBefore', 'spaceAfter', 'boxSize', 'boxPosition',
  'firstMargin', 'lastMargin',
];

// An object whose members are properties, found when they are asked for.
const group = (names, find) => {
  const g = {};
  for (const n of names) Object.defineProperty(g, n, { get: () => find(n), enumerable: true });
  return g;
};

const content = (l, inside) => (name) => {
  name = plain(name);
  const id = host.shape(l, inside, typeof name === 'number' ? name : String(name));
  if (id === undefined) fail(`there is no shape "${name}"`);
  const find = (n) => {
    const h = host.prop(l, `shapes/${id}/${camel(n)}`);
    return h < 0 ? undefined : propOf(h);
  };
  const g = group(SHAPE, find);
  g.name = host.shapeName(l, id);
  g.content = content(l, id);
  // The transform of a group, which has its properties itself.
  g.transform = group(['anchorPoint', 'position', 'scale', 'rotation', 'skew', 'skewAxis', 'opacity'], find);
  return Object.freeze(g);
};

const markers = (read) => {
  const all = read();
  const key = (i) => {
    if (typeof i === 'string') {
      const k = all.findIndex((m) => m[2] === i);
      if (k < 0) fail(`there is no marker "${i}"`);
      i = k + 1;
    }
    const m = all[number(i) - 1];
    if (!m) fail(`there is no marker ${i}`);
    return Object.freeze({ index: number(i), time: m[0], duration: m[1], comment: m[2] });
  };
  return Object.freeze({
    numKeys: all.length,
    key,
    nearestKey: (t) => {
      t = at(t);
      if (all.length === 0) fail('there are no markers');
      let best = 0;
      all.forEach((m, i) => { if (Math.abs(m[0] - t) < Math.abs(all[best][0] - t)) best = i; });
      return key(best + 1);
    },
  });
};

const layers = [];
const comps = [];
const layerOf = (l) => layers[l] || (layers[l] = new Layer(l));
const compOf = (c) => comps[c] || (comps[c] = new Comp(c));

const one = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]];
const point = (p) => { const [x = 0, y = 0, z = 0] = list(p); return [x, y, z]; };

class Layer {
  #l;
  #cache = Object.create(null);
  constructor(l) { this.#l = l; }
  static of(l) { return l instanceof Layer ? l.#l : fail('this is not a layer'); }
  #keep(name, make) { return this.#cache[name] === undefined ? (this.#cache[name] = make()) : this.#cache[name]; }
  #find(path, what) {
    return this.#keep(path, () => {
      const h = host.prop(this.#l, path);
      return h < 0 ? fail(`layer "${this.name}" has no ${what}`) : propOf(h);
    });
  }
  static transform(l, name) { return l.#find('transform/' + TRANSFORM[name], name); }

  get $layer() { return this.#l; }
  get comp() { return this.#keep('comp', () => compOf(host.compOf(this.#l))); }
  get index() { return this.#info('index'); }
  get name() { return this.#info('name'); }
  get width() { return this.#info('width'); }
  get height() { return this.#info('height'); }
  get inPoint() { return this.#info('inPoint'); }
  get outPoint() { return this.#info('outPoint'); }
  get startTime() { return this.#info('startTime'); }
  get enabled() { return this.#info('enabled'); }
  get hasVideo() { return this.#info('hasVideo'); }
  get hasAudio() { return this.#info('hasAudio'); }
  get threeD() { return this.#info('threeD'); }
  get active() { return this.activeAtTime(); }
  activeAtTime(t) { t = at(t); return this.enabled && t >= this.inPoint && t < this.outPoint; }
  get hasParent() { return this.#info('parent') >= 0; }
  get parent() {
    const p = this.#info('parent');
    return p < 0 ? fail(`layer "${this.name}" has no parent`) : layerOf(p);
  }
  get source() {
    const c = this.#info('source');
    return c < 0 ? fail(`layer "${this.name}" shows no composition`) : compOf(c);
  }
  #info(what) { return host.layer(this.#l, what); }

  get transform() {
    return this.#keep('transform', () => Object.freeze(group(Object.keys(TRANSFORM), (n) => Layer.transform(this, n))));
  }
  get timeRemap() { return this.#find('time_remap', 'time remap'); }
  get audio() { return Object.freeze(group(['audioLevels'], () => this.#find('audio/audio_levels', 'sound'))); }
  get text() {
    const l = this;
    return this.#keep('text', () => {
      const g = group(TEXT, (n) => l.#find('text/' + camel(n), n));
      Object.defineProperty(g, 'axis', {
        value: (tag) => l.#find(`text/axis_${plain(tag)}`, `axis "${plain(tag)}"`),
        enumerable: true,
      });
      Object.defineProperty(g, 'sourceText', {
        get: () => {
          const h = host.prop(l.#l, 'text/source_text');
          if (h >= 0) return propOf(h).value;
          const t = host.layer(l.#l, 'text');
          return t === null ? fail(`layer "${l.name}" is not a text`) : t;
        },
        enumerable: true,
      });
      return Object.freeze(g);
    });
  }
  get marker() { return this.#keep('marker', () => markers(() => host.markers(this.#l, true))); }
  get mask() {
    return this.#keep('mask', () => (name) => {
      name = plain(name);
      const id = host.mask(this.#l, typeof name === 'number' ? name : String(name));
      if (id === undefined) fail(`layer "${this.name}" has no mask "${name}"`);
      const find = (n, what) => this.#find(`masks/${id}/${n}`, what);
      return Object.freeze({
        get maskPath() { return find('path', 'path'); },
        get maskFeather() { return find('feather', 'feather'); },
        get maskOpacity() { return find('opacity', 'opacity'); },
        get maskExpansion() { return find('expansion', 'expansion'); },
      });
    });
  }
  get content() { return this.#keep('content', () => content(this.#l, null)); }
  get effect() {
    return this.#keep('effect', () => (name) => {
      name = plain(name);
      const id = host.effect(this.#l, typeof name === 'number' ? name : String(name));
      if (id === undefined) fail(`layer "${this.name}" has no effect "${name}"`);
      const param = (p) => {
        p = plain(p);
        const h = host.param(this.#l, id, typeof p === 'number' ? p : String(p));
        if (h < 0) fail(`effect "${name}" has no "${p}"`);
        // The layer that is chosen there, not the property that says which.
        return host.isLayer(h) ? valueOf(h, now()) : propOf(h);
      };
      Object.defineProperty(param, 'param', { value: param });
      return param;
    });
  }

  sourceRectAtTime(t) {
    const r = host.rect(this.#l, at(t));
    if (!r) fail(`the size of layer "${this.name}" is not known`);
    return { left: r[0], top: r[1], width: r[2], height: r[3] };
  }

  // From the layer to its parent.
  static #own(l, t) {
    const v = (n, d) => {
      const h = host.prop(l, 'transform/' + n);
      return h < 0 ? d : valueOf(h, t);
    };
    const p3 = (n, d) => { const p = v(n, null); return p === null ? [d, d, d] : [p[0], p[1], p.length > 2 ? p[2] : d]; };
    const joined = host.prop(l, 'transform/position') >= 0;
    const place = (u) => joined ? point(valueOf(host.prop(l, 'transform/position'), u))
      : ['position_x', 'position_y', 'position_z'].map((n) => {
        const h = host.prop(l, 'transform/' + n);
        return h < 0 ? 0 : valueOf(h, u);
      });
    let turn = v('rotation', 0);
    if (host.layer(l, 'alongPath')) {
      const d = sub(place(t + 0.001), place(t - 0.001));
      if (d[0] !== 0 || d[1] !== 0) turn += Math.atan2(d[1], d[0]) * 180 / Math.PI;
    }
    return host.matrix([p3('anchor_point', 0), place(t), p3('scale', 100), p3('orientation', 0), [v('rotation_x', 0), v('rotation_y', 0), turn]]);
  }
  static #world(l, t) {
    let m = one;
    for (let i = 0; l >= 0 && i < 100000; i++) {
      const o = Layer.#own(l, t);
      m = o.map((r) => [0, 1, 2, 3].map((c) => r[0] * m[0][c] + r[1] * m[1][c] + r[2] * m[2][c] + r[3] * m[3][c]));
      l = host.layer(l, 'parent');
    }
    return m;
  }
  #flat(p, out) { return list(p).length > 2 || this.threeD ? out : out.slice(0, 2); }
  toComp(p, t) {
    const [m, v] = [Layer.#world(this.#l, at(t)), point(p)];
    return this.#flat(p, [0, 1, 2].map((r) => m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3]));
  }
  fromComp(p, t) {
    const v = host.inverse(Layer.#world(this.#l, at(t)), point(p), 1);
    return v ? this.#flat(p, v) : fail(`layer "${this.name}" is scaled to nothing`);
  }
  toCompVec(p, t) {
    const [m, v] = [Layer.#world(this.#l, at(t)), point(p)];
    return this.#flat(p, [0, 1, 2].map((r) => m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2]));
  }
  fromCompVec(p, t) {
    const v = host.inverse(Layer.#world(this.#l, at(t)), point(p), 0);
    return v ? this.#flat(p, v) : fail(`layer "${this.name}" is scaled to nothing`);
  }
  // There are no cameras yet: the world is the composition.
  toWorld(p, t) { return this.toComp(p, t); }
  fromWorld(p, t) { return this.fromComp(p, t); }
  toWorldVec(p, t) { return this.toCompVec(p, t); }
  fromWorldVec(p, t) { return this.fromCompVec(p, t); }
  toString() { return `[layer ${this.name}]`; }
}
for (const n of Object.keys(TRANSFORM)) {
  Object.defineProperty(Layer.prototype, n, { get() { return Layer.transform(this, n); } });
}

class Comp {
  #c;
  #cache = Object.create(null);
  constructor(c) { this.#c = c; }
  #info(what) { return host.comp(this.#c, what); }
  get name() { return this.#info('name'); }
  get width() { return this.#info('width'); }
  get height() { return this.#info('height'); }
  get duration() { return this.#info('duration'); }
  get frameDuration() { return this.#info('frameDuration'); }
  get displayStartTime() { return this.#info('displayStartTime'); }
  get pixelAspect() { return this.#info('pixelAspect'); }
  get numLayers() { return this.#info('numLayers'); }
  get bgColor() { return this.#info('bgColor'); }
  get marker() { return this.#cache.marker || (this.#cache.marker = markers(() => host.markers(this.#c, false))); }
  layer(which, relative) {
    which = plain(which);
    if (which instanceof Layer) which = which.index + (relative === undefined ? 0 : number(relative));
    const l = host.find(this.#c, typeof which === 'number' ? which : String(which));
    if (l < 0) fail(`there is no layer "${which}" in "${this.name}"`);
    return layerOf(l);
  }
  toString() { return `[composition ${this.name}]`; }
}

const comp = (name) => {
  const c = host.findComp(String(name));
  return c < 0 ? fail(`there is no composition "${name}"`) : compOf(c);
};

// ---- Time ----

const frameOf = () => layerOf(cur.l).comp.frameDuration;
// A little more, for a time that is a hair before its frame.
const timeToFrames = (t, fps, duration = false) => {
  const f = at(t) * (fps === undefined ? 1 / frameOf() : number(fps));
  return f >= 0 || duration ? Math.trunc(f + Math.sign(f) * 1e-6) : Math.floor(f + 1e-6);
};
const framesToTime = (n, fps) => (n === undefined ? timeToFrames() : number(n)) * (fps === undefined ? frameOf() : 1 / number(fps));
const timeToTimecode = (t, base = 30, duration = false) => {
  base = Math.max(1, Math.round(number(base)));
  const all = timeToFrames(t, base, duration);
  const n = Math.abs(all);
  const two = (v) => String(v).padStart(2, '0');
  const s = Math.floor(n / base);
  return (all < 0 ? '-' : '') + [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60, n % base].map(two).join(':');
};
const timeToCurrentFormat = (t, fps, duration = false) =>
  timeToTimecode(t, fps === undefined ? Math.round(1 / frameOf()) : fps, duration);
const posterizeTime = (fps) => {
  fps = number(fps);
  if (fps > 0) cur.t = Math.floor(cur.start * fps + 1e-6) / fps;
  now();
  return cur.t;
};

// ---- Colour ----

const rgbToHsl = (c) => {
  const [r, g, b, a = 1] = list(c);
  const [hi, lo] = [Math.max(r, g, b), Math.min(r, g, b)];
  const [l, d] = [(hi + lo) / 2, hi - lo];
  if (d === 0) return [0, 0, l, a];
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = hi === r ? ((g - b) / d + 6) % 6 : hi === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h / 6, s, l, a];
};
const hslToRgb = (c) => {
  const [h, s, l, a = 1] = list(c);
  const f = (n) => {
    const k = ((n + h * 12) % 12 + 12) % 12;
    return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1));
  };
  return [f(0), f(8), f(4), a];
};
const hexToRgb = (hex) => {
  let s = String(hex).replace(/^#|^0x/i, '');
  if (s.length === 3 || s.length === 4) s = [...s].map((c) => c + c).join('');
  if (!/^([0-9a-f]{6}|[0-9a-f]{8})$/i.test(s)) fail(`"${hex}" is not a colour`);
  return [0, 2, 4, 6].map((i) => i < s.length ? parseInt(s.slice(i, i + 2), 16) / 255 : 1);
};

// ---- The names an expression sees ----

const names = Object.create(null);
Object.assign(names, {
  add, sub, mul, div, mod, dot, cross, normalize, length, clamp, lookAt,
  linear, ease, easeIn, easeOut,
  random, seedRandom, gaussRandom, noise,
  comp, createPath, posterizeTime,
  timeToFrames, framesToTime, timeToTimecode, timeToCurrentFormat,
  rgbToHsl, hslToRgb, hexToRgb,
  degreesToRadians: (d) => number(d) * Math.PI / 180,
  radiansToDegrees: (r) => number(r) * 180 / Math.PI,
  __add: add, __sub: sub, __mul: mul, __div: div, __mod: mod, __neg: neg,
});
const getters = Object.create(null);
getters.time = now;
getters.value = () => raw(cur.h, cur.t);
getters.thisProperty = () => propOf(cur.h);
getters.thisLayer = () => layerOf(cur.l);
getters.thisComp = () => layerOf(cur.l).comp;
// What belongs to the layer or the property of the expression needs no name in front.
for (const n of Object.getOwnPropertyNames(Layer.prototype)) {
  if (n === 'constructor' || n === 'comp' || n === 'toString' || n[0] === '$') continue;
  const method = typeof Object.getOwnPropertyDescriptor(Layer.prototype, n).value === 'function';
  getters[n] = method ? () => { const l = layerOf(cur.l); return l[n].bind(l); } : () => layerOf(cur.l)[n];
}
for (const n of Object.getOwnPropertyNames(Property.prototype)) {
  if (['constructor', 'value', 'name', 'length', 'valueOf', 'toString', 'toJSON', '0', '1', '2', '3'].includes(n)) continue;
  const method = typeof Object.getOwnPropertyDescriptor(Property.prototype, n).value === 'function';
  getters[n] = method ? () => { const p = propOf(cur.h); return p[n].bind(p); } : () => propOf(cur.h)[n];
}
for (const n in names) getters[n] = () => names[n];

// No clock, and chance only as it is above: a frame looks the same whenever it is drawn.
const noClock = () => fail('there is no clock in an expression: a frame must always look the same');
const RealDate = Date;
RealDate.now = noClock;
globalThis.Date = new Proxy(RealDate, {
  construct: (d, args) => args.length === 0 ? noClock() : new d(...args),
  apply: noClock,
});
Object.defineProperty(RealDate.prototype, 'constructor', { value: globalThis.Date });
Math.random = () => chance();
const frozen = Object.freeze;
for (const n of ['Atomics', 'SharedArrayBuffer', 'WeakRef', 'FinalizationRegistry', 'performance', 'Promise', 'queueMicrotask', 'navigator']) {
  delete globalThis[n];
}

// Whoever gets hold of the global object may leave something in it.
const guarded = (o, k) => {
  const v = o[k];
  delete o[k];
  Object.defineProperty(o, k, { get: () => { untidy = true; return v; }, enumerable: false, configurable: false });
};
const kinds = [function () {}, function* () {}, async function () {}, async function* () {}];
for (const f of kinds) guarded(Object.getPrototypeOf(f), 'constructor');
for (const k of ['globalThis', 'eval', 'Function']) guarded(G, k);
// Nor can it be closed, or given what cannot be taken away.
const define = Object.defineProperty;
const open = (o, k) => {
  const f = o[k];
  define(o, k, { value: (it, ...rest) => it === G ? fail('the global object stays as it is') : f(it, ...rest) });
};
for (const k of ['defineProperty', 'defineProperties', 'freeze', 'seal', 'preventExtensions', 'setPrototypeOf']) open(Object, k);
for (const k of ['defineProperty', 'preventExtensions', 'setPrototypeOf']) open(Reflect, k);

// An object can have a member of its own with the name of one of a frozen prototype.
const own = (proto) => {
  for (const k of ownKeys(proto)) {
    const d = Object.getOwnPropertyDescriptor(proto, k);
    if (!('value' in d) || !d.configurable) continue;
    define(proto, k, {
      get: () => d.value,
      set(v) {
        if (this !== proto && this !== G) define(this, k, { value: v, writable: true, enumerable: true, configurable: true });
      },
      enumerable: false,
      configurable: false,
    });
  }
};
for (const o of [Object, Error, EvalError, RangeError, ReferenceError, SyntaxError, TypeError, URIError]) own(o.prototype);

// What one expression does to these the next one would see.
const seen = new Set([G]);
const freeze = (o) => {
  if ((typeof o !== 'object' && typeof o !== 'function') || o === null || seen.has(o)) return;
  seen.add(o);
  for (const k of Reflect.ownKeys(o)) {
    const d = Object.getOwnPropertyDescriptor(o, k);
    freeze(d.value);
    freeze(d.get);
    freeze(d.set);
  }
  freeze(Object.getPrototypeOf(o));
  frozen(o);
};
for (const o of [Layer, Comp, Property, Path, Key, ...kinds.map((f) => Object.getPrototypeOf(f))]) freeze(o);
for (const k of ownKeys(G)) {
  const d = Object.getOwnPropertyDescriptor(G, k);
  if ('get' in d) {
    if (d.get() !== G) freeze(d.get());
    continue;
  }
  freeze(d.value);
  if (d.configurable) define(G, k, { value: d.value, writable: false, enumerable: false, configurable: false });
}
for (const n in getters) {
  const get = getters[n];
  define(G, n, {
    get: () => shadow !== null && n in shadow ? shadow[n] : cur === null ? undefined : get(),
    set: (v) => { if (shadow === null) shadow = Object.create(null); shadow[n] = v; },
    enumerable: false,
    configurable: false,
  });
}
freeze(Object.getPrototypeOf(G));
ours = new Set(ownKeys(G));
untidy = false;

return {
  // For the Rust side: the value of a property. Nothing else runs.
  value: (h, t) => {
    if (cur !== null) { cur = null; shadow = null; untidy = false; tidy(); }
    host.look(h, t) === undefined && run(h, t);
  },
  // The project has changed.
  reset: (all) => {
    layers.length = 0;
    comps.length = 0;
    props.length = 0;
    if (all) code = [];
  },
  names: Object.keys(getters),
};
})
