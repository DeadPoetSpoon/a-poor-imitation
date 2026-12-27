# world · 协议 12 单人开发指南

从仓库根目录启动。四个程序和共享库须使用同一版本。协议 7 的命令行启动、连接后领取预设角色、自动生成浏览器证书和网页配置等流程已停用。

协议 9 将器官和姿态拆成独立组件，协议 10 在个人视图中加入主观体验，协议 11 扩充记忆条目和主观提示，协议 12 增加三维位置、观察输入和可见表面。请同时重新构建 world 和各客户端。原身份文件可继续使用。如已部署浏览器面板，更新自管 `touchpad/connection.json` 中的 `protocol_version` 为 12 后重新发布。此次升级无须更换密钥或证书。

## 在本机开始

1. 检查 `config/world.toml`。已有本地配置时直接使用。新克隆可运行以下 PowerShell 命令，从[模板](../config/world.example.toml)创建仅开启本机 UDP 的配置。模板本身默认同时启用 UDP 与 WebTransport，后者需要自备证书。
2. 先启动 world，等日志出现 `ready`。第一次启动会创建玩家身份和客户端配置。
3. 另开终端启动 Observer。看到 `ENTER / Join world` 时按 **Enter**。也可以先接入 Console，暂停后申请入场，观察恢复时的变化。

```powershell
if (-not (Test-Path -LiteralPath config/world.toml)) {
    $template = Get-Content -Raw -Encoding utf8 config/world.example.toml
    $local = $template -replace '(?m)(\[network\.webtransport\]\r?\nenabled = )true', '${1}false'
    [IO.File]::WriteAllText((Join-Path $PWD 'config/world.toml'), $local)
}
cargo run -p world
```

```powershell
cargo run -p observer -- --name River --hair black --length-mm 60
```

```powershell
cargo run -p console
```

### 三维视觉与像素画面

Observer 只提供斜俯视 2D 像素画面。普通身份使用模板种子 123456 和默认人数，按 Enter 后找到画面下方背着包、戴红围巾的自己。金色箭头表示视线方向，明显抬头或低头时，右侧会显示俯仰刻度。入场能看到四名人物的全部或部分轮廓。按 W 向前走约 2 米，第五个人会在藤蔓石墙右上方出现。按住右方向键转身，人群会退出视野，地面仍随人物卷动。

红围巾是固定的玩家标记。创建时的 `--hair` 仍作用于世界人物，自己的图标不随发色变化。身体朝向用四向精灵近似，快速转头时真实躯干可能还在跟随。

| 操作 | 效果 |
|---|---|
| 鼠标右键拖动或方向键 | 转头、抬头和低头，躯干跟随水平朝向 |
| 按住 Alt 再观察 | 暂时只转动头和眼睛，松开回正 |
| WASD | 相对身体前进、左移、后退、右移。转身后 W 会朝画面下方走，不能穿过隔墙 |
| F3 | 切换精简面板和详细状态 |
| Tab（创造身份） | 切换到二维总览，用 WASD 平移地图。人物停止移动，地图视角不会改变人物认知 |

[生成](src/population.rs)使用五列带种子扰动的站位，便于复现可见和遮挡场景。玩家脚底固定从 (0, 0, 660) 厘米入场，面朝 −Z，视线略微朝下。NPC 仍随机生成外观和身体属性，暂时不会自行走动。人物和墙体都在三维空间中。行走只改变 X 和 Z。

[视线控制](src/vision.rs)在每个 WorldStep 先更新眼睛、头和身体的局部旋转，随后移动并观察。只有已入场的 Observer 能提交观察输入。暂停、错过当前 epoch、非有限或过大的转角会被拒绝。转向时断开连接会丢弃尚未完成的输入。所有人物独立接受视觉判定，包括离线人物。

[几何判定](src/vision/geometry.rs)按眼睛自身条件分别检测斜距、水平视角与俯仰范围，在每个朝向观察者的外表面做 3×3 采样。射线检测墙体、其他人物和对象自身遮挡。两眼的可见片合并，完全可见的九片合为一个面。场景、视点和视力不变时沿用上一步结果。视觉线索再经过认知判断、记忆与权限投影。

[共享几何](../base/src/scene.rs)用方块拼出头发、脸、衣服、手指区域和腿脚。普通玩家只收到相对双眼中点的表面片、颜色和主观印象，不接收目标姓名、真实编号、身体中心或内部组件。[像素渲染](../observer/src/view/pixel.rs)将厘米坐标投影到 320×180 画布，水平为 0.24X，向下为 0.115Z − 0.18Y，窗口尽量按整数倍最近邻放大。[人物绘制](../observer/src/view/pixel/actors.rs)用实际可见区域裁剪精灵，线索不足时只画局部色块。树木、花草和道路是背景装饰，不参与碰撞和视线判定。

