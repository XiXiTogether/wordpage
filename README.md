<p align="center">
  <img src="docs/logo.png" width="104" height="104" alt="词页标志">
</p>

<h1 align="center">词页 · 考研背词</h1>

<p align="center">配合刘晓艳 27 版《你还在背单词吗？》使用的 Windows 考研英语背诵工具。</p>

<p align="center">
  <a href="#运行与构建"><img src="https://img.shields.io/badge/Windows-x64-315d75" alt="Windows x64"></a>
  <a href="#运行与构建"><img src="https://img.shields.io/badge/Rust-Tauri-315d75" alt="Rust 与 Tauri"></a>
  <a href="#学习方式"><img src="https://img.shields.io/badge/Study-Offline-2f6d65" alt="离线学习"></a>
  <a href="#开源协议"><img src="https://img.shields.io/badge/License-MIT-4c687a" alt="MIT 许可证"></a>
</p>

## 界面

<p align="center"><img src="docs/overview.jpg" alt="课程首页：核心词、基础词、扩展词与学习进度" width="820"></p>

<p align="center">
  <img src="docs/compact.png" alt="背诵小条：英文、中文释义与翻词" width="368">
  <img src="docs/study.png" alt="展开小窗：音标、释义、双语例句和学习操作" width="348">
</p>

## 学习方式

- **背诵**：英文单词和中文释义同时显示，翻到下一词时记录进度。
- **回想**：先看英文，在心里回想释义；按 <kbd>↓</kbd> 揭晓，再选择「认识」或「不认识」。
- **间隔复习**：到期旧词优先于新词。可调整每轮新词数，学习记录保存在本机。
- **词表导入**：按 Excel 模板整理单词、释义和例句，再导入自己的词表。

- **课程词表**：每课分别显示「认识」和「熟悉」进度。双击课程，或通过右键菜单打开完整中英词表。

## 运行与构建

[下载 Windows x64 版](https://github.com/XiXiTogether/wordpage/releases/latest/download/WordPage-Windows-x64.zip)。解压后打开 `WordPage-Windows-x64.exe`。

桌面程序面向 Windows x64，使用 Rust、Tauri 和 WebView2。源码构建步骤见 [BUILD.md](BUILD.md)。

## 词库来源

词页最初使用 [ilom666/kaoyan-words](https://github.com/ilom666/kaoyan-words) 对刘晓艳 27 版《你还在背单词吗？》的非官方 OCR 整理。可在应用内下载 Excel 模板，填入自己的词表后导入。

## 开源协议

仓库中的词页源码采用 [MIT License](LICENSE)，第三方依赖保留[各自的许可声明](THIRD-PARTY-NOTICES.txt)。
