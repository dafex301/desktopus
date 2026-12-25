# Known devices

Made from the files in `core/devices`. Update it with:

```powershell
cargo run -p desktopus-core -- devices --markdown > docs/devices.md
```

| Device | Kind | USB ids | Reading | Changing | Not tried yet |
|---|---|---|---|---|---|
| [8BitDo Ultimate 2 Bluetooth](../core/devices/8bitdo-ultimate-2-bluetooth.json) | controller | `2dc8:310b`, `2dc8:3109` | Tested | Tested | triggers, vibration, options, gyro |
| [8BitDo Ultimate 2 Wireless](../core/devices/8bitdo-ultimate-2-wireless.json) | controller | `2dc8:310b`, `2dc8:6013`, `2dc8:6012` | Untested | Untested |  |
| [GameSir Cyclone 2](../core/devices/gamesir-cyclone-2.json) | controller | `3537:1053`, `3537:101d`, `3537:100b`, `3537:102a` | Untested | Untested |  |
| [Microsoft Xbox Controller](../core/devices/microsoft-xbox-controller.json) | controller | `045e:02d1`, `045e:02dd`, `045e:02ea`, `045e:0b12`, `045e:0b13`, `045e:02e0`, `045e:02fd`, `045e:0b20` | Live view only | Live view only |  |
| [Nintendo Switch Pro Controller](../core/devices/nintendo-switch-pro-controller.json) | controller | `057e:2009` | Live view only | Live view only |  |
| [Sony DualSense](../core/devices/sony-dualsense.json) | controller | `054c:0ce6` | Live view only | Live view only |  |
| [Sony DualSense Edge](../core/devices/sony-dualsense-edge.json) | controller | `054c:0df2` | Live view only | Live view only |  |
| [Sony DualShock 4](../core/devices/sony-dualshock-4.json) | controller | `054c:05c4`, `054c:09cc`, `054c:0ba0` | Live view only | Live view only |  |
| [WOBKEY Rainy 75](../core/devices/wobkey-rainy-75.json) | keyboard | `320f:5088`, `320f:5055` | Tested | Tested | macros |
| [VortexSeries Ignix F7](../core/devices/vortexseries-ignix-f7.json) | mouse | `1d57:fa60` | Tested | Tested | mouse buttons, power, stage colors, macros |

# From PeriHub

