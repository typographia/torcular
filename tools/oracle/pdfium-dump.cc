// Dump pdfium's character-level text geometry as Torcular layout JSON.
//
// Build (native libpdfium required):
//   g++ -std=c++17 -O2 -I "$PDFIUM_DIR/public" pdfium-dump.cc \
//       -L "$PDFIUM_LIB_DIR" -lpdfium -o pdfium-dump
//
// Usage:
//   pdfium-dump sample.pdf 1 > /tmp/pdfium.json
//
// This is intentionally a separate process: the product must never link
// pdfium.  See docs/05-oracle.md.

#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <sstream>
#include <string>
#include <vector>

#include "fpdf_formfill.h"
#include "fpdf_text.h"
#include "fpdf_transformpage.h"
#include "fpdfview.h"

namespace {

void AppendUtf8(std::ostringstream& out, uint32_t code) {
  if (code <= 0x7F) {
    out << static_cast<char>(code);
  } else if (code <= 0x7FF) {
    out << static_cast<char>(0xC0 | (code >> 6));
    out << static_cast<char>(0x80 | (code & 0x3F));
  } else if (code <= 0xFFFF) {
    out << static_cast<char>(0xE0 | (code >> 12));
    out << static_cast<char>(0x80 | ((code >> 6) & 0x3F));
    out << static_cast<char>(0x80 | (code & 0x3F));
  } else {
    out << static_cast<char>(0xF0 | (code >> 18));
    out << static_cast<char>(0x80 | ((code >> 12) & 0x3F));
    out << static_cast<char>(0x80 | ((code >> 6) & 0x3F));
    out << static_cast<char>(0x80 | (code & 0x3F));
  }
}

void AppendJsonString(std::ostringstream& out, uint32_t code) {
  switch (code) {
    case '"':
      out << "\\\"";
      return;
    case '\\':
      out << "\\\\";
      return;
    case '\n':
      out << "\\n";
      return;
    case '\r':
      out << "\\r";
      return;
    case '\t':
      out << "\\t";
      return;
    default:
      break;
  }
  if (code < 0x20) {
    const char* hex = "0123456789abcdef";
    out << "\\u00" << hex[(code >> 4) & 0xF] << hex[code & 0xF];
    return;
  }
  AppendUtf8(out, code);
}

void AppendRect(std::ostringstream& out, double left, double bottom, double right,
                double top) {
  out << "[" << static_cast<long long>(left * 1000000.0) << ","
      << static_cast<long long>(bottom * 1000000.0) << ","
      << static_cast<long long>(right * 1000000.0) << ","
      << static_cast<long long>(top * 1000000.0) << "]";
}

}  // namespace

