use chrono::Datelike;
use clap::Parser;
use colored::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

/// Spec file formatter
#[derive(Parser, Debug)]
#[command(name = "spec-formatter")]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Path to config file
    #[arg(short, long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// Spec files or directories to process
    #[arg(value_name = "PATHS")]
    targets: Vec<PathBuf>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Config {
    #[serde(default = "default_contributor")]
    contributor: String,
    replacements: Vec<Replacement>,
    deletions: Vec<Deletion>,
    fixed_replacements: Vec<FixedReplacement>,
    formatting: FormattingConfig,
}

fn default_contributor() -> String {
    "Unknown <unknown@example.com>".to_string()
}

#[derive(Debug, Deserialize, Serialize)]
struct Replacement {
    pattern: String,
    replace: String,
    skip_lines: Vec<String>,
    #[serde(default)]
    is_regex: bool,
    #[serde(default = "default_scope")]
    scope: String, // "dependencies", "files", "all"
}

// 一般主要是替换***-devel为pkgconfig(xxx)
fn default_scope() -> String {
    "dependencies".to_string()
}
// 正则匹配删除某行，或者非正则，包含字符串则删除某行
#[derive(Debug, Deserialize, Serialize)]
struct Deletion {
    pattern: String,
    #[serde(default)]
    is_regex: bool,
}

#[derive(Debug, Deserialize, Serialize)]
struct FixedReplacement {
    pattern: String,
    replace: String,
    #[serde(default)]
    is_regex: bool,
}

#[derive(Debug, Deserialize, Serialize)]
struct FormattingConfig {
    align_base: String,
    base_spacing: usize,
    build_option_spacing: usize,
    align_fields: Vec<String>,
    source_patch_align: bool,
}

const HEADER_TEMPLATE: &str = r#"# SPDX-FileCopyrightText: (C) {year} Institute of Software, Chinese Academy of Sciences (ISCAS)
# SPDX-FileCopyrightText: (C) {year} openRuyi Project Contributors
{contributors}
#
# SPDX-License-Identifier: MulanPSL-2.0
"#;

const FOOTER_TEMPLATE: &str = "%changelog
%autochangelog
";

fn main() {
    let cli = Cli::parse();

    let spec_files = if cli.targets.is_empty() {
        // 没有参数，处理当前目录下的所有 spec 文件
        find_spec_files_in_dir(&std::env::current_dir().expect("无法获取当前目录"))
    } else {
        // 有参数，处理指定的文件或目录
        let mut files = Vec::new();
        for target in &cli.targets {
            if !target.exists() {
                eprintln!("{}", format!("✗ 路径不存在: {}", target.display()).red());
                process::exit(1);
            }

            if target.is_file() {
                // 检查是否是 spec 文件
                if target.extension().and_then(|s| s.to_str()) == Some("spec") {
                    files.push(target.clone());
                } else {
                    eprintln!(
                        "{}",
                        format!("✗ 不是 spec 文件: {}", target.display()).red()
                    );
                    process::exit(1);
                }
            } else if target.is_dir() {
                // 递归查找目录下的所有 spec 文件
                files.extend(find_spec_files_recursive(target));
            }
        }
        files
    };

    if spec_files.is_empty() {
        println!("未找到 .spec 文件");
        process::exit(0);
    }

    // 加载配置文件（如果指定了配置路径则使用，否则自动搜索）
    let config = load_config(cli.config.as_deref());

    // 处理每个 spec 文件
    for spec_file in spec_files {
        println!("正在处理文件: {}", spec_file.display());
        println!("{}", "=".repeat(50));

        match process_spec_file(&spec_file, &config) {
            Ok(changes) => {
                if changes > 0 {
                    println!(
                        "{}",
                        format!("✓ 文件处理完成，共 {} 处修改", changes).green()
                    );
                } else {
                    println!("{}", "✓ 文件处理完成，无需修改".green());
                }
            }
            Err(e) => {
                eprintln!("{}", format!("✗ 处理失败: {}", e).red());
                process::exit(1);
            }
        }
        println!("{}", "=".repeat(50));
    }
}

