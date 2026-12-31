// Converte os videos do jogo (Indeo 4) em MJPEG, com o decodificador que vem no
// proprio disco (DRIVERS\IR41_32.AX), so neste processo. O som e copiado.
// Uso: converter <IR41_32.AX> <entrada.avi> <saida.avi>
#include <windows.h>
#include <vfw.h>
#include <wincodec.h>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <vector>
using Bytes = std::vector<uint8_t>;
typedef LRESULT(CALLBACK* Proc)(DWORD_PTR, HDRVR, UINT, LPARAM, LPARAM);
static Proc g_proc;
static LRESULT CALLBACK Driver(DWORD_PTR id, HDRVR h, UINT m, LPARAM a, LPARAM b) {
    if (!id && m == ICM_GETINFO) {  // so responde depois de aberto
        if (!a) return sizeof(ICINFO);
        if (b < (LPARAM)sizeof(ICINFO)) return 0;
        ICINFO i = {};
        i.dwSize = sizeof i; i.fccType = ICTYPE_VIDEO; i.fccHandler = mmioFOURCC('I','V','4','1');
        *(ICINFO*)a = i;
        return sizeof i;
    }
    return g_proc(id, h, m, a, b);
}
static uint32_t U32(const Bytes& b, size_t o) { uint32_t v = 0; if (o + 4 <= b.size()) memcpy(&v, &b[o], 4); return v; }
static void Put32(Bytes& b, uint32_t v) { b.insert(b.end(), (uint8_t*)&v, (uint8_t*)&v + 4); }
static bool Jpeg(IWICImagingFactory* w, const Bytes& bottomUp, int W, int H, Bytes& out) {
    int st = (W * 3 + 3) & ~3;
    Bytes px(st * H);
    for (int y = 0; y < H; ++y) memcpy(&px[y * st], &bottomUp[(H - 1 - y) * st], st);
    IStream* s = nullptr; IWICBitmapEncoder* e = nullptr; IWICBitmapFrameEncode* f = nullptr; IPropertyBag2* bag = nullptr;
    WICPixelFormatGUID fmt = GUID_WICPixelFormat24bppBGR;
    bool ok = SUCCEEDED(CreateStreamOnHGlobal(nullptr, TRUE, &s)) && SUCCEEDED(w->CreateEncoder(GUID_ContainerFormatJpeg, nullptr, &e)) &&
              SUCCEEDED(e->Initialize(s, WICBitmapEncoderNoCache)) && SUCCEEDED(e->CreateNewFrame(&f, &bag));
    if (ok) {
        PROPBAG2 p = {}; p.pstrName = const_cast<LPOLESTR>(L"ImageQuality");
        VARIANT v; VariantInit(&v); v.vt = VT_R4; v.fltVal = 0.95f;
        bag->Write(1, &p, &v);
        ok = SUCCEEDED(f->Initialize(bag)) && SUCCEEDED(f->SetSize(W, H)) && SUCCEEDED(f->SetPixelFormat(&fmt)) &&
             SUCCEEDED(f->WritePixels(H, st, UINT(px.size()), px.data())) && SUCCEEDED(f->Commit()) && SUCCEEDED(e->Commit());
    }
    HGLOBAL g; STATSTG z = {};
    if (ok && SUCCEEDED(GetHGlobalFromStream(s, &g)) && SUCCEEDED(s->Stat(&z, STATFLAG_NONAME))) {
        auto* d = (uint8_t*)GlobalLock(g); out.assign(d, d + z.cbSize.LowPart); GlobalUnlock(g);
    } else ok = false;
    if (bag) bag->Release();
    if (f) f->Release();
    if (e) e->Release();
    if (s) s->Release();
    return ok;
}
int wmain(int argc, wchar_t** argv) {
    if (argc != 4) return 2;
    HMODULE m = LoadLibraryExW(argv[1], nullptr, LOAD_WITH_ALTERED_SEARCH_PATH);
    if (!m) return printf("decodificador nao carrega: %lu\n", GetLastError()), 3;
    g_proc = (Proc)(void*)GetProcAddress(m, "DriverProc");
    if (!g_proc || !g_proc(0, (HDRVR)m, DRV_LOAD, 0, 0) || !g_proc(0, (HDRVR)m, DRV_ENABLE, 0, 0)) return puts("decodificador nao inicia"), 3;
    HIC ic = ICOpenFunction(ICTYPE_VIDEO, mmioFOURCC('I','V','4','1'), ICMODE_DECOMPRESS, (FARPROC)(void*)Driver);
    if (!ic) return puts("decodificador recusado"), 3;
    Bytes in;
    FILE* f = _wfopen(argv[2], L"rb");
    if (!f) return 4;
    fseek(f, 0, SEEK_END); in.resize(ftell(f)); rewind(f);
    size_t n = fread(in.data(), 1, in.size(), f); fclose(f);
    if (n != in.size() || n < 64) return 4;
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    IWICImagingFactory* w = nullptr;
    if (FAILED(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&w)))) return 5;
    BITMAPINFOHEADER src = {}, dst = {};
    Bytes hdr, movi, rgb, jpg;
    int frames = 0, empty = 0, bad = 0;
    bool video = false, began = false;
    // Cabecalho inteiro copiado, so o codec muda.
    size_t i = 12;
    for (; i + 12 <= n; ) {
        uint32_t len = U32(in, i + 4);
        if (!memcmp(&in[i], "LIST", 4) && !memcmp(&in[i + 8], "movi", 4)) break;
        size_t end = i + 8 + len + (len & 1);
        if (end > n) return puts("AVI cortado"), 4;
        if (!memcmp(&in[i], "LIST", 4) && !memcmp(&in[i + 8], "hdrl", 4)) {
            hdr.assign(&in[i], &in[i] + (end - i));
            for (size_t k = 12; k + 48 < hdr.size(); ++k) {
                if (!memcmp(&hdr[k], "strh", 4)) { video = !memcmp(&hdr[k + 8], "vids", 4); if (video) memcpy(&hdr[k + 12], "MJPG", 4); }
                if (video && !memcmp(&hdr[k], "strf", 4)) { memcpy(&src, &hdr[k + 8], sizeof src); memcpy(&hdr[k + 8 + 16], "MJPG", 4); video = false; }
            }
        }
        i = end;
    }
    if (!src.biWidth || i + 12 > n) return puts("AVI desconhecido"), 4;
    dst.biSize = sizeof dst; dst.biWidth = src.biWidth; dst.biHeight = src.biHeight; dst.biPlanes = 1; dst.biBitCount = 24;
    dst.biSizeImage = ((src.biWidth * 3 + 3) & ~3) * src.biHeight;
    rgb.resize(dst.biSizeImage);
    if (ICDecompressBegin(ic, &src, &dst) != ICERR_OK) return puts("formato recusado"), 6;
    size_t stop = i + 8 + U32(in, i + 4);
    if (stop > n) stop = n;
    auto chunk = [&](const char* tag, const uint8_t* d, size_t l) {
        movi.insert(movi.end(), tag, tag + 4); Put32(movi, uint32_t(l)); movi.insert(movi.end(), d, d + l);
        if (l & 1) movi.push_back(0);
    };
    for (i += 12; i + 8 <= stop; ) {
        uint32_t len = U32(in, i + 4);
        if (!memcmp(&in[i], "LIST", 4)) { i += 12; continue; }
        if (i + 8 + len > stop) break;
        if (!memcmp(&in[i + 2], "wb", 2)) chunk("01wb", &in[i + 8], len);
        else if (in[i] == '0' && in[i + 1] == '0') {
            if (len) {
                src.biSizeImage = len;
                LRESULT r = ICDecompress(ic, began ? 0 : 0, &src, &in[i + 8], &dst, rgb.data());
                began = true;
                if (r != ICERR_OK && r != ICERR_DONTDRAW) ++bad;
                if (!Jpeg(w, rgb, src.biWidth, src.biHeight, jpg)) return puts("JPEG falhou"), 7;
            } else ++empty;
            if (!jpg.empty()) { chunk("00dc", jpg.data(), jpg.size()); ++frames; }
        }
        i += 8 + len + (len & 1);
    }
    ICDecompressEnd(ic); ICClose(ic);
    Bytes out;
    auto tag = [&](const char* t) { out.insert(out.end(), t, t + 4); };
    tag("RIFF"); Put32(out, uint32_t(4 + hdr.size() + 12 + movi.size())); tag("AVI ");
    out.insert(out.end(), hdr.begin(), hdr.end());
    tag("LIST"); Put32(out, uint32_t(4 + movi.size())); tag("movi");
    out.insert(out.end(), movi.begin(), movi.end());
    f = _wfopen(argv[3], L"wb");
    if (!f || fwrite(out.data(), 1, out.size(), f) != out.size() || fclose(f)) return 8;
    printf("%ldx%ld, %d quadros, %d repetidos, %d com erro\n", src.biWidth, src.biHeight, frames, empty, bad);
    return bad ? 9 : 0;
}