These models come from [PeriHub](https://github.com/hex-dump/perihub), and so do the levels:

- **supported**: someone tested it on the real device.
- **experimental**: built from documentation. Desktopus asks before the first change.
- **by memory**: a Logitech mouse whose memory format decides. Desktopus asks before the first change.
- **read only**: nothing is changed.
- **closed**: not opened. On Linux, what you type could come through the same channel.

"Changes" says whether Desktopus can change anything on it. It leaves out devices that cannot report their settings.

| Models | Supported | Experimental | By memory | Read only | Closed | Changes in Desktopus |
|---|---|---|---|---|---|---|
| Windows | 19 | 323 | 34 | 76 | 1 | 265 of 453 |
| Linux | 15 | 274 | 34 | 19 | 111 | 215 of 453 |

| Device | Kind | USB ids | Windows | Linux | Changes |
|---|---|---|---|---|---|
| Artery W669 keyboard 2e3c c365 | keyboard | `2e3c:c365` | supported | closed | yes |
| ASUS ROG Chakram | mouse | `0b05:18e3`, `0b05:18e5` | experimental | experimental | yes |
| ASUS ROG Chakram Core | mouse | `0b05:1958` | experimental | experimental | yes |
| ASUS ROG Chakram X | mouse | `0b05:1a18`, `0b05:1a1a` | experimental | experimental | yes |
| ASUS ROG Gladius II | mouse | `0b05:1845` | experimental | experimental | yes |
| ASUS ROG Gladius II Core | mouse | `0b05:18dd` | experimental | experimental | yes |
| ASUS ROG Gladius II Origin | mouse | `0b05:1877` | experimental | experimental | yes |
| ASUS ROG Gladius II Origin COD | mouse | `0b05:18b1` | experimental | experimental | yes |
| ASUS ROG Gladius II Origin PNK LTD | mouse | `0b05:18cd` | experimental | experimental | yes |
| ASUS ROG Gladius II Wireless | mouse | `0b05:18a0` | experimental | experimental | yes |
| ASUS ROG Gladius III | mouse | `0b05:197b` | experimental | experimental | yes |
| ASUS ROG Gladius III Wireless | mouse | `0b05:197d`, `0b05:197f` | experimental | experimental | yes |
| ASUS ROG Gladius III Wireless AimPoint | mouse | `0b05:1a70`, `0b05:1a72` | experimental | experimental | yes |
| ASUS ROG GX860 Buzzard | mouse | `0b05:1816` | experimental | experimental | yes |
| ASUS ROG Harpe Ace Mini | mouse | `0b05:1b63` | experimental | experimental | yes |
| ASUS ROG Harpe Wireless | mouse | `0b05:1a92` | experimental | experimental | yes |
| ASUS ROG Keris | mouse | `0b05:195c` | experimental | experimental | yes |
| ASUS ROG Keris Wireless | mouse | `0b05:195e`, `0b05:1960` | experimental | experimental | yes |
| ASUS ROG Keris Wireless AimPoint | mouse | `0b05:1a66`, `0b05:1a68` | experimental | experimental | yes |
| ASUS ROG Pugio | mouse | `0b05:1846` | experimental | experimental | yes |
| ASUS ROG Pugio II | mouse | `0b05:1906`, `0b05:1908` | experimental | experimental | yes |
| ASUS ROG Spatha X | mouse | `0b05:1979`, `0b05:1977` | experimental | experimental | yes |
| ASUS ROG Strix Carry | mouse | `0b05:18b4` | experimental | experimental | yes |
| ASUS ROG Strix Impact | mouse | `0b05:1847` | experimental | experimental | yes |
| ASUS ROG Strix Impact II | mouse | `0b05:18e1` | experimental | experimental | yes |
| ASUS ROG Strix Impact II Electro Punk | mouse | `0b05:1956` | experimental | experimental | yes |
| ASUS ROG Strix Impact II Moonlight White | mouse | `0b05:19d2` | experimental | experimental | yes |
| ASUS ROG Strix Impact II Wireless | mouse | `0b05:1947`, `0b05:1949` | experimental | experimental | yes |
| ASUS ROG Strix Impact III | mouse | `0b05:1a88` | experimental | experimental | yes |
| ASUS TUF Gaming M3 | mouse | `0b05:1910` | experimental | experimental | yes |
| ASUS TUF Gaming M3 Gen II | mouse | `0b05:1a9b` | experimental | experimental | yes |
| ASUS TUF Gaming M4 Air | mouse | `0b05:1a03` | experimental | experimental | yes |
| ASUS TUF Gaming M5 | mouse | `0b05:1898` | experimental | experimental | yes |
| ASUS TUF Gaming Mini WL Mouse Miku | mouse | `0b05:1c56`, `0b05:1c57` | experimental | experimental | yes |
| Cooler Master MM530 | mouse | `2516:0065` | experimental | experimental | yes |
| Cooler Master MM711 | mouse | `2516:0101` | experimental | experimental | yes |
| Cooler Master MM720 | mouse | `2516:0141` | experimental | experimental | yes |
| Cooler Master MM730 | mouse | `2516:0165` | experimental | experimental | yes |
| Corsair DARK CORE RGB PRO | mouse | `1b1c:1b80` | experimental | experimental | no |
| Corsair DARK CORE RGB PRO receiver | receiver | `1b1c:1b81` | experimental | experimental | no |
| Corsair DARK CORE RGB PRO SE | mouse | `1b1c:1b7e` | experimental | experimental | no |
| Corsair DARK CORE RGB PRO SE receiver | receiver | `1b1c:1b7f` | experimental | experimental | no |
| Corsair DARKSTAR RGB WIRELESS | mouse | `1b1c:1bb2` | experimental | experimental | no |
| Corsair HARPOON RGB | mouse | `1b1c:1b3c` | supported | supported | no |
| Corsair HARPOON RGB WIRELESS | mouse | `1b1c:1b5e` | experimental | experimental | no |
| Corsair HARPOON RGB WIRELESS receiver | receiver | `1b1c:1b65` | experimental | experimental | no |
| Corsair HARPOON V2 | mouse | `1b1c:2b2e` | experimental | experimental | no |
| Corsair IRONCLAW RGB WIRELESS | mouse | `1b1c:1b4c` | experimental | experimental | no |
| Corsair IRONCLAW RGB WIRELESS receiver | receiver | `1b1c:1b66` | experimental | experimental | no |
| Corsair IRONCLAW WIRELESS SE | mouse | `1b1c:2b32` | experimental | experimental | no |
| Corsair K100 AIR WIRELESS | keyboard | `1b1c:1bab` | experimental | experimental | no |
| Corsair K100 RGB | keyboard | `1b1c:1b7c` | experimental | experimental | no |
| Corsair K100 RGB | keyboard | `1b1c:1b7d` | experimental | experimental | no |
| Corsair K100 RGB | keyboard | `1b1c:1bc5` | experimental | experimental | no |
| Corsair K55 CORE RGB | keyboard | `1b1c:1bfe` | experimental | experimental | no |
| Corsair K55 CORE RGB | keyboard | `1b1c:2b05` | experimental | experimental | no |
| Corsair K55 CORE TKL RGB | keyboard | `1b1c:2b20` | experimental | experimental | no |
| Corsair K55 PRO RGB | keyboard | `1b1c:1ba4` | experimental | experimental | no |
| Corsair K55 RGB | keyboard | `1b1c:1b3d` | experimental | experimental | no |
| Corsair K55 RGB PRO XT | keyboard | `1b1c:1ba1` | experimental | experimental | no |
| Corsair K57 RGB WIRELESS | keyboard | `1b1c:1b6e` | experimental | experimental | no |
| Corsair K60 RGB PRO | keyboard | `1b1c:1ba0` | experimental | experimental | no |
| Corsair K60 RGB PRO LP | keyboard | `1b1c:1bad` | experimental | experimental | no |
| Corsair K60 RGB PRO TKL | keyboard | `1b1c:1bc7` | read only | read only | no |
| Corsair K60 RGB PRO TKL | keyboard | `1b1c:1bed` | read only | read only | no |
| Corsair K65 PLUS WIRELESS | keyboard | `1b1c:2b10` | experimental | experimental | no |
| Corsair K65 PLUS WIRELESS | keyboard | `1b1c:2b11` | experimental | experimental | no |
| Corsair K65 PLUS WIRELESS | keyboard | `1b1c:2b23` | experimental | experimental | no |
| Corsair K65 PRO MINI | keyboard | `1b1c:1bd7` | experimental | experimental | no |
| Corsair K65 RGB MINI | keyboard | `1b1c:1baf` | experimental | experimental | no |
| Corsair K65 RGB MINI | keyboard | `1b1c:1bc3` | experimental | experimental | no |
| Corsair K65 RGB MINI | keyboard | `1b1c:1bcf` | experimental | experimental | no |
| Corsair K70 CORE RGB | keyboard | `1b1c:1bfd` | experimental | experimental | no |
| Corsair K70 CORE RGB | keyboard | `1b1c:1bff` | experimental | experimental | no |
| Corsair K70 CORE RGB | keyboard | `1b1c:2b0a` | experimental | experimental | no |
| Corsair K70 CORE TKL | keyboard | `1b1c:2b01` | experimental | experimental | no |
| Corsair K70 CORE TKL WIRELESS | keyboard | `1b1c:2b02` | experimental | experimental | no |
| Corsair K70 MAX | keyboard | `1b1c:1bc0` | experimental | experimental | no |
| Corsair K70 PRO | keyboard | `1b1c:1bb3` | experimental | experimental | no |
| Corsair K70 PRO | keyboard | `1b1c:1bc4` | experimental | experimental | no |
| Corsair K70 PRO | keyboard | `1b1c:1bc6` | experimental | experimental | no |
| Corsair K70 PRO | keyboard | `1b1c:1bd4` | experimental | experimental | no |
| Corsair K70 PRO MINI WIRELESS | keyboard | `1b1c:1bb6` | experimental | experimental | no |
| Corsair K70 PRO MINI WIRELESS | keyboard | `1b1c:1bd3` | experimental | experimental | no |
| Corsair K70 PRO TKL | keyboard | `1b1c:2b14` | experimental | experimental | no |
| Corsair K70 RGB MK.2 | keyboard | `1b1c:1b49` | read only | read only | no |
| Corsair K70 RGB TKL | keyboard | `1b1c:1b73` | experimental | experimental | no |
| Corsair K70 RGB TKL CS | keyboard | `1b1c:1bb9` | experimental | experimental | no |
| Corsair K95 RGB PLATINUM XT | keyboard | `1b1c:1b89` | experimental | experimental | no |
| Corsair KATAR PRO | mouse | `1b1c:1b93` | experimental | experimental | no |
| Corsair KATAR PRO WIRELESS Gaming Dongle | receiver | `1b1c:1b94` | experimental | experimental | no |
| Corsair KATAR PRO XT | mouse | `1b1c:1bac` | experimental | experimental | no |
| Corsair M55 | mouse | `1b1c:2b03` | experimental | experimental | no |
| Corsair M55 RGB PRO | mouse | `1b1c:1b70` | experimental | experimental | no |
| Corsair M65 RGB ULTRA | mouse | `1b1c:1b9e` | experimental | experimental | no |
| Corsair M65 RGB ULTRA WIRELESS | mouse | `1b1c:1bb5` | experimental | experimental | no |
| Corsair M65 RGB ULTRA WIRELESS | mouse | `1b1c:1bd6` | experimental | experimental | no |
| Corsair M75 | mouse | `1b1c:1bf0` | experimental | experimental | no |
| Corsair M75 AIR WIRELESS | mouse | `1b1c:1bf2` | experimental | experimental | no |
| Corsair M75 WIRELESS | mouse | `1b1c:1bf1` | experimental | experimental | no |
| Corsair M75 WIRELESS | mouse | `1b1c:2b08` | experimental | experimental | no |
| Corsair MAKR 75 | keyboard | `1b1c:2b04` | experimental | experimental | no |
| Corsair NIGHTSABRE WIRELESS | mouse | `1b1c:1bb8` | experimental | experimental | no |
| Corsair SABRE PRO CS | mouse | `1b1c:1b7a` | experimental | experimental | no |
| Corsair SABRE RGB PRO | mouse | `1b1c:1b79` | experimental | experimental | no |
| Corsair SABRE RGB PRO WIRELESS | mouse | `1b1c:1b98` | experimental | experimental | no |
| Corsair SABRE V2 PRO | mouse | `1b1c:2b28` | experimental | experimental | no |
| Corsair SABRE V2 PRO CF | mouse | `1b1c:2b25` | experimental | experimental | no |
| Corsair SABRE V2 PRO MG | mouse | `1b1c:2b29` | experimental | experimental | no |
| Corsair SCIMITAR ELITE WIRELESS SE | mouse | `1b1c:2b22` | supported | supported | no |
| Corsair SCIMITAR RGB | mouse | `1b1c:1b1e` | supported | supported | yes |
| Corsair SCIMITAR RGB ELITE | mouse | `1b1c:1be3` | experimental | experimental | no |
| Corsair SCIMITAR RGB ELITE WIRELESS | mouse | `1b1c:1bdb` | experimental | experimental | no |
| Corsair SLIPSTREAM WIRELESS USB Receiver | receiver | `1b1c:1ba6` | experimental | experimental | no |
| Corsair SLIPSTREAM WIRELESS USB Receiver | receiver | `1b1c:1bdc` | experimental | experimental | no |
| Corsair SLIPSTREAM WIRELESS USB Receiver | receiver | `1b1c:2b00` | experimental | experimental | no |
| EVGA X12 | mouse | `3842:2422` | experimental | experimental | yes |
| EVGA X20 | mouse | `3842:2420` | read only | read only | no |
| EVision RGB keyboard 0c45 5004 | keyboard | `0c45:5004` | read only | closed | no |
| EVision RGB keyboard 0c45 5104 | keyboard | `0c45:5104` | read only | closed | no |
| EVision RGB keyboard 0c45 5204 | keyboard | `0c45:5204` | read only | closed | no |
| EVision RGB keyboard 0c45 652f | keyboard | `0c45:652f` | read only | closed | no |
| EVision RGB keyboard 0c45 7672 | keyboard | `0c45:7672` | read only | closed | no |
| EVision RGB keyboard 0c45 7698 | keyboard | `0c45:7698` | read only | closed | no |
| EVision RGB keyboard 0c45 8513 | keyboard | `0c45:8513` | read only | closed | no |
| EVision RGB keyboard 0c45 8520 | keyboard | `0c45:8520` | read only | closed | no |
| EVision RGB keyboard 320f 5000 | keyboard | `320f:5000` | experimental | closed | yes |
| EVision RGB keyboard 320f 502a | keyboard | `320f:502a` | read only | closed | no |
| EVision RGB keyboard 320f 5041 | keyboard | `320f:5041` | read only | closed | no |
| EVision RGB keyboard 320f 505b | keyboard | `320f:505b` | experimental | closed | yes |
| EVision RGB keyboard 320f 5064 | keyboard | `320f:5064` | supported | closed | yes |
| EVision RGB keyboard 320f 5078 | keyboard | `320f:5078` | read only | closed | no |
| EVision RGB keyboard 320f 5084 | keyboard | `320f:5084` | read only | closed | no |
| EVision RGB keyboard 320f 50f6 | keyboard | `320f:50f6` | read only | closed | no |
| EVision RGB keyboard 3299 0012 | keyboard | `3299:0012` | read only | closed | no |
| Glorious Model D | mouse | `258a:0033` | experimental | experimental | yes |
| Glorious Model O Eternal | mouse | `3794:a000` | experimental | experimental | yes |
| Glorious Model O/O- | mouse | `258a:0036` | experimental | experimental | yes |
| Lamzu Atlantis | mouse | `3554:f50f` | read only | read only | no |
| Logitech G Pro | mouse | `046d:c085` | by memory | by memory | yes |
| Logitech G Pro | mouse | `046d:c08c` | by memory | by memory | yes |
| Logitech G Pro Wireless | mouse | `046d:c088`, `046d:4079` | by memory | by memory | yes |
| Logitech G Pro X Superlight | mouse | `046d:c094`, `046d:4093` | by memory | by memory | yes |
| Logitech G102/G103/G203 | mouse | `046d:c084` | by memory | by memory | yes |
| Logitech G102/G103/G203 | mouse | `046d:c092` | by memory | by memory | yes |
| Logitech G102/G103/G203 | mouse | `046d:c09d` | by memory | by memory | yes |
| Logitech G213 Prodigy | keyboard | `046d:c336` | supported | closed | no |
| Logitech G300 | mouse | `046d:c246` | supported | supported | yes |
| Logitech G302 | mouse | `046d:c07f` | by memory | by memory | yes |
| Logitech G303 | mouse | `046d:c080` | by memory | by memory | yes |
| Logitech G303 Shroud Edition | mouse | `046d:c097`, `046d:409e` | by memory | by memory | yes |
| Logitech G304 X LIGHTSPEED | mouse | `046d:c0a7`, `046d:40bc` | by memory | by memory | yes |
| Logitech G305 | mouse | `046d:4074` | by memory | by memory | yes |
| Logitech G309 LIGHTSPEED | mouse | `046d:40b1`, `046d:b03c` | by memory | by memory | yes |
| Logitech G316 X 75 | keyboard | `046d:c36a` | read only | read only | no |
| Logitech G402 | mouse | `046d:c07e` | by memory | by memory | yes |
| Logitech G403 | mouse | `046d:c083` | by memory | by memory | yes |
| Logitech G403 HERO | mouse | `046d:c08f` | by memory | by memory | yes |
| Logitech G403 Wireless | mouse | `046d:c082`, `046d:405d` | by memory | by memory | yes |
| Logitech G500 | mouse | `046d:c068` | read only | read only | no |
| Logitech G500s | mouse | `046d:c24e` | experimental | experimental | yes |
| Logitech G502 HERO | mouse | `046d:c08b` | supported | supported | yes |
| Logitech G502 LIGHTSPEED | mouse | `046d:c08d`, `046d:407f` | by memory | by memory | yes |
| Logitech G502 Proteus Core | mouse | `046d:c07d` | by memory | by memory | yes |
| Logitech G502 Proteus Spectrum | mouse | `046d:c332` | by memory | by memory | yes |
| Logitech G502 X | mouse | `046d:c099` | by memory | by memory | yes |
| Logitech G502 X PLUS | mouse | `046d:c095`, `046d:4099` | by memory | by memory | yes |
| Logitech G502 X Wireless | mouse | `046d:c098`, `046d:409f` | supported | supported | yes |
| Logitech G512 | keyboard | `046d:c342` | read only | closed | no |
| Logitech G512 RGB | keyboard | `046d:c33c` | read only | closed | no |
| Logitech G515 LS TKL | keyboard | `046d:b390` | read only | closed | no |
| Logitech G515 LS TKL | keyboard | `046d:c355` | experimental | closed | no |
| Logitech G600 | mouse | `046d:c24a` | experimental | experimental | yes |
| Logitech G603 | mouse | `046d:406c` | by memory | by memory | yes |
| Logitech G604 | mouse | `046d:4085`, `046d:b024` | by memory | by memory | yes |
| Logitech G610 Orion | keyboard | `046d:c333` | read only | closed | no |
| Logitech G610 Orion | keyboard | `046d:c338` | read only | closed | no |
| Logitech G700 | mouse | `046d:c06b` | read only | read only | no |
| Logitech G700s | mouse | `046d:c07c` | experimental | experimental | yes |
| Logitech G703 | mouse | `046d:c087`, `046d:4070` | by memory | by memory | yes |
| Logitech G703 HERO | mouse | `046d:c090`, `046d:4086` | by memory | by memory | yes |
| Logitech G705 | mouse | `046d:c096`, `046d:409d` | by memory | by memory | yes |
| Logitech G810 Orion Spectrum | keyboard | `046d:c331` | read only | closed | no |
| Logitech G810 Orion Spectrum | keyboard | `046d:c337` | read only | closed | no |
| Logitech G815 | keyboard | `046d:c33f` | experimental | closed | no |
| Logitech G9 | mouse | `046d:c048` | read only | read only | no |
| Logitech G900 | mouse | `046d:c081`, `046d:4053` | by memory | by memory | yes |
| Logitech G903 | mouse | `046d:c086`, `046d:4067` | by memory | by memory | yes |
| Logitech G903 HERO | mouse | `046d:c091`, `046d:4087` | by memory | by memory | yes |
| Logitech G910 | keyboard | `046d:c335` | read only | closed | no |
| Logitech G910 Orion Spark | keyboard | `046d:c32b` | read only | closed | no |
| Logitech G915 | keyboard | `046d:c33e` | read only | closed | no |
| Logitech G915 TKL | keyboard | `046d:c343` | read only | closed | no |
| Logitech G915 X | keyboard | `046d:c359` | experimental | experimental | no |
| Logitech G9x | mouse | `046d:c066` | read only | read only | no |
| Logitech G9x (Call of Duty MW3 Edition) | mouse | `046d:c249` | read only | read only | no |
| Logitech LIGHTSPEED receiver | receiver | `046d:c539` | experimental | experimental | yes |
| Logitech LIGHTSPEED receiver | receiver | `046d:c53a` | experimental | experimental | yes |
| Logitech LIGHTSPEED receiver | receiver | `046d:c53d` | experimental | experimental | yes |
| Logitech LIGHTSPEED receiver | receiver | `046d:c53f` | experimental | experimental | yes |
| Logitech LIGHTSPEED receiver | receiver | `046d:c541` | experimental | experimental | yes |
| Logitech LIGHTSPEED receiver | receiver | `046d:c543` | experimental | experimental | yes |
| Logitech LIGHTSPEED receiver | receiver | `046d:c545` | experimental | experimental | yes |
| Logitech LIGHTSPEED receiver | receiver | `046d:c547` | experimental | experimental | yes |
| Logitech LIGHTSPEED receiver | receiver | `046d:c54d` | experimental | experimental | yes |
| Logitech Logi Bolt receiver | receiver | `046d:c548` | experimental | experimental | yes |
| Logitech MX Keys Mini | keyboard | `046d:b369` | read only | closed | no |
| Logitech MX518 | mouse | `046d:c08e` | by memory | by memory | yes |
| Logitech Nano receiver | receiver | `046d:c52f` | read only | read only | no |
| Logitech Nano receiver | receiver | `046d:c534` | read only | closed | no |
| Logitech PRO 2 LIGHTSPEED | mouse | `046d:c09a`, `046d:40a8` | by memory | by memory | yes |
| Logitech PRO K/DA | keyboard | `046d:c339` | experimental | closed | yes |
| Logitech PRO X 2 | mouse | `046d:c09b`, `046d:40a9` | by memory | by memory | yes |
| Logitech PRO X 2 DEX | mouse | `046d:c0a0`, `046d:40b8` | by memory | by memory | yes |
| Logitech PRO X RAPID | keyboard | `046d:c35b` | read only | read only | no |
| Logitech Signature M650 L | mouse | `046d:b02a` | read only | read only | no |
| Logitech Unifying receiver | receiver | `046d:c52b` | experimental | closed | yes |
| Logitech Unifying receiver | receiver | `046d:c532` | experimental | closed | yes |
| MCHOSE mouse (receiver 100b) | mouse | `3837:100b` | read only | closed | no |
| Pulsar X2 CrazyLight | mouse | `3710:3414` | experimental | experimental | yes |
| Pulsar X2 Wired | mouse | `3710:1402` | experimental | experimental | yes |
| Pulsar X2A Medium Wired | mouse | `3710:1404` | experimental | experimental | yes |
| Pulsar X2H Wired Medium | mouse | `3710:1403` | experimental | experimental | yes |
| Pulsar X3 | mouse | `3710:3409` | experimental | experimental | yes |
| Pulsar X3 LHD | mouse | `3710:3410` | experimental | experimental | yes |
| Pulsar X3 LHD CrazyLight | mouse | `3710:3527` | experimental | experimental | yes |
| Pulsar Xlite v4 | mouse | `3710:3401` | experimental | experimental | yes |
| Pulsar Xlite Wired | mouse | `3710:1401` | experimental | experimental | yes |
| Razer Abyssus | mouse | `1532:0042` | experimental | experimental | yes |
| Razer Abyssus 1800 | mouse | `1532:0020` | experimental | experimental | yes |
| Razer Abyssus 2000 | mouse | `1532:005e` | experimental | experimental | yes |
| Razer Abyssus Elite (D.Va Edition) | mouse | `1532:006a` | experimental | experimental | yes |
| Razer Abyssus Essential | mouse | `1532:006b` | experimental | experimental | yes |
| Razer Abyssus V2 | mouse | `1532:005b` | experimental | experimental | yes |
| Razer Anansi | keyboard | `1532:010f` | read only | closed | no |
| Razer Basilisk | mouse | `1532:0064` | experimental | experimental | yes |
| Razer Basilisk Essential | mouse | `1532:0065` | experimental | experimental | yes |
| Razer Basilisk Mobile (Wired) | mouse | `1532:00d3` | experimental | experimental | yes |
| Razer Basilisk Ultimate | mouse | `1532:0086` | experimental | experimental | yes |
| Razer Basilisk Ultimate (Wireless) | mouse | `1532:0088` | experimental | experimental | yes |
| Razer Basilisk V2 | mouse | `1532:0085` | experimental | experimental | yes |
| Razer Basilisk V3 | mouse | `1532:0099` | experimental | experimental | yes |
| Razer Basilisk V3 35K | mouse | `1532:00cb` | experimental | experimental | yes |
| Razer Basilisk V3 Pro (Wired) | mouse | `1532:00aa` | experimental | experimental | yes |
| Razer Basilisk V3 Pro (Wireless) | mouse | `1532:00ab` | experimental | experimental | yes |
| Razer Basilisk V3 Pro 35K (Wired) | mouse | `1532:00cc` | experimental | experimental | yes |
| Razer Basilisk V3 Pro 35K (Wireless) | mouse | `1532:00cd` | experimental | experimental | yes |
| Razer Basilisk V3 Pro 35K Phantom Green Edition (Wired) | mouse | `1532:00d6` | experimental | experimental | yes |
| Razer Basilisk V3 Pro 35K Phantom Green Edition (Wireless) | mouse | `1532:00d7` | experimental | experimental | yes |
| Razer Basilisk V3 X HyperSpeed | mouse | `1532:00b9` | experimental | experimental | yes |
| Razer Basilisk X HyperSpeed | mouse | `1532:0083` | experimental | experimental | yes |
| Razer BlackWidow (Classic) | keyboard | `1532:011b` | read only | closed | no |
| Razer BlackWidow 2019 | keyboard | `1532:0241` | experimental | closed | yes |
| Razer BlackWidow Chroma | keyboard | `1532:0203` | read only | closed | no |
| Razer BlackWidow Chroma (Overwatch) | keyboard | `1532:0211` | read only | closed | no |
| Razer BlackWidow Chroma V2 | keyboard | `1532:0221` | read only | closed | no |
| Razer BlackWidow Elite | keyboard | `1532:0228` | experimental | closed | yes |
| Razer BlackWidow Essential | keyboard | `1532:0237` | read only | closed | no |
| Razer BlackWidow Lite | keyboard | `1532:0235` | read only | closed | no |
| Razer BlackWidow Stealth Edition | keyboard | `1532:010e` | read only | closed | no |
| Razer BlackWidow Tournament Edition 2014 | keyboard | `1532:011c` | read only | closed | no |
| Razer BlackWidow Tournament Edition Chroma | keyboard | `1532:0209` | read only | closed | no |
| Razer BlackWidow Ultimate 2012 | keyboard | `1532:010d` | read only | closed | no |
| Razer BlackWidow Ultimate 2013 | keyboard | `1532:011a` | read only | closed | no |
| Razer BlackWidow Ultimate 2016 | keyboard | `1532:0214` | read only | closed | no |
| Razer BlackWidow V3 | keyboard | `1532:024e` | experimental | closed | yes |
| Razer BlackWidow V3 Mini HyperSpeed (Wired) | keyboard | `1532:0258` | experimental | closed | yes |
| Razer BlackWidow V3 Mini HyperSpeed (Wireless) | keyboard | `1532:0271` | experimental | closed | yes |
| Razer BlackWidow V3 Pro 2.4 Ghz Wireless | keyboard | `1532:025c` | experimental | closed | yes |
| Razer BlackWidow V3 Pro Wired | keyboard | `1532:025a` | experimental | closed | yes |
| Razer BlackWidow V3 TK | keyboard | `1532:0a24` | experimental | closed | yes |
| Razer BlackWidow V4 | keyboard | `1532:0287` | experimental | closed | yes |
| Razer BlackWidow V4 75% | keyboard | `1532:02a5` | experimental | closed | yes |
| Razer BlackWidow V4 Low-profile Tenkeyless HyperSpeed (Wired) | keyboard | `1532:02d4` | experimental | closed | yes |
| Razer BlackWidow V4 Low-profile Tenkeyless HyperSpeed (Wireless) | keyboard | `1532:02d2` | experimental | closed | yes |
| Razer BlackWidow V4 Mini HyperSpeed | keyboard | `1532:02b9` | experimental | experimental | yes |
| Razer BlackWidow V4 Mini HyperSpeed (wireless) | keyboard | `1532:02ba` | experimental | experimental | yes |
| Razer BlackWidow V4 Pro | keyboard | `1532:028d` | experimental | closed | yes |
| Razer BlackWidow V4 Tenkeyless HyperSpeed (Wired) | keyboard | `1532:02d7` | experimental | closed | yes |
| Razer BlackWidow V4 Tenkeyless HyperSpeed (Wireless) | keyboard | `1532:02d5` | experimental | closed | yes |
| Razer BlackWidow V4 X | keyboard | `1532:0293` | experimental | closed | yes |
| Razer BlackWidow X Chroma | keyboard | `1532:0216` | read only | closed | no |
| Razer BlackWidow X Tournament Edition Chroma | keyboard | `1532:021a` | read only | closed | no |
| Razer BlackWidow X Ultimate | keyboard | `1532:0217` | read only | closed | no |
| Razer Cobra | mouse | `1532:00a3` | experimental | experimental | yes |
| Razer Cobra HyperSpeed | mouse | `1532:00da` | experimental | experimental | yes |
| Razer Cobra Pro (Wired) | mouse | `1532:00af` | experimental | experimental | yes |
| Razer Cobra Pro (Wireless) | mouse | `1532:00b0` | experimental | experimental | yes |
| Razer Cynosa Chroma | keyboard | `1532:022a` | experimental | closed | yes |
| Razer Cynosa Chroma Pro | keyboard | `1532:022c` | read only | closed | no |
| Razer Cynosa Lite | keyboard | `1532:023f` | read only | closed | no |
| Razer Cynosa V2 | keyboard | `1532:025e` | experimental | closed | yes |
| Razer DeathAdder 1800 | mouse | `1532:0038` | experimental | experimental | yes |
| Razer DeathAdder 2000 | mouse | `1532:004f` | experimental | experimental | yes |
| Razer DeathAdder 2013 | mouse | `1532:0037` | experimental | experimental | yes |
| Razer DeathAdder 3500 | mouse | `1532:0054` | experimental | experimental | yes |
| Razer DeathAdder Chroma | mouse | `1532:0043` | supported | supported | yes |
| Razer DeathAdder Elite | mouse | `1532:005c` | experimental | experimental | yes |
| Razer DeathAdder Essential | mouse | `1532:006e` | experimental | experimental | yes |
| Razer DeathAdder Essential (2021) | mouse | `1532:0098` | supported | supported | yes |
| Razer DeathAdder Essential (White Edition) | mouse | `1532:0071` | experimental | experimental | yes |
| Razer DeathAdder V2 | mouse | `1532:0084` | experimental | experimental | yes |
| Razer DeathAdder V2 Lite | mouse | `1532:00a1` | experimental | experimental | yes |
| Razer DeathAdder V2 Mini | mouse | `1532:008c` | experimental | experimental | yes |
| Razer DeathAdder V2 Pro (Wired) | mouse | `1532:007c` | experimental | experimental | yes |
| Razer DeathAdder V2 Pro (Wireless) | mouse | `1532:007d` | experimental | experimental | yes |
| Razer DeathAdder V2 X HyperSpeed | mouse | `1532:009c` | experimental | experimental | yes |
| Razer DeathAdder V3 | mouse | `1532:00b2` | experimental | experimental | yes |
| Razer DeathAdder V3 HyperSpeed (Wired) | mouse | `1532:00c4` | experimental | experimental | yes |
| Razer DeathAdder V3 HyperSpeed (Wireless) | mouse | `1532:00c5` | experimental | experimental | yes |
| Razer DeathAdder V3 Pro (Wired) | mouse | `1532:00b6` | supported | supported | yes |
| Razer DeathAdder V3 Pro (Wired) | mouse | `1532:00c2` | experimental | experimental | yes |
| Razer DeathAdder V3 Pro (Wireless) | mouse | `1532:00b7` | supported | supported | yes |
| Razer DeathAdder V3 Pro (Wireless) | mouse | `1532:00c3` | experimental | experimental | yes |
| Razer DeathAdder V4 Pro (Wired) | mouse | `1532:00be` | experimental | experimental | yes |
| Razer DeathAdder V4 Pro (Wireless) | mouse | `1532:00bf` | experimental | experimental | yes |
| Razer DeathStalker Chroma | keyboard | `1532:0204` | read only | closed | no |
| Razer DeathStalker Expert | keyboard | `1532:0202` | read only | closed | no |
| Razer DeathStalker V2 | keyboard | `1532:0295` | experimental | closed | yes |
| Razer DeathStalker V2 Pro (Wired) | keyboard | `1532:0292` | experimental | closed | yes |
| Razer DeathStalker V2 Pro (Wireless) | keyboard | `1532:0290` | experimental | closed | yes |
| Razer DeathStalker V2 Pro TKL (Wired) | keyboard | `1532:0298` | experimental | closed | yes |
| Razer DeathStalker V2 Pro TKL (Wireless) | keyboard | `1532:0296` | experimental | closed | yes |
| Razer DeathStalker/DeathStalker Essential | keyboard | `1532:0118` | read only | closed | no |
| Razer Diamondback Chroma | mouse | `1532:004c` | experimental | experimental | yes |
| Razer Huntsman | keyboard | `1532:0227` | experimental | closed | yes |
| Razer Huntsman Elite | keyboard | `1532:0226` | experimental | closed | yes |
| Razer Huntsman Mini | keyboard | `1532:0257` | experimental | closed | yes |
| Razer Huntsman Mini Analog | keyboard | `1532:0282` | experimental | closed | yes |
| Razer Huntsman Mini JP | keyboard | `1532:0269` | experimental | closed | yes |
| Razer Huntsman Tournament Edition | keyboard | `1532:0243` | experimental | closed | yes |
| Razer Huntsman V2 | keyboard | `1532:026c` | experimental | closed | yes |
| Razer Huntsman V2 Analog | keyboard | `1532:0266` | experimental | closed | yes |
| Razer Huntsman V2 Tenkeyless | keyboard | `1532:026b` | supported | closed | yes |
| Razer Huntsman V3 HE Magnetic Tenkeyless 8KHz | keyboard | `1532:02ea` | read only | closed | no |
| Razer Huntsman V3 Pro | keyboard | `1532:02a6` | experimental | closed | yes |
| Razer Huntsman V3 Pro 8KHz | keyboard | `1532:02cf` | read only | closed | no |
| Razer Huntsman V3 Pro Mini | keyboard | `1532:02b0` | experimental | closed | yes |
| Razer Huntsman V3 Pro TKL | keyboard | `1532:02a7` | experimental | closed | yes |
| Razer Imperator 2012 | mouse | `1532:002f` | experimental | experimental | yes |
| Razer Joro | keyboard | `1532:02cd` | read only | closed | no |
| Razer Lancehead (Wired) | mouse | `1532:0059` | experimental | experimental | yes |
| Razer Lancehead (Wireless) | mouse | `1532:005a` | experimental | experimental | yes |
| Razer Lancehead Tournament Edition | mouse | `1532:0060` | experimental | experimental | yes |
| Razer Lancehead Wireless (Wired) | mouse | `1532:0070` | experimental | experimental | yes |
| Razer Lancehead Wireless (Wireless) | mouse | `1532:006f` | experimental | experimental | yes |
| Razer Mamba 2012 (Wired) | mouse | `1532:0024` | experimental | experimental | yes |
| Razer Mamba 2012 (Wireless) | mouse | `1532:0025` | experimental | experimental | yes |
| Razer Mamba Chroma (Wired) | mouse | `1532:0044` | experimental | experimental | yes |
| Razer Mamba Chroma (Wireless) | mouse | `1532:0045` | experimental | experimental | yes |
| Razer Mamba Elite | mouse | `1532:006c` | experimental | experimental | yes |
| Razer Mamba Tournament Edition | mouse | `1532:0046` | experimental | experimental | yes |
| Razer Mamba Wireless (Wired) | mouse | `1532:0073` | experimental | experimental | yes |
| Razer Mamba Wireless (Wireless) | mouse | `1532:0072` | experimental | experimental | yes |
| Razer Naga | mouse | `1532:0015` | experimental | experimental | yes |
| Razer Naga 2012 | mouse | `1532:002e` | experimental | experimental | yes |
| Razer Naga 2014 | mouse | `1532:0040` | experimental | experimental | yes |
| Razer Naga Chroma | mouse | `1532:0053` | experimental | experimental | yes |
| Razer Naga Epic | mouse | `1532:001f` | experimental | experimental | yes |
| Razer Naga Epic Chroma (Wired) | mouse | `1532:003e` | experimental | experimental | yes |
| Razer Naga Epic Chroma (Wireless) | mouse | `1532:003f` | experimental | experimental | yes |
| Razer Naga Hex | mouse | `1532:0041` | experimental | experimental | yes |
| Razer Naga Hex (Red) | mouse | `1532:0036` | experimental | experimental | yes |
| Razer Naga Hex V2 | mouse | `1532:0050` | experimental | experimental | yes |
| Razer Naga Left Handed Edition 2020 | mouse | `1532:008d` | experimental | experimental | yes |
| Razer Naga Pro (Wired) | mouse | `1532:008f` | experimental | experimental | yes |
| Razer Naga Pro (Wireless) | mouse | `1532:0090` | experimental | experimental | yes |
| Razer Naga Trinity | mouse | `1532:0067` | supported | supported | yes |
| Razer Naga V2 Pro (Wired) | mouse | `1532:00a7` | experimental | experimental | yes |
| Razer Naga V2 Pro (Wireless) | mouse | `1532:00a8` | experimental | experimental | yes |
| Razer Naga X | mouse | `1532:0096` | experimental | experimental | yes |
| Razer Ornata | keyboard | `1532:021f` | read only | closed | no |
| Razer Ornata Chroma | keyboard | `1532:021e` | experimental | closed | yes |
| Razer Ornata V2 | keyboard | `1532:025d` | experimental | closed | yes |
| Razer Ornata V3 | keyboard | `1532:02a1` | experimental | closed | yes |
| Razer Ornata V3 (Alternate) | keyboard | `1532:028f` | experimental | closed | yes |
| Razer Ornata V3 Tenkeyless | keyboard | `1532:02a3` | experimental | closed | yes |
| Razer Ornata V3 X | keyboard | `1532:0294` | experimental | closed | yes |
| Razer Ornata V3 X (Alternate) | keyboard | `1532:02a2` | experimental | closed | yes |
| Razer Orochi (Wired) | mouse | `1532:0048` | experimental | experimental | yes |
| Razer Orochi 2011 | mouse | `1532:0013` | experimental | experimental | yes |
| Razer Orochi 2013 | mouse | `1532:0039` | experimental | experimental | yes |
| Razer Ouroboros | mouse | `1532:0032` | experimental | experimental | yes |
| Razer Pro Click (Wired) | mouse | `1532:0080` | experimental | experimental | yes |
| Razer Pro Click V2 (Wired) | mouse | `1532:00d0` | experimental | experimental | yes |
| Razer Pro Click V2 (Wireless) | mouse | `1532:00d1` | experimental | experimental | yes |
| Razer Pro Click V2 Vertical Edition (Wired) | mouse | `1532:00c7` | experimental | experimental | yes |
| Razer Pro Click V2 Vertical Edition (Wireless) | mouse | `1532:00c8` | experimental | experimental | yes |
| Razer Taipan | mouse | `1532:0034` | experimental | experimental | yes |
| Razer Tartarus V2 | keyboard | `1532:022b` | supported | supported | yes |
| Razer Viper | mouse | `1532:0078` | experimental | experimental | yes |
| Razer Viper 8KHz | mouse | `1532:0091` | experimental | experimental | yes |
| Razer Viper Mini | mouse | `1532:008a` | experimental | experimental | yes |
| Razer Viper Mini SE (Wired) | mouse | `1532:009e` | experimental | experimental | yes |
| Razer Viper Ultimate (Wired) | mouse | `1532:007a` | experimental | experimental | yes |
| Razer Viper Ultimate (Wireless) | mouse | `1532:007b` | experimental | experimental | yes |
| Razer Viper V2 Pro (Wired) | mouse | `1532:00a5` | experimental | experimental | yes |
| Razer Viper V2 Pro (Wireless) | mouse | `1532:00a6` | experimental | experimental | yes |
| Razer Viper V3 HyperSpeed | mouse | `1532:00b8` | experimental | experimental | yes |
| Razer Viper V3 Pro (Wired) | mouse | `1532:00c0` | experimental | experimental | yes |
| Razer Viper V3 Pro (Wireless) | mouse | `1532:00c1` | experimental | experimental | yes |
| Razer Viper V3 Pro SE (Wired) | mouse | `1532:00de` | experimental | experimental | yes |
| Razer Viper V3 Pro SE (Wireless) | mouse | `1532:00df` | experimental | experimental | yes |
| Redragon K708 Pro (on its cable) | keyboard | `320f:511b` | read only | closed | no |
| Redragon K708 Pro (through its receiver) | keyboard | `320f:511c` | read only | closed | no |
| Roccat Kone EMP | mouse | `1e7d:2e24` | read only | read only | no |
| Roccat Kone Pure | mouse | `1e7d:2dbe`, `1e7d:2dc2` | read only | read only | no |
| Roccat Kone XTD | mouse | `1e7d:2e22` | read only | read only | no |
| SinoWealth keyboard 258a 013b | keyboard | `258a:013b` | read only | closed | no |
| SinoWealth wireless mouse 258a 002f | mouse | `258a:002f` | read only | closed | no |
| SteelSeries Aerox 3 | mouse | `1038:1836` | experimental | experimental | no |
| SteelSeries Aerox 3 Wireless | mouse | `1038:183a`, `1038:187a` | experimental | experimental | no |
| SteelSeries Aerox 3 Wireless (through its receiver) | mouse | `1038:1838`, `1038:1878` | experimental | experimental | no |
| SteelSeries Aerox 5 | mouse | `1038:1850` | experimental | experimental | no |
| SteelSeries Aerox 5 Wireless | mouse | `1038:1854`, `1038:185e`, `1038:1862` | experimental | experimental | no |
| SteelSeries Aerox 5 Wireless (through its receiver) | mouse | `1038:1852`, `1038:185c`, `1038:1860` | experimental | experimental | no |
| SteelSeries Aerox 9 Wireless | mouse | `1038:185a`, `1038:1876` | experimental | experimental | no |
| SteelSeries Aerox 9 Wireless (through its receiver) | mouse | `1038:1858`, `1038:1874` | experimental | experimental | no |
| SteelSeries Apex 3 | keyboard | `1038:161a` | closed | closed | no |
| SteelSeries Apex 3 TKL | keyboard | `1038:1622` | supported | supported | yes |
| SteelSeries Apex 5 | keyboard | `1038:161c` | experimental | experimental | yes |
| SteelSeries Apex 7 | keyboard | `1038:1612` | experimental | experimental | yes |
| SteelSeries Apex 7 TKL | keyboard | `1038:1618` | experimental | experimental | yes |
| SteelSeries Apex 9 TKL | keyboard | `1038:1634` | experimental | experimental | yes |
| SteelSeries Apex Pro | keyboard | `1038:1610` | supported | supported | yes |
| SteelSeries Kana v2 | mouse | `1038:137a` | experimental | experimental | no |
| SteelSeries Kinzu v2 | mouse | `1038:1366`, `1038:1378` | experimental | experimental | no |
| SteelSeries Prime | mouse | `1038:182e`, `1038:182a`, `1038:1856` | experimental | experimental | no |
| SteelSeries Prime Mini | mouse | `1038:184d` | experimental | experimental | no |
| SteelSeries Prime Wireless | mouse | `1038:1842`, `1038:184a` | experimental | experimental | no |
| SteelSeries Prime Wireless (through its receiver) | mouse | `1038:1840`, `1038:1848` | experimental | experimental | no |
| SteelSeries Prime+ | mouse | `1038:182c` | experimental | experimental | no |
| SteelSeries Rival 100 / Rival 105 | mouse | `1038:1702`, `1038:170a`, `1038:170b`, `1038:170c`, `1038:1814` | experimental | experimental | no |
| SteelSeries Rival 110 / Rival 106 | mouse | `1038:1729`, `1038:1816` | experimental | experimental | no |
| SteelSeries Rival 3 | mouse | `1038:1824`, `1038:184c` | experimental | experimental | no |
| SteelSeries Rival 3 Gen 2 | mouse | `1038:1870` | experimental | experimental | no |
| SteelSeries Rival 3 Wireless | mouse | `1038:1830` | experimental | experimental | no |
| SteelSeries Rival 3 Wireless Gen 2 | mouse | `1038:1872` | experimental | experimental | no |
| SteelSeries Rival 300 / Rival | mouse | `1038:1384`, `1038:1392`, `1038:1710`, `1038:1712`, `1038:171c`, `1038:1394`, `1038:171a`, `1038:1716`, `1038:1714`, `1038:1718` | experimental | experimental | no |
| SteelSeries Rival 300S | mouse | `1038:1810` | experimental | experimental | no |
| SteelSeries Rival 310 | mouse | `1038:1720`, `1038:171e`, `1038:1736` | experimental | experimental | no |
| SteelSeries Rival 5 | mouse | `1038:183c`, `1038:183e` | experimental | experimental | no |
| SteelSeries Rival 500 | mouse | `1038:170e` | experimental | experimental | no |
| SteelSeries Rival 600 | mouse | `1038:1724`, `1038:172e` | experimental | experimental | no |
| SteelSeries Rival 650 Wireless | mouse | `1038:172b`, `1038:1726` | experimental | experimental | no |
| SteelSeries Rival 700 / Rival 710 | mouse | `1038:1700`, `1038:1730` | supported | supported | no |
| SteelSeries Rival 95 / Rival 100 PC Bang | mouse | `1038:1706`, `1038:1707`, `1038:1704`, `1038:1708` | experimental | experimental | no |
| SteelSeries Sensei 310 | mouse | `1038:1722` | experimental | experimental | no |
| SteelSeries Sensei [RAW] | mouse | `1038:1369`, `1038:1362`, `1038:136d`, `1038:136f`, `1038:1380`, `1038:1390` | experimental | experimental | no |
| SteelSeries Sensei TEN | mouse | `1038:1832`, `1038:1834` | experimental | experimental | no |
| Wraith W60 | keyboard | `2e3c:c368` | experimental | closed | yes |
| YJX mouse (YJX receiver) | mouse | `a8a5:2255` | read only | read only | no |
| YJX mouse (YJX, on its cable) | mouse | `a8a4:2255` | read only | read only | no |
