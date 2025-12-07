# Spec Formatter

一个用 Rust 编写的高性能 RPM spec 文件格式化和规范化工具。

## 功能特性

### 1. 自动格式化
- **统一头部**: 自动添加 SPDX 标准的文件头部
- **统一尾部**: 自动添加标准的 changelog 结尾
- **字段对齐**: 基于 `BuildSystem:` 字段自动对齐所有主要字段
- **自动添加 RemoteAsset**: 在 URL 和第一个 Source 之间自动插入 `#!RemoteAsset` 标记

### 2. 字符串替换
- 支持简单字符串替换
- 支持正则表达式替换
- 支持条件跳过（如跳过 Provides 行）
- 通过 YAML 配置文件定义规则

### 3. 行删除
- 自动删除匹配规则的行（如 `%ldconfig_scriptlets`）
- 支持正则表达式匹配

### 4. 固定替换
- Release 行固定替换为 `Release:        %autorelease`

## 安装

### 从源码编译

```bash
cd spec-formatter
cargo build --release
sudo cp target/release/spec-formatter /usr/local/bin/
```

### 安装配置文件

```bash
sudo mkdir -p /etc/spec-formatter
sudo cp config.yaml /etc/spec-formatter/
```

## 使用方法

在包含 spec 文件的目录中运行：

```bash
spec-formatter
```

工具会：
1. 自动查找当前目录下的所有 `.spec` 文件
2. 应用格式化和替换规则
3. 原地修改文件
4. 输出所有修改的详细信息

## 配置文件

配置文件搜索路径（按优先级）：
1. `./spec-formatter.yaml` （当前目录）
2. `./config.yaml` （当前目录）
3. `/etc/spec-formatter/config.yaml` （系统配置）

### 配置示例

```yaml
# 字符串替换规则
replacements:
  - pattern: "ninja-build"
    replace: "ninja"
    skip_lines: []
    
  - pattern: "qt6-qt([a-z]+)"
    replace: "qt6-$1"
    skip_lines: ["Provides:"]
    is_regex: true

# 删除规则
deletions:
  - pattern: "^%ldconfig_scriptlets"
    is_regex: true

# 固定替换规则
fixed_replacements:
  - pattern: "^Release:"
    replace: "Release:        %autorelease"
    is_regex: true

# 格式化配置
formatting:
  align_base: "BuildSystem:"
  base_spacing: 4
  build_option_spacing: 2
  align_fields:
    - "Name:"
    - "Version:"
    - "Release:"
  source_patch_align: true
```

## 集成到 Git Hooks

可以将此工具集成到 pre-commit hook 中，自动格式化提交的 spec 文件：

```bash
#!/usr/bin/env bash

# 运行 spec-formatter
if command -v spec-formatter > /dev/null; then
    echo "正在格式化 spec 文件..."
    if ! spec-formatter; then
        echo "spec-formatter 执行失败" 1>&2
        exit 1
    fi
    
    # 如果有修改，将修改后的文件添加到暂存区
    if git diff --name-only | grep -q '\.spec$'; then
        echo "重新添加修改后的 spec 文件..."
        git add *.spec 2>/dev/null || true
    fi
fi

# 继续执行其他 pre-commit 检查...
```

## 输出示例

```
正在处理文件: qt6-tools.spec
==================================================
删除行: %ldconfig_scriptlets gui
删除行: %ldconfig_scriptlets
原始行: BuildRequires: ninja-build
修改为: BuildRequires: ninja
---
原始行: BuildRequires: qt6-qtbase-devel >= %{version}
修改为: BuildRequires: qt6-base-devel >= %{version}
---
✓ 文件处理完成，共 5 处修改
==================================================
```

## 性能

- 处理 100 行的 spec 文件：< 10ms
- 处理 1000 行的 spec 文件：< 50ms

相比 bash 脚本版本，性能提升约 50-100 倍。

## 许可证

MulanPSL-2.0
