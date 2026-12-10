# M0 — Windows host startup smoke

Date: 2026-12-10. Source b7e942d0633a8cb0264ae9a35c23dd0a39e93297; [CI run](https://github.com/thebimhouseinfo-sudo/CAI-Files/actions/runs/48499188693).
Windows 11 Pro x64, i9-9880H, 32 GB RAM, Intel UHD 630 and Quadro T2000; active adapter not measured.
Five local launches per host, CI debug binaries with placeholder panes; polling window handle/responding every 100 ms and sampling memory 3 s later.

| Host | Window ms (all five) | Working set MiB (all five) | Private MiB (all five) | EXE bytes |
|---|---|---|---|---:|
| eframe | 2767.6,849.2,830.5,856.6,857.6 | 225.92,184.62,184.62,184.66,184.67 | 394.89,373.21,374.31,374.25,374.56 | 43569152 |
| Bevy | 2210,874.4,905,924.1,875.7 | 374.89,346.63,345.81,345.62,344.64 | 501.45,490.32,492.07,491.10,486.13 | 156315648 |

Both 5/5 launches responded. Repeated runs median eframe/Bevy: window 852.9/890.35 ms, working set 184.64/345.715 MiB.
Hashes: eframe E33D3BCA13CA4635C30BC5D0B08912D1F2DB2C4BADE50F20E81A0608E60C0A18; Bevy 9B0F6754FCA43EA68EFA863B7567B7E059BAD90AD7A633A9E3206273482C98D8.
No first-frame measurement, visual interaction, cold-cache control, VRAM or real mixed-viewer acceptance. Recommend eframe-first investigation, not production host lock.
Human explicitly requests development/build on GitHub; no libraries/toolchains installed on target Windows machine. Portable artifacts only for local runtime tests.
