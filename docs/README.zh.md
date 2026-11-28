# ronf

dotfiles 同步管理器：在 `ronf.toml` 里写好「仓库路径 → 系统位置」，`ronf sync` 把它们链接（或复制）过去。系统里已有同名文件或目录时，首次同步先把它备份起来，不会直接覆盖。

英文版见 [README.md](../README.md)。

## 安装

预编译二进制在 [releases](https://github.com/hmeqo/ronf/releases/latest) 页面。下载 `ronf-<version>-x86_64-unknown-linux-gnu` 后放进 `PATH`，`SHA256SUMS` 是它的校验和。

支持平台：`x86_64-unknown-linux-gnu`，glibc 2.17 及以上。

从源码安装：

```bash
cargo install --git https://github.com/hmeqo/ronf.git      # 安装 ronf 可执行文件
```

在克隆下来的仓库里，也可以 `cargo install --path crates/ronf` 安装，或 `cargo build --release -p ronf` 只构建到 `target/release/ronf`。

需要带 glibc 2.17 基线的打包产物时用 `./build.sh`（需要 `zig` 和 `cargo-zigbuild`），产物在 `dist/`。

除 `init` 外的写命令和交互界面会持有 `.ronf/lock` 咨询锁，第二个实例直接失败，避免并发写坏 state。

仓库在 `rust-toolchain.toml` 里固定 nightly：rustfmt 配置需要它，代码本身 stable 也能编译。

## 使用

```bash
ronf                    # 无参数：进入交互界面
ronf install myapp      # 安装一个 mod
ronf sync               # 让改动生效
ronf uninstall myapp    # 卸载并还原备份
```

`ronf list` / `ronf info <mod>` 看当前状态，`ronf <命令> --help` 看具体参数。`ronf sync --plan` 只打印计划不执行；任一 entry 失败时命令退出码为 1。

## 配置

两种方式：直接编辑 `ronf.toml`，或用下面的命令。

### ronf.toml

`ronf.toml` 说明哪些文件放到哪里：

- 一个 mod 是一组文件或目录，`entries` 里每条写明仓库里的 `source` 和系统里的 `target`
- `mode` 可选：默认 `symlink`（链接文件或整个目录），也可以设成 `copy`（复制文件，或镜像整棵目录树，删除源里已不存在的目标项）
- mod 可以拆成若干 opt，每个 opt 单独安装/卸载；没有 opt 的 mod 整体安装
- profile 是给一组 mod 起的名字，方便一次切换整套
- `source` 相对仓库，`target` 里可以用 `~` 和 `$VAR`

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

### 命令

```bash
ronf init               # 创建 ronf.toml 与 .ronf/
ronf map -n myapp data/myapp.toml ~/.config/myapp/config.toml   # 登记一条「仓库路径 → 系统位置」
ronf add -n myapp data/myapp.toml ~/.config/myapp/config.toml   # 把系统里已有的路径收进仓库，声明、启用并同步
ronf remove myapp       # 卸载文件、还原备份并删除 mod 声明
```

