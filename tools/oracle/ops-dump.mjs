import { getDocument } from "pdfjs-dist/legacy/build/pdf.mjs";
const [, , file, pageArg] = process.argv;
const doc = await getDocument({ url: new URL("file://" + file), disableFontFace: true,
  standardFontDataUrl: "/home/nzinfo/src.pdfium/refs/engines/pdf.js/external/standard_fonts/",
  cMapUrl: "/home/nzinfo/src.pdfium/refs/engines/pdf.js/external/cmaps/", cMapPacked: true }).promise;
const page = await doc.getPage(+pageArg);
const ops = await page.getOperatorList();
const names = Object.fromEntries(Object.entries(ops.fnArray.map ? [] : []));
const OPS = (await import("pdfjs-dist/legacy/build/pdf.mjs")).OPS ?? null;
// fn numbers → names via the OPS table
const table = {};
const mod = await import("pdfjs-dist/legacy/build/pdf.mjs");
for (const [k, v] of Object.entries(mod.OPS)) table[v] = k;
let out = [];
for (let i = 0; i < ops.fnArray.length; i++) {
  const name = table[ops.fnArray[i]];
  const args = JSON.stringify(ops.argsArray[i])?.slice(0, 90);
  if (["showText","showSpacedText","nextLine","nextLineSetLeading","setTextMatrix","moveText","setFont","setTextRise","beginText","endText","setCharSpacing","setWordSpacing"].includes(name)) {
    out.push(`${i} ${name} ${args}`);
  }
}
console.log(out.join("\n"));
