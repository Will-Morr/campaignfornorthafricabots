// 3D strategy-map prototype for the Campaign for North Africa archive.
// Terrain comes from data/semantic/hexes.jsonl + assets/map/reconstructed.svg.
// Units replay review/turn.json (a referee-private synthetic practice exercise).
import * as THREE from "three";
import { MapControls } from "three/examples/jsm/controls/MapControls.js";
import DATA from "./data.json";

const R = 1.0854, HW = 0.94; // pointy-top hex circumradius / half-width (SVG units / 100)
const CORNERS = [[0, -R], [HW, -R / 2], [HW, R / 2], [0, R], [-HW, R / 2], [-HW, -R / 2]];
const T = Object.fromEntries(DATA.terrains.map((n, i) => [n, i]));
// terrain: [height, roughness, colour]
const TERRAIN = {
  clear: [0.32, 0.06, "#d9bf86"], desert: [0.38, 0.22, "#e6b45c"], rough: [0.55, 0.22, "#a88a5a"],
  rock_gravel: [0.42, 0.09, "#c4a777"], delta: [0.2, 0.03, "#7f9a4c"], salt_marsh: [0.12, 0.02, "#b9b8a0"],
  sea: [-0.75, 0.05, "#2f7f8f"], coast: [0.14, 0.04, "#e3cf9c"], mountain: [0.95, 0.45, "#8a6a45"],
  swamp: [0.1, 0.02, "#6f845a"], heavy_vegetation: [0.26, 0.05, "#5f7f3c"],
};
const tinfo = DATA.terrains.map((n) => TERRAIN[n]);

// ---------- deterministic noise ----------
function hash(x, y) { const s = Math.sin(x * 127.1 + y * 311.7) * 43758.5453; return s - Math.floor(s); }
function vnoise(x, y) {
  const xi = Math.floor(x), yi = Math.floor(y), xf = x - xi, yf = y - yi;
  const u = xf * xf * (3 - 2 * xf), v = yf * yf * (3 - 2 * yf);
  const a = hash(xi, yi), b = hash(xi + 1, yi), c = hash(xi, yi + 1), d = hash(xi + 1, yi + 1);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
const fbm = (x, y) => vnoise(x, y) * 0.55 + vnoise(x * 2.1, y * 2.1) * 0.3 + vnoise(x * 4.3, y * 4.3) * 0.15 - 0.5;

// ---------- hex lookup ----------
const hexes = DATA.hexes.map(([id, x, z, t]) => ({ id, x, z, t }));
const byId = new Map(hexes.map((h) => [h.id, h]));
let minX = Infinity, maxX = -Infinity, minZ = Infinity, maxZ = -Infinity;
for (const h of hexes) { minX = Math.min(minX, h.x); maxX = Math.max(maxX, h.x); minZ = Math.min(minZ, h.z); maxZ = Math.max(maxZ, h.z); }
const key = (x, z) => Math.round(x * 50) + "," + Math.round(z * 50);

// ---------- renderer / scene ----------
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
renderer.setSize(innerWidth, innerHeight);
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFSoftShadowMap;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
renderer.toneMappingExposure = 1.05;
document.getElementById("stage").appendChild(renderer.domElement);
const scene = new THREE.Scene();
const HAZE = new THREE.Color("#cfd6d4");
scene.background = HAZE;
scene.fog = new THREE.Fog(HAZE, 40, 160);
const camera = new THREE.PerspectiveCamera(38, innerWidth / innerHeight, 0.1, 900);
const controls = new MapControls(camera, renderer.domElement);
controls.enableDamping = true; controls.dampingFactor = 0.08;
controls.minDistance = 2.5; controls.maxDistance = 270;
controls.minPolarAngle = 0.35; controls.maxPolarAngle = 1.05;
controls.screenSpacePanning = false;
const hemi = new THREE.HemisphereLight("#fff4de", "#7a6a50", 1.25); scene.add(hemi);
const sun = new THREE.DirectionalLight("#fff0d0", 2.4);
sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048);
Object.assign(sun.shadow.camera, { left: -18, right: 18, top: 18, bottom: -18, near: 1, far: 120 });
sun.shadow.bias = -0.0006; sun.shadow.normalBias = 0.03;
scene.add(sun, sun.target);

// ---------- terrain mesh ----------
const cornerAcc = new Map();
function acc(map, x, z, h, rough, col) {
  const k = key(x, z); let e = map.get(k);
  if (!e) map.set(k, (e = { h: 0, r: 0, c: new THREE.Color(0, 0, 0), n: 0, sea: 0 }));
  e.h += h; e.r += rough; e.c.r += col.r; e.c.g += col.g; e.c.b += col.b; e.n++; if (h < 0) e.sea++;
}
const hexCol = hexes.map((h) => new THREE.Color(tinfo[h.t][2]).convertSRGBToLinear());
hexes.forEach((h, i) => {
  h.base = tinfo[h.t][0] + (h.t === T.sea ? 0 : (hash(h.x, h.z) - 0.5) * 0.06);
  for (const [dx, dz] of CORNERS) acc(cornerAcc, h.x + dx, h.z + dz, h.base, tinfo[h.t][1], hexCol[i]);
});
const corner = (x, z) => { const e = cornerAcc.get(key(x, z)); return { h: e.h / e.n, r: e.r / e.n, c: e.c.clone().multiplyScalar(1 / e.n) }; };

