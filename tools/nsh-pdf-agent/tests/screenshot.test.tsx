import { open, test } from "nsh/test";

test("screenshot the Torcular web demo", async () => {
  const app = await open("../App.tsx", { width: 1280, height: 900 });
  await app.wait(8000);
  await app.screenshot("/tmp/torcular-nsh.png");
});