fn find_spec_files_in_dir(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("spec") {
                files.push(path);
            }
        }
    }

    files
}

fn find_spec_files_recursive(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();

            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("spec") {
                files.push(path);
            } else if path.is_dir() {
                // 递归处理子目录
                files.extend(find_spec_files_recursive(&path));
            }
        }
    }

    files
}

// 优先使用命令行指定的配置文件，否则，就根据路径进行默认搜索
fn load_config(config_path: Option<&Path>) -> Config {
    // 如果指定了配置文件路径，直接使用
    if let Some(path) = config_path {
        if !path.exists() {
            eprintln!("{}", format!("✗ 配置文件不存在: {}", path.display()).red());
            process::exit(1);
        }
        let content =
            fs::read_to_string(path).expect(&format!("无法读取配置文件: {}", path.display()));
        return serde_yaml::from_str(&content)
            .expect(&format!("无法解析配置文件: {}", path.display()));
    }

    // 否则，按优先级搜索配置文件
    // 获取可执行文件所在目录
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()));

    // 配置文件搜索路径（按优先级）
    let mut config_paths = vec![];

    // 1. 可执行文件所在目录
    if let Some(dir) = exe_dir {
        config_paths.push(dir.join("spec-formatter.yaml"));
        config_paths.push(dir.join("config.yaml"));
    }

    // 2. 当前工作目录
    config_paths.push(Path::new("./spec-formatter.yaml").to_path_buf());
    config_paths.push(Path::new("./config.yaml").to_path_buf());

    // 3. 系统配置目录
    config_paths.push(Path::new("/etc/spec-formatter/config.yaml").to_path_buf());

    for path in config_paths {
        if path.exists() {
            let content =
                fs::read_to_string(&path).expect(&format!("无法读取配置文件: {}", path.display()));
            return serde_yaml::from_str(&content)
                .expect(&format!("无法解析配置文件: {}", path.display()));
        }
    }

    // 如果没有找到配置文件，使用默认配置
    eprintln!("{}", "警告: 未找到配置文件，使用默认配置".yellow());
    default_config()
}

fn default_config() -> Config {
    Config {
        contributor: default_contributor(),
        replacements: vec![],
        deletions: vec![],
        fixed_replacements: vec![],
        formatting: FormattingConfig {
            align_base: "BuildSystem:".to_string(),
            base_spacing: 4,
            build_option_spacing: 2,
            align_fields: vec![
                "Name:".to_string(),
                "Version:".to_string(),
                "Release:".to_string(),
            ],
            source_patch_align: true,
        },
    }
}