const positions = [], colors = [], indices = [], vindex = new Map();
const tmpC = new THREE.Color();
function vert(x, z, h, r, c, extraNoise = 1) {
  const k = key(x, z); if (vindex.has(k)) return vindex.get(k);
  const n = fbm(x * 0.9, z * 0.9) * r * 2 * extraNoise + fbm(x * 3.1 + 9, z * 3.1) * r * 0.6;
  const y = h + n;
  const shade = 0.93 + fbm(x * 0.35 + 40, z * 0.35) * 0.35;
  tmpC.copy(c).multiplyScalar(shade);
  if (y > 0.9) tmpC.lerp(new THREE.Color("#6e5236").convertSRGBToLinear(), Math.min(1, (y - 0.9) * 1.2));
  if (y < 0.05 && y > -0.2) tmpC.lerp(new THREE.Color("#ead9a8").convertSRGBToLinear(), 0.55);
  positions.push(x, y, z); colors.push(tmpC.r, tmpC.g, tmpC.b);
  const i = positions.length / 3 - 1; vindex.set(k, i); return i;
}
const hexCenterIdx = [];
hexes.forEach((h, i) => {
  const ti = tinfo[h.t];
  const c = vert(h.x, h.z, h.base + (h.t === T.mountain ? 0.35 : 0), ti[1], hexCol[i]);
  hexCenterIdx.push(c);
  const ks = CORNERS.map(([dx, dz]) => { const p = corner(h.x + dx, h.z + dz); return { x: h.x + dx, z: h.z + dz, ...p }; });
  const mids = ks.map((k) => vert((h.x + k.x) / 2, (h.z + k.z) / 2, (h.base + k.h) / 2, (ti[1] + k.r) / 2, hexCol[i].clone().lerp(k.c, 0.5)));
  const kv = ks.map((k) => vert(k.x, k.z, k.h, k.r, k.c));
  for (let a = 0; a < 6; a++) {
    const b = (a + 1) % 6, A = ks[a], B = ks[b];
    const e = vert((A.x + B.x) / 2, (A.z + B.z) / 2, (A.h + B.h) / 2, (A.r + B.r) / 2, A.c.clone().lerp(B.c, 0.5));
    indices.push(c, mids[b], mids[a], mids[a], mids[b], e, mids[a], e, kv[a], mids[b], kv[b], e);
  }
});
const tgeo = new THREE.BufferGeometry();
tgeo.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
const baseColors = new Float32Array(colors);
tgeo.setAttribute("color", new THREE.Float32BufferAttribute(colors.slice(), 3));
tgeo.setIndex(indices); tgeo.computeVertexNormals();
const terrain = new THREE.Mesh(tgeo, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.95, metalness: 0, flatShading: false }));
terrain.receiveShadow = true; scene.add(terrain);

// height sampling: triangles bucketed into a 1-unit grid, barycentric lookup
const buckets = new Map(); const bkey = (i, j) => i * 100003 + j;
for (let t = 0; t < indices.length; t += 3) {
  const a = indices[t] * 3, b = indices[t + 1] * 3, c = indices[t + 2] * 3;
  const x0 = Math.floor(Math.min(positions[a], positions[b], positions[c])), x1 = Math.floor(Math.max(positions[a], positions[b], positions[c]));
  const z0 = Math.floor(Math.min(positions[a + 2], positions[b + 2], positions[c + 2])), z1 = Math.floor(Math.max(positions[a + 2], positions[b + 2], positions[c + 2]));
  for (let i = x0; i <= x1; i++) for (let j = z0; j <= z1; j++) { const k = bkey(i, j); let l = buckets.get(k); if (!l) buckets.set(k, (l = [])); l.push(t); }
}
function heightAt(x, z) {
  const l = buckets.get(bkey(Math.floor(x), Math.floor(z))); if (!l) return 0;
  for (const t of l) {
    const a = indices[t] * 3, b = indices[t + 1] * 3, c = indices[t + 2] * 3;
    const ax = positions[a], az = positions[a + 2], bx = positions[b], bz = positions[b + 2], cx = positions[c], cz = positions[c + 2];
    const d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz); if (Math.abs(d) < 1e-9) continue;
    const u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d, v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d, w = 1 - u - v;
    if (u >= -1e-6 && v >= -1e-6 && w >= -1e-6) return u * positions[a + 1] + v * positions[b + 1] + w * positions[c + 1];
  }
  return 0;
}

// ---------- water ----------
const W = maxX - minX + 80, D = maxZ - minZ + 80;
const wgeo = new THREE.PlaneGeometry(W, D, 260, 90); wgeo.rotateX(-Math.PI / 2);
const wmat = new THREE.MeshStandardMaterial({ color: "#2a86a6", transparent: true, opacity: 0.78, roughness: 0.15, metalness: 0.1 });
const uTime = { value: 0 };
wmat.onBeforeCompile = (s) => {
  s.uniforms.uTime = uTime;
  s.vertexShader = "uniform float uTime;\n" + s.vertexShader.replace("#include <begin_vertex>",
    `#include <begin_vertex>
     float w = sin(position.x*1.3+uTime*1.1)*0.025 + sin(position.z*1.7-uTime*0.8)*0.02 + sin((position.x+position.z)*3.1+uTime*2.0)*0.008;
     transformed.y += w;`);
  s.fragmentShader = "uniform float uTime;\n" + s.fragmentShader.replace("#include <color_fragment>",
    `#include <color_fragment>
     vec3 wp = vViewPosition;
     diffuseColor.rgb *= 0.95 + 0.05*sin(uTime*0.7);`);
};
const water = new THREE.Mesh(wgeo, wmat);
water.position.set((minX + maxX) / 2, 0.0, (minZ + maxZ) / 2); water.receiveShadow = true; scene.add(water);
// deep ocean floor beyond the map so the edge doesn't show
const floor = new THREE.Mesh(new THREE.PlaneGeometry(W * 3, D * 3).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ color: "#1d5f78" }));
floor.position.set(water.position.x, -1.2, water.position.z); scene.add(floor);

// ---------- hex grid overlay ----------
const gpos = []; const seenEdge = new Set();
hexes.forEach((h) => {
  if (h.t === T.sea) return;
  for (let a = 0; a < 6; a++) {
    const b = (a + 1) % 6;
    const ax = h.x + CORNERS[a][0], az = h.z + CORNERS[a][1], bx = h.x + CORNERS[b][0], bz = h.z + CORNERS[b][1];
    const ek = [key(ax, az), key(bx, bz)].sort().join("|"); if (seenEdge.has(ek)) continue; seenEdge.add(ek);
    const pa = positions.slice(vindex.get(key(ax, az)) * 3, vindex.get(key(ax, az)) * 3 + 3);
    const pm = positions.slice(vindex.get(key((ax + bx) / 2, (az + bz) / 2)) * 3, vindex.get(key((ax + bx) / 2, (az + bz) / 2)) * 3 + 3);
    const pb = positions.slice(vindex.get(key(bx, bz)) * 3, vindex.get(key(bx, bz)) * 3 + 3);
    gpos.push(pa[0], pa[1] + 0.025, pa[2], pm[0], pm[1] + 0.025, pm[2], pm[0], pm[1] + 0.025, pm[2], pb[0], pb[1] + 0.025, pb[2]);
  }
});
const grid = new THREE.LineSegments(new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(gpos, 3)),
  new THREE.LineBasicMaterial({ color: "#3b2f1f", transparent: true, opacity: 0.22, depthWrite: false }));
