# TOCA Touring Car Championship for Windows 11

**[Leia em português](README.pt-BR.md)**

Install and play the 1997 PC game **TOCA Touring Car Championship** on Windows
11, from your own disc image. Choose the file, press **Install**, then press
**Play**. The car behaves as in the original.

This project contains no game files: you need your own copy of the game.

> **Beta.** Installed and played on one Windows 11 PC, with Xbox and DualSense
> controllers, and also in a clean Windows 11 (Windows Sandbox), with the
> keyboard only. Not tested yet: Windows 10 and
> installing from an ISO, without music. Whether it works or not, please
> [tell us](../../issues/new/choose).

<img src="docs/imagens/launcher-en.jpg" width="660" alt="The launcher, with the three ways to play">

## What it does

- **A simple installer**, in English and Portuguese, that reads your disc image
  and copies the CD music too. After that the game no longer needs the disc.
- **Three ways to play:** Recommended, As in 1997 or Your way.
- **Picture:** resolutions up to your screen's, widescreen or 4:3, more frames
  per second without changing the game's speed, smooth edges, sharper textures
  and the look of the monitors of the time.
- **Xbox and PlayStation controllers** with no setup, with original, reduced or
  no rumble. The launcher shows the buttons of the connected controller, or the
  keys when there is none.

<img src="docs/imagens/imagem-en.jpg" width="660" alt="The launcher's picture options">

## What you need

- Windows 11 and about 1 GB free.
- **The image of your own disc**, as BIN with its CUE, or ISO. An ISO file
  doesn't hold the CD music: with one, the game has no music.

For now one edition is accepted: the **1997 one, version 1.0**, with English,
French and German voices. With another disc the installer says so and installs
nothing. Its **Copy details** button gives the text needed to add your edition.
Send only that text
[here](../../issues/new/choose), never the game's files. Please don't ask here where to get
the game.

It doesn't work with the PlayStation version, nor with *TOCA 2* and later games.

## How to install

1. Download `TOCASetup.exe` from the [releases page](../../releases).
2. Open it. It has no digital signature, so Windows may show "Windows protected
   your PC". To go on, press **More info → Run anyway**. Do that only with the
   file from this project's page; you can check it first (see below).
3. Choose your disc image (if there is a CUE file, choose the CUE) and the
   folder to install in.
4. Press **Install**, then **Play now**. From then on, use the desktop shortcut.

<img src="docs/imagens/instalador-en.jpg" width="540" alt="The installer recognises the chosen disc">

You don't need to be an administrator, and your disc image is only read.

**To check the downloaded file**, compare the code this command shows with the
one in `SHA256SUMS.txt`, on the same page:

```powershell
Get-FileHash TOCASetup.exe
```

**To update**, open the new `TOCASetup.exe` and press **Update**. The disc isn't
needed, and your records and championships stay.

## Controls in the race

| | Keyboard | Xbox | PlayStation |
| --- | --- | --- | --- |
| Accelerate | Up arrow | RT | R2 |
| Brake and reverse | Down arrow | LT | L2 |
| Steer | Arrows | Left stick or D-pad | Left stick or D-pad |
| Gear up | F | A | X |
| Gear down | V | X | Square |
| Look back | Z | LB | L1 |
| Change camera | C | Y | Triangle |
| Horn | 1 | L3 | L3 |
| Pause | Esc | Menu | Options |

To change buttons or keys, use the options inside the game.

## If something goes wrong

- **The controller doesn't show up:** turn it on before opening the game.
- **The game or the launcher doesn't open:** update your graphics driver.
- **Something else:** in the launcher, under **Advanced**, use **Copy details**
  and [report it here](../../issues/new/choose).

## How to uninstall

In Windows settings, open **Apps → Installed apps**, find **TOCA Touring Car
Championship** and choose **Uninstall**. You decide whether to keep your records
and settings. Your disc image is not deleted.

## AI use

Most of this project's code and texts were written with Anthropic's Claude Code.
A person made the decisions, approved each step and tested it in the real game.
[tocafix](https://github.com/tijayfly/tocafix), which this project is based on,
also states that it was made with Claude's assistance.

[REAL rating](https://www.realgoodai.org/real-rating): **5 (Full AI)**, from the
official questionnaire, on December 31, 2026.

## Credits and rights

TOCA Touring Car Championship is © Codemasters. This project is not affiliated
with Codemasters or Electronic Arts, contains no game files and only runs the
copy you own.
The game art seen in the launcher's pictures is Codemasters' too.

The engine that runs the game today is
[tocafix](https://github.com/tijayfly/tocafix), by tijayfly, with our changes.
The windows come from
[rea-launcher-sdk](https://github.com/akitaonrails/rea-launcher-sdk) and
[rea-colin-mcrae](https://github.com/akitaonrails/rea-colin-mcrae), by
AkitaOnRails and contributors. Controllers use [SDL](https://www.libsdl.org).
Please report problems with this version here, not to them.

Our code is licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
Full list: [THIRD_PARTY.md](THIRD_PARTY.md). To build it:
[COMPILAR.md](COMPILAR.md) (in Portuguese).
