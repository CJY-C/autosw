# AutoSW · 魔灵召唤装备分析助手

面向 Windows x64 Steam 玩家，使用简体中文界面。本工具独立开发，只读取本地 SWEX 账号快照。无需 SWOP、游戏密码或云端服务。它不会操作游戏、执行强化或出售装备。

## 快速上手

1. 安装 Windows 构建生成的 NSIS 安装包，打开 AutoSW。用「导入 JSON」选择 [演示账号](examples/demo.json)，也可以直接把文件拖进窗口。默认中档应看到 6 枚符文、2 件神器。
2. 将 [SWEX](https://github.com/Xzandro/sw-exporter/releases) 的 Profile Export 完整账号 JSON 导入。也可以点击「选择目录」，指定只放账号导出文件的目录。软件启动时会恢复监控。监控只覆盖目录第一层，不会主动让 SWEX 重新导出。
3. 在左上角选择账号。点击装备查看原始副属性、研磨、转换、评分明细和建议依据。「标记」用于本地筛选，与游戏锁定状态分开。CSV 优先导出筛选范围内已勾选的装备，未勾选时导出全部筛选结果。
4. 在「规则配置」调整参数并保存，当前账号会重新评分。离开页面前请保存编辑。历史记录展示相邻两次导入间新增、消失、变化的装备 ID。手动导入旧文件会将其视为最新快照。

监控会先按修改时间读取目录中的 JSON，等待文件稳定至少 800 毫秒。单文件上限 128 MB。损坏的 JSON、缺少必要列表的导出或空仓库不会取代上一次成功快照。相邻两份账号和装备内容完全相同时不新增记录。SQLite 文件保存在 Tauri 应用数据目录的 `local.autosw.desktop/autosw.sqlite`，包含账号标识、装备快照、规则、标记与监控路径。数据未加密。请勿提交个人账号文件和数据库。

## 评分与边界

评分参考 [AutoSW 仓库清理说明](https://autosw.net/仓库清理功能详解/)。每项副属性按「（基础值 + 研磨值）÷ 单次平均强化值 × 权重」累加。主属性和固有属性不计分。符文速度默认 1.5 倍，神器按体力、攻击、防御附伤及技能 1 至 3 的暴伤、治疗、命中默认 1.2 倍。参数可修改，权重填 0 可忽略该项。

| 档位 | 宽松 | 较宽松 | 标准 | 严格 | 极严格 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 符文 | 3 | 4 | 5 | 6 | 6.5 |
| 神器 | 5 | 6 | 6.5 | 7 | 7.5 |

- 先保护已装备、RTA 使用、已标记或锁定、已转换的装备。未知属性、保护状态缺失、非六星符文和未满级神器列入复核。部分导出不含神器锁定列表或单件锁定字段，可能导致整批神器需要复核。仍可查看已识别属性的得分。
- 自定义规则从上到下首次匹配生效，每条内的条件同时满足。位置只针对符文，神器不适用强化规则。自定义出售会覆盖得分判断，请谨慎配置。
- 无匹配规则时，达到保留线即建议保留。未达到时，以剩余至 +12 的强化次数乘以可选词条的最高单次分值估算潜力。若仍可达标则建议强化至下一个 3 的倍数，否则建议出售。上限为乐观估计，未模拟随机概率、特定位置的全部限制或魔灵配装需求。
- 数据格式参考 [SWEX 映射](https://github.com/Xzandro/sw-exporter/blob/master/app/mapping.js) 和 [社区解析实现](https://github.com/tototriou/sw-blacksmith/blob/4035fc7569edbd94d6d31c0fb19b41c4f7dcd203/src/lib/importAccount.ts)。[神器数值范围](https://github.com/tototriou/sw-blacksmith/blob/4035fc7569edbd94d6d31c0fb19b41c4f7dcd203/src/lib/artifacts.ts) 和符文默认均值为参考参数。算法不保证与付费工具相同。首次使用请对照游戏核对数量、词条和保护状态。

## 开发和打包

Windows 开发需要 Node.js 24、稳定版 Rust MSVC、Visual Studio C++ 桌面开发工具与 WebView2。仓库根目录运行以下命令。

```sh
npm ci
npm run tauri -- dev
```

生成 Windows 安装包可运行 `npm run tauri -- build --bundles nsis`。产物在 `src-tauri/target/release/bundle/nsis/`。GitHub Actions 的 Windows desktop 工作流会构建并归档未签名安装包和演示 JSON。工作流不发布版本。

NixOS x86_64 开发可先运行 `nix develop`。前端需要 Tauri 桌面环境提供本地接口，单独启动 Vite 无法导入数据。

```sh
npm ci
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features
cargo check --locked --manifest-path src-tauri/Cargo.toml --features custom-protocol
```

Windows 验收时先导入演示 JSON，再选择一个空目录，复制演示文件，修改装备等级并重新保存，确认历史只增加一次。写入截断文件后应提示错误且保留原数据。重启后检查监控、规则与标记，再使用本人的真实导出交叉核对。无需将原始账号文件上传到仓库。