fn process_spec_file(path: &Path, config: &Config) -> Result<usize, String> {
    let content = fs::read_to_string(path).map_err(|e| format!("读取文件失败: {}", e))?;

    let lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();

    // 1. 检测是否已有 SPDX header
    let has_existing_header = has_spdx_header(&lines);
    let existing_header = if has_existing_header {
        extract_existing_header(&lines)
    } else {
        String::new()
    };

    // 1.1 提取或生成 contributor 信息
    let mut contributor = if has_existing_header {
        // 已有 header，提取 contributor（不用于 header，仅用于后续 scope="all" 替换）
        extract_contributor(&lines, &config.contributor)
    } else {
        // 无 header，使用配置的 contributor
        format!("# SPDX-FileContributor: {}", config.contributor)
    };

    // 1.2 对 contributor 应用 scope="all" 的替换规则
    for replacement in &config.replacements {
        if replacement.scope == "all" {
            if replacement.is_regex {
                if let Ok(re) = Regex::new(&replacement.pattern) {
                    contributor = re
                        .replace_all(&contributor, &replacement.replace)
                        .to_string();
                }
            } else {
                contributor = contributor.replace(&replacement.pattern, &replacement.replace);
            }
        }
    }

    // 2. 提取主体内容（去除头部和尾部）
    let body_lines = extract_body(&lines);

    // 2.1 提取 Name 字段值（用于 %files 区段内容中的 %{name} 展开）
    let package_name = extract_package_name(&body_lines);

    // 3. 全局应用删除规则（在分离区域之前）
    let (body_lines, deletion_count) = apply_deletions(body_lines, &config.deletions);

    // 4. 分离头部定义区和脚本/文件区
    let (header_section, script_section) = split_header_and_scripts(body_lines);

    // 5. 只对头部区进行格式化处理
    // 5.1 替换所有Tab为4个空格
    let header_section: Vec<String> = header_section
        .iter()
        .map(|line| line.replace('\t', "    "))
        .collect();

    // 5.2 添加 RemoteAsset 标记（在 URL 和第一个 Source 之间）
    let header_section = ensure_remote_asset(header_section);

    // 5.3 格式化
    let header_section = format_lines(header_section, &config.formatting);

    // 5.4 在 %description 前添加空行
    let header_section = ensure_blank_before_description(header_section);

    // 5.5 应用固定替换
    let (header_section, fixed_count) =
        apply_fixed_replacements(header_section, &config.fixed_replacements);

    // 5.6 拆分多依赖行（BuildRequires）
    let header_section = split_multi_dependency_lines(header_section);

    // 5.7 应用字符串替换到头部区（scope="dependencies" 或 "all"）
    let (header_section, header_replace_count) =
        apply_replacements_by_scope(header_section, &config.replacements, "header", None);

    // 6. 对脚本区应用替换（scope="files" 或 "all"）
    let (script_section, script_replace_count) = apply_replacements_by_scope(
        script_section,
        &config.replacements,
        "script",
        Some(&package_name),
    );

    // 7. 合并头部区和脚本区
    let mut final_lines = header_section;
    final_lines.extend(script_section);

    // 移除末尾的空行
    while let Some(last) = final_lines.last() {
        if last.trim().is_empty() {
            final_lines.pop();
        } else {
            break;
        }
    }

    // 8. 组装最终内容
    let mut final_content = String::new();

    // 添加头部
    if has_existing_header {
        // 保留原有的完整 header
        final_content.push_str(&existing_header);
        if !existing_header.ends_with('\n') {
            final_content.push('\n');
        }
    } else {
        // 生成新 header，使用当前年份
        let current_year = chrono::Local::now().year();
        let header = HEADER_TEMPLATE
            .replace("{year}", &current_year.to_string())
            .replace("{contributors}", &contributor);
        final_content.push_str(&header);
    }
    final_content.push('\n');

    // 添加主体
    for line in final_lines {
        final_content.push_str(&line);
        final_content.push('\n');
    }

    // 添加尾部（%changelog 前固定一个空行）
    final_content.push('\n');
    final_content.push_str(FOOTER_TEMPLATE);

    // 写回文件
    fs::write(path, final_content).map_err(|e| format!("写入文件失败: {}", e))?;

    Ok(deletion_count + fixed_count + header_replace_count + script_replace_count)
}

// 检测文件是否已有 SPDX header
fn has_spdx_header(lines: &[String]) -> bool {
    for line in lines.iter().take(10) {
        let trimmed = line.trim();
        if trimmed.starts_with("# SPDX-FileCopyrightText:")
            || trimmed.starts_with("# SPDX-License-Identifier:")
        {
            return true;
        }
        // 如果遇到非注释行（不是空行也不是#开头），说明没有header
        if !trimmed.is_empty() && !trimmed.starts_with('#') {
            return false;
        }
    }
    false
}

// 提取已有的完整 SPDX header（包括所有SPDX相关行和空注释行）
fn extract_existing_header(lines: &[String]) -> String {
    let mut header_lines = Vec::new();

    for line in lines {
        let trimmed = line.trim();

        // SPDX 相关行或纯注释行
        if trimmed.starts_with("# SPDX-")
            || trimmed.starts_with("# SPDX-License-Identifier:")
            || (trimmed.starts_with('#') && trimmed.len() <= 2)
        {
            header_lines.push(line.clone());
        } else if !trimmed.is_empty() {
            // 遇到第一个非空非注释行，header结束
            break;
        }
    }

    header_lines.join("\n")
}

