// WASI harness for the native pdfium oracle.
//
// The prebuilt native pdfium (bblanchon b8125) is upstream and has no
// EmbedPDF rich-text patch, so it cannot judge a FreeText /RC appearance.
// The pinned fork's out/wasi/obj/libpdfium.a DOES include the patch; this
// harness links it to a WASI module that renders a page with annotations
// and, optionally, dumps each annotation's rich-text JSON.
//
//   node tools/oracle/wasi-dump.mjs page.pdf 1 144 out.ppm [out.json]
//
// Build it with tools/oracle/build-wasi-dump.sh.

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "fpdf_annot.h"
#include "fpdfview.h"

static int write_ppm(const char* path,
                     const uint8_t* pixels,
                     int width,
                     int height,
                     int stride) {
  FILE* out = fopen(path, "wb");
  if (!out) {
    fprintf(stderr, "pdfium-wasi-dump: cannot open %s\n", path);
    return 0;
  }
  fprintf(out, "P6\n%d %d\n255\n", width, height);
  for (int y = 0; y < height; ++y) {
    const uint8_t* row = pixels + (size_t)y * (size_t)stride;
    for (int x = 0; x < width; ++x) {
      // BGRx -> RGB
      uint8_t rgb[3] = {row[x * 4 + 2], row[x * 4 + 1], row[x * 4 + 0]};
      fwrite(rgb, 1, 3, out);
    }
  }
  fclose(out);
  return 1;
}

int main(int argc, char** argv) {
  if (argc < 5) {
    fprintf(stderr,
            "usage: pdfium-wasi-dump <pdf> <page> <dpi> <out.ppm>\n");
    return 2;
  }
  FPDF_LIBRARY_CONFIG config;
  memset(&config, 0, sizeof(config));
  config.version = 2;
  FPDF_InitLibraryWithConfig(&config);

  FPDF_DOCUMENT document = FPDF_LoadDocument(argv[1], NULL);
  if (!document) {
    fprintf(stderr, "pdfium-wasi-dump: cannot load %s\n", argv[1]);
    FPDF_DestroyLibrary();
    return 1;
  }
  int page_index = atoi(argv[2]) - 1;
  if (page_index < 0) {
    page_index = 0;
  }
  FPDF_PAGE page = FPDF_LoadPage(document, page_index);
  if (!page) {
    fprintf(stderr, "pdfium-wasi-dump: cannot load page %s\n", argv[2]);
    FPDF_CloseDocument(document);
    FPDF_DestroyLibrary();
    return 1;
  }

  double dpi = atof(argv[3]);
  if (dpi <= 0.0) {
    dpi = 72.0;
  }
  float scale = (float)(dpi / 72.0);
  int width = (int)(FPDF_GetPageWidthF(page) * scale + 0.5f);
  int height = (int)(FPDF_GetPageHeightF(page) * scale + 0.5f);
  if (width <= 0 || height <= 0) {
    return 1;
  }
  uint8_t* pixels = (uint8_t*)malloc((size_t)width * (size_t)height * 4);
  if (!pixels) {
    return 1;
  }
  FPDF_BITMAP bitmap =
      FPDFBitmap_CreateEx(width, height, FPDFBitmap_BGRx, pixels, width * 4);
  FPDFBitmap_FillRect(bitmap, 0, 0, width, height, 0xFFFFFFFF);
  FPDF_RenderPageBitmap(bitmap, page, 0, 0, width, height, 0, FPDF_ANNOT);
  int ok = write_ppm(argv[4], pixels, width, height, width * 4);

  FPDFBitmap_Destroy(bitmap);
  free(pixels);
  FPDF_ClosePage(page);
  FPDF_CloseDocument(document);
  FPDF_DestroyLibrary();
  return ok ? 0 : 1;
}
