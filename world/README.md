# world · 协议 8 单人开发指南

从仓库根目录启动。四个程序和共享库须使用同一版本。协议 7 的命令行启动、连接后领取预设角色、自动生成浏览器证书和网页配置等流程已停用。

## 在本机开始

1. 检查 `config/world.toml`。已有本地配置时直接使用。新克隆可运行以下 PowerShell 命令，从[模板](../config/world.example.toml)创建仅开启本机 UDP 的配置。模板本身默认同时启用 UDP 与 WebTransport，后者需要自备证书。
2. 先启动 world，等日志出现 `ready`。第一次启动会创建玩家身份和客户端配置。
3. 另开终端启动 Observer。看到 `Not entered` 时按 **Enter**。也可以先接入 Console，暂停后申请入场，观察恢复时的变化。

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

### 试一次暂停入场

在 Console 输入 `connect` 和 `pause`，然后去 Observer 按 Enter。Console 的 `status` 应显示等待恢复。输入 `speed 0.37`，世界保持暂停。输入 `resume`，等下一次同步，再用 `list` 和 `peek River` 查看人物。若未指定名称，请用 `list` 显示的实际姓名。默认世界现在有 5 名 NPC 与 1 名玩家人物，普通玩家只能看到自己。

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
python -c "import hashlib,json,ssl,pathlib; der=ssl.PEM_cert_to_DER_cert(pathlib.Path('config/certs/server.crt').read_text()); print(json.dumps(dict(address='127.0.0.1:5001',certificate_hash=list(hashlib.sha256(der).digest()),socket_index=1,protocol_version=8)))"
```

world 不写网页配置或证书。Trunk 会把 connection.json 作为静态资源发布，其中只能包含公开连接信息。地址必须是带端口的 IP。

## 从代码追踪一次操作

[入口](src/main.rs)加载配置、安装协议并绑定网络。[NetworkPlugin](src/network.rs) 在 PreStartup 安装传输资源。[SessionPlugin](src/session.rs) 创建独立的 Player 实体，并把每条已验证的连接指向同一个 PlayerId。[凭证存储](src/credentials.rs)与[访问规则](src/permissions.rs)独立。

[PopulationPlugin](src/population.rs) 通过[生成器](src/generation.rs)创建 NPC。只接受来自已验证 Observer 的入场申请。暂停时每个玩家最多挂起一份，所有端都离开时取消，尚有一端则继续等待。恢复后先处理入场再推进模拟。玩家人物与 NPC 共用 Human 组件，另附 PlayerCharacter 和 MoveIntent。ObjectId 在本世界内递增分配。

[SimulationPlugin](src/simulation.rs) 用真实时间乘以倍率和频率，累积应执行的 WorldStep 步数，保留小数余量。每步距离为 300 / tick_rate，64 Hz 下每步 4.6875 单位。每轮在完成一步后检查 4 毫秒预算，过载时舍弃剩余整数步，实际倍率按约半秒的采样窗口统计。倍率允许任意有限正数。暂停期间网络、授权查询、配对、调速和入场申请继续，移动输入丢弃。恢复后递增 epoch 并清空临时意图，客户端按当前按键重新上报。

[SyncPlugin](src/sync.rs) 在发送前更新视图。普通端收到 [PlayerView](../base/src/protocol.rs)，其中的感受来自 Interoception 分级，位置是相对出生点按 10 单位取整的移动反馈。创造端另收世界概览、世界时间和已注册的原始人物组件，可用 `peek NAME --full` 检查。Decision 等内部状态仍留在服务端。新增复制实体时必须明确 Audience，防止未经筛选的组件进入普通客户端。

当前尚未实现多人房主、存档、多周目、独立意识、心灵控制、道具测量及记忆演化、自动生理和自主决策。

## 回归验证

```powershell
cargo fmt --all -- --check
cargo test --locked --workspace
cargo build --locked -p world -p observer -p console
cargo build --locked -p touchpad --target wasm32-unknown-unknown
```

[回环测试](tests/loopback.rs) 使用独立临时目录、真实 world 子进程和无窗口客户端。它覆盖启动失败、同一玩家多端入场、权限、暂停、旧输入、断线与重启。浏览器配对界面、真实键盘、HUD 和移动设备布局仍需在各自环境中交互验证。
