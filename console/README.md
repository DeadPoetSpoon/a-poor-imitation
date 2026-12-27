# Console

纯字符 world 控制台，不创建窗口，不领取 Human，也不发送移动输入。

```sh
cargo run -p world
cargo run -p console
```

启动后处于离线状态。输入以下命令连接并检查人物：

```text
connect
peek 1
peek 1 --full
disconnect
connect alice@192.168.1.10:5000
peek 2
exit
```

## 命令

| 命令 | 行为 |
|---|---|
| `connect [用户名][@IP[:PORT]]` | 连接 world，默认 `spoon@127.0.0.1:5000` |
| `peek GENERAL_NAME` | 显示所有同名人物的身份、位置、移动状态、归属、生理指标和记忆用量 |
| `peek GENERAL_NAME --full` | 展开生理状态、行为脑、感知脑、记忆条目和四个躯体区域的同步详情 |
| `disconnect` | 断开连接并清除旧快照 |
| `help` | 显示语法和示例 |
| `exit` | 主动断开并退出；输入结束 EOF 也会退出 |

用户名、IP、端口可分别省略：`connect`、`connect alice`、
`connect @192.168.1.10`、`connect alice@192.168.1.10`、`connect alice@:5000`。
IPv6 使用方括号，例如 `connect spoon@[::1]:5000`。地址仅接受 IP，不解析域名。
用户名默认 `spoon`，允许 1–64 个 UTF-8 字节，不含空白、控制字符或 `@`。
相同用户名可以建立多个独立会话；用户名是会话标识，本次不提供密码认证。

`connect` 最多等待 10 秒，收到世界数据后返回。连接失败后可以重试；
已有连接时须先执行 `disconnect`，不会自动重连。

## peek 输出

`peek 1` 按名字编号 `GeneralName(1)` 查找，按 `HumanId` 排序。人物之间以空行分隔。
例如第一个人物尚未被领取时，概况如下。

```text
Human #1
  Name         1
  Kind         0
  Position     (-120.00, 0.00)
  Status       Idle
  Owner        Unassigned

  Life         Alive
  Awareness    Awake
  Breathing    12 breaths/min · 500 mL · Inhaling
  Heart rate   72 bpm
  Blood O₂     98%
  Memory       0 / 32
```

`peek 1 --full` 保留身份与状态，随后按 Physiology、Behavioral Brain、Perceptive Brain、
Head、Torso、Hands、Feet 展开。生命状态和意识分别显示在 `Life` 和 `Awareness`。
血压和血氧来自 `Circulation`，心率和每搏输出量来自 `Heart`。
眼、耳、肺、肾、手、脚按左、右两侧分行显示。耳朵记录灵敏度和频率范围。
`Hearing` 列出感知到的声音、来源、响度和关注状态，`Body senses` 列出饥饿、口渴等主观感受。
记忆按存储顺序显示目标人物、标签、强度和原始时间戳。
`Status` 取自 `HumanStatus.moving`，`Owner` 显示控制者的网络 ID 或 `Unassigned`。
WASD 目前更新位置和移动状态，`Locomotion` 独立显示组件中的方向和速度。

缺失的字段显示 `--`。已知字段使用 `base` 中的 `Display` 展示当前值与单位，省略上下限。
新增同步组件尚无专用格式时，详细模式会在 `[Other]` 下通过反射展示，
未注册反射时保留组件名和提示。

读取的是 console 持续接收的最新本地同步快照，不包含 world 私有的
`Decision`、`Owner`、`MoveIntent`，也不包含客户端内部组件。等待输入时同步仍会继续；
断线后不允许读取旧数据。后台状态消息在下一次命令或提示符刷新时输出，避免打断输入。

终端支持 ANSI 且 `TERM` 不是 `dumb` 时可输出彩色文字（Windows 自动尝试启用）；设置 `NO_COLOR`
或重定向输出时使用纯文本。普通标准输入不提供补全、历史记录或 shell 执行。

## 其他客户端

所有连接都携带用户名与客户端类型。observer 默认为 `spoon`，可使用：

```sh
cargo run -p observer -- --username alice
```

touchpad 使用 URL 参数，例如 `https://localhost:8080/?username=alice`。
只有 observer 会领取 Human，console 与 touchpad 均为只读会话。
协议版本为 7，world 与所有客户端需要一同重建。
