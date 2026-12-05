# NSH screenshot agent for the web demo

`nsh test --target` runs an app's tests on a real platform and can take a PNG
of the window (`app.screenshot(path)`).  This directory wraps the Torcular web
demo in a one-view NSH app so the test agent can drive and capture it.

## Setup

Install the NSH CLI (the distribution is large):

```sh
curl -fsSL https://nsh.dev/install.sh | sh
```

Serve the demo from the repository root:

```sh
tools/serve-web-demo.sh            # http://127.0.0.1:8000/
```

The demo opens a PDF named by `?file=` (see `crates/torcular-web/examples/main.js`).
For the bundled test, expose one of the reference PDFs:

```sh
ln -s ../../../../refs/engines/pdfium/testing/corpus/third_party/tcpdf/example_001.pdf \
  crates/torcular-web/examples/sample.pdf
```

## Run

```sh
cd tools/nsh-pdf-agent
nsh test tests/screenshot.test.tsx --target web    # headless Chrome
# or a GTK window (needs GTK 4.14+ and WebKitGTK 6.0):
nsh test tests/screenshot.test.tsx --target linux
```

The screenshot lands in `/tmp/torcular-nsh.png`.  `App.tsx` can point at any
URL; `app.wait(ms)` gives the wasm worker time to finish a page.  On a machine
without a display, wrap the Linux target in `xvfb-run -a`.

`--target web` requires Chrome, Edge or Chromium; `--target linux` renders the
`WebView` through WebKitGTK.