scene.add(grid);

// ---------- roads & railways ----------
function ribbon(list, width, color, lift) {
  const p = [], idx = [];
  for (const [a, b] of list) {
    const A = byId.get(a), B = byId.get(b); if (!A || !B) continue;
    const dx = B.x - A.x, dz = B.z - A.z, L = Math.hypot(dx, dz), nx = -dz / L * width, nz = dx / L * width;
    const N = 6, base = p.length / 3;
    for (let s = 0; s <= N; s++) {
      const x = A.x + dx * s / N, z = A.z + dz * s / N, y = heightAt(x, z) + lift;
      p.push(x + nx, y, z + nz, x - nx, y, z - nz);
      if (s < N) { const q = base + s * 2; idx.push(q, q + 2, q + 1, q + 1, q + 2, q + 3); }
    }
  }
  const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3)); g.setIndex(idx); g.computeVertexNormals();
  const m = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ color, roughness: 1, polygonOffset: true, polygonOffsetFactor: -2 }));
  m.receiveShadow = true; scene.add(m); return m;
}
ribbon(DATA.routes.filter((r) => r[2] === "road"), 0.09, "#8c7454", 0.03);
ribbon(DATA.routes.filter((r) => r[2] === "railroad"), 0.05, "#3c3630", 0.045);

// ---------- props (instanced) ----------
function instanced(geo, mat, mats) {
  const m = new THREE.InstancedMesh(geo, mat, mats.length);
  mats.forEach((x, i) => m.setMatrixAt(i, x)); m.castShadow = m.receiveShadow = true; scene.add(m); return m;
}
const M = (x, y, z, s = 1, ry = 0, sy = s) => new THREE.Matrix4().compose(new THREE.Vector3(x, y, z), new THREE.Quaternion().setFromEuler(new THREE.Euler(0, ry, 0)), new THREE.Vector3(s, sy, s));
const rnd = (i, k) => hash(i * 1.37 + k, k * 2.11 - i);
const peaks = [], rocks = [], palmT = [], palmL = [], houses = [], dunes = [];
hexes.forEach((h, i) => {
  if (h.t === T.mountain) for (let k = 0; k < 3; k++) {
    const x = h.x + (rnd(i, k) - 0.5) * 1.1, z = h.z + (rnd(i, k + 5) - 0.5) * 1.1;
    peaks.push(M(x, heightAt(x, z) - 0.1, z, 0.45 + rnd(i, k + 9) * 0.35, rnd(i, k) * 6, 0.6 + rnd(i, k + 3) * 0.6));
  }
  if (h.t === T.rough) for (let k = 0; k < 4; k++) {
    const x = h.x + (rnd(i, k) - 0.5) * 1.4, z = h.z + (rnd(i, k + 5) - 0.5) * 1.4;
    rocks.push(M(x, heightAt(x, z), z, 0.08 + rnd(i, k + 2) * 0.1, rnd(i, k) * 6));
  }
  if ((h.t === T.delta && rnd(i, 1) > 0.55) || h.t === T.heavy_vegetation) for (let k = 0; k < 3; k++) {
    const x = h.x + (rnd(i, k) - 0.5) * 1.3, z = h.z + (rnd(i, k + 5) - 0.5) * 1.3, y = heightAt(x, z), s = 0.8 + rnd(i, k + 7) * 0.5;
    palmT.push(M(x, y, z, s)); palmL.push(M(x, y + 0.42 * s, z, s, rnd(i, k) * 6));
  }
  if (h.t === T.desert && rnd(i, 4) > 0.5) {
    const x = h.x + (rnd(i, 2) - 0.5), z = h.z + (rnd(i, 3) - 0.5);
    dunes.push(M(x, heightAt(x, z) - 0.04, z, 0.55, 0.6, 0.35));
  }
});
const featAt = new Map(); for (const [id, k] of DATA.features) { if (!featAt.has(id)) featAt.set(id, new Set()); featAt.get(id).add(k); }
const flats = [];
for (const [id, kinds] of featAt) {
  const h = byId.get(id); if (!h) continue; const i = hexes.indexOf(h);
  const n = kinds.has("major_city") ? 16 : kinds.has("port") ? 8 : kinds.has("village_bir") || kinds.has("training_area") ? 3 : 0;
  for (let k = 0; k < n; k++) {
    const r = Math.sqrt(rnd(i, k)) * (n > 8 ? 0.7 : 0.45), a = rnd(i, k + 11) * Math.PI * 2;
    const x = h.x + Math.cos(a) * r, z = h.z + Math.sin(a) * r, s = 0.09 + rnd(i, k + 4) * 0.07;
    houses.push(M(x, heightAt(x, z) + s * 0.5, z, s, rnd(i, k) * 1.5, s * (0.8 + rnd(i, k + 3) * (n > 8 ? 1.4 : 0.4))));
  }
  if (kinds.has("oasis")) for (let k = 0; k < 4; k++) {
    const x = h.x + (rnd(i, k) - 0.5) * 0.9, z = h.z + (rnd(i, k + 5) - 0.5) * 0.9, y = heightAt(x, z);
    palmT.push(M(x, y, z, 1)); palmL.push(M(x, y + 0.42, z, 1, rnd(i, k) * 6));
  }
  if (kinds.has("airfield")) flats.push(M(h.x, heightAt(h.x, h.z) + 0.02, h.z, 1, 0.5));
}
const std = (c, r = 0.9) => new THREE.MeshStandardMaterial({ color: c, roughness: r });
instanced(new THREE.ConeGeometry(1, 1.2, 6).translate(0, 0.6, 0), std("#7d5f3e"), peaks);
instanced(new THREE.DodecahedronGeometry(1, 0), std("#8f7656"), rocks);
instanced(new THREE.CylinderGeometry(0.018, 0.03, 0.45, 5).translate(0, 0.225, 0), std("#6b4f2c"), palmT);
instanced(new THREE.ConeGeometry(0.2, 0.12, 7).translate(0, 0.02, 0), std("#3f6b2a"), palmL);
instanced(new THREE.BoxGeometry(1, 1, 1), std("#efe6d2", 0.8), houses);
if (flats.length) instanced(new THREE.BoxGeometry(1.2, 0.02, 0.22), std("#77726a"), flats);

