# 南湖突围 · 实录音效

守卫图书馆与单人搜打撤共用一套声音。通用音效见本页，AK-47、M4A4、MP7、AWP 的开火、机械声和新命中音效详见[四枪采样与署名](FIELD_AUDIO.md)。源文件在 `assets/foley/`，均为 24 kHz、单声道、16 位带符号小端 PCM，无文件头。以 `ffplay -f s16le -ar 24000 -ac 1 assets/foley/rifle-a.pcm` 可单独试听。

[刀具与挥动](STEEL.md)、[开闭栓与装卸弹匣](BOLT.md)、[脚步、跳落和涉水](FOOTSTEPS.md) 各有独立的来源与处理说明。下表补齐枪声和碰撞使用的 10 段录音。时间以毫秒计，按本次解码文件的起点计算。各原作采用 [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)。

| 文件 | 原作作者和来源 | 起点 / 取样长度 |
| --- | --- | --- |
| rifle-a、b、c | [qubodup · M16 Rifle Shots](https://freesound.org/people/qubodup/sounds/187677/) | 1748.3 / 428，3228.5 / 463，5084.5 / 421 |
| scatter | [Kobrakon47 · Saiga 12k](https://freesound.org/people/Kobrakon47/sounds/569309/) | 131.9 / 832 |
| heavy、brass | [ajhartman42295 · .50 BMG](https://freesound.org/people/ajhartman42295/sounds/668071/) | 17.4 / 342，759.6 / 435 |
| thump | [sodaderz](https://freesound.org/people/sodaderz/sounds/570186/) · 09392.wav | 2453.75 / 186 |
| slap | [sodaderz](https://freesound.org/people/sodaderz/sounds/570185/) · 05789.wav | 805.42 / 186 |
| rubble | [rodincoil](https://freesound.org/people/rodincoil/sounds/321143/) · 03434.wav | 129 / 215 |
| tink | [Debsound](https://freesound.org/people/Debsound/sounds/730748/) · 02320.wav | 4 / 270 |

枪声和弹壳截自 Freesound 播放器的公开预览。表中带编号的 WAV 来自 [FoleySet 数据集](https://zenodo.org/records/20735877)，可查阅[数据集说明](https://arxiv.org/html/2606.25980v1)。裁切时按片段去掉直流偏移、过滤低频杂音、控制峰值并淡入淡出，仅分发处理后的片段。

## 在游戏里的用法

- `src/music/foley.rs` 负责重采样和混音。墙面、土面、命中奶蛙各有不同的撞击声，命中和击败用软冲击及不同长度的液体飞溅声区分。
- `src/music/firearms.rs` 为 AK-47、M4A4、MP7 和 AWP 分别编排枪声与动作声，M4A1-S 有消声变体。拔枪、检视、进出瞄准、拆装弹匣和上膛跟随实际动作。中途切枪会取消后续换弹提示。
- `src/music/arsenal.rs` 与 `src/music/sniper.rs` 管理枪组、连续发射的录音变化和大狙的破空、拉栓、退壳。大厅和广场使用不同的反射延时，均为游戏内模拟。
- 35 件远程武器按枪组和型号选用素材。四把重点武器各有三组轮换底音，部分采用近似型号的实录和游戏设计音。电击、部分低频、破空和提示声保留合成层。脚步依据地面切换，室内用地砖，室外用水泥。
- 刀的扣合、停转和换弹等声音跟随动作时点。用 `cargo test --locked --release music::` 检查音量边界、静音、脚步和动作音。