fn extract_contributor(lines: &[String], default_contributor: &str) -> String {
    let mut contributors = Vec::new();

    for line in lines {
        if line.contains("SPDX-FileContributor:") {
            if let Some(contributor) = line.split(':').nth(1) {
                let contrib = contributor.trim();
                if !contrib.is_empty() {
                    contributors.push(contrib.to_string());
                }
            }
        }
    }

    if contributors.is_empty() {
        format!("# SPDX-FileContributor: {}", default_contributor)
    } else {
        contributors
            .iter()
            .map(|c| format!("# SPDX-FileContributor: {}", c))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn extract_package_name(lines: &[String]) -> String {
    for line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with("Name:") {
            if let Some(name) = trimmed.strip_prefix("Name:") {
                return name.trim().to_string();
            }
        }
    }
    "".to_string()
}

fn extract_body(lines: &[String]) -> Vec<String> {
    let mut body = Vec::new();
    let mut in_header = true;

    for line in lines {
        let trimmed = line.trim();

        // 跳过 SPDX 头部
        if in_header {
            if trimmed.starts_with("# SPDX-")
                || trimmed.starts_with("# SPDX-License-Identifier:")
                || (trimmed.starts_with("#") && trimmed.len() <= 2)
            {
                continue;
            }
            // 遇到第一个非头部行，结束头部检测
            if !trimmed.is_empty() {
                in_header = false;
            }
        }

        // 遇到 %changelog 停止（不包含该行及之后的内容）
        if trimmed.starts_with("%changelog") {
            break;
        }

        // 添加到 body（如果已经过了头部）
        if !in_header {
            body.push(line.clone());
        }
    }

    body
}

// 分离头部定义区（需格式化）和脚本/文件区（不格式化）
// 头部区：从开始到最后一个 %description 的内容结束
// 脚本区：%prep、%build、%install、%check、%files 等及其内容
fn split_header_and_scripts(lines: Vec<String>) -> (Vec<String>, Vec<String>) {
    let mut header = Vec::new();
    let mut scripts = Vec::new();
    let mut last_description_end = None;

    // 找到最后一个 %description 后的第一个脚本区段
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("%prep")
            || trimmed.starts_with("%build")
            || trimmed.starts_with("%install")
            || trimmed.starts_with("%check")
            || trimmed.starts_with("%files")
        {
            last_description_end = Some(i);
            break;
        }
    }

    if let Some(split_index) = last_description_end {
        header = lines[..split_index].to_vec();
        scripts = lines[split_index..].to_vec();
    } else {
        // 如果没有脚本区，全部是头部
        header = lines;
    }

    (header, scripts)
}

fn ensure_blank_before_description(lines: Vec<String>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();

        // 如果是 %description 行，且前一行不是空行，添加空行
        if trimmed.starts_with("%description") && i > 0 {
            if let Some(prev_line) = result.last() {
                if !prev_line.trim().is_empty() {
                    result.push(String::new());
                }
            }
        }

        result.push(line.clone());
    }

    result
}

fn ensure_remote_asset(lines: Vec<String>) -> Vec<String> {
    let mut result = Vec::new();

    // 遍历所有行，检查每个 Source 是否需要添加 #!RemoteAsset
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        let trimmed = line.trim();

        // 检查是否是 Source 行
        if trimmed.starts_with("Source") {
            // 提取 Source 的值（冒号后面的内容）
            if let Some(colon_pos) = trimmed.find(':') {
                let value = trimmed[colon_pos + 1..].trim();

                // 检查值是否是 URL（以 http:// 或 https:// 开头）
                let is_url = value.starts_with("http://") || value.starts_with("https://");

                if is_url {
                    // 检查上一行是否已经是 #!RemoteAsset
                    let has_remote_asset = if i > 0 {
                        let prev_line = &lines[i - 1];
                        let prev_trimmed = prev_line.trim();
                        prev_trimmed.starts_with("#!RemoteAsset")
                    } else {
                        false
                    };

                    // 如果上一行不是 #!RemoteAsset，则在当前行之前添加
                    if !has_remote_asset {
                        result.push("#!RemoteAsset:  sha256:".to_string());
                    }
                }
            }
        }

        result.push(line.clone());
        i += 1;
    }

    result
}