// ---------- place labels ----------
const labelLayer = document.getElementById("labels");
const labels = DATA.names.map(([id, name, minor]) => {
  const h = byId.get(id); if (!h) return null;
  const el = document.createElement("div"); el.className = "place" + (minor ? " minor" : ""); el.textContent = name;
  labelLayer.appendChild(el);
  return { el, p: new THREE.Vector3(h.x, heightAt(h.x, h.z) + 0.25, h.z), minor: !!minor };
}).filter(Boolean).sort((a, b) => a.minor - b.minor);
// collapse duplicates (e.g. five Cairo hexes) to their average position
const merged = new Map();
for (const l of labels) { const k = l.el.textContent; if (merged.has(k)) { merged.get(k).push(l); l.el.remove(); l.dead = true; } else merged.set(k, [l]); }
for (const [, ls] of merged) { const p = new THREE.Vector3(); ls.forEach((l) => p.add(l.p)); ls[0].p.copy(p.multiplyScalar(1 / ls.length)); }

// ---------- units ----------
const SIDE = { axis: { name: "Axis", banner: "#9b3a2b", body: "#7c7651", trim: "#4e4a33" }, cw: { name: "Commonwealth", banner: "#0f6b66", body: "#b99f68", trim: "#6d5a39" } };
function soldier(side) {
  const g = new THREE.Group(), s = SIDE[side];
  const body = new THREE.Mesh(new THREE.CylinderGeometry(0.035, 0.045, 0.13, 6), std(s.body)); body.position.y = 0.11;
  const legs = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.03, 0.07, 6), std(s.trim)); legs.position.y = 0.035;
  const head = new THREE.Mesh(new THREE.SphereGeometry(0.028, 8, 6), std("#d7a985")); head.position.y = 0.2;
  const helm = new THREE.Mesh(new THREE.SphereGeometry(0.034, 8, 4, 0, Math.PI * 2, 0, Math.PI / 2), std(s.trim, 0.6)); helm.position.y = 0.205;
  const rifle = new THREE.Mesh(new THREE.BoxGeometry(0.012, 0.012, 0.14), std("#3a2d20")); rifle.position.set(0.04, 0.13, 0.03); rifle.rotation.x = -0.6;
  g.add(body, legs, head, helm, rifle); g.traverse((o) => (o.castShadow = true)); return g;
}
function fieldGun(side) {
  const g = new THREE.Group(), s = SIDE[side];
  const wheelGeo = new THREE.CylinderGeometry(0.06, 0.06, 0.025, 12).rotateZ(Math.PI / 2);
  for (const x of [-0.08, 0.08]) { const w = new THREE.Mesh(wheelGeo, std("#2e2a24")); w.position.set(x, 0.06, 0); g.add(w); }
  const shield = new THREE.Mesh(new THREE.BoxGeometry(0.2, 0.1, 0.015), std(s.body)); shield.position.set(0, 0.11, 0.03);
  const barrel = new THREE.Mesh(new THREE.CylinderGeometry(0.014, 0.018, 0.3, 8).rotateX(Math.PI / 2), std(s.trim, 0.5));
  barrel.position.set(0, 0.12, 0.15); barrel.rotation.x = -0.25; barrel.name = "barrel";
  const trail = new THREE.Mesh(new THREE.BoxGeometry(0.03, 0.02, 0.28), std(s.trim)); trail.position.set(0, 0.04, -0.14); trail.rotation.x = 0.2;
  g.add(shield, barrel, trail);
  for (const [x, z] of [[-0.12, -0.12], [0.13, -0.05]]) { const c = soldier(side); c.scale.setScalar(0.85); c.position.set(x, 0, z); g.add(c); }
  g.traverse((o) => (o.castShadow = true)); return g;
}
function makeStack(side) {
  const root = new THREE.Group();
  const foot = new THREE.Group(); foot.name = "foot";
  [[0, 0], [0.13, 0.06], [-0.13, 0.05], [0.05, -0.12], [-0.08, -0.11], [0.16, -0.08]].forEach(([x, z]) => { const s = soldier(side); s.position.set(x, 0, z); s.rotation.y = (hash(x, z) - 0.5) * 0.4; foot.add(s); });
  foot.position.set(-0.3, 0, 0.18);
  const gun = fieldGun(side); gun.name = "gun"; gun.position.set(0.3, 0, -0.1);
  // base disc in side colour, like a game-piece footprint
  const disc = new THREE.Mesh(new THREE.CircleGeometry(0.72, 6).rotateX(-Math.PI / 2).rotateY(Math.PI / 6), new THREE.MeshBasicMaterial({ color: SIDE[side].banner, transparent: true, opacity: 0.28, depthWrite: false }));
  disc.position.y = 0.02;
  root.add(disc, foot, gun); foot.scale.setScalar(1.7); gun.scale.setScalar(1.7); root.userData = { side, foot, gun, disc };
  scene.add(root);
  const banner = document.createElement("div"); banner.className = "banner " + side;
  banner.innerHTML = `<div class="flag"><span class="ico foot"></span><span class="ico gun"></span></div><div class="meta"><div class="toe"><i></i></div><div class="chips"></div></div>`;
  labelLayer.appendChild(banner); root.userData.banner = banner;
  return root;
}
const units = { axis: makeStack("axis"), cw: makeStack("cw") };