Console 的 status 给出当前轮廓的粗略方向和距离。Touchpad 地图把 (X, −Z) 投影为平面，普通身份看到的青色圆点取自已见表面，短线表示相对眼高的偏移，不能按真实身份选择。创造模式仍可检查完整数据。

第一版为几何近似。固定眼高 1.6 米，瞳距 6.4 厘米，向上 45°、向下 55°，最远 24 米并随健康和视力降低。窗口只展示地图的一部分，窗口大小不会改变服务器计算的视野。极窄缝隙可能漏采，局部遮挡边缘可能有缺口。墙体是共享静态场景，未加入人物之间的碰撞、动态光照、逐指运动或视野外预测。模拟与网络开销会随人数和可见表面增加，目前按六人场景验证。

### 试一次暂停入场

在 Console 输入 `connect` 和 `pause`，然后去 Observer 按 Enter。Console 的 `status` 应显示等待恢复。输入 `speed 0.37`，世界保持暂停。输入 `resume`，等下一次同步，再用 `list` 和 `peek River` 查看人物。若未指定名称，请用 `list` 显示的实际姓名。默认世界现在有 5 名 NPC 与 1 名玩家人物，普通玩家能看到眼前的局部外观，只有自己的人物可按名字查询。

| 端 | 操作 |
|---|---|
| [Observer](../observer/src/main.rs) | Enter 申请入场，WASD 移动，P 暂停或恢复，1 / 2 / 3 设置 0.5× / 1× / 2×，F2 申请配对码，断线后 R 重新连接 |
| [Console](../console/src/command.rs) | `connect`、`status`、`list`、`peek "River Song" --full`、`pause`、`resume`、`speed 1.25`、`pair`、`devices`、`revoke 1`、`disconnect`、`exit`。输入 `help` 查看地址格式 |
| [Touchpad](../touchpad/src/dashboard.rs) | Reconnect 重连，Pair again 换用新配对码，Pause / Run 暂停或恢复，½× 与 2× 按当前设定倍率减半或翻倍。Fit all 调整视野 |

Observer 可省略人物选项，届时由服务端随机选择。当前只开放人类。姓名 1–32 个字符，不接受首尾空白、控制字符和双引号。发色可用 black、brown、blonde、red、gray，发长可用整数 0–1000 毫米。姓名允许重复，`peek` 按名称匹配，可返回多条。连接用户名仅用于标识连接，不决定角色和权限。

## 配置与凭证

[配置解析](src/config.rs)仅在启动时运行。必须有 `[world]`。默认 `mode = "single"`、初始 5 名 NPC、64 Hz、1×、不暂停、最多 16 条连接。模板固定种子 123456，删去 seed 行将使用随机种子，日志会打印本次种子。保持同版本、种子、配置和生成次序即可复现。重启会重建世界，停机时间不补算。

- `network.bind` 默认为 `127.0.0.1`，原生 UDP 使用 5000，WebTransport 使用 UDP 5001。启用的端口必须非零且互异。选择通配监听地址时需额外指定同一地址族、客户端可达的 `network.advertise_ip`。直接绑定具体 IP 时省略该字段即可。
- 缺配置、解析失败、端口占用、没有启用传输、启用了 WebTransport 却缺少 PEM 证书或私钥，都会导致启动失败。网络绑定先于身份初始化。运行中断线按会话离开处理，不关闭世界。
- `config/players.toml` 保存玩家编号、原生公钥、设备编号和凭证摘要。开发时先停服，把该文件中的 `creator = false` 改成 `true`，重启后该玩家所有端共享创造权限。恢复普通身份同样需要停服修改和重启。
- `config/client.toml` 保存原生连接地址、同一个玩家编号、各客户端对应的密钥路径。首次初始化后修改 IP 或 UDP 端口时同步修改其中的 `address`。修改地址或密钥后重启 Observer。Console 下次 connect 会重新读取。
- `config/observer.pk8` 与 `config/console.pk8` 是各自的私钥。单独备份整套身份文件，限制本机读权限。服务端已有玩家记录时不会重新发放密钥。缺文件或不匹配时恢复同批备份。首次创建中断、仅残留部分客户端文件时会拒绝覆盖。
- 默认使用一位玩家。三端同时在线是 3 条会话、1 名玩家。玩家身份、创造权限和配对记录跨重启保留。已创建人物只在本次 world 进程内保留，断线重连会自动验证并恢复关联。重启 world 后需要重新按 Enter。