fn apply_deletions(lines: Vec<String>, deletions: &[Deletion]) -> (Vec<String>, usize) {
    let mut result = Vec::new();
    let mut count = 0;

    for line in lines {
        let mut should_delete = false;

        for deletion in deletions {
            if deletion.is_regex {
                if let Ok(re) = Regex::new(&deletion.pattern) {
                    if re.is_match(&line) {
                        should_delete = true;
                        count += 1;
                        println!("{} {}", "删除行:".red(), line.trim());
                        break;
                    }
                }
            } else if line.contains(&deletion.pattern) {
                should_delete = true;
                count += 1;
                println!("{} {}", "删除行:".red(), line.trim());
                break;
            }
        }

        if !should_delete {
            result.push(line);
        }
    }

    (result, count)
}

fn format_lines(lines: Vec<String>, config: &FormattingConfig) -> Vec<String> {
    let mut result = Vec::new();

    // 固定的内容开始列（第16列，即字段名+冒号+空格后的位置）
    const CONTENT_START_COLUMN: usize = 16;

    // HERE 文档标记追踪
    let mut in_heredoc = false;
    let mut heredoc_delimiter = String::new();

    for line in lines {
        let trimmed = line.trim();

        // 检查 HERE 文档开始 (cat << EOF 或 cat <<EOF)
        if !in_heredoc && trimmed.contains("<<") {
            if let Some(pos) = trimmed.find("<<") {
                let after = &trimmed[pos + 2..].trim();
                // 提取分隔符（通常是 EOF, 'EOF', "EOF" 等）
                let delimiter = after
                    .split_whitespace()
                    .next()
                    .unwrap_or("EOF")
                    .trim_matches(|c| c == '\'' || c == '"');
                if !delimiter.is_empty() {
                    in_heredoc = true;
                    heredoc_delimiter = delimiter.to_string();
                    result.push(line.clone());
                    continue;
                }
            }
        }

        // 检查 HERE 文档结束
        if in_heredoc {
            if trimmed == heredoc_delimiter {
                in_heredoc = false;
                heredoc_delimiter.clear();
            }
            // HERE 文档内的内容保持原样，不格式化
            result.push(line.clone());
            continue;
        }

        // 格式化主要字段（包括 BuildSystem）- 内容固定从第16列开始
        let formatted = if trimmed.starts_with(&config.align_base) {
            // BuildSystem 字段
            let rest = trimmed[config.align_base.len()..].trim_start();
            let padding = CONTENT_START_COLUMN.saturating_sub(config.align_base.len());
            format!("{}{}{}", config.align_base, " ".repeat(padding), rest)
        } else if let Some(field) = config.align_fields.iter().find(|f| trimmed.starts_with(*f)) {
            // 其他对齐字段（包括 BuildRequires 和 Requires）
            let rest = trimmed[field.len()..].trim_start();
            let padding = CONTENT_START_COLUMN.saturating_sub(field.len());
            format!("{}{}{}", field, " ".repeat(padding), rest)
        }
        // 格式化 BuildOption
        else if trimmed.starts_with("BuildOption(") {
            if let Some(pos) = trimmed.find("):") {
                let prefix = &trimmed[..pos + 2];
                let rest = trimmed[pos + 2..].trim_start();
                format!(
                    "{}{}{}",
                    prefix,
                    " ".repeat(config.build_option_spacing),
                    rest
                )
            } else {
                line.clone()
            }
        }
        // 格式化 %package
        else if trimmed.starts_with("%package") {
            format_package_line(trimmed, CONTENT_START_COLUMN)
        }
        // 格式化 %description
        else if trimmed.starts_with("%description") {
            format_description_line(trimmed)
        }
        // 格式化 Source/Patch - 也对齐到第16列
        else if config.source_patch_align
            && (trimmed.starts_with("Source") || trimmed.starts_with("Patch"))
        {
            format_source_patch_line(trimmed, CONTENT_START_COLUMN)
        } else {
            line.clone()
        };

        result.push(formatted);
    }

    result
}