// ---------- effects ----------
const fx = [];
const sprite = (() => { const c = document.createElement("canvas"); c.width = c.height = 64; const x = c.getContext("2d"); const g = x.createRadialGradient(32, 32, 0, 32, 32, 32); g.addColorStop(0, "rgba(255,255,255,1)"); g.addColorStop(0.4, "rgba(255,255,255,0.6)"); g.addColorStop(1, "rgba(255,255,255,0)"); x.fillStyle = g; x.fillRect(0, 0, 64, 64); return new THREE.CanvasTexture(c); })();
function puff(pos, color, size, life, vel = new THREE.Vector3(0, 0.4, 0), additive = false) {
  const m = new THREE.Sprite(new THREE.SpriteMaterial({ map: sprite, color, transparent: true, depthWrite: false, blending: additive ? THREE.AdditiveBlending : THREE.NormalBlending }));
  m.position.copy(pos); m.scale.setScalar(size * 0.4); scene.add(m);
  fx.push({ m, t: 0, life, vel, size, upd(dt) { this.t += dt; const k = this.t / this.life; this.m.position.addScaledVector(this.vel, dt); this.m.scale.setScalar(this.size * (0.4 + k)); this.m.material.opacity = (1 - k) * (additive ? 1 : 0.7); return k < 1; } });
}
const flash = new THREE.PointLight("#ffb347", 0, 4); scene.add(flash);
let shake = 0;
function shell(from, to, delay, onHit) {
  const mesh = new THREE.Mesh(new THREE.SphereGeometry(0.03, 6, 4), new THREE.MeshBasicMaterial({ color: "#ffd27a" }));
  const mid = from.clone().lerp(to, 0.5); mid.y += from.distanceTo(to) * 0.6;
  const curve = new THREE.QuadraticBezierCurve3(from.clone(), mid, to.clone());
  let fired = false;
  fx.push({ t: -delay, upd(dt) {
    this.t += dt; if (this.t < 0) return true;
    if (!fired) { fired = true; scene.add(mesh); puff(from, "#ffcf70", 0.6, 0.25, new THREE.Vector3(0, 0.2, 0), true); puff(from, "#c9c2b5", 0.8, 1.2); flash.position.copy(from); flash.intensity = 6; }
    const k = Math.min(1, this.t / 0.9); mesh.position.copy(curve.getPoint(k));
    if (Math.random() < 0.6) puff(mesh.position, "#d8d2c8", 0.25, 0.5, new THREE.Vector3(0, 0.05, 0));
    if (k >= 1) {
      scene.remove(mesh); flash.position.copy(to); flash.intensity = 10; shake = 0.25;
      puff(to, "#ffb347", 1.6, 0.35, new THREE.Vector3(0, 0.5, 0), true);
      for (let i = 0; i < 6; i++) puff(to.clone().add(new THREE.Vector3((Math.random() - 0.5) * 0.4, 0.05, (Math.random() - 0.5) * 0.4)), "#6b5a45", 1.2 + Math.random(), 1.6 + Math.random(), new THREE.Vector3((Math.random() - 0.5) * 0.3, 0.35 + Math.random() * 0.3, (Math.random() - 0.5) * 0.3));
      onHit && onHit(); return false;
    }
    return true;
  } });
}
function floatText(side, text, cls) {
  const el = document.createElement("div"); el.className = "float " + cls; el.textContent = text; labelLayer.appendChild(el);
  const base = units[side].position.clone().add(new THREE.Vector3(0, 0.9, 0));
  fx.push({ t: 0, upd(dt) { this.t += dt; const p = base.clone().add(new THREE.Vector3(0, this.t * 0.4, 0)).project(camera); el.style.transform = `translate(${(p.x * 0.5 + 0.5) * innerWidth}px,${(-p.y * 0.5 + 0.5) * innerHeight}px) translate(-50%,-50%)`; el.style.opacity = String(Math.max(0, 1 - this.t / 2.2)); if (this.t > 2.2) { el.remove(); return false; } return true; } });
}

