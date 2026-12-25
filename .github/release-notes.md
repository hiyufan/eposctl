**[⬇ Download the installer (eposctl-setup.exe)](https://github.com/hiyufan/eposctl/releases/latest/download/eposctl-setup.exe)**: Start menu entry, optional start with Windows, uninstaller. No administrator rights.

**[⬇ 下载安装程序（eposctl-setup.exe）](https://github.com/hiyufan/eposctl/releases/latest/download/eposctl-setup.exe)**：开始菜单快捷方式、可选开机启动、可卸载，不需要管理员权限。

**What's new / 更新内容**

- Mute the microphone by hotkey, smart button or tray menu, with an on-screen hint and a tone / 一键静音麦克风：快捷键、智能键或托盘菜单都可以，带屏幕提示和提示音
- Per-program rules can also carry microphone EQ, noise gate, sidetone, noise reduction and game / voice balance / 按程序切换时，可以连麦克风均衡器、噪声门、侧音、降噪和游戏 / 语音平衡一起换
- Lower the game while a voice chat program makes sound (off by default) / 队友说话时自动压低游戏声（默认关闭）
- Shows the headset's name and battery when it connects, and pauses music and videos when you switch it off; both can be turned off in Settings → Automation / 耳机开机时显示名称和电量，关机时暂停音乐和视频；两者都可在 设置 → 自动化 里关闭
- Presets that follow the H3PRO's noise cancelling switch (off by default) / 拨动 H3PRO 的降噪开关时自动换预设（默认关闭）
- The H3PRO's smart button can play / pause / H3PRO 智能键新增播放 / 暂停
- Auto power-off switch for the H3PRO on the Device page / “设备”页新增 H3PRO 自动关机开关
- Warm and Clear voice presets for the microphone / 麦克风新增“温暖”和“清晰”预设
- A warning when surround is on but Windows does not send the headset 7.1 / 开着环绕声但 Windows 没有输出 7.1 时会提醒

**Not yet tried on a real headset / 还没在真耳机上验证**

These were built and tested in a simulated setup. On a real H3PRO Hybrid we only confirmed the signals they rely on: power on / off, battery, noise cancelling switch, a short press of the smart button, and reading the auto power-off state. Please [report](https://github.com/hiyufan/eposctl/issues) anything that does not work.

以上新功能是在模拟环境里开发和测试的。真实的 H3PRO Hybrid 上只确认过它们依赖的信号：开关机、电量、降噪开关、智能键短按，以及读取自动关机状态。下面这几项尤其需要实际使用来验证，有问题欢迎[反馈](https://github.com/hiyufan/eposctl/issues)：

- Pausing players when the headset is switched off / 耳机关机时暂停播放器
- Lowering the game while voice chat is talking / 队友说话时压低游戏声
- Changing auto power-off: the command has never been sent to a real headset; eposctl reads the state back afterwards / 切换自动关机：设置指令从未在真耳机上发过，eposctl 设置后会读回确认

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
