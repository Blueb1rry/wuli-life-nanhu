# 图书馆攻防 · 四枪采样与署名

守馆与单人搜打撤使用同一套声音。素材采用 CC0 1.0。只随游戏提供混音后的 PCM 片段，未使用商业游戏提取音轨。来自枪械和环境录音的声音做过分层及艺术处理，部分参考相近型号，不能当作武器实录样本使用。

## 文件组织

`assets/foley/field/` 下共 23 份原始 PCM 文件，合计 473,520 字节。格式为 24 kHz、单声道、有符号 16 位小端，无文件头。下表的五个近场开火音频各存储三段等长的混音，按剩余弹量轮换。其余 18 个文件每份一个动作。复核单个开火素材时可连续播放三个变体。

```sh
ffplay -f s16le -ar 24000 -ac 1 assets/foley/field/awp.pcm
cargo test --locked --release music::
```

| 文件 | 单段时长 | 处理 |
| --- | ---: | --- |
| ak.pcm | 425 ms | A3 单发，三个轻微变速版本，保留金属声与回响 |
| m4.pcm | 325 ms | M5 逐发切片，叠加 AR-15 射手身后的短促起音 |
| mp7.pcm | 240 ms | P6 原录音为 P90 连射，拆成三次独立的激发，加入 M45 机件声 |
| awp.pcm | 762 ms | S8 的起音与 S6b 的低频，另叠加 Tikka 射手身后的短促起音 |
| m4s.pcm | 241 ms | Savage 消声录音与 AR-15 机件声，限制高频 |

## 开火后的远处回声

近处枪声、原有反射和远处回声分开处理。前三个开火变体沿用原始混音，远处回声在近处枪声定好音量后叠加，避免改变起音。每次开火独立播放完整片段，拉栓、退壳和下一发沿用各自的触发时间。SSG 08 继续使用升调的近处狙击枪声和原有反射，其他枪型也保留原有回声。后续调整需核对原有反射及停火后的余音，避免缩短或削弱。

`assets/foley/echo/` 下有 8 份原始 PCM，合计 718,320 字节。24 kHz 单声道、有符号 16 位小端。每支枪的 plaza、hall 分别对应室外和室内。下表列出延迟和从扣动扳机起算的整段时长，单位均为毫秒。文件省略开头延迟，量化前放大 6.5 倍以保留较轻的尾音，播放时恢复比例。

| 文件前缀 | 室外延迟 | 室内延迟 | 室外总长 | 室内总长 |
| --- | ---: | ---: | ---: | ---: |
| awp | 235 | 170 | 4600 | 2700 |
| ak | 185 | 125 | 1700 | 1700 |
| m4 | 185 | 125 | 1500 | 1500 |
| mp7 | 185 | 125 | 1300 | 1300 |

素材仅来自下文四把枪已混好的 CC0 开火片段。将三段变体与离线合成的脉冲响应卷积，按频段处理空间反射的疏密与衰减。AWP 的广场回声使用选听版 S46，前 235 毫秒保持原样，包含回声的开火音频共 110,400 个采样点。AWP 在 280 和 535 毫秒前后只对新增的回声层做短暂避让，原有枪声和机械声不变。室内使用更早、更密的反射。空间参数为游戏设计值，未在南湖现场测量。图书馆与广场共用单声道播放管线。

## AWP 低频 C 版

广场与馆内都使用选定的 C 版。只在 AWP 开火后第 11 至 210 毫秒之间增强低频。前 11 毫秒的起音、210 毫秒后的原声、全部远处回声、射速、拉栓和退壳时间不变。SSG 08 继续使用原始底音。

`assets/foley/awp-body.pcm` 为 61,632 字节的 24 kHz 单声道有符号 16 位小端 PCM。前 3 段是室外，后 3 段是馆内，每段 214 毫秒，按原有弹量规则选择。前 210 毫秒存放增强前后的差值，末尾 4 毫秒静音给混音器作淡出。写入时把差值放大 2 倍保留精度，播放时按相同音量曲线还原为一半。

