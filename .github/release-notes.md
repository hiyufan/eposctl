**[⬇ Download the installer (eposctl-setup.exe)](https://github.com/hiyufan/eposctl/releases/latest/download/eposctl-setup.exe)**: Start menu entry, optional start with Windows, uninstaller. No administrator rights.

**[⬇ 下载安装程序（eposctl-setup.exe）](https://github.com/hiyufan/eposctl/releases/latest/download/eposctl-setup.exe)**：开始菜单快捷方式、可选开机启动、可卸载，不需要管理员权限。

**What's new / 更新内容**

- Redesigned window with a light and dark look, smoother animations and a simpler layout / 全新界面，支持浅色和深色，动画更流畅，布局更简洁
- Tells you when a new version is out; can be turned off in Settings / 有新版本时提醒，可在设置里关闭
- Setup says whether the audio driver was installed or needs a restart; uninstalling closes the app and asks about your settings / 安装程序会说明驱动是否装好、是否需要重启；卸载时会先关闭程序，并询问是否删除设置
- Only the installer is published from now on; it includes the command-line tool / 以后只发布安装程序，命令行工具已包含在内

**Upgrading / 覆盖安装**

Run the installer over your existing installation. It keeps your presets, settings, and Start with Windows preference.

直接运行安装包覆盖安装即可。原有预设、设置和开机启动状态会保留。

Unofficial, open-source replacement for the discontinued EPOS Gaming Suite on Windows. Tested with the **EPOS H3PRO Hybrid** (USB dongle `1395:0303`).
开源的 EPOS Gaming Suite 替代品，已在 **EPOS H3PRO Hybrid** 上测试。

**Requirements / 要求:** Windows 10/11 x64. The headset's EQ, surround, reverb and noise gate need the EPOS audio driver, which came with the Gaming Suite installer (the Gaming Suite app itself is not needed). EPOS no longer offers it for download; when it is missing, the installer can download the [official, unmodified Gaming Suite installer](https://github.com/hiyufan/eposctl/releases/tag/epos-gaming-suite-1.12.2) and run it, or set up Equalizer APO (open source) for the EQ only. Battery, sidetone and mic noise reduction work either way.
需要 Windows 10/11 64 位。耳机的均衡器、环绕声、混响、噪声门需要 EPOS 音效驱动（随 Gaming Suite 安装包安装，不需要 Gaming Suite 软件本身）。EPOS 已不再提供下载；缺少驱动时，安装程序可以下载并运行 [Gaming Suite 官方原版安装包](https://github.com/hiyufan/eposctl/releases/tag/epos-gaming-suite-1.12.2)，或者改装开源的 Equalizer APO（只提供均衡器）。电量、侧音、麦克风降噪不需要驱动。

Windows may warn "Windows protected your PC" because the installer is not code-signed: click **More info → Run anyway**.
如果提示“Windows 已保护你的电脑”（文件未签名），点 **更多信息 → 仍要运行**。

Have a different EPOS model? Run `eposctl report --query` and open a [device report](https://github.com/hiyufan/eposctl/issues/new?template=device-report.yml). 其他型号欢迎提交设备报告。

Not affiliated with or endorsed by EPOS / Demant.