// ---------- replay script ----------
const STAGE_NAME = { III: "Stage III · Barrage", IV: "Stage IV · Rest", V: "Stage V · Movement", VI: "Stage VI · End" };
function buildSteps(run) {
  const steps = run.frames.map((f) => ({ ...f, stage: "III" })).concat(run.continuation);
  steps.push({ ...steps[steps.length - 1], kind: "end", actor: "host", stage: "VI", points: null, dice: null, losses: null });
  return steps;
}
function narrate(s, prev) {
  const who = s.actor === "axis" ? "Axis" : s.actor === "cw" ? "Commonwealth" : "Referee";
  switch (s.kind) {
    case "start": return ["Turn begins", "Axis at " + s.axis.hex + ", Commonwealth at " + s.cw.hex + ". Both sides hold 8 Ammo and 4 Fuel."];
    case "move": { const to = s.actor === "axis" ? s.axis.hex : s.cw.hex; return [who + " advances", who + " moves to " + to + (s.cost ? " · " + s.cost + " CP" : "") + "."]; }
    case "forward": return [who + " guns go Forward", "Artillery deploys to fire this exchange."];
    case "plot": return [who + " plots a barrage", s.points ? "Barrage points: Axis " + s.points[0] + " · Commonwealth " + s.points[1] + "." : "Target chosen in secret."];
    case "fire": return ["Barrage!", "Rolls " + s.dice.join(" / ") + ". Losses: Axis " + s.losses[0] + " TOE, Commonwealth " + s.losses[1] + " TOE."];
    case "repeat": return ["Axis fires again", "The Axis player spends more Ammo on a second exchange."];
    case "finish": return [who + " ends the barrage", "No further exchange this stage."];
    case "first": return ["Axis goes first", "Initiative player chooses to act first."];
    case "second": return ["Axis goes second", "Axis waits to rest its foot battalion."];
    case "hold": return [who + " holds", s.recovery && (s.recovery[0] || s.recovery[1]) ? "Rest restores " + Math.max(...s.recovery) + " cohesion." : "No movement."];
    case "end": return ["Turn ends", "Final positions: Axis " + s.axis.hex + ", Commonwealth " + s.cw.hex + "."];
  }
  return [s.kind, ""];
}
const hexPos = (id, side) => { const h = byId.get(id); return new THREE.Vector3(h.x, heightAt(h.x, h.z), h.z); };
let seat = "referee", runId = "repeat", steps = [], step = 0, playing = false, stepTimer = 0, moving = null, state = null;
const logEl = document.getElementById("log");
// Seat-aware narration: a seat sees its own numbers, never the other side's or the referee's dice.
function noteFor(s, prev) {
  let [title, detail] = narrate(s, prev);
  if (seat === "referee") return [title, detail];
  const mine = seat === "axis" ? 0 : 1, other = s.actor !== "host" && s.actor !== seat;
  if (s.kind === "fire") detail = "Rolls are private to the referee. " + (s.losses[mine] ? "You lose " + s.losses[mine] + " TOE." : "No losses to your units.");
  if (s.kind === "plot") detail = other ? "The enemy has plotted a target." : s.points ? "Your barrage: " + s.points[mine] + " points." : "Target chosen.";
  if (s.kind === "start") detail = "Your units at " + (seat === "axis" ? s.axis.hex : s.cw.hex) + ". Enemy sighted at " + (seat === "axis" ? s.cw.hex : s.axis.hex) + ".";
  if (s.kind === "repeat" && other) detail = "A second exchange begins.";
  if (s.kind === "hold" && other) detail = "The enemy does not move.";
  return [title, detail];
}
function renderLog() {
  logEl.innerHTML = "";
  for (let k = step; k >= Math.max(0, step - 5); k--) {
    const s = steps[k], [title, detail] = noteFor(s, steps[k - 1]);
    const item = document.createElement("div"); item.className = "note " + s.actor; item.innerHTML = `<b>${title}</b><span>${detail}</span>`;
    if (k !== step) item.style.animation = "none"; logEl.appendChild(item);
  }
}
function setState(s, animate) {
  const prev = state; state = s;
  for (const side of ["axis", "cw"]) {
    const u = units[side], target = hexPos(s[side].hex);
    if (animate && prev && prev[side].hex !== s[side].hex) moving = { side, from: u.position.clone(), to: target, t: 0 };
    else if (!moving || moving.side !== side) u.position.copy(target);
    // face the enemy
    const other = hexPos(s[side === "axis" ? "cw" : "axis"].hex);
    u.rotation.y = Math.atan2(other.x - target.x, other.z - target.z);
    // TOE losses thin the foot group
    const foot = u.userData.foot; foot.children.forEach((c, i) => (c.visible = i < Math.max(1, s[side].toe)));
  }
  updateFog(); renderBanners();
}
function renderBanners() {
  for (const side of ["axis", "cw"]) {
    const b = units[side].userData.banner, v = state[side], hidden = seat !== "referee" && seat !== side;
    b.querySelector(".toe i").style.width = (v.toe / 6) * 100 + "%";
    b.querySelector(".chips").innerHTML = hidden
      ? `<span title="Hidden from this seat">TOE ?</span><span>Ammo ?</span><span>Fuel ?</span>`
      : `<span>TOE ${v.toe}</span><span>Ammo ${v.ammo}</span><span>Fuel ${v.fuel}</span>` + (v.cohesion ? `<span class="bad">Coh ${v.cohesion}</span>` : "");
    b.querySelector(".toe").style.visibility = hidden ? "hidden" : "visible";
  }
}
function doStep(i, animate = true) {
  step = i; const s = steps[i], prev = steps[i - 1];
  setState(s, animate);
  document.getElementById("stageName").textContent = STAGE_NAME[s.stage] || "";
  document.getElementById("rev").textContent = "Rev " + s.revision;
  renderLog();
  document.getElementById("scrub").value = String(i);
  document.getElementById("count").textContent = i + 1 + " / " + steps.length;
  renderDecision(s, i);
  if (animate && s.kind === "fire") {
    for (const [side, other, n] of [["axis", "cw", s.points[0]], ["cw", "axis", s.points[1]]]) {
      if (!n) continue;
      const g = units[side].userData.gun; const from = new THREE.Vector3(); g.getObjectByName("barrel").getWorldPosition(from);
      for (let k = 0; k < 3; k++) {
        const to = units[other].position.clone().add(new THREE.Vector3((Math.random() - 0.5) * 0.9, 0.05, (Math.random() - 0.5) * 0.9));
        shell(from, to, k * 0.35 + (side === "cw" ? 0.15 : 0), k === 2 ? () => { const l = s.losses[side === "axis" ? 1 : 0]; floatText(other, l ? "−" + l + " TOE" : "No loss", l ? "loss" : "miss"); } : null);
      }
    }
  }
  if (animate) focusOn(units.axis.position.clone().lerp(units.cw.position, 0.5));
}

// ---------- decision panel ----------
// Each choice point lists the high-level options open to the acting seat.
// "explored" options have a recorded branch you can jump to; others are listed but not recorded.
function decisionAt(s, i) {
  const side = s.actor === "axis" ? "Axis" : "Commonwealth";
  const v = s.actor === "axis" ? s.axis : s.cw;
  switch (s.kind) {
    case "repeat": case "finish":
      if (s.stage !== "III") break;
      return { side, q: "After the barrage: spend more Ammo?", why: "Axis has " + v.ammo + " Ammo left" + (s.kind === "repeat" ? " before firing again" : "") + ". Another exchange risks running dry.",
        opts: [{ label: "Fire again", chosen: s.kind === "repeat", run: "repeat" }, { label: "Stop and keep Ammo", chosen: s.kind === "finish", run: "once" }] };
    case "first": case "second":
      return { side, q: "Initiative: act first or second this stage?", why: "Going second lets the foot battalion rest if it spends no CP.",
        opts: [{ label: "Go first", chosen: s.kind === "first" }, { label: "Go second", chosen: s.kind === "second" }] };
    case "move": case "hold":
      if (s.stage === "III" && s.kind === "move" && s.actor === "axis" && i === 1) return { side, q: "Close with the enemy?", why: "Moving adjacent enables a barrage next segment. Costs CP and Fuel.", opts: [{ label: "Advance", chosen: true }, { label: "Stay", chosen: false }] };
      return { side, q: "Movement: move or hold?", why: side + " has " + v.fuel + " Fuel, cohesion " + v.cohesion + ".",
        opts: [{ label: s.kind === "move" ? "Move to " + (s.target || v.hex) : "Move", chosen: s.kind === "move" }, { label: "Hold", chosen: s.kind === "hold" }] };
    case "forward": return { side, q: "Artillery posture?", why: "Forward guns can fire but are exposed.", opts: [{ label: "Forward", chosen: true }, { label: "Back", chosen: false }] };
  }
  return null;
}
const decEl = document.getElementById("decision");
function renderDecision(s, i) {
  const d = decisionAt(s, i);
  if (!d) { decEl.className = "panel"; return; }
  const hidden = seat !== "referee" && d.side !== (seat === "axis" ? "Axis" : "Commonwealth");
  decEl.className = "panel show " + s.actor;
  decEl.innerHTML = `<div class="dh"><span class="who">${d.side} decision</span><span class="st">${STAGE_NAME[s.stage] || ""}</span></div><div class="q">${d.q}</div>` +
    (hidden ? `<div class="why">The other seat's reasoning and options are private.</div>` :
    `<div class="why">${d.why}</div><div class="opts">` + d.opts.map((o) => `<button class="opt ${o.chosen ? "chosen" : ""}" ${o.run && !o.chosen ? `data-branch="${o.run}"` : "disabled"}>` +
      `<span>${o.label}</span><em>${o.chosen ? "Bot's choice" : o.run ? "See this branch →" : "Not recorded"}</em></button>`).join("") + `</div>`);
  decEl.querySelectorAll("[data-branch]").forEach((b) => b.addEventListener("click", () => { const at = step; playing = false; loadRun(b.dataset.branch); doStep(Math.min(at, steps.length - 1), false); syncPlay(); }));
}

