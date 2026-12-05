import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

const OUT = resolve(process.argv[2] ?? "src-tauri/icons");

function crc32(buffer) {
  let table = crc32.table;
  if (!table) {
    table = new Int32Array(256);
    for (let n = 0; n < 256; n += 1) {
      let c = n;
      for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      table[n] = c;
    }
    crc32.table = table;
  }
  let crc = -1;
  for (let i = 0; i < buffer.length; i += 1) crc = (crc >>> 8) ^ table[(crc ^ buffer[i]) & 0xff];
  return (crc ^ -1) >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body), 0);
  return Buffer.concat([length, body, crc]);
}

function encodePng(width, height, rgba) {
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y += 1) {
    raw[y * (width * 4 + 1)] = 0;
    rgba.copy(raw, y * (width * 4 + 1) + 1, y * width * 4, (y + 1) * width * 4);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function canvas(size) {
  const data = Buffer.alloc(size * size * 4);
  return { size, data };
}

function blend(target, index, r, g, b, a) {
  if (a <= 0) return;
  const alpha = a / 255;
  const offset = index * 4;
  const dstA = target.data[offset + 3] / 255;
  const outA = alpha + dstA * (1 - alpha);
  if (outA === 0) return;
  target.data[offset] = Math.round((r * alpha + target.data[offset] * dstA * (1 - alpha)) / outA);
  target.data[offset + 1] = Math.round((g * alpha + target.data[offset + 1] * dstA * (1 - alpha)) / outA);
  target.data[offset + 2] = Math.round((b * alpha + target.data[offset + 2] * dstA * (1 - alpha)) / outA);
  target.data[offset + 3] = Math.round(outA * 255);
}

function roundedRect(target, x0, y0, x1, y1, radius, color) {
  const [r, g, b, a] = color;
  for (let y = Math.floor(y0); y < Math.ceil(y1); y += 1) {
    for (let x = Math.floor(x0); x < Math.ceil(x1); x += 1) {
      if (x < 0 || y < 0 || x >= target.size || y >= target.size) continue;
      const dx = x < x0 + radius ? x0 + radius - x : x > x1 - radius ? x - (x1 - radius) : 0;
      const dy = y < y0 + radius ? y0 + radius - y : y > y1 - radius ? y - (y1 - radius) : 0;
      if (dx * dx + dy * dy > radius * radius) continue;
      blend(target, y * target.size + x, r, g, b, a);
    }
  }
}

function line(target, x0, y0, x1, y1, width, color) {
  const [r, g, b, a] = color;
  const steps = Math.max(2, Math.ceil(Math.hypot(x1 - x0, y1 - y0) * 2));
  for (let step = 0; step <= steps; step += 1) {
    const t = step / steps;
    const cx = x0 + (x1 - x0) * t;
    const cy = y0 + (y1 - y0) * t;
    for (let dy = -width; dy <= width; dy += 1) {
      for (let dx = -width; dx <= width; dx += 1) {
        if (dx * dx + dy * dy > width * width) continue;
        const px = Math.round(cx + dx);
        const py = Math.round(cy + dy);
        if (px < 0 || py < 0 || px >= target.size || py >= target.size) continue;
        blend(target, py * target.size + px, r, g, b, a);
      }
    }
  }
}

function disc(target, cx, cy, radius, color) {
  const [r, g, b, a] = color;
  for (let y = Math.floor(cy - radius); y <= Math.ceil(cy + radius); y += 1) {
    for (let x = Math.floor(cx - radius); x <= Math.ceil(cx + radius); x += 1) {
      if (x < 0 || y < 0 || x >= target.size || y >= target.size) continue;
      const dx = x - cx;
      const dy = y - cy;
      if (dx * dx + dy * dy > radius * radius) continue;
      blend(target, y * target.size + x, r, g, b, a);
    }
  }
}

function renderMark(size) {
  const target = canvas(size);
  const scale = size / 256;
  const pad = 6 * scale;
  // Base plate.
  roundedRect(target, pad, pad, size - pad, size - pad, 56 * scale, [18, 25, 35, 255]);
  roundedRect(target, pad, pad, size - pad, size - pad, 56 * scale, [59, 130, 246, 26]);
  // Atlas layers: three stacked nodes with connectors.
  const cx = size / 2;
  const topY = 74 * scale;
  const midY = 128 * scale;
  const lowY = 182 * scale;
  const spread = 46 * scale;
  line(target, cx, topY, cx - spread, midY, 7 * scale, [59, 130, 246, 210]);
  line(target, cx, topY, cx + spread, midY, 7 * scale, [139, 92, 246, 210]);
  line(target, cx - spread, midY, cx, lowY, 7 * scale, [34, 197, 94, 200]);
  line(target, cx + spread, midY, cx, lowY, 7 * scale, [139, 92, 246, 150]);
  disc(target, cx, topY, 21 * scale, [59, 130, 246, 255]);
  disc(target, cx - spread, midY, 15 * scale, [139, 92, 246, 255]);
  disc(target, cx + spread, midY, 15 * scale, [34, 197, 94, 255]);
  disc(target, cx, lowY, 18 * scale, [229, 231, 235, 255]);
  // Centre ring on the root node.
  disc(target, cx, topY, 8 * scale, [13, 17, 23, 235]);
  return target;
}

function ico(pngs) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(pngs.length, 4);
  let offset = 6 + 16 * pngs.length;
  const entries = [];
  for (const { size, data } of pngs) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0;
    entry[3] = 0;
    entry.writeUInt16LE(1, 4);
    entry.writeUInt16LE(32, 6);
    entry.writeUInt32LE(data.length, 8);
    entry.writeUInt32LE(offset, 12);
    offset += data.length;
    entries.push(entry);
  }
  return Buffer.concat([header, ...entries, ...pngs.map((p) => p.data)]);
}

mkdirSync(OUT, { recursive: true });
const targets = [
  { name: "32x32.png", size: 32 },
  { name: "128x128.png", size: 128 },
  { name: "128x128@2x.png", size: 256 },
  { name: "icon.png", size: 512 },
];
for (const target of targets) {
  const image = renderMark(target.size);
  writeFileSync(resolve(OUT, target.name), encodePng(target.size, target.size, image.data));
}
const iconEntries = [16, 32, 48, 64, 128, 256].map((size) => ({
  size,
  data: encodePng(size, size, renderMark(size).data),
}));
writeFileSync(resolve(OUT, "icon.ico"), ico(iconEntries));
writeFileSync(resolve(OUT, "icon.svg"), [
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">',
  '<rect x="6" y="6" width="244" height="244" rx="56" fill="#121923" stroke="#22303F" stroke-width="4"/>',
  '<path d="M128 74 L82 128 M128 74 L174 128 M82 128 L128 182 M174 128 L128 182" stroke="#3B82F6" stroke-width="7" stroke-linecap="round" fill="none"/>',
  '<circle cx="128" cy="74" r="21" fill="#3B82F6"/>',
  '<circle cx="82" cy="128" r="15" fill="#8B5CF6"/>',
  '<circle cx="174" cy="128" r="15" fill="#22C55E"/>',
  '<circle cx="128" cy="182" r="18" fill="#E5E7EB"/>',
  '<circle cx="128" cy="74" r="8" fill="#0D1117"/>',
  "</svg>",
  "",
].join(""));
console.log("icons written to", OUT);
