# Standby

基于 **Rust + GPUI** 开发的 Win / macOS 双端极简久坐强制休息工具，完全收敛于系统托盘 / 菜单栏运行。

## 核心特性

- **单一循环**：工作（默认 45 分钟）→ 预倒计时（默认 10 秒）→ 强制休息（默认 5 分钟）→ 自动进入下一轮。
- **无声缓冲预警**：进入强制休息前 10 秒，在主屏角落浮现不抢占焦点、完全鼠标穿透的半透明极简数字倒计时（10 → 1）；期间支持通过托盘点击“暂停计时”临时中止。
- **全屏多屏强制遮罩**：倒计时归零后自动识别并覆盖所有连接的显示器，窗口级强置顶（覆盖全屏应用、失焦自动拉回、禁用关闭与退出，无需额外辅助功能权限），直到休息倒计时结束才自动解锁。
- **3 套低调皮肤**：
  1. **纯黑息屏**：全黑界面，动鼠标在角落极暗浮现剩余时间（支持开启“完全无字模式”）。
  2. **假装系统更新**：按当前 OS 自动匹配 macOS 暗色系统更新 / Windows Update 风格，进度百分比严格对应真实剩余时间。
  3. **极简暗色倒计时**：深色背景居中大字倒计时。
- **智能空闲与休眠重置**：休眠、锁屏或键鼠空闲达到休息时长后，自动重置为新一轮工作计时；短时休眠则冻结计时。
- **系统托盘极简收敛**：无 Dock / 任务栏图标，仅保留状态展示、立即休息、暂停/恢复计时、设置浮窗、开机自启与退出。

## 构建与运行

```bash
# 运行单元测试
cargo test

# 开发模式运行
cargo run

# 构建发布版
cargo build --release
```

## 打包安装包

### macOS（生成 `.app` 与 `.dmg`）
```bash
bash packaging/macos/package.sh
```
产物位于 `dist/Standby.app` 和 `dist/Standby-<version>-macos-<arch>.dmg`（双击 DMG 拖入「应用程序」即可安装）。

### Windows（生成便携版 `.exe` 与 Inno Setup 安装包）
```powershell
.\packaging\windows\package.ps1
```
产物位于 `dist/Standby-<version>-windows-x64-portable.exe`，若本机安装了 Inno Setup 6 还会同时产出 `dist/Standby-<version>-windows-x64-setup.exe`（免管理员权限安装）。

推送 `v*` tag 时，GitHub Actions 会自动触发 [release.yml](.github/workflows/release.yml) 构建双端安装包并发布到 GitHub Release。