**信任边界**　原生端使用 Ed25519 签署随机挑战，服务端校验协议和端的类别后才开启复制。Renet 原生 UDP 使用 Unsecure 模式，应用层身份验证不提供可信服务器认证和完整的链路保护。限本机、可信网络或受保护隧道使用。私钥依赖文件系统访问控制。不要向网页目录、日志或版本库写入密钥、设备凭证或配对码。

## 使用浏览器

1. 将自行管理的 PEM 证书和私钥路径填入 `[network.webtransport]`，设 `enabled = true` 并重启 world。保留 UDP 可让原生端申请首次配对码。仅 WebTransport 启动时，需已有配对设备才能直接登录。
2. 在仓库根目录用下方 Python 命令计算**单张叶证书**的 DER SHA-256 字节数组。按实际地址、端口和传输顺序调整参数。把输出保存为 `touchpad/connection.json`。双传输时索引为 1，仅 WebTransport 时为 0。换证后重新计算并重新发布网页。
3. 安装 WASM 目标和 Trunk 后，在 `touchpad` 目录运行 `trunk serve`，本机访问 `http://127.0.0.1:8080`。手机须能访问目标地址和端口，并通过受信任的 HTTPS 加载页面。浏览器需支持 WebTransport 的证书哈希校验，使用符合浏览器要求的短期证书，例如有效期 10 天的 ECDSA P-256 证书。
4. 用 Console 的 `pair` 或 Observer 的 F2 申请 8 位配对码，在浏览器提示框输入。新码取代旧码，按现实时间默认 300 秒失效，成功一次或累计 5 次失败后失效。暂停世界不影响倒计时。
5. 浏览器将凭证保存在当前站点的 localStorage，按服务地址区分。只在可信网页上使用。Console 的 `devices` 列出设备编号，`revoke 1` 撤销指定设备并请求断开其会话。撤销后选择 Pair again，输入新码。重新配对产生新设备编号，旧凭证需另行撤销。

```powershell
python -c "import hashlib,json,ssl,pathlib; der=ssl.PEM_cert_to_DER_cert(pathlib.Path('config/certs/server.crt').read_text()); print(json.dumps(dict(address='127.0.0.1:5001',certificate_hash=list(hashlib.sha256(der).digest()),socket_index=1,protocol_version=12)))"
```

world 不写网页配置或证书。Trunk 会把 connection.json 作为静态资源发布，其中只能包含公开连接信息。地址必须是带端口的 IP。

## 从代码追踪一次操作

[入口](src/main.rs)加载配置、安装协议并绑定网络。[NetworkPlugin](src/network.rs) 在 PreStartup 安装传输资源。[SessionPlugin](src/session.rs) 创建独立的 Player 实体，并把每条已验证的连接指向同一个 PlayerId。[凭证存储](src/credentials.rs)与[访问规则](src/permissions.rs)独立。

[PopulationPlugin](src/population.rs) 通过[生成器](src/generation.rs)创建 NPC。只接受来自已验证 Observer 的入场申请。暂停时每个玩家最多挂起一份，所有端都离开时取消，尚有一端则继续等待。恢复后先处理入场再推进模拟。玩家人物与 NPC 共用 Human 组件，另附 PlayerCharacter 和 MoveIntent。ObjectId 在本世界内递增分配。

[SimulationPlugin](src/simulation.rs) 用真实时间乘以倍率和频率，累积应执行的 WorldStep 步数，保留小数余量。每步距离为 300 / tick_rate，64 Hz 下每步 4.6875 单位。每轮在完成一步后检查 4 毫秒预算，过载时舍弃剩余整数步，实际倍率按约半秒的采样窗口统计。倍率允许任意有限正数。暂停期间网络、授权查询、配对、调速和入场申请继续，移动输入丢弃。恢复后递增 epoch 并清空临时意图，客户端按当前按键重新上报。

[SyncPlugin](src/sync.rs) 在发送前更新视图。普通端收到 [PlayerView](../base/src/protocol.rs)，包括当前可见的表面、主观判断与感受，位置是相对出生点按 10 单位取整的移动反馈。创造端另收世界概览、世界时间和已注册的原始人物组件，可用 `peek NAME --full` 检查。Decision 等内部状态仍留在服务端。新增复制实体时必须明确 Audience，防止未经筛选的组件进入普通客户端。

