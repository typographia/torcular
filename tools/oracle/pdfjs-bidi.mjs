import { bidi } from "../../../refs/engines/pdf.js/src/core/bidi.js";
const inputs = process.argv.slice(2);
for (const s of inputs) {
  const r = bidi(s, -1, false);
  console.log(JSON.stringify(r.str));
}
