#!/usr/bin/env node
/**
 * Generates original RGBA PNG and ICO app icons for Stash (Pip the Pocket Owl emblem)
 * using zero external dependencies (Node built-in zlib + fs only).
 */

import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { deflateSync } from "node:zlib";

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i += 1) {
    c ^= buf[i];
    for (let k = 0; k < 8; k += 1) {
      c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crcBuf = Buffer.alloc(4);
  const combined = Buffer.concat([typeBuf, data]);
  crcBuf.writeUInt32BE(crc32(combined), 0);
  return Buffer.concat([len, combined, crcBuf]);
}

function encodePng(width, height, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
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
  for (let y = 0; y < height; y += 1) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const idat = deflateSync(raw, { level: 9 });
  return Buffer.concat([sig, pngChunk("IHDR", ihdr), pngChunk("IDAT", idat), pngChunk("IEND", Buffer.alloc(0))]);
}

function blendPixel(rgba, size, x, y, r, g, b, a) {
  if (x < 0 || y < 0 || x >= size || y >= size || a <= 0) return;
  const idx = (y * size + x) * 4;
  const srcA = Math.min(1, Math.max(0, a));
  const dstA = rgba[idx + 3] / 255;
  const outA = srcA + dstA * (1 - srcA);
  if (outA <= 0) return;
  rgba[idx] = Math.round((r * srcA + rgba[idx] * dstA * (1 - srcA)) / outA);
  rgba[idx + 1] = Math.round((g * srcA + rgba[idx + 1] * dstA * (1 - srcA)) / outA);
  rgba[idx + 2] = Math.round((b * srcA + rgba[idx + 2] * dstA * (1 - srcA)) / outA);
  rgba[idx + 3] = Math.round(outA * 255);
}

function dist(x1, y1, x2, y2) {
  return Math.hypot(x1 - x2, y1 - y2);
}

function sdRoundRect(px, py, cx, cy, hw, hh, r) {
  const qx = Math.abs(px - cx) - (hw - r);
  const qy = Math.abs(py - cy) - (hh - r);
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
}

function renderIcon(size) {
  const rgba = Buffer.alloc(size * size * 4);
  const inv = 1 / size;

  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const u = (x + 0.5) * inv;
      const v = (y + 0.5) * inv;
      const aa = 1.4 * inv;

      // Warm terracotta/forest rounded square badge
      const bgDist = sdRoundRect(u, v, 0.5, 0.5, 0.46, 0.46, 0.19);
      const bgAlpha = Math.min(1, Math.max(0, 0.5 - bgDist / aa));
      if (bgAlpha > 0) {
        // Subtle warm sage-emerald gradient
        const t = v;
        const r = Math.round(35 + t * 14);
        const g = Math.round(115 - t * 20);
        const b = Math.round(92 - t * 12);
        blendPixel(rgba, size, x, y, r, g, b, bgAlpha);
      }

      // Owl ear tufts
      const leftEar = dist(u, v, 0.31, 0.25) - 0.11;
      const rightEar = dist(u, v, 0.69, 0.25) - 0.11;
      const earA = Math.min(1, Math.max(0, 0.5 - Math.min(leftEar, rightEar) / aa));
      if (earA > 0) {
        blendPixel(rgba, size, x, y, 222, 146, 74, earA);
      }

      // Owl body (warm honey-amber oval)
      const bodyD = Math.hypot((u - 0.5) / 0.30, (v - 0.56) / 0.31) - 1;
      const bodyA = Math.min(1, Math.max(0, 0.5 - (bodyD * 0.30) / aa));
      if (bodyA > 0) {
        blendPixel(rgba, size, x, y, 234, 163, 86, bodyA);
      }

      // Cream belly / notebook front
      const bellyD = Math.hypot((u - 0.5) / 0.20, (v - 0.66) / 0.19) - 1;
      const bellyA = Math.min(1, Math.max(0, 0.5 - (bellyD * 0.20) / aa));
      if (bellyA > 0) {
        blendPixel(rgba, size, x, y, 253, 245, 230, bellyA);
      }

      // Big friendly cream eye rings
      const eyeL = dist(u, v, 0.39, 0.44) - 0.115;
      const eyeR = dist(u, v, 0.61, 0.44) - 0.115;
      const eyeRingA = Math.min(1, Math.max(0, 0.5 - Math.min(eyeL, eyeR) / aa));
      if (eyeRingA > 0) {
        blendPixel(rgba, size, x, y, 255, 251, 242, eyeRingA);
      }

      // Warm dark pupils
      const pupL = dist(u, v, 0.40, 0.44) - 0.058;
      const pupR = dist(u, v, 0.60, 0.44) - 0.058;
      const pupA = Math.min(1, Math.max(0, 0.5 - Math.min(pupL, pupR) / aa));
      if (pupA > 0) {
        blendPixel(rgba, size, x, y, 38, 42, 48, pupA);
      }

      // Eye sparkles
      const spL = dist(u, v, 0.42, 0.42) - 0.022;
      const spR = dist(u, v, 0.62, 0.42) - 0.022;
      const spA = Math.min(1, Math.max(0, 0.5 - Math.min(spL, spR) / aa));
      if (spA > 0) {
        blendPixel(rgba, size, x, y, 255, 255, 255, spA);
      }

      // Golden beak triangle-ish diamond
      const beakD = Math.abs(u - 0.5) * 1.4 + Math.abs(v - 0.53) - 0.065;
      const beakA = Math.min(1, Math.max(0, 0.5 - beakD / aa));
      if (beakA > 0) {
        blendPixel(rgba, size, x, y, 242, 184, 64, beakA);
      }

      // Tiny green trust-bookmark accent on the belly
      const markD = sdRoundRect(u, v, 0.5, 0.74, 0.13, 0.065, 0.025);
      const markA = Math.min(1, Math.max(0, 0.5 - markD / aa));
      if (markA > 0) {
        blendPixel(rgba, size, x, y, 47, 158, 108, markA);
      }
    }
  }

  return encodePng(size, size, rgba);
}

function encodeIco(pngBuffers) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2); // ICO
  header.writeUInt16LE(pngBuffers.length, 4);

  const dirEntries = [];
  let offset = 6 + pngBuffers.length * 16;

  for (const { size, data } of pngBuffers) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0;
    entry[3] = 0;
    entry.writeUInt16LE(1, 4);
    entry.writeUInt16LE(32, 6);
    entry.writeUInt32LE(data.length, 8);
    entry.writeUInt32LE(offset, 12);
    dirEntries.push(entry);
    offset += data.length;
  }

  return Buffer.concat([header, ...dirEntries, ...pngBuffers.map((p) => p.data)]);
}

const outDir = path.join(process.cwd(), "src-tauri", "icons");
mkdirSync(outDir, { recursive: true });

const png32 = renderIcon(32);
const png64 = renderIcon(64);
const png128 = renderIcon(128);
const png256 = renderIcon(256);

writeFileSync(path.join(outDir, "32x32.png"), png32);
writeFileSync(path.join(outDir, "128x128.png"), png128);
writeFileSync(path.join(outDir, "128x128@2x.png"), png256);
writeFileSync(path.join(outDir, "icon.png"), png256);
writeFileSync(
  path.join(outDir, "icon.ico"),
  encodeIco([
    { size: 32, data: png32 },
    { size: 64, data: png64 },
    { size: 128, data: png128 },
    { size: 256, data: png256 },
  ]),
);

console.log("Generated app icons in src-tauri/icons/");
