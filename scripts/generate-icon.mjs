// Renders the LaunchDock app icon as a PNG (no dependencies).
// Usage: node scripts/generate-icon.mjs [outfile]
import { deflateSync } from "node:zlib";
import { writeFileSync } from "node:fs";

const SIZE = 1024;
const out = process.argv[2] ?? "app-icon.png";
const px = new Uint8ClampedArray(SIZE * SIZE * 4);

const clamp01 = (v) => Math.min(1, Math.max(0, v));
const coverage = (distance) => clamp01(0.5 - distance);

function sdRoundRect(x, y, cx, cy, halfW, halfH, radius) {
  const qx = Math.abs(x - cx) - (halfW - radius);
  const qy = Math.abs(y - cy) - (halfH - radius);
  const outside = Math.hypot(Math.max(qx, 0), Math.max(qy, 0));
  return outside + Math.min(Math.max(qx, qy), 0) - radius;
}

function sdCircle(x, y, cx, cy, radius) {
  return Math.hypot(x - cx, y - cy) - radius;
}

function lerp(a, b, t) {
  return a + (b - a) * t;
}

for (let y = 0; y < SIZE; y++) {
  for (let x = 0; x < SIZE; x++) {
    const sx = x + 0.5;
    const sy = y + 0.5;

    let r = 0;
    let g = 0;
    let b = 0;
    let a = 0;

    const over = (cr, cg, cb, ca) => {
      if (ca <= 0) return;
      const outA = ca + a * (1 - ca);
      if (outA <= 0) {
        a = 0;
        return;
      }
      r = (cr * ca + r * a * (1 - ca)) / outA;
      g = (cg * ca + g * a * (1 - ca)) / outA;
      b = (cb * ca + b * a * (1 - ca)) / outA;
      a = outA;
    };

    // Rounded-square body with a diagonal indigo -> violet gradient.
    const body = coverage(sdRoundRect(sx, sy, SIZE / 2, SIZE / 2, 500, 500, 224));
    if (body > 0) {
      const t = clamp01((sx * 0.35 + sy * 0.65) / SIZE);
      over(lerp(88, 138, t), lerp(108, 77, t), lerp(245, 240, t), body);
    }

    // Soft top highlight.
    const highlight = coverage(sdRoundRect(sx, sy, SIZE / 2, 96, 430, 60, 44));
    if (highlight > 0) over(255, 255, 255, highlight * 0.1);

    // Dock bar holding the three launcher dots.
    const bar = coverage(sdRoundRect(sx, sy, SIZE / 2, 730, 330, 116, 58));
    if (bar > 0) over(255, 255, 255, bar * 0.16);

    const dots = [
      { cx: 356, color: [255, 138, 101] },
      { cx: 512, color: [255, 200, 87] },
      { cx: 668, color: [94, 230, 168] },
    ];
    for (const dot of dots) {
      const cover = coverage(sdCircle(sx, sy, dot.cx, 730, 56));
      if (cover > 0) over(dot.color[0], dot.color[1], dot.color[2], cover);
    }

    const offset = (y * SIZE + x) * 4;
    px[offset] = r;
    px[offset + 1] = g;
    px[offset + 2] = b;
    px[offset + 3] = a * 255;
  }
}

// --- minimal PNG encoder ---

const crcTable = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buffer) {
  let c = 0xffffffff;
  for (const byte of buffer) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body), 0);
  return Buffer.concat([length, body, crc]);
}

const raw = Buffer.alloc((SIZE * 4 + 1) * SIZE);
for (let y = 0; y < SIZE; y++) {
  raw[y * (SIZE * 4 + 1)] = 0; // filter: none
  Buffer.from(px.buffer, y * SIZE * 4, SIZE * 4).copy(
    raw,
    y * (SIZE * 4 + 1) + 1,
  );
}

const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(SIZE, 0);
ihdr.writeUInt32BE(SIZE, 4);
ihdr[8] = 8; // bit depth
ihdr[9] = 6; // RGBA
ihdr[10] = 0;
ihdr[11] = 0;
ihdr[12] = 0;

const png = Buffer.concat([
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
  chunk("IHDR", ihdr),
  chunk("IDAT", deflateSync(raw, { level: 9 })),
  chunk("IEND", Buffer.alloc(0)),
]);

writeFileSync(out, png);
console.log(`wrote ${out} (${SIZE}x${SIZE}, ${png.length} bytes)`);