fn format_package_line(line: &str, _content_start: usize) -> String {
    if line.contains(" -n ") {
        // %package -n subpackage -> 5个空格 + -n + 1个空格 + 包名
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[1] == "-n" {
            return format!("%package     -n {}", parts[2]);
        }
    } else {
        // %package subpackage -> 8个空格 + 包名
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            return format!("%package        {}", parts[1]);
        }
    }
    line.to_string()
}

fn format_description_line(line: &str) -> String {
    if line.contains(" -n ") {
        // %description -n subpackage -> 1个空格 + -n + 1个空格 + 包名
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[1] == "-n" {
            return format!("%description -n {}", parts[2]);
        }
    } else {
        // %description -> 4个空格
        let rest = line.trim_start_matches("%description").trim_start();
        if rest.is_empty() {
            return "%description".to_string();
        }
        return format!("%description    {}", rest);
    }
    line.to_string()
}

fn format_source_patch_line(line: &str, content_start: usize) -> String {
    if let Some(pos) = line.find(':') {
        let prefix = &line[..pos + 1];
        let rest = line[pos + 1..].trim_start();
        let padding = content_start.saturating_sub(prefix.len());
        format!("{}{}{}", prefix, " ".repeat(padding.max(1)), rest)
    } else {
        line.to_string()
    }
}

fn apply_fixed_replacements(
    lines: Vec<String>,
    replacements: &[FixedReplacement],
) -> (Vec<String>, usize) {
    let mut result = Vec::new();
    let mut count = 0;

    for line in lines {
        let mut new_line = line.clone();
        let trimmed = line.trim();

        for replacement in replacements {
            // 特殊处理：如果是Release行且已经是标准格式，跳过
            if trimmed.starts_with("Release:") && trimmed == "Release:        %autorelease" {
                continue;
            }

            if replacement.is_regex {
                if let Ok(re) = Regex::new(&replacement.pattern) {
                    if re.is_match(&new_line) {
                        let replaced = re.replace(&new_line, &replacement.replace).to_string();
                        if replaced != new_line {
                            println!("{} {}", "原始行:".yellow(), new_line.trim());
                            println!("{} {}", "修改为:".green(), replaced.trim());
                            println!("---");
                            count += 1;
                            new_line = replaced;
                        }
                    }
                }
            } else if new_line.contains(&replacement.pattern) {
                let replaced = new_line.replace(&replacement.pattern, &replacement.replace);
                if replaced != new_line {
                    println!("{} {}", "原始行:".yellow(), new_line.trim());
                    println!("{} {}", "修改为:".green(), replaced.trim());
                    println!("---");
                    count += 1;
                    new_line = replaced;
                }
            }
        }

        result.push(new_line);
    }

    (result, count)
}

fn split_multi_dependency_lines(lines: Vec<String>) -> Vec<String> {
    let mut result = Vec::new();
    // 只有 BuildRequires 需要拆分多个依赖，其他字段（Requires/Recommends等）通常是单个包加版本约束
    let dependency_fields = ["BuildRequires:"];

    for line in lines {
        let trimmed = line.trim();
        let mut is_dependency = false;
        let mut field_name = "";

        // 检查是否是依赖字段行
        for field in &dependency_fields {
            if trimmed.starts_with(field) {
                is_dependency = true;
                field_name = field;
                break;
            }
        }

        if is_dependency {
            // 提取字段后的内容
            let content = trimmed[field_name.len()..].trim();

            // 如果内容包含多个空格分隔的包名，拆分它们
            let parts: Vec<&str> = content.split_whitespace().collect();

            if parts.is_empty() {
                // 空行，保持原样
                result.push(line);
            } else if parts.len() == 1
                || content.contains(">=")
                || content.contains("<=")
                || content.contains("==")
            {
                // 单个包或包含版本比较符，可能是完整的依赖声明
                // 需要智能判断是否真的是多个包
                let mut current_pkg = String::new();
                let mut i = 0;

                while i < parts.len() {
                    if current_pkg.is_empty() {
                        current_pkg = parts[i].to_string();
                    } else {
                        // 检查是否是版本比较符
                        if parts[i] == ">="
                            || parts[i] == "<="
                            || parts[i] == "=="
                            || parts[i] == ">"
                            || parts[i] == "<"
                        {
                            // 这是版本比较，继续累加
                            current_pkg.push(' ');
                            current_pkg.push_str(parts[i]);
                            if i + 1 < parts.len() {
                                current_pkg.push(' ');
                                current_pkg.push_str(parts[i + 1]);
                                i += 1;
                            }
                        } else {
                            // 这是新的包名，输出之前的
                            result.push(format!("{}  {}", field_name, current_pkg));
                            current_pkg = parts[i].to_string();
                        }
                    }
                    i += 1;
                }

                // 输出最后一个
                if !current_pkg.is_empty() {
                    result.push(format!("{}  {}", field_name, current_pkg));
                }
            } else {
                // 多个简单包名，直接拆分
                for part in parts {
                    result.push(format!("{}  {}", field_name, part));
                }
            }
        } else {
            result.push(line);
        }
    }

    result
}

