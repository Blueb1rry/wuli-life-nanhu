# 四枪近身机械声

## 动作与取样

`src/invasion/reload.rs` 提供换弹动作时间和接触点。`src/music/firearms.rs` 中的 `GunCue::lead_ms` 记录从录音起点到主撞击的时间。播放起点为接触时刻减去这段提前量。游戏每帧按顺序消费这一帧经过的所有事件，切枪时取消后续事件。若画面已经推进，`src/music/mechanics.rs` 会裁去已过的引入部分，在主撞击前至少留下 2 毫秒，并在裁切后用 12 个采样点渐入。音乐与音效静音时也消费已过的事件，避免恢复时补响。

枪械主录音和装备活动来自 [四枪实录](FIELD_AUDIO.md) 的四组 `-out`、`-in`、`-rack` 及 `gear`、`check`、`awp-open`、`awp-close`。弹匣和枪托移动来自 [机械声录音](BOLT.md) 的 `bolt-mag-out`、`bolt-mag-in`、`bolt-draw`。手臂摩擦使用 [脚步和衣料录音](FOOTSTEPS.md) 中 Kenney 的 `step-cloth-1`、`step-cloth-2`。弹壳碰地使用[通用音效](NANHU_FOLEY.md)的 `brass`、`tink`。上述录音依各自记录的 CC0 许可使用，均为 24 kHz 单声道。每把枪分别调整装备层速度，主机械录音保持原有音高，分层加入袖口、换手、取出新匣和握稳的轻响。

| 枪型 | 退匣提前量 | 插匣提前量 | 其余关键声响 |
| --- | --- | --- | --- |
| AK-47 | 27 毫秒 | 118 毫秒 | 弹匣后端碰撞与挂入分层。将 `ak-rack` 在 63 毫秒处分开，后拉提前 30 毫秒，复进提前 35 毫秒，两处主响在有弹和空仓时分别相隔 100 与 110 毫秒。 |
| M4A4 | 34 毫秒 | 118 毫秒 | 弹匣井擦动、直插和掌根轻碰，空仓释放主响提前 77 毫秒。 |
| MP7 | 28 毫秒 | 118 毫秒 | 短摩擦、轻硬扣和快速回握，空仓复位主响提前 49 毫秒。 |
| AWP | 53 毫秒 | 118 毫秒 | 在 `awp-open` 第 130 毫秒和 `awp-close` 第 143 毫秒分别切入，开栓、闭栓各提前 35 毫秒。 |

AWP 普通射击沿用独立的开闭栓声。最后一发且有备弹时，换弹动画在 0.28 秒开栓，2.19 秒推回，2.48 秒锁止。只有当次带壳的动作会在 0.81 秒开始播放弹壳落地声，弹壳的声音独立于闭栓。

## 新增空仓扳机

四个 `assets/foley/mechanics/*-dry.pcm` 取自 Ben Jaszczak 团队 [Free Firearms SFX Library](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/README.md) 的 Master Tracks，按 [CC0 1.0](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/LICENSE) 使用。录音类别可查 [原始表](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Sheet.xlsx) 的 dry fire 条目。M4A4、MP7 和 AWP 使用同类枪械拟音。

| 游戏素材 | 录音 | 原始区间（毫秒） | 时长（毫秒） |
| --- | --- | --- | --- |
| ak-dry.pcm | [AK-47 C_7](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AK-47/C_7.wav) | 328–447 | 119 |
| m4-dry.pcm | [AR-15 D_16](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/AR-15/D_16.wav) | 369–481 | 112 |
| mp7-dry.pcm | [Carl Gustav M45 G_3](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Carl%20Gustav%20M45_Swedish%20K/G_3.wav) | 710–811 | 101 |
| awp-dry.pcm | [Tikka T3 W_13](https://github.com/buddingmonkey/FreeFirearmsSFXLibrary/blob/beb2f4041f3d6740fa0aeaf0e71159bd65a78c1b/Master%20Tracks/Tikka/W_13.wav) | 405–534 | 129 |

下载时按镜像对应提交的 Git 文件对象核对全部四段原始 WAV。使用 FFmpeg 解码并下混至 24 kHz 单声道，按表中区间截取。滤掉低频底噪和 10.2 kHz 以上高频，轻推 1.2 kHz 以下的枪身共振，1 毫秒淡入和 20 毫秒淡出。峰值归一到 0.88，输出 16 位小端有符号整数 PCM，共 22,128 字节。
