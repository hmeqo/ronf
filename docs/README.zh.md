# ronf

[English](../README.md)

用一个 `ronf.toml` 把 dotfiles 仓库里的文件放到系统位置。`ronf sync` 建立链接或复制，首次同步会备份已有目标，并把结果写进 `.ronf/state.toml`，卸载时据此还原。

## 安装

x86_64 Linux，glibc 2.17 及以上。从 Releases 下载 `ronf-<version>-x86_64-unknown-linux-gnu`，放进 `PATH`；`SHA256SUMS` 是校验和。

从源码安装：

```bash
cargo install --git https://github.com/hmeqo/ronf.git
```

## 快速开始

```bash
ronf init
$EDITOR ronf.toml
ronf sync
```

不带参数运行 `ronf` 进入交互界面；`ronf sync --plan` 只预览计划，不写文件。

## 命令

| 命令 | 作用 |
|---|---|
| `ronf` | 打开 TUI |
| `ronf init` | 创建 `ronf.toml` 和 `.ronf/` |
| `ronf map -n name source target` | 登记仓库里已有的路径 |
| `ronf add -n name source target` | 把系统路径移进仓库，声明、启用并同步 |
| `ronf install <mod\|mod.opt>` | 启用并执行 |
| `ronf uninstall <mod\|mod.opt>` | 停用并还原备份 |
| `ronf sync [--plan]` | 执行待生效的改动 |
| `ronf list`、`ronf info <mod>` | 查看当前状态 |
| `ronf remove <mod\|mod.opt>` | 卸载并删除声明 |
| `ronf profile add\|remove\|apply\|list` | 管理 profile |

任一 entry 失败时，`sync`、`install`、`uninstall`、`remove`、`profile apply` 退出码为 1。

## 配置

`ronf.toml` 必须位于当前目录。

- mod 是一组文件或目录；每个 `entries` 项写明仓库里的 `source` 和系统里的 `target`。
- `mode` 可选：默认 `symlink`，也可以设成 `copy`（复制文件或镜像目录树，删除源里不存在的目标项）。
- opt 是 mod 里可单独安装/卸载的部分；没有 opt 的 mod 整体安装。
- profile 给一组 mod 起名，方便一次切换。
- `source` 相对仓库；`target` 支持 `~` 和 `$VAR`。

```toml
[mod.myapp]
entries = [
  { source = "data/myapp/app.toml", target = "~/.config/myapp/app.toml" },
]
docs = { packages = ["myapp"], notes = ["restart myapp to apply"] }

[mod.kde.opt.base]
entries = [
  { source = "data/kde/kdeglobals", target = "~/.kde/kdeglobals" },
]

[mod.kde.opt.yakuake]
mode = "copy"
entries = [
  { source = "data/kde/yakuakerc", target = "~/.kde/yakuakerc" },
]

[profile.desktop]
mods = ["myapp", "kde"]
```

## 行为

- 首次同步把已有的真实文件或目录备份到 `.ronf/backup/`；后续同步原地更新目标。
- `.ronf/state.toml` 由程序写入；`uninstall` 和 `remove` 据此还原备份。
- 除 `init` 外的写命令和 TUI 会持有 `.ronf/lock`，第二个实例直接失败。
- `sync --plan` 和 `list` 不写 state。

## 开发

```bash
cargo test --workspace
playground/simulate.sh          # 手动端到端验证
./build.sh                      # 需要 zig 和 cargo-zigbuild；产物在 dist/
```

仓库为 rustfmt 固定 nightly；代码本身 stable 也能编译。