int main(int argc, char** argv) {
  const char* ppm_path = nullptr;
  double dpi = 72.0;
  int arg = 1;
  while (arg < argc) {
    if (std::strcmp(argv[arg], "--ppm") == 0 && arg + 1 < argc) {
      ppm_path = argv[arg + 1];
      arg += 2;
    } else if (std::strcmp(argv[arg], "--dpi") == 0 && arg + 1 < argc) {
      dpi = std::atof(argv[arg + 1]);
      arg += 2;
    } else {
      break;
    }
  }
  if (arg >= argc) {
    std::fprintf(stderr, "usage: pdfium-dump [--ppm out.ppm] [--dpi N] <pdf> [page]\n");
    return 2;
  }
  const char* pdf_path = argv[arg];
  const int page_number = arg + 1 < argc ? std::atoi(argv[arg + 1]) : 1;
  FPDF_LIBRARY_CONFIG config{};
  config.version = 2;
  FPDF_InitLibraryWithConfig(&config);

  FPDF_DOCUMENT document = FPDF_LoadDocument(pdf_path, nullptr);
  if (!document) {
    std::fprintf(stderr, "pdfium-dump: cannot open %s\n", pdf_path);
    FPDF_DestroyLibrary();
    return 1;
  }
  if (page_number < 1 || page_number > FPDF_GetPageCount(document)) {
    std::fprintf(stderr, "pdfium-dump: page out of range\n");
    FPDF_CloseDocument(document);
    FPDF_DestroyLibrary();
    return 1;
  }

  FPDF_FORMHANDLE form_handle = nullptr;
  if (ppm_path) {
    FPDF_FORMFILLINFO form_info{};
    form_info.version = 1;
    form_handle = FPDFDOC_InitFormFillEnvironment(document, &form_info);
  }
  FPDF_PAGE page = FPDF_LoadPage(document, page_number - 1);
  if (!page) {
    std::fprintf(stderr, "pdfium-dump: cannot load page\n");
    FPDF_CloseDocument(document);
    FPDF_DestroyLibrary();
    return 1;
  }
  if (ppm_path) {
    if (form_handle) {
      FORM_OnAfterLoadPage(page, form_handle);
    }
    const double scale = dpi / 72.0;
    const int width = static_cast<int>(
        std::ceil(FPDF_GetPageWidthF(page) * scale));
    const int height = static_cast<int>(
        std::ceil(FPDF_GetPageHeightF(page) * scale));
    if (width <= 0 || height <= 0) {
      std::fprintf(stderr, "pdfium-dump: invalid page size\n");
      FPDF_ClosePage(page);
      FPDF_CloseDocument(document);
      FPDF_DestroyLibrary();
      return 1;
    }
    std::vector<unsigned char> pixels(
        static_cast<size_t>(width) * static_cast<size_t>(height) * 4);
    FPDF_BITMAP bitmap = FPDFBitmap_CreateEx(
        width, height, FPDFBitmap_BGRx, pixels.data(), width * 4);
    if (!bitmap) {
      std::fprintf(stderr, "pdfium-dump: cannot create bitmap\n");
      FPDF_ClosePage(page);
      FPDF_CloseDocument(document);
      FPDF_DestroyLibrary();
      return 1;
    }
    FPDFBitmap_FillRect(bitmap, 0, 0, width, height, 0xFFFFFFFF);
    FPDF_RenderPageBitmap(bitmap, page, 0, 0, width, height, 0, FPDF_ANNOT);
    if (form_handle) {
      FPDF_FFLDraw(form_handle, bitmap, page, 0, 0, width, height, 0,
                   FPDF_ANNOT);
    }
    FPDFBitmap_Destroy(bitmap);

    FILE* out = std::fopen(ppm_path, "wb");
    if (!out) {
      std::fprintf(stderr, "pdfium-dump: cannot write %s\n", ppm_path);
      FPDF_ClosePage(page);
      FPDF_CloseDocument(document);
      FPDF_DestroyLibrary();
      return 1;
    }
    std::fprintf(out, "P6\n%d %d\n255\n", width, height);
    for (size_t index = 0; index < pixels.size(); index += 4) {
      std::fputc(pixels[index + 2], out);
      std::fputc(pixels[index + 1], out);
      std::fputc(pixels[index], out);
    }
    std::fclose(out);
    if (form_handle) {
      FORM_OnBeforeClosePage(page, form_handle);
    }
    FPDF_ClosePage(page);
    if (form_handle) {
      FPDFDOC_ExitFormFillEnvironment(form_handle);
    }
    FPDF_CloseDocument(document);
    FPDF_DestroyLibrary();
    return 0;
  }
  FPDF_TEXTPAGE text = FPDFText_LoadPage(page);
  if (!text) {
    std::fprintf(stderr, "pdfium-dump: cannot load page text\n");
    if (text) FPDFText_ClosePage(text);
    if (page) FPDF_ClosePage(page);
    FPDF_CloseDocument(document);
    FPDF_DestroyLibrary();
    return 1;
  }

  float media[4] = {0, 0, 0, 0};
  float crop[4] = {0, 0, 0, 0};
  FPDFPage_GetMediaBox(page, &media[0], &media[1], &media[2], &media[3]);
  FPDFPage_GetCropBox(page, &crop[0], &crop[1], &crop[2], &crop[3]);

  std::ostringstream out;
  out << "{\n  \"page\": " << page_number << ",\n";
  out << "  \"width\": " << FPDF_GetPageWidthF(page) << ",\n";
  out << "  \"height\": " << FPDF_GetPageHeightF(page) << ",\n";
  out << "  \"media_box\": ";
  AppendRect(out, media[0], media[1], media[2], media[3]);
  out << ",\n  \"crop_box\": ";
  AppendRect(out, crop[0], crop[1], crop[2], crop[3]);
  out << ",\n  \"glyphs\": [\n";

  const int count = FPDFText_CountChars(text);
  bool first = true;
  for (int i = 0; i < count; ++i) {
    // FPDFText_GetUnicode returns UTF-16 code units.  Combine a surrogate
    // pair into one code point so the JSON is valid UTF-8 and one logical
    // character is one glyph, matching the layout IR.
    uint32_t unicode = FPDFText_GetUnicode(text, i);
    if (unicode >= 0xD800 && unicode <= 0xDBFF && i + 1 < count) {
      const uint32_t low = FPDFText_GetUnicode(text, i + 1);
      if (low >= 0xDC00 && low <= 0xDFFF) {
        unicode = 0x10000 + ((unicode - 0xD800) << 10) + (low - 0xDC00);
        ++i;
      }
    }
    double x = 0, y = 0, left = 0, right = 0, bottom = 0, top = 0, size = 0;
    FS_RECTF loose{};
    FS_MATRIX matrix{};
    if (!FPDFText_GetCharOrigin(text, i, &x, &y) ||
        !FPDFText_GetCharBox(text, i, &left, &right, &bottom, &top) ||
        !FPDFText_GetLooseCharBox(text, i, &loose) ||
        !FPDFText_GetMatrix(text, i, &matrix)) {
      continue;
    }
    size = FPDFText_GetFontSize(text, i);
    if (!first) out << ",\n";
    first = false;
    out << "    {\"text\": \"";
    AppendJsonString(out, unicode);
    out << "\", \"origin\": [" << static_cast<long long>(x * 1000000.0) << ","
        << static_cast<long long>(y * 1000000.0) << "], \"bbox_tight\": ";
    AppendRect(out, left, bottom, right, top);
    out << ", \"bbox_loose\": ";
    AppendRect(out, loose.left, loose.bottom, loose.right, loose.top);
    out << ", \"trm\": [" << static_cast<long long>(matrix.a * 1000000.0) << ","
        << static_cast<long long>(matrix.b * 1000000.0) << ","
        << static_cast<long long>(matrix.c * 1000000.0) << ","
        << static_cast<long long>(matrix.d * 1000000.0) << ","
        << static_cast<long long>(matrix.e * 1000000.0) << ","
        << static_cast<long long>(matrix.f * 1000000.0) << "], \"font_size\": "
        << static_cast<long long>(size * 1000000.0);
    out << ", \"generated\": " << (FPDFText_IsGenerated(text, i) ? "true" : "false");
    out << ", \"hyphen\": " << (FPDFText_IsHyphen(text, i) ? "true" : "false");
    out << ", \"unicode_error\": "
        << (FPDFText_HasUnicodeMapError(text, i) ? "true" : "false") << "}";
  }

  out << "\n  ]\n}\n";
  std::fputs(out.str().c_str(), stdout);

  FPDFText_ClosePage(text);
  FPDF_ClosePage(page);
  FPDF_CloseDocument(document);
  FPDF_DestroyLibrary();
  return 0;
}
