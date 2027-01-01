# TOCA Touring Car Championship para Windows 11

**[Read in English](README.md)**

Instale e jogue o **TOCA Touring Car Championship** de PC, de 1997, no Windows
11, a partir da imagem do seu próprio disco. Escolha o arquivo, clique em
**Instalar** e depois em **Jogar**. O carro se comporta como no original.

Este projeto não contém nenhum arquivo do jogo: você precisa ter a sua cópia.

> **Versão beta.** Instalada e jogada em um PC com Windows 11, com controles de
> Xbox e DualSense, e também em um Windows 11 limpo (Windows Sandbox), só com o
> teclado. Ainda não testamos no Windows 10 nem a
> instalação por ISO, sem música. Funcionou ou não,
> [conte para nós](../../issues/new/choose).

<img src="docs/imagens/launcher-pt.jpg" width="660" alt="O launcher, com os três jeitos de jogar">

## O que ele faz

- **Instalador simples**, em português e inglês, que lê a imagem do disco e
  copia também as músicas do CD. Depois, o jogo não precisa mais do disco.
- **Três jeitos de jogar:** Recomendado, Como em 1997 ou Do seu jeito.
- **Imagem:** resolução até a da sua tela, tela larga ou 4:3, mais quadros por
  segundo sem mudar a velocidade do jogo, bordas lisas, texturas mais nítidas e
  imitação dos monitores da época.
- **Controles de Xbox e PlayStation** sem configurar nada, com vibração
  original, reduzida ou desligada. O launcher mostra os botões do controle
  conectado, ou as teclas quando não há controle.

<img src="docs/imagens/imagem-pt.jpg" width="660" alt="As opções de imagem do launcher">

## O que você precisa

- Windows 11 e cerca de 1 GB livre.
- **A imagem do seu próprio disco**, em BIN com o CUE, ou ISO. Um arquivo ISO
  não guarda as músicas do CD: com ele, o jogo fica sem música.

Por enquanto, uma edição é aceita: a **de 1997, versão 1.0**, com vozes em
inglês, francês e alemão. Com outro disco, o instalador avisa e não instala
nada. O botão **Copiar detalhes** dá o texto que permite incluir a sua edição.
Envie só esse texto
[por aqui](../../issues/new/choose), nunca os arquivos do jogo. Por favor, não pergunte aqui
onde conseguir o jogo.

Não funciona com a versão de PlayStation nem com o *TOCA 2* e os seguintes.

## Como instalar

1. Baixe o `TOCASetup.exe` na [página de versões](../../releases).
2. Abra o arquivo. Ele não tem assinatura digital, então o Windows pode mostrar
   "O Windows protegeu o computador". Para continuar, clique em **Mais
   informações → Executar assim mesmo**. Só faça isso com o arquivo da página
   deste projeto; se quiser, confira antes (veja abaixo).
3. Escolha a imagem do seu disco (se houver um arquivo CUE, escolha o CUE) e a
   pasta de instalação.
4. Clique em **Instalar** e depois em **Jogar agora**. Nas próximas vezes, use o
   atalho da área de trabalho.

<img src="docs/imagens/instalador-pt.jpg" width="540" alt="O instalador reconhece o disco escolhido">

Não precisa ser administrador, e a imagem do disco é apenas lida.

**Para conferir o arquivo baixado**, compare o código que este comando mostra
com o que está em `SHA256SUMS.txt`, na mesma página:

```powershell
Get-FileHash TOCASetup.exe
```

**Para atualizar**, abra o `TOCASetup.exe` novo e clique em **Atualizar**. Não
precisa do disco, e seus recordes e campeonatos continuam.

## Controles na corrida

| | Teclado | Xbox | PlayStation |
| --- | --- | --- | --- |
| Acelerar | Seta para cima | RT | R2 |
| Frear e dar ré | Seta para baixo | LT | L2 |
| Virar | Setas | Analógico esquerdo ou direcional | Analógico esquerdo ou direcional |
| Aumentar marcha | F | A | X |
| Diminuir marcha | V | X | Quadrado |
| Olhar para trás | Z | LB | L1 |
| Trocar câmera | C | Y | Triângulo |
| Buzina | 1 | L3 | L3 |
| Pausa | Esc | Menu | Options |

Para trocar botões ou teclas, use as opções dentro do jogo.

## Se algo der errado

- **O controle não aparece:** ligue-o antes de abrir o jogo.
- **O jogo ou o launcher não abre:** atualize o driver da placa de vídeo.
- **Outro problema:** no launcher, em **Avançado**, use **Copiar detalhes** e
  [relate aqui](../../issues/new/choose).

## Como desinstalar

Nas configurações do Windows, abra **Aplicativos → Aplicativos instalados**, ache
**TOCA Touring Car Championship** e escolha **Desinstalar**. Você decide se
mantém os recordes e as configurações. A imagem do seu disco não é apagada.

## Uso de IA

O código e os textos deste projeto foram escritos em grande parte com o Claude
Code, da Anthropic. As decisões, a aprovação de cada etapa e os testes no jogo
real foram feitos por uma pessoa. O
[tocafix](https://github.com/tijayfly/tocafix), em que o projeto se baseia,
também declara ajuda do Claude.

Nível na [escala REAL](https://www.realgoodai.org/real-rating): **5 (Full AI)**, pelo
questionário oficial, em 31/12/2026.

## Créditos e direitos

TOCA Touring Car Championship é © Codemasters. Este projeto não é afiliado à
Codemasters nem à Electronic Arts, não contém arquivos do jogo e só roda a cópia
que é sua.
A arte do jogo que aparece nas fotos do launcher também é da Codemasters.

O motor que faz o jogo rodar hoje é o
[tocafix](https://github.com/tijayfly/tocafix), de tijayfly, com modificações
nossas. As janelas vêm do
[rea-launcher-sdk](https://github.com/akitaonrails/rea-launcher-sdk) e do
[rea-colin-mcrae](https://github.com/akitaonrails/rea-colin-mcrae), de
AkitaOnRails e colaboradores. Os controles usam o [SDL](https://www.libsdl.org).
Problemas desta versão devem ser relatados aqui, e não a eles.

O nosso código tem licença [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).
Lista completa: [THIRD_PARTY.md](THIRD_PARTY.md). Para compilar:
[COMPILAR.md](COMPILAR.md).