fn apply_replacements(lines: Vec<String>, replacements: &[Replacement]) -> (Vec<String>, usize) {
    let mut result = Vec::new();
    let mut count = 0;

    for line in lines {
        let mut new_line = line.clone();

        // 检查是否应该跳过这一行
        let should_skip = |skip_lines: &[String]| {
            skip_lines
                .iter()
                .any(|pattern| line.trim().starts_with(pattern))
        };

        for replacement in replacements {
            if should_skip(&replacement.skip_lines) {
                continue;
            }

            if replacement.is_regex {
                if let Ok(re) = Regex::new(&replacement.pattern) {
                    if re.is_match(&new_line) {
                        let replaced = re.replace_all(&new_line, &replacement.replace).to_string();
                        if replaced != new_line {
                            println!("{} {}", "原始行:".yellow(), new_line.trim());
                            println!("{} {}", "修改为:".green(), replaced.trim());
                            println!("---");
                            count += 1;
                            new_line = replaced;
                        }
                    }
                }
            } else if new_line.contains(&replacement.pattern) {
                let replaced = new_line.replace(&replacement.pattern, &replacement.replace);
                if replaced != new_line {
                    println!("{} {}", "原始行:".yellow(), new_line.trim());
                    println!("{} {}", "修改为:".green(), replaced.trim());
                    println!("---");
                    count += 1;
                    new_line = replaced;
                }
            }
        }

        result.push(new_line);
    }

    (result, count)
}