来源为上一轮 S46 的 6 段开火混音，沿用下文 CC0 素材，未加入新录音。离线对前 350 毫秒做零相位频段提取，57 至 246 Hz 频段在第 83 至 115 毫秒额外叠加 2.48 倍，246 至 395 Hz 最多额外叠加 0.86 倍。按试听 C 版包络平滑过渡并对突出峰值做软限幅。没有拉长炸响，也没有对整枪或尾音重新归一化。若修改 AWP 基础混音，须用新底音重新计算对应差值并对照实测。

差值文件 SHA-256 为 `d9f7fc2421b27502b0e03f2e2748780c387fdf52a7a404c1a54c2bf6094ac4fd`。

## 第一人称选音

四支枪均按单发制作，由游戏按射速播放。处理包括片段裁切、单声道下混、低通抗混叠、动态包络、均衡、叠加短促的枪机或射手身后录音、软限幅和首尾渐变。按环境继续使用游戏的室内外反射。听感属于音效设计，原始机位与具体枪型不一。狙击普通射击开栓和闭栓在开火后 280 与 535 毫秒触发，保留[通用音效](NANHU_FOLEY.md)中 brass、tink 的弹壳落地声。AWP 最后一发触发空仓换弹时的独立事件见[四枪近身机械声](MECHANICS.md)。SSG 08 沿用与 AWP 共用底音并升调的规则。

