#!/usr/bin/env node
// Dump pdf.js `getTextContent()` as run-level JSON.
//
// The acceptance oracle for glyph geometry is pdfium; pdf.js is the oracle for
// text runs and text-layer semantics.  This script is intentionally small so
// the version of pdfjs-dist used in a report is explicit in package.json.
//
// In Node, pdf.js reads CMaps and standard-font data from filesystem paths
// (its NodeBinaryDataFactory), so point the options at the pinned pdf.js
// reference data.  Without this it silently loses CJK text and some standard
// glyph maps.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { getDocument } from "pdfjs-dist/legacy/build/pdf.mjs";

const [, , file, pageArg] = process.argv;
if (!file) {
  console.error("usage: pdfjs-dump.mjs <file.pdf> [page]");
  process.exit(2);
}

const external = fileURLToPath(
  new URL("../../../refs/engines/pdf.js/external/", import.meta.url),
);
const cmapDirectory = path.join(external, "bcmaps");
const standardFontDirectory = path.join(external, "standard_fonts");

const options = {
  data: new Uint8Array(fs.readFileSync(file)),
  useSystemFonts: true,
  isEvalSupported: false,
};
if (fs.existsSync(cmapDirectory) && fs.existsSync(standardFontDirectory)) {
  options.cMapUrl = cmapDirectory + path.sep;
  options.cMapPacked = true;
  options.standardFontDataUrl = standardFontDirectory + path.sep;
}

const doc = await getDocument(options).promise;
const pageNumber = Number(pageArg || "1");
const page = await doc.getPage(pageNumber);
const text = await page.getTextContent({
  disableNormalization: true,
  includeMarkedContent: true,
});

// Annotation appearances are not page-content text.  Keep their rectangles in
// the dump so layout comparisons can exclude items that fall inside them.
let annotations = [];
try {
  annotations = (await page.getAnnotations({ intent: "display" })).map((annotation) => ({
    id: annotation.id,
    subtype: annotation.subtype,
    rect: annotation.rect,
    contents: annotation.contents,
    hasAppearance: annotation.hasAppearance,
  }));
} catch (error) {
  annotations = [];
}

const items = text.items
  .filter((item) => Object.prototype.hasOwnProperty.call(item, "str"))
  .map((item) => ({
    str: item.str,
    dir: item.dir,
    width: item.width,
    height: item.height,
    transform: item.transform,
    fontName: item.fontName,
    hasEOL: item.hasEOL,
  }));

process.stdout.write(
  JSON.stringify(
    {
      page: pageNumber,
      view: page.view,
      rotate: page.rotate,
      items,
      annotations,
      styles: text.styles,
    },
    null,
    2,
  ),
);
