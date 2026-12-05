import fs from "node:fs";
import { createCanvas } from "@napi-rs/canvas";
import { getDocument } from "pdfjs-dist/legacy/build/pdf.mjs";

const [, , file, pageArg, outArg] = process.argv;
const doc = await getDocument({
  data: new Uint8Array(fs.readFileSync(file)),
  standardFontDataUrl: "/home/nzinfo/src.pdfium/refs/engines/pdf.js/external/standard_fonts/",
  cMapUrl: "/home/nzinfo/src.pdfium/refs/engines/pdf.js/external/cmaps/",
  cMapPacked: true,
  disableFontFace: true,
}).promise;
const page = await doc.getPage(+pageArg);
const viewport = page.getViewport({ scale: 1 });
const canvas = createCanvas(Math.round(viewport.width), Math.round(viewport.height));
const ctx = canvas.getContext("2d");
await page.render({ canvasContext: ctx, viewport }).promise;
fs.writeFileSync(outArg, canvas.toBuffer("image/png"));
console.log(`wrote ${outArg} ${Math.round(viewport.width)}x${Math.round(viewport.height)}`);
