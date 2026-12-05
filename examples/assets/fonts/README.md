# Fonts

Every font here is redistributed unmodified under the SIL Open Font License
1.1; each family's folder holds its licence as `OFL.txt`. Template paths
resolve against `examples/` (the CLI's working examples and the Studio
server's default `--asset-dir`), so a template names them as
`assets/fonts/<folder>/<file>.ttf`.

Print Forge Studio offers exactly these families in its font picker; the
catalog is `apps/studio/src/model/fonts.ts`. All are static TrueType files with
unrestricted embedding (OS/2 `fsType` 0), as PDF/X-4 output embeds them.

| Folder | Family | Styles | Source |
| --- | --- | --- | --- |
| `liberation-sans` | Liberation Sans 2.1.5 | Regular, Bold, Italic, Bold Italic | [liberationfonts/liberation-fonts](https://github.com/liberationfonts/liberation-fonts/releases/tag/2.1.5) (`liberation-fonts-ttf-2.1.5.tar.gz`) |
| `poppins` | Poppins | Regular, Bold, Italic, Bold Italic | [google/fonts `ofl/poppins`](https://github.com/google/fonts/tree/main/ofl/poppins) |
| `pt-sans` | PT Sans | Regular, Bold, Italic, Bold Italic | [google/fonts `ofl/ptsans`](https://github.com/google/fonts/tree/main/ofl/ptsans) |
| `pt-serif` | PT Serif | Regular, Bold, Italic, Bold Italic | [google/fonts `ofl/ptserif`](https://github.com/google/fonts/tree/main/ofl/ptserif) |
| `barlow-condensed` | Barlow Condensed | Regular, Bold, Italic, Bold Italic | [google/fonts `ofl/barlowcondensed`](https://github.com/google/fonts/tree/main/ofl/barlowcondensed) |
| `ibm-plex-mono` | IBM Plex Mono | Regular, Bold, Italic, Bold Italic | [google/fonts `ofl/ibmplexmono`](https://github.com/google/fonts/tree/main/ofl/ibmplexmono) |

Liberation Sans has the same character widths as Helvetica and Arial, so it is
the example templates' font and Studio's default.

Several licences reserve font names ("Liberation", "PT Sans", "PT Serif",
"ParaType", "Plex"), so a modified font file committed here would need a
different name. Keep the files as downloaded.