// 根据区域和 scope 应用替换
// region: "header" (头部定义区) 或 "script" (脚本/文件区)
// scope: "dependencies" (只替换依赖行), "files" (只替换%files区), "all" (所有行)
fn apply_replacements_by_scope(
    lines: Vec<String>,
    replacements: &[Replacement],
    region: &str,
    package_name: Option<&str>,
) -> (Vec<String>, usize) {
    let mut result = Vec::new();
    let mut count = 0;
    let mut in_files_section = false;

    for line in lines {
        let trimmed = line.trim();

        // 检测是否进入或退出 %files 区段
        if trimmed.starts_with("%files") {
            in_files_section = true;
        } else if in_files_section
            && trimmed.starts_with("%")
            && !trimmed.starts_with("%{")
            && !trimmed.starts_with("%license")
            && !trimmed.starts_with("%dir")
            && !trimmed.starts_with("%doc")
        {
            // 遇到其他 % 区段（不是 %files 相关指令），退出 %files
            in_files_section = false;
        }

        let mut new_line = line.clone();
        let mut changed = true;

        // 持续应用替换，直到没有更多替换发生（支持链式替换）
        while changed {
            changed = false;
            let current_trimmed = new_line.trim();

            // 检查是否应该跳过这一行
            let should_skip = |skip_lines: &[String]| {
                skip_lines
                    .iter()
                    .any(|pattern| current_trimmed.starts_with(pattern))
            };

            for replacement in replacements {
                if should_skip(&replacement.skip_lines) {
                    continue;
                }

                // 根据 scope 和当前上下文判断是否应该应用此替换
                let should_apply = match replacement.scope.as_str() {
                    "dependencies" => {
                        // 只在头部区的依赖行应用（使用当前的内容判断）
                        region == "header"
                            && (current_trimmed.starts_with("BuildRequires:")
                                || current_trimmed.starts_with("Requires:"))
                    }
                    "files" => {
                        // 只在脚本区的 %files 区段应用
                        region == "script" && in_files_section
                    }
                    "all" => {
                        // 在所有区域应用（但可以通过 skip_lines 排除特定行）
                        true
                    }
                    _ => false,
                };

                if !should_apply {
                    continue;
                }

                if replacement.is_regex {
                    if let Ok(re) = Regex::new(&replacement.pattern) {
                        if re.is_match(&new_line) {
                            let replaced =
                                re.replace_all(&new_line, &replacement.replace).to_string();
                            if replaced != new_line {
                                println!("{} {}", "原始行:".yellow(), new_line.trim());
                                println!("{} {}", "修改为:".green(), replaced.trim());
                                println!("---");
                                count += 1;
                                new_line = replaced;
                                changed = true;
                                break; // 重新开始遍历所有规则
                            }
                        }
                    }
                } else {
                    // 对于 dependencies scope，使用精确匹配（单词边界）
                    let replaced = if replacement.scope == "dependencies" {
                        // 对于依赖项，需要确保包名是完整的，不是其他包名的一部分
                        // 例如：glib-devel 不应该匹配 json-glib-devel
                        //      zlib-devel 不应该匹配 zlib-devel-static
                        let pattern_str = regex::escape(&replacement.pattern);
                        // 匹配模式：确保 pattern 前后不是连字符或字母数字
                        // (?:^|\s) 表示行首或空白字符
                        // (?:\s|$|>=|<=|=|<|>) 表示空白、行尾或比较符
                        let full_pattern =
                            format!(r"(?:^|\s)({})(?:\s|$|>=|<=|=|<|>)", pattern_str);
                        if let Ok(re) = Regex::new(&full_pattern) {
                            re.replace_all(&new_line, |caps: &regex::Captures| {
                                let full_match = caps.get(0).unwrap().as_str();
                                // 保留前导空白
                                let leading = if full_match.starts_with(char::is_whitespace) {
                                    &full_match[..1]
                                } else {
                                    ""
                                };
                                // 保留尾随字符（空白或比较符）
                                let trailing_char = full_match.chars().last().unwrap();
                                let trailing = if trailing_char.is_whitespace()
                                    || ['>', '<', '='].contains(&trailing_char)
                                {
                                    &full_match[full_match.len() - 1..]
                                } else {
                                    ""
                                };
                                format!("{}{}{}", leading, &replacement.replace, trailing)
                            })
                            .to_string()
                        } else {
                            new_line.clone()
                        }
                    } else {
                        // 其他 scope 使用普通字符串替换
                        new_line.replace(&replacement.pattern, &replacement.replace)
                    };

                    if replaced != new_line {
                        println!("{} {}", "原始行:".yellow(), new_line.trim());
                        println!("{} {}", "修改为:".green(), replaced.trim());
                        println!("---");
                        count += 1;
                        new_line = replaced;
                        changed = true;
                        break; // 重新开始遍历所有规则
                    }
                }
            }
        }

        // 在 %files 区段内容中展开 %{name}，但不处理 %files 声明行本身
        if in_files_section && region == "script" {
            let is_files_directive = new_line.trim().starts_with("%files");
            if !is_files_directive {
                if let Some(pkg_name) = package_name {
                    if !pkg_name.is_empty() && new_line.contains("%{name}") {
                        let expanded = new_line.replace("%{name}", pkg_name);
                        if expanded != new_line {
                            println!("{} {}", "原始行:".yellow(), new_line.trim());
                            println!("{} {}", "修改为:".green(), expanded.trim());
                            println!("{}", "(展开 %files 区段内容中的 %{name} 宏)".cyan());
                            println!("---");
                            new_line = expanded;
                        }
                    }
                }
            }
        }

        result.push(new_line);
    }

    (result, count)
}