当前尚未实现多人房主、存档、多周目、独立意识、心灵控制、道具测量、自动生理和自主决策。

## 人物组件与 Bundle

[Human](../base/src/organism/mod.rs) 只生成一个人物实体。[Body](../base/src/organism/body.rs) 将身体部分组织成嵌套 Bundle。创建前可用 `human.body.head.eyes.left.acuity` 赋值。创建后用 `Query<&LeftEye>` 或 `entity.get::<LeftEye>()` 直接读左眼。整组移除仍可以用 `entity.remove::<Torso>()`。

| 组装层 | 实际挂在人物实体上的组件 |
|---|---|
| [Head](../base/src/organism/body/head.rs) | Face、LeftEye、RightEye、LeftEar、RightEar、Nose、Mouth、Hair |
| [Torso](../base/src/organism/body/torso.rs) | Heart、LeftLung、RightLung、Stomach、Liver、LeftKidney、RightKidney、Intestines |
| [Hands](../base/src/organism/body/hands.rs) 与 [Feet](../base/src/organism/body/feet.rs) | LeftHand、RightHand、LeftFoot、RightFoot |
| [三维旋转](../base/src/organism/body/pose.rs) | BodyPose、HeadPose、LeftEyePose、RightEyePose |

同一实体每种组件只能出现一次。[paired_organs!](../base/src/organism/body.rs) 为左右两侧生成独立类型，例如 LeftEye 和 RightEye 复用 Eye 的字段与初值。它们可以单独查询、变更、移除和复制。Eyes、Ears、Lungs、Kidneys、Hands、Feet 是成对组装的 Bundle。

```rust
use base::organism::{HeadPose, LeftEye, LeftEyePose};
use bevy::prelude::*;

fn inspect_left_eye(eyes: Query<(&LeftEye, &HeadPose, &LeftEyePose), Changed<LeftEyePose>>) {
    for (eye, head, gaze) in &eyes {
        let relative_to_body = head.rotation * gaze.rotation;
        debug!("acuity {}, direction {:?}", eye.acuity, relative_to_body * Vec3::NEG_Z);
    }
}
```

身体、头部、左右眼分别保存相对世界、身体、头部的旋转。Bundle 默认使用单位四元数，入场时设置初始朝向。用 `HeadPose::eye_rotations` 计算两眼的世界朝向。创造模式下 `peek NAME --full` 可检查各个器官和四元数，缺失的单项显示为 `--`。普通身份仍受个人视图限制。世界位置使用三维 PersonPosition，观察和移动均由服务端模拟。

## 四脑与主观置信度

[Brain](../base/src/organism/brain.rs) 将行为脑、感知脑、认知脑和决策脑组装到每个人物。新加入的 [CognitiveBrain](../base/src/organism/brain/cognitive_brain.rs) 含七个服务端私有组件。

| 组件 | 职责 |
|---|---|
| Recognition | 人物当前的局部体验及辨认线索，使用该人物自己的观察编号 |
| Knowledge | 此人已知的线索、候选称呼、知识来源和关联强度 |
| Reasoning | 此次观察的备选解释及依据，保留有冲突的解释 |
| Beliefs | 当下判断、形成时间，以及最近 32 段判断变化的调试历史 |
| Learning | 等待本步处理的一次性亲身经历 |
| EmotionalMemory | 与某种感知线索关联的恐惧强度 |
| Recall | 当前被唤起的主观回忆、相关知识与感受 |

[reason](src/cognition.rs) 在 WorldStep 内处理输入发生变化的人物。当前按线索的清晰程度乘以既有认知的关联强度计算分数，同一解释取最强依据。先尝试辨认具体对象，再退回种类、基础刺激。同一层的两个候选分差小于 15 或最高分低于 40 时退回下一层。所有层都不可靠时只描述局部，达到 40 出现猜测，达到 85 直接使用主观称呼。数值均为暂定游戏参数。即使得到满分也可能认错。重复渲染不增加分数，改变结论不会改写当时的判断。

[view](src/sync.rs) 只将当前体验投影为 [Impression](../base/src/protocol.rs)，通过三端共用的 PlayerView.status 呈现。人物认知组件不参与原始复制。内部体验可以脱离真实实体存在，玩家端不会收到真伪标志。高置信度本身不会生成幻视。

### 新人物的知识与经历

[Knowledge::default](../base/src/organism/brain/cognitive_brain/knowledge.rs) 为每个人物单独构造相同的基础知识，不消耗世界随机数。NPC 和玩家人物都由 [Generator::generate](src/generation.rs) 调用 Human::new。入场时 Recognition、Reasoning、Beliefs 和个人 Memory 仍为空。认识苹果，不代表记得吃过苹果。

