/* Substitui o dplayx.dll (DirectPlay) na pasta do jogo.
 * O TOURCARS.EXE v1.0 so importa os ordinais 1 e 2 e nao abre sem eles; o
 * Windows 11 nao traz o DirectPlay ativado. Aqui o jogo em rede apenas
 * responde "indisponivel". */
#include <windows.h>

#define DPERR_UNAVAILABLE_ ((HRESULT)0x887700AAL)

/* ordinal 1 */
HRESULT WINAPI DirectPlayCreate(void *guid, void **out, void *outer) {
    (void)guid; (void)outer;
    if (out) *out = NULL;
    return DPERR_UNAVAILABLE_;
}
/* ordinal 2: nenhum tipo de conexao para listar */
HRESULT WINAPI DirectPlayEnumerateA(void *callback, void *context) {
    (void)callback; (void)context;
    return S_OK;
}