- A3 和 S6b 来自 hamsunqiu 整理的 [Modern Military Weapons Sound Pack v0.4](https://hamsunqiu.itch.io/modern-military-weapons-sound-pack-38-wav-cc0)。M5、P6、S8 使用各原作公开提供的高质量播放器音频。均标注 [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)。各区间以解码后起点为零，单位毫秒。散列对应下载的源文件。
- 表中所列为实际取材范围，多个切片的起止按整毫秒向外取整。S6b 是原录音中的第二声。AWP 当前采用第二版与第五版的混合，保留弹壳和拉栓单独触发的行为。

| 选段 | 作者与原作 | 源文件 | 取材区间 | 源 SHA-256 |
| --- | --- | --- | --- | --- |
| A3 | [serøutōnin--deprivəd](https://freesound.org/people/ser%C3%B8ut%C5%8Dnin--depriv%C9%99d/sounds/855843/) | ar_single_near_03.wav | 6–446 | `9ab6c0c0e1e5830361bb7c72636f523da2e5dac2def070f5b312d50b21018ee8` |
| M5 | [mnslugger20](https://freesound.org/people/mnslugger20/sounds/259758/) | 259758.mp3 | 87–150、582–643、731–795，末段余响 779–1072 | `0348a615ade23b322d1b98214cf36098f291463e32e771e7c9d4fb4101e4cfb7` |
| P6 | [areniporgen](https://freesound.org/people/areniporgen/sounds/740896/) | 740896.mp3 | 41–102、167–224、2918–2973，余响 2990–3236 | `328d70034d5bc3fcbd9b3dcdcd86129d06e1294690cd8749f9f26d17b16962b2` |
| S8 | [qubodup](https://freesound.org/people/qubodup/sounds/182435/) | 182435.mp3 | 1011–1802 | `352485ecd408bef1876088b4486eacf20eccd3d26a6e840fc07613f8f451b6d6` |
| S6b | [LilMati](https://freesound.org/people/LilMati/sounds/524738/) | sr_single_near_01.wav | 694–1485 | `c30f41298e33f01f6c4043b4f63e84961a27bcd0cc6c2756b7b0a6776e96decf` |

额外使用 Ben Jaszczak 的 [Free Firearms SFX Library](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary) 的 Master Tracks。各段只取下列起音位置之后至多约 125 毫秒。AK、M4、MP7 和 AWP 的机械细节来自下文同名 rack 片段，分别约为 16–44 与 93–128、71–125、45–69 与 94–118、105–126 毫秒。

- [D_27](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AR-15/D_27.wav) 取自 502、4787、10162 毫秒附近。
- [G_32](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Carl%20Gustav%20M45_Swedish%20K/G_32.wav) 取自 307、3497、6724 毫秒附近。
- [W_28](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Tikka/W_28.wav) 取自 727、11682 毫秒附近。

## 上一版开火录音与保留的消声变体

下列两节保留早期配方和原作者记录。M4A1-S 继续使用该版音频。上方表格列出了当前四把枪实际使用的片段。

Ben Jaszczak 团队的 [The Free Firearm Sound Library](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/tree/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b)，镜像附 [CC0 1.0](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/LICENSE)。表中为原始录音的起音位置，单位毫秒。文件名带 P 的是 Prepared SFX，其余是 Master Tracks。每处使用其后不足一秒的采样，避开下一发。消声变体也使用上表 M4A4 的 D_27 和 D_24P。

| 用途 | 音源 | 原始位置 |
| --- | --- | --- |
| AK-47 | [C_28P](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Prepared%20SFX/AK-47/C_28P.wav) | 611、3257、6020 |
| AK-47 | [C_39](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AK-47/C_39.wav) | 538、3767、7266 |
| AK-47 | [C_31P](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Prepared%20SFX/AK-47/C_31P.wav) | 338、4401 |
| M4A4 | [D_32P](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Prepared%20SFX/AR-15/D_32P.wav) | 703、5647 |
| M4A4 | [D_27](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AR-15/D_27.wav) | 502、4787、10162 |
| M4A4 | [D_24P](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Prepared%20SFX/AR-15/D_24P.wav) | 548、3909 |
| MP7 | [G_31P](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Prepared%20SFX/Carl%20Gustav%20M45/G_31P.wav) | 310、3501、6727 |
| MP7 | [G_32](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Carl%20Gustav%20M45_Swedish%20K/G_32.wav) | 307、3497、6724 |
| MP7 | [G_20P](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Prepared%20SFX/Carl%20Gustav%20M45/G_20P.wav) | 347、2259、5266 |
| AWP | [W_29P](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Prepared%20SFX/Tikka/W_29P.wav) | 577、5664 |
| AWP | [M_26P](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Prepared%20SFX/Mosin%20Nagant/M_26P.wav) | 1137、6104、10742 |
| AWP | [W_25](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Tikka/W_25.wav) | 710、7341 |
| M4A1-S | [T_29](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Savage%2010%20.300%20Blackout/T_29.wav) | 629、3358 |

## 游戏设计音和远场补充

取自 hamsunqiu 的 [Modern Military Weapons Sound Pack v0.4](https://hamsunqiu.itch.io/modern-military-weapons-sound-pack-38-wav-cc0)。依据发布页、压缩包内 manifest.csv 和 SOURCES_CC0.txt 的 CC0 记录保留原作者链接。原包 SHA-256 为 `82c41b2fa7b64a1820d425cd2b4163a12099105a57b4942c5b6dabf198fc9413`。

- AK 使用 ar_single_near_01、02、03 的首发部分，按起音取前约 280 毫秒作为金属响声。
- AWP 使用 sr_single_near_01 的首发，取约 12 至 540 毫秒，另取 sr_single_near_03 和 04 的前段。M4A4 也叠加 03 的短瞬态。03 截取范围不超过前 380 毫秒，04 不超过前 150 毫秒。
- 四枪都使用 fx_exp_single_far_01 的低频片段，在约 2 至 350 毫秒内剪裁。消声变体不使用此段。

| 原文件 | 作者与上游来源 | 原文件 SHA-256 |
| --- | --- | --- |
| sr_single_near_01.wav | [LilMati 524738](https://freesound.org/people/LilMati/sounds/524738/) | `c30f41298e33f01f6c4043b4f63e84961a27bcd0cc6c2756b7b0a6776e96decf` |
| sr_single_near_03.wav | [qubodup 855606](https://freesound.org/people/qubodup/sounds/855606/) | `44dab0585ba06cc3de9a6757cf8566e5d48850ec60f83355b8c0a89c8f2981ec` |
| sr_single_near_04.wav | [qubodup 855607](https://freesound.org/people/qubodup/sounds/855607/) | `15dfef093ae6d4700d4e61903a6c8b520b2f1fd6696af049684c55be7c58dae9` |
| ar_single_near_01.wav | [serøutōnin--deprivəd 855841](https://freesound.org/people/ser%C3%B8ut%C5%8Dnin--depriv%C9%99d/sounds/855841/) | `53027f32be134109e6d05ccf1311a5b77d8e07eec8b1e9fc5d6e534bc70c08f4` |
| ar_single_near_02.wav | [serøutōnin--deprivəd 855842](https://freesound.org/people/ser%C3%B8ut%C5%8Dnin--depriv%C9%99d/sounds/855842/) | `187a3cd871a4036baf5396b203dadf6073357917475fc46340cd7612e50a5c22` |
| ar_single_near_03.wav | [serøutōnin--deprivəd 855843](https://freesound.org/people/ser%C3%B8ut%C5%8Dnin--depriv%C9%99d/sounds/855843/) | `9ab6c0c0e1e5830361bb7c72636f523da2e5dac2def070f5b312d50b21018ee8` |
| fx_exp_single_far_01.wav | [qubodup 162363](https://freesound.org/people/qubodup/sounds/162363/) | `ae64fea0b9fdfa90144464e426ea905f6791c1249b349cd6e1bc259a10311d00` |

## 换弹、枪机和携行实录

素材为 Ben Jaszczak 团队的 [Free Firearm Sound Library](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/README.md) 中的 Master Tracks，按 [CC0 1.0](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/LICENSE) 使用。[原始录音表](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Sheet.xlsx) 给出各编号对应的录制动作。M4、MP7 和 AWP 采用相近武器的声音设计，不代表对应型号的现场录音。

24 kHz 单声道有符号 16 位小端 PCM。原始实录分段重排，按动作落点变速，每处金属撞击并联同片段的降调低频，均衡、软限幅和首尾渐变。插匣的落锁点均在播放后约 118 毫秒。表内每段用原始文件编号和截取区间标明，单位毫秒，按主瞬态对齐，时间四舍五入。

| 文件 | 原录音区间（毫秒） | 成品时长（毫秒） |
| --- | --- | ---: |
| ak-out.pcm | C_11 272–523 | 235 |
| ak-in.pcm | C_10 203–427 | 222 |
| ak-rack.pcm | C_2 1177–1337、C_2 457–681 | 182 |
| m4-out.pcm | D_5 1350–1500、D_5 1526–1712 | 235 |
| m4-in.pcm | D_4 910–1038、D_4 1224–1409 | 224 |
| m4-rack.pcm | D_15 408–652、D_7 344–509 | 177 |
| mp7-out.pcm | G_9 1178–1351、G_9 427–572 | 205 |
| mp7-in.pcm | G_8 1737–2028、G_8 468–605 | 222 |
| mp7-rack.pcm | G_10 222–389、G_10 410–563 | 164 |
| awp-out.pcm | W_5 1003–1290、T_3 737–900 | 241 |
| awp-in.pcm | W_4 947–1119、W_4 1134–1321 | 234 |
| awp-rack.pcm | T_3 730–919、T_5 538–724 | 188 |
| awp-open.pcm | W_16 388–591、W_16 577–853、W_8 425–613 | 264 |
| awp-close.pcm | W_16 820–1079、W_16 1142–1403、T_5 577–775 | 313 |
| gear.pcm | G_1 656–992、W_18 395–531 | 241 |
| check.pcm | C_6 335–503、G_0 386–643 | 198 |

原始文件按 Master Tracks 中的文件夹归类。

- AK-47　[C_2](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AK-47/C_2.wav)、[C_6](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AK-47/C_6.wav)、[C_10](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AK-47/C_10.wav)、[C_11](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AK-47/C_11.wav)
- AR-15　[D_4](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AR-15/D_4.wav)、[D_5](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AR-15/D_5.wav)、[D_7](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AR-15/D_7.wav)、[D_15](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AR-15/D_15.wav)
- Carl Gustav M45_Swedish K　[G_0](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Carl%20Gustav%20M45_Swedish%20K/G_0.wav)、[G_1](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Carl%20Gustav%20M45_Swedish%20K/G_1.wav)、[G_8](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Carl%20Gustav%20M45_Swedish%20K/G_8.wav)、[G_9](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Carl%20Gustav%20M45_Swedish%20K/G_9.wav)、[G_10](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Carl%20Gustav%20M45_Swedish%20K/G_10.wav)
- Savage 10 .300 Blackout　[T_3](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Savage%2010%20.300%20Blackout/T_3.wav)、[T_5](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Savage%2010%20.300%20Blackout/T_5.wav)
- Tikka　[W_4](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Tikka/W_4.wav)、[W_5](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Tikka/W_5.wav)、[W_8](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Tikka/W_8.wav)、[W_16](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Tikka/W_16.wav)、[W_18](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Tikka/W_18.wav)

## 奶蛙命中与击败

对应 `hit.pcm` 与 `kill.pcm`。

两个音效均取自下列 Freesound 作品的高质量播放器预览。已在每个作品页逐项核对 [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)。数字为解码后片段的起止毫秒，变速和叠加发生在裁切之后，最终时长以输出文件为准。

| 作者与原作 | 命中 | 击败 |
| --- | --- | --- |
| mrickey13 · [Splat/Squish 3](https://freesound.org/people/mrickey13/sounds/515620/) | 0–75 | — |
| mrickey13 · [Splat/Squish 4](https://freesound.org/people/mrickey13/sounds/515621/) | — | 1–191 |
| nebulasnails · [Wet Splat 1.mp3](https://freesound.org/people/nebulasnails/sounds/495118/) | 73–155 | 73–269、220–300 |
| sebastientate · [Splat 1](https://freesound.org/people/sebastientate/sounds/719129/) | — | 46–195 |
| Breviceps · [Mud Splat](https://freesound.org/people/Breviceps/sounds/445109/) | 17–81 | 233–325 |
| bolkmar · [Water drop (splash)](https://freesound.org/people/bolkmar/sounds/451126/) | 59–106 | 57–330 |
| BMacZero · [Bubbles_Single2.wav](https://freesound.org/people/BMacZero/sounds/96125/) | 82–174 | 82–260 |

命中使用湿毛巾落下、挤压和短水滴声，击败时再加一层液体翻涌。离线处理包括 35 Hz 高通、抗混叠滤波、变速、分层、软限幅和淡入淡出。输出 24 kHz 单声道、有符号 16 位小端 PCM，命中 78 毫秒、击败 263 毫秒。

## 广场环境与命中变化

本地四枪品鉴版的开火、回声和 AWP 射后开闭栓沿用低频 C 版。换弹、切枪与开镜等动作见[四枪近身机械声](MECHANICS.md)。

`assets/foley/plaza` 中的树叶风声与果实破裂层由 OpenAI Sound 为本项目生成。没有使用商业游戏的录音。它们与上面列出的 CC0 录音来源不同，生成层不标为 CC0，公开收录前请维护者复核来源和使用条款。

- `leaves.ulaw` 由 27 秒风声和树叶沙沙声截取。去低频、均衡、首尾等功率交叉渐变 2 秒、软限幅，保存为 16 kHz 单声道 G.711 μ-law，循环长 24 秒。进入馆内时降低风声，离开后渐强，独立于直升机循环。
- `hit.pcm` 与 `kill.pcm` 叠加上表的两段基础混音及 7 秒果实破裂声中的三个片段，分别从约 129、2610、5058 毫秒处选取，调整速度、分层、软限幅并淡入淡出。每个文件按顺序存放三种变化，24 kHz 单声道有符号小端 16 位 PCM。每次命中 80 毫秒，每次击败 277 毫秒，击败多一层飞溅和水滴。