// ---------- fog of war (seat views) ----------
const fogRadius = 3.2;
function updateFog() {
  const col = tgeo.attributes.color, pos = tgeo.attributes.position.array;
  if (seat === "referee") { col.array.set(baseColors); col.needsUpdate = true; units.axis.visible = units.cw.visible = true; return; }
  const own = units[seat].position, enemy = seat === "axis" ? "cw" : "axis";
  const see = (x, z) => Math.hypot(x - own.x, z - own.z);
  for (let i = 0; i < pos.length / 3; i++) {
    const d = see(pos[i * 3], pos[i * 3 + 2]);
    const k = d < fogRadius ? 1 : d < fogRadius + 1.2 ? 1 - (d - fogRadius) / 1.2 * 0.62 : 0.38;
    const g = (baseColors[i * 3] + baseColors[i * 3 + 1] + baseColors[i * 3 + 2]) / 3;
    for (let c = 0; c < 3; c++) col.array[i * 3 + c] = (baseColors[i * 3 + c] * k + g * (1 - k) * 0.5) * (0.5 + 0.5 * k);
  }
  col.needsUpdate = true;
  units[enemy].visible = see(units[enemy].position.x, units[enemy].position.z) < fogRadius + 0.5;
  units[enemy].userData.banner.style.display = units[enemy].visible ? "" : "none";
}

// ---------- camera helpers ----------
let fly = null;
function focusOn(p, dist) {
  const off = camera.position.clone().sub(controls.target);
  if (dist) off.setLength(dist);
  fly = { t: 0, fromT: controls.target.clone(), toT: p.clone(), fromC: camera.position.clone(), toC: p.clone().add(off) };
}
camera.position.set((minX + maxX) / 2, 185, maxZ + 140); controls.target.set((minX + maxX) / 2, 0, (minZ + maxZ) / 2 + 8); controls.update();

// ---------- minimap ----------
const mini = document.getElementById("mini"), mctx = mini.getContext("2d");
const MW = mini.width, MH = mini.height, ms = Math.min(MW / (maxX - minX + 2), MH / (maxZ - minZ + 2));
const mx = (x) => (x - minX + 1) * ms, mz = (z) => (z - minZ + 1) * ms;
const miniBase = document.createElement("canvas"); miniBase.width = MW; miniBase.height = MH;
{ const c = miniBase.getContext("2d"); c.fillStyle = "#1f6f8c"; c.fillRect(0, 0, MW, MH);
  hexes.forEach((h) => { c.fillStyle = tinfo[h.t][2]; c.fillRect(mx(h.x) - ms, mz(h.z) - ms, ms * 2 + 0.6, ms * 2 + 0.6); }); }
mini.addEventListener("click", (e) => { const r = mini.getBoundingClientRect(); const x = (e.clientX - r.left) * (MW / r.width) / ms + minX - 1, z = (e.clientY - r.top) * (MH / r.height) / ms + minZ - 1; focusOn(new THREE.Vector3(x, 0, z)); });
function drawMini() {
  mctx.drawImage(miniBase, 0, 0);
  const ray2 = new THREE.Raycaster(), plane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0), pts = [];
  for (const [u, v] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) { ray2.setFromCamera(new THREE.Vector2(u, v), camera); const p = new THREE.Vector3(); if (ray2.ray.intersectPlane(plane, p)) pts.push(p); }
  if (pts.length === 4) { mctx.strokeStyle = "#fff"; mctx.lineWidth = 1.5; mctx.beginPath(); pts.forEach((p, i) => (i ? mctx.lineTo : mctx.moveTo).call(mctx, mx(p.x), mz(p.z))); mctx.closePath(); mctx.stroke(); }
  for (const side of ["axis", "cw"]) { if (!units[side].visible) continue; const p = units[side].position; mctx.fillStyle = SIDE[side].banner; mctx.beginPath(); mctx.arc(mx(p.x), mz(p.z), 3.5, 0, 7); mctx.fill(); mctx.strokeStyle = "#fff"; mctx.stroke(); }
}

