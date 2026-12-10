<p align="center">
  <img src="docs/logo.png" width="104" height="104" alt="词页 Logo">
</p>

<h1 align="center">词页 · 考研背词</h1>

<p align="center">配合刘晓艳 27 版《你还在背单词吗？》使用的非官方 Windows 背词小窗。<br>给边上班边备考的人用：随手背几张，记不牢的词下轮再练。</p>

<p align="center">
  <a href="https://github.com/XiXiTogether/wordpage/releases/latest"><img src="https://img.shields.io/github/v/release/XiXiTogether/wordpage?label=Release&amp;color=315d75" alt="最新版本"></a>
  <a href="https://github.com/XiXiTogether/wordpage/releases/latest/download/WordPage-Windows-x64.zip"><img src="https://img.shields.io/badge/Windows-x64-315d75" alt="下载 Windows x64 版"></a>
  <a href="#怎么背"><img src="https://img.shields.io/badge/Study-Offline-2f6d65" alt="离线背词"></a>
  <a href="#开源协议"><img src="https://img.shields.io/badge/License-MIT-4c687a" alt="MIT 许可证"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/XiXiTogether/wordpage/releases/latest/download/WordPage-Windows-x64.zip">下载 Windows 版</a></strong>
  · <a href="#怎么背">怎么背</a>
  · <a href="#词库来源">词库来源</a>
</p>

## 桌面版实拍

下面三张是在 Windows 上运行**桌面完整版**时截取的窗口。截图使用演示词表，不含个人学习记录。GitHub 可下载的是公开版，界面更精简。

<p align="center"><img src="docs/desktop-home.jpg" alt="桌面完整版实拍：选课、学习进度与小窗刷词入口" width="760"></p>

<p align="center">
  <img src="docs/desktop-strip.jpg" alt="桌面完整版实拍：背诵小条显示英文和中文释义" width="314">
  <img src="docs/desktop-recall.jpg" alt="桌面完整版实拍：揭晓释义后选择认识或不认识" width="312">
</p>

<details>
<summary>查看 GitHub 下载版界面</summary>
<br>
<img src="docs/home.png" alt="GitHub 公开版首页：学习进度、模式切换和导入入口" width="760">
</details>

## 快速开始

下载 ZIP，解压后打开 `WordPage-Windows-x64.exe`。在首页选「背诵」或「回想」，点「小窗刷词」就能开始。不用登录，学习进度保存在本机。

## 怎么背

**先用「背诵」过一遍。** 小条直接显示英文和中文；点下一词就记录进度。不必在工作窗口和背词软件之间反复切换。

**再用「回想」测自己记没记住。** 先看英文，在脑子里想词义，再按 <kbd>↓</kbd> 揭晓中文，选「认识」或「不认识」。带例句的词，展开后可以连同句子一起看。

**旧词先复习，新词按配额学。** 每次从托盘退出词页、再启动，算新一轮。到期旧词排在新词前；选「不认识」的词，下一轮会再出现。每轮新词数可以在首页调整。

## 词库来源

最初的个人版使用 [ilom666/kaoyan-words](https://github.com/ilom666/kaoyan-words) 根据刘晓艳 27 版《你还在背单词吗？》用 OCR 整理的非官方词库。

**GitHub 公开版只内置 18 个独立编写的演示词，不附原书或完整词库。** 想配合自己的词书使用，可以在首页下载 Excel 模板，填入有权使用的词表，再点「导入 Excel」。

## 开源协议

词页公开版源码采用 [MIT License](LICENSE)。第三方依赖按各自的[许可证](THIRD-PARTY-NOTICES.txt)分发；原书和上游词库不属于本项目的 MIT 授权范围。