| KnowledgeSource | 来源 | 创建时的内容 |
|---|---|---|
| Innate | 先天认知 | 亮、暗、运动、快速逼近可能有危险 |
| Initial | 初始知识 | 人、手、苹果、戒指、石头、树、火、水的外观特征和基础词义 |
| Experience | 亲身经历 | 空，后续可写入亲自观察到的关联 |
| Teaching | 他人传授 | 空，后续可单独撤回某种说法 |
| Inference | 自主推理 | 空，推测需要明确写入，避免每步用旧判断强化自己 |
| SpecialAbility | 特殊能力 | 空，预留给读取记忆、跨周目知识等玩法 |

调用 `knowledge.learn(cue, label, source, strength)` 可以更新同一来源的强度，`knowledge.withdraw(&cue, label, source)` 只撤回该来源。不同来源支持同一判断时取最强依据。每个人物独立维护这些关联。知识、来源和强度保留在服务端。

例如 `Cue::Pattern(Pattern::RoundFruitWithStem)` 表示带柄的圆形果实。默认关联到 apple 的强度是 90，线索清晰度为 60 时得分 54，人物会产生猜测。看到清晰线索时得分为 90，可以直接称其为苹果，仍可能认错。

语言理解、从任意文本自动提取知识、能力解锁、极端状态触发和画面或声音变化尚未接入。以下测试用构造的线索验证人物初始知识、不同判断、暂停、改判和无实体体验。

```powershell
cargo test --locked -p world --bin world cognition::tests
cargo test --locked -p base subjective_messages
cargo test --locked -p base knowledge::tests
cargo test --locked -p world --bin world generation::tests
```

### 记忆、知识和情绪的独立演化

[世界步](src/simulation.rs)的顺序为转向 → 移动 → 视觉采样 → 整点遗忘 → 消费新经历 → 辨认与保存旧判断 → 唤起回忆。[记忆系统](src/cognition/memory.rs)处理所有人物，暂停期间不会消耗经历或更新记忆。调速影响世界步推进速度，断线与客户端帧率不参与结算。

- 当判断发生变化或感知消失时，[reason](src/cognition.rs) 把上一世界步的主观印象写到 [Memory](../base/src/organism/brain/perceptive_brain.rs)。可记住一次误认、疑问或幻视，无须填写真实对象编号。普通观察不会自动产生因果知识。Beliefs.history 仅供服务端调试，回想不从这里找已经遗忘的经过。
- 真正的经历由服务端交互系统向人物的 Learning 写入一次 Experience。它可以同时留下经过、可能的后果和条件反应。只有明确的后果才进入知识，恐惧可以单独存在。相同线索重现时，Recall 汇总仍可回忆的经过、相关后果和当前恐惧，不写回 Learning。
- 普通端通过 [PlayerView](../base/src/protocol.rs) 看到人物想起的文字及分级感受。不会收到知识库、刺激来源、真实目标或内部强度。创造身份可通过 Console 的 `peek NAME --full` 查看仍在 Memory 中的条目。
- 首版按世界时整点为已满一小时的经历减 5 分，归零或超过容量后移除。每日知识与恐惧单独结算。即时反应取决于线索清晰度。详细时间规则见 [Knowledge](../base/src/organism/brain/cognitive_brain/knowledge.rs) 和 [fade、learn、recall](src/cognition/memory.rs)。

下面的测试在 1 Hz 与 64 Hz 两个世界中注入同一个事件，跳至每个整点运行实际调度。先能回想在门口被狗咬的经过，再只知道狗可能咬人，撤回这条知识后仍会害怕。当前没有狗、咬伤玩法或完整情绪模拟，真实游玩不会自动出现这个示例。

```powershell
cargo test --locked -p world --bin world episode_lesson_and_fear
cargo test --locked -p world --bin world inference_tracks
cargo test --locked -p base decay_and_deliberate
```

## 回归验证

```powershell
cargo fmt --all -- --check
cargo test --locked --workspace
cargo build --locked -p world -p observer -p console
cargo build --locked -p touchpad --target wasm32-unknown-unknown
```

[回环测试](tests/loopback.rs) 使用独立临时目录、真实 world 子进程和无窗口客户端。它覆盖启动失败、同一玩家多端入场、权限、暂停、旧输入、断线与重启。浏览器配对界面、真实键盘、HUD 和移动设备布局仍需在各自环境中交互验证。