// ---------- UI ----------
const scrub = document.getElementById("scrub");
function loadRun(id) {
  runId = id; steps = buildSteps(DATA.replay.runs.find((r) => r.id === id)); scrub.max = String(steps.length - 1);
  logEl.innerHTML = ""; state = null; moving = null; doStep(0, false);
  document.querySelectorAll("[data-run]").forEach((b) => b.classList.toggle("on", b.dataset.run === id));
}
document.querySelectorAll("[data-run]").forEach((b) => b.addEventListener("click", () => { playing = false; syncPlay(); loadRun(b.dataset.run); }));
document.querySelectorAll("[data-seat]").forEach((b) => b.addEventListener("click", () => {
  seat = b.dataset.seat; document.querySelectorAll("[data-seat]").forEach((x) => x.classList.toggle("on", x === b));
  units.axis.visible = units.cw.visible = true; units.axis.userData.banner.style.display = units.cw.userData.banner.style.display = "";
  updateFog(); renderBanners(); renderDecision(steps[step], step); renderLog();
}));
const playBtn = document.getElementById("play");
function syncPlay() { playBtn.textContent = playing ? "❚❚ Pause" : step >= steps.length - 1 ? "↻ Replay" : "▶ Play"; }
playBtn.addEventListener("click", () => {
  if (step >= steps.length - 1) { logEl.innerHTML = ""; doStep(0, false); }
  playing = !playing; stepTimer = 0.6; syncPlay();
  if (playing && camera.position.distanceTo(controls.target) > 30) focusOn(units.axis.position.clone().lerp(units.cw.position, 0.5), 5.5);
});
document.getElementById("next").addEventListener("click", () => { playing = false; if (step < steps.length - 1) doStep(step + 1); syncPlay(); });
document.getElementById("prev").addEventListener("click", () => { playing = false; if (step > 0) { logEl.innerHTML = ""; doStep(step - 1, false); } syncPlay(); });
scrub.addEventListener("input", () => { playing = false; moving = null; logEl.innerHTML = ""; doStep(Number(scrub.value), false); syncPlay(); });
document.getElementById("battle").addEventListener("click", () => focusOn(units.axis.position.clone().lerp(units.cw.position, 0.5), 5.5));
document.getElementById("overview").addEventListener("click", () => focusOn(new THREE.Vector3((minX + maxX) / 2, 0, (minZ + maxZ) / 2 + 8), 235));
document.getElementById("gridBtn").addEventListener("click", (e) => { grid.visible = !grid.visible; e.target.classList.toggle("on", grid.visible); });
addEventListener("keydown", (e) => { if (e.key === "g") grid.visible = !grid.visible; if (e.key === " ") { e.preventDefault(); playBtn.click(); } if (e.key === "ArrowRight") document.getElementById("next").click(); });
addEventListener("resize", () => { camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix(); renderer.setSize(innerWidth, innerHeight); });

// ---------- main loop ----------
const clock = new THREE.Clock(); const tmp = new THREE.Vector3();
function project(el, p, dy = 0) {
  tmp.copy(p).project(camera);
  if (tmp.z > 1) { el.style.display = "none"; return null; }
  el.style.display = ""; el.style.transform = `translate(${(tmp.x * 0.5 + 0.5) * innerWidth}px,${(-tmp.y * 0.5 + 0.5) * innerHeight + dy}px) translate(-50%,-100%)`;
  return tmp;
}
function loop() {
  const dt = Math.min(0.05, clock.getDelta()); uTime.value += dt;
  if (fly) {
    fly.t = Math.min(1, fly.t + dt / 1.4); const k = 1 - Math.pow(1 - fly.t, 3);
    controls.target.lerpVectors(fly.fromT, fly.toT, k); camera.position.lerpVectors(fly.fromC, fly.toC, k); if (fly.t >= 1) fly = null;
  }
  if (moving) {
    moving.t = Math.min(1, moving.t + dt / 1.6); const u = units[moving.side], k = moving.t * moving.t * (3 - 2 * moving.t);
    u.position.lerpVectors(moving.from, moving.to, k); u.position.y = heightAt(u.position.x, u.position.z);
    u.userData.foot.children.forEach((c, i) => (c.position.y = Math.abs(Math.sin(moving.t * 30 + i)) * 0.03));
    if (Math.random() < 0.5) puff(u.position.clone().add(new THREE.Vector3((Math.random() - 0.5) * 0.5, 0.05, (Math.random() - 0.5) * 0.5)), "#cbb48a", 0.7, 1.1, new THREE.Vector3(0, 0.15, 0));
    if (moving.t >= 1) { u.userData.foot.children.forEach((c) => (c.position.y = 0)); moving = null; updateFog(); }
  }
  if (playing && !moving) {
    stepTimer -= dt;
    if (stepTimer <= 0) { if (step < steps.length - 1) { doStep(step + 1); stepTimer = steps[step].kind === "fire" ? 3.2 : steps[step].kind === "move" ? 2.2 : 1.5; } else { playing = false; } syncPlay(); }
  }
  for (let i = fx.length - 1; i >= 0; i--) if (!fx[i].upd(dt)) { const f = fx[i]; if (f.m) { scene.remove(f.m); f.m.material.dispose(); } fx.splice(i, 1); }
  flash.intensity *= Math.pow(0.02, dt);
  controls.update();
  if (shake > 0) { shake -= dt; camera.position.x += (Math.random() - 0.5) * shake * 0.15; camera.position.y += (Math.random() - 0.5) * shake * 0.15; }
  // sun & shadow follow the view
  const dist = camera.position.distanceTo(controls.target);
  sun.position.copy(controls.target).add(new THREE.Vector3(-14, 26, 10)); sun.target.position.copy(controls.target);
  const sc = Math.min(60, Math.max(8, dist * 0.9)); Object.assign(sun.shadow.camera, { left: -sc, right: sc, top: sc, bottom: -sc }); sun.shadow.camera.updateProjectionMatrix();
  scene.fog.near = dist * 1.4; scene.fog.far = dist * 4 + 20;
  // labels: majors always, minors when close
  const placed = [];
  for (const l of labels) {
    if (l.dead) continue; if (l.minor && dist > 28) { l.el.style.display = "none"; continue; }
    const fs = Math.max(10, Math.min(15, 260 / dist)); l.el.style.fontSize = fs + "px";
    const q = project(l.el, l.p); if (!q) continue;
    const x = (q.x * 0.5 + 0.5) * innerWidth, y = (-q.y * 0.5 + 0.5) * innerHeight, w = l.el.textContent.length * fs * 0.62;
    if (placed.some((r) => Math.abs(r[0] - x) < (r[2] + w) / 2 && Math.abs(r[1] - y) < fs * 1.3)) { l.el.style.display = "none"; continue; }
    placed.push([x, y, w]);
  }
  for (const side of ["axis", "cw"]) { const u = units[side]; const b = u.userData.banner; if (!u.visible) { b.style.display = "none"; continue; } project(b, u.position.clone().add(new THREE.Vector3(0, 0.55, 0))); b.style.opacity = dist > 45 ? "0" : "1"; }
  renderer.render(scene, camera);
  drawMini();
  requestAnimationFrame(loop);
}
loadRun("repeat"); syncPlay();
document.getElementById("loading").remove();
loop();
window.__demo = { focusOn, doStep, units, controls, camera, get steps() { return steps; }, setPlaying(v) { playing = v; } };
