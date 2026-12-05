#!/usr/bin/env node
// Render one page with pdf.js + @napi-rs/canvas.
//
// pdfium is the pixel oracle for the corpus goldens; pdf.js is the second
// renderer used to tell a real drawing error from a pdfium rasteriser quirk.
//
//   node tools/oracle/pdfjs-render.mjs <file.pdf> <page> <out.png> [dpi]

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { createCanvas, DOMMatrix, ImageData, Path2D } from "@napi-rs/canvas";
import { getDocument } from "pdfjs-dist/legacy/build/pdf.mjs";

const [, , file, pageArg, outPath, dpiArg] = process.argv;
if (!file || !pageArg || !outPath) {
  console.error("usage: pdfjs-render.mjs <file.pdf> <page> <out.png> [dpi]");
  process.exit(2);
}
const dpi = Number(dpiArg || 72);

if (!globalThis.DOMMatrix) globalThis.DOMMatrix = DOMMatrix;
if (!globalThis.ImageData) globalThis.ImageData = ImageData;
if (!globalThis.Path2D) globalThis.Path2D = Path2D;

const external = fileURLToPath(
  new URL("../../../refs/engines/pdf.js/external/", import.meta.url),
);
const cmapDirectory = path.join(external, "bcmaps");
const standardFontDirectory = path.join(external, "standard_fonts");

const options = {
  data: new Uint8Array(fs.readFileSync(file)),
  useSystemFonts: true,
  isEvalSupported: false,
  disableFontFace: false,
};
if (fs.existsSync(cmapDirectory) && fs.existsSync(standardFontDirectory)) {
  options.cMapUrl = cmapDirectory + path.sep;
  options.cMapPacked = true;
  options.standardFontDataUrl = standardFontDirectory + path.sep;
}

const doc = await getDocument(options).promise;
const page = await doc.getPage(Number(pageArg));
const viewport = page.getViewport({ scale: dpi / 72 });
const canvas = createCanvas(Math.ceil(viewport.width), Math.ceil(viewport.height));
const context = canvas.getContext("2d");

const canvasFactory = {
  create(width, height) {
    const c = createCanvas(width, height);
    return { canvas: c, context: c.getContext("2d") };
  },
  reset(target, width, height) {
    target.canvas.width = width;
    target.canvas.height = height;
  },
  destroy(target) {
    target.canvas.width = 0;
    target.canvas.height = 0;
  },
};

await page.render({ canvasContext: context, viewport, canvasFactory }).promise;
fs.writeFileSync(outPath, await canvas.encode("png"));
