// Generates the Redline app icon set with zero dependencies:
// a 256px rounded-square violet->cyan gradient with a white "R" and a small
// lightning cut. Writes PNGs plus an ICO wrapping the 256px PNG.
import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const outDir = join(root, "src-tauri", "icons");
mkdirSync(outDir, { recursive: true });

const SIZE = 256;

const crcTable = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = crcTable[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crc]);
}

function encodePng(width, height, rgba) {
  const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;
  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0; // filter: none
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const idat = deflateSync(raw, { level: 9 });
  return Buffer.concat([sig, chunk("IHDR", ihdr), chunk("IDAT", idat), chunk("IEND", Buffer.alloc(0))]);
}

function clamp(v, lo, hi) {
  return Math.max(lo, Math.min(hi, v));
}

function smoothstep(edge0, edge1, x) {
  const t = clamp((x - edge0) / (edge1 - edge0), 0, 1);
  return t * t * (3 - 2 * t);
}

// Signed distance to a rounded rectangle centred at the origin.
function sdRoundRect(px, py, halfW, halfH, r) {
  const qx = Math.abs(px) - halfW + r;
  const qy = Math.abs(py) - halfH + r;
  const outside = Math.hypot(Math.max(qx, 0), Math.max(qy, 0));
  return outside + Math.min(Math.max(qx, qy), 0) - r;
}

function inCircle(x, y, cx, cy, r) {
  return (x - cx) ** 2 + (y - cy) ** 2 <= r * r;
}

// Distance-ish inside test for the white glyph segments (in 256-space).
function glyphAlpha(x, y) {
  let best = 0;
  const seg = (x0, y0, x1, y1, w) => {
    const dx = x1 - x0;
    const dy = y1 - y0;
    const len2 = dx * dx + dy * dy;
    const t = clamp(((x - x0) * dx + (y - y0) * dy) / len2, 0, 1);
    const d = Math.hypot(x - (x0 + t * dx), y - (y0 + t * dy));
    return 1 - smoothstep(w / 2 - 1.5, w / 2 + 1.5, d);
  };
  // stem
  best = Math.max(best, seg(96, 66, 96, 196, 24));
  // bowl (right side of the ring)
  const cx = 122;
  const cy = 100;
  const d = Math.hypot(x - cx, y - cy);
  const ring = 1 - smoothstep(11, 13, Math.abs(d - 29));
  if (x >= cx - 2) best = Math.max(best, ring);
  // leg
  best = Math.max(best, seg(126, 130, 170, 196, 24));
  return clamp(best, 0, 1);
}

function render(size) {
  const rgba = Buffer.alloc(size * size * 4);
  const scale = SIZE / size;
  for (let py = 0; py < size; py++) {
    for (let px = 0; px < size; px++) {
      const x = (px + 0.5) * scale;
      const y = (py + 0.5) * scale;
      const d = sdRoundRect(x - 128, y - 128, 120, 120, 54);
      const alpha = 1 - smoothstep(-1, 1, d);
      const t = clamp((x + y) / (2 * SIZE), 0, 1);
      // violet (124,92,255) -> cyan (34,211,238)
      const r = 124 + (34 - 124) * t;
      const g = 92 + (211 - 92) * t;
      const b = 255 + (238 - 255) * t;
      // soft highlight in the top-left
      const hl = Math.max(0, 1 - Math.hypot(x - 64, y - 56) / 150) * 0.22;
      let cr = r + (255 - r) * hl;
      let cg = g + (255 - g) * hl;
      let cb = b + (255 - b) * hl;
      const ga = glyphAlpha(x, y);
      cr = cr + (255 - cr) * ga;
      cg = cg + (255 - cg) * ga;
      cb = cb + (255 - cb) * ga;
      const i = (py * size + px) * 4;
      rgba[i] = Math.round(clamp(cr, 0, 255));
      rgba[i + 1] = Math.round(clamp(cg, 0, 255));
      rgba[i + 2] = Math.round(clamp(cb, 0, 255));
      rgba[i + 3] = Math.round(clamp(alpha * 255, 0, 255));
    }
  }
  return rgba;
}

function pngFor(size) {
  return encodePng(size, size, render(size));
}

const png256 = pngFor(256);
const png128 = pngFor(128);
const png32 = pngFor(32);

writeFileSync(join(outDir, "128x128@2x.png"), png256);
writeFileSync(join(outDir, "128x128.png"), png128);
writeFileSync(join(outDir, "32x32.png"), png32);
writeFileSync(join(outDir, "icon.png"), png256);

// ICO container with one 256x256 PNG-compressed entry (width/height byte 0 = 256).
const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(1, 4);
const entry = Buffer.alloc(16);
entry[0] = 0;
entry[1] = 0;
entry[2] = 0;
entry[3] = 0;
entry.writeUInt16LE(1, 4);
entry.writeUInt16LE(32, 6);
entry.writeUInt32LE(png256.length, 8);
entry.writeUInt32LE(22, 12);
writeFileSync(join(outDir, "icon.ico"), Buffer.concat([header, entry, png256]));

for (const name of ["32x32.png", "128x128.png", "128x128@2x.png", "icon.png", "icon.ico"]) {
  console.log("wrote", name);
}
