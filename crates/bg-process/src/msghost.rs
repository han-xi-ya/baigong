//! 信使协议编解码(ARCHITECTURE §1:src/msghost.rs)。
//! 上游协议实测清单(2026-12-05 逐家读 hanxi 源码定案,见 DECISIONS D41/D46;
//! markeron 一条为 2026-12-07 对上游 `ifer47/markeron` 一手源码取证新增):
//! - **quicklook = 真命名管道客户端**:`quicklook/instance/pipes_windows.go:15`
//!   管道名 = `\\.\pipe\QuickLook.App.Pipe.` + 用户 SID(`:21-32` 现取令牌 SID),
//!   消息是行首字面量 `Quit` / `Reload`(`instance.go:28-34`,注释「与上游 PipeMessages 行首字段逐字对齐」);
//!   投递失败 → 回落强杀(`instance_test.go:264` 的冒烟就是钉这条)。
//! - **papertodo = 第二实例信使(带命令词)**:`papertodo/instance/messenger.go:10-31`
//!   同路径再拉一个实例,argv 传 `show`/`hide`/`exit`(`instance.go:101,136,145`),
//!   由上游 WPF SingleInstanceHelper 经命名管道转发给主实例;信使不 Wait、不进 Job。
//!   **旧注记「papertodo WM_COPYDATA」是未取证的字面量,作废。**
//! - **openidea = 第二实例信使(无参数)**:`openidea/instance/messenger.go:10-30`,
//!   回调无条件 show+focus;旧注记「端口探活」同样作废。
//! - **markeron = 真 WM_COPYDATA(单实例信使帧)**:一手来源
//!   `github.com/ifer47/markeron@master src-tauri/src/single_instance_win.rs`
//!   (该文件头 :3 注明派生自 tauri-plugin-single-instance,自家改造为
//!   `SendMessageTimeoutW(SMTO_ABORTIFHUNG)` + 主线程 ACK 防僵尸,:5-9):
//!   - **dwData 判别码 = 1542**(:52 `const WMCOPYDATA_SINGLE_INSTANCE_DATA: usize = 1542;`;
//!     接收端只认这一个值,:438 `if (*cds_ptr).dwData == WMCOPYDATA_SINGLE_INSTANCE_DATA`);
//!   - **载荷 = UTF-8(不是 UTF-16)、`|` 分隔、以 NUL 字节结尾**(:296-297
//!     `let args = std::env::args().collect::<Vec<String>>().join("|");` +
//!     `let data = format!("{cwd}|{args}\0");`),`cbData = 字节数(含末位 NUL)`,
//!     **没有额外长度前缀**(:298-302 `let bytes = data.as_bytes();` → `cbData: bytes.len() as u32`);
//!   - 发送式(:305-314):`SendMessageTimeoutW(hwnd, WM_COPYDATA, 0, &COPYDATASTRUCT,
//!     SMTO_ABORTIFHUNG, 5000ms, &mut result)` —— wParam 恒 0;
//!   - 接收式(:440-443):`CStr::from_ptr(lpData).to_string_lossy()`(截到**首个** NUL)
//!     → `split('|')` 首段 = cwd、其余 = argv;argv/cwd 的**内容**对 markeron 无语义
//!     ——`lib.rs:314` 的回调 `|app, _args, _cwd| on_second_instance(app)` 直接忽略,
//!     帧本身 = 「敲一下单实例通道」= 切换标注态(Hidden↔Drawing,
//!     hanxi `internal/modules/markeron/instance/messenger.go:10`)。
//!   - 目标消息窗:class `{id}-sic`、标题 `{id}-siw`(:137-138,
//!     `FindWindowW(class, title)` 定位 :158);`id` = tauri identifier
//!     `com.markeron.app`(src-tauri/tauri.conf.json)⇒ 实际窗类 `com.markeron.app-sic`。
//!   - 就绪时序:hanxi `markeron/service.go:28` 注明互斥体就绪后需 **800ms** 缓冲
//!     消息窗才注册完毕(`service.go:355` 冷启动补缓冲),投递方必须吃到这条。
//!     hanxi 自己**不伪造帧**:拉一个无参二次实例让上游插件转发
//!     (`markeron/instance/messenger.go:19-26` `exec.Command(exe)` + `Start` 后 `Release`,
//!     刻意不 Wait、不进 Job)。百工直投帧与否是投递路线问题(R 条目交主会话裁),
//!     **编码层只按上面的实证写**,字节级判据见 `tests/msghost.rs`。
//!
//! 除此之外**没有任何模块**需要百工自己拼 WM_COPYDATA 帧 —— `Command::Quit/Show/Raw`
//! 与 `decode_pipe_line` 继续显式拒绝是对的,别为不存在的调用方造通用层。Win32 投递/接收
//! 原语在 bg-win32,这里只做字节/结构语义。

use crate::Error;
use serde::{Deserialize, Serialize};

/// 单实例信使帧的 dwData。实证 `ifer47/markeron` `src-tauri/src/single_instance_win.rs:52`
/// (tauri-plugin-single-instance 同值,该文件头 :3 注明派生关系)。
const SI_DW_DATA: usize = 1542;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// 优雅退出(quicklook)
    Quit,
    /// 显示/聚焦(papertodo)
    Show,
    /// 单实例信使帧(markeron,已按上游实证接线)。
    /// 编码式逐字对上游 `single_instance_win.rs:296-297`:
    /// `format!("{cwd}|{argv.join(\"|\")}\0")`,UTF-8,`cbData` 含末位 NUL。
    /// 语义 = 敲一次单实例通道(markeron 主实例回调里等价于「切换标注」),
    /// `cwd`/`argv` 内容不参与语义,只为回环与上游同形保留。
    /// 线上形状 argv 恒 ≥1(真实二次实例必带 argv[0]);`argv=[]` 编码出的
    /// `cwd|\0` 解码回 `argv=[""]` —— 与上游 :441-442 同形的不对称,不偷偷修。
    SingleInstance { cwd: String, argv: Vec<String> },
    /// 自定义载荷(方言模块自解释)
    Raw { kind: u32, payload: String },
}

/// WM_COPYDATA 帧编码。目前**只接线 markeron 实证到的单实例信使帧**
/// (`Command::SingleInstance`):返回 `(dwData, 载荷串)`,载荷串含末位 NUL,
/// 投递方按 `payload.as_bytes().len()` 填 `cbData`、`lpData = 首字节指针`
/// (上游同式,`single_instance_win.rs:298-302`)。
///
/// 其余命令一律显式拒绝:dwData 判别码与载荷编码是**上游私有协议**,
/// 没有实证一家就接线一家,猜一套等于给未来埋雷。绝不 panic、绝不假成功。
pub fn encode_copydata(cmd: &Command) -> crate::Result<(usize, String)> {
    match cmd {
        // 上游 :296-297 逐字同式:args = argv.join("|"),data = "{cwd}|{args}" + NUL。
        // argv 为空串集时仍保留 `cwd|` 的分隔位(空 join = 空串),这是上游行为。
        Command::SingleInstance { cwd, argv } => {
            Ok((SI_DW_DATA, format!("{cwd}|{}\0", argv.join("|"))))
        }
        Command::Quit | Command::Show | Command::Raw { .. } => Err(Error::Refused(
            "该命令的 WM_COPYDATA 协议未取证(目前只接线 markeron 单实例信使帧,其余家等实证)".into(),
        )),
    }
}

/// WM_COPYDATA 帧解码,镜像上游接收端 `single_instance_win.rs:438-443` 的解析:
/// dwData 必须 =1542,否则不认账;载荷截到**首个** NUL(上游 `CStr::from_ptr` 同式),
/// UTF-8 lossy(上游 `to_string_lossy` 同式,坏字节 → U+FFFD),`split('|')`
/// 首段 = cwd、其余 = argv。
///
/// 缺 NUL 结尾的帧**拒收**:上游发送端恒带末位 NUL(:297),缺了即是坏帧 ——
/// 上游 `CStr::from_ptr` 在这种情况下会越过 `cbData` 继续找终止符(它自己的隐患),
/// 百工侧不跟着赌,如实报错。
pub fn decode_copydata(dw_data: usize, payload: &[u8]) -> crate::Result<Command> {
    if dw_data != SI_DW_DATA {
        return Err(Error::Refused(format!(
            "WM_COPYDATA dwData={dw_data} 不是单实例信使码({SI_DW_DATA}),不认账"
        )));
    }
    let end = payload.iter().position(|&b| b == 0).ok_or_else(|| {
        Error::Refused(
            "WM_COPYDATA 载荷缺 NUL 结尾(上游发送端恒带,single_instance_win.rs:297)".into(),
        )
    })?;
    let text = String::from_utf8_lossy(&payload[..end]);
    let mut it = text.split('|');
    Ok(Command::SingleInstance {
        cwd: it.next().unwrap_or_default().to_owned(),
        argv: it.map(str::to_owned).collect(),
    })
}

/// 管道一行 → 命令。同上:词表是上游私有(papertodo show/hide/exit 三家各异),
/// 未接线时如实拒绝,不 panic。
pub fn decode_pipe_line(_line: &str) -> crate::Result<Command> {
    Err(Error::Refused(
        "命名管道信使解码未接线(等首个需要它的模块按实证协议补)".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 判据:未接线的信使面必须"明确失败",而不是 `todo!()`  panic 或假成功。
    /// (markeron 单实例帧已接线,不再属于这一面;字节级判据在 tests/msghost.rs。)
    #[test]
    fn unwired_messengers_refuse_instead_of_panicking() {
        let enc = encode_copydata(&Command::Show);
        assert!(enc.is_err(), "未接线不得返回 Ok");
        assert!(
            enc.unwrap_err().to_string().contains("未取证"),
            "错误话术要说明缺什么"
        );
        let dec = decode_pipe_line("show");
        assert!(dec.is_err(), "未接线不得返回 Ok");
        assert!(dec.unwrap_err().to_string().contains("未接线"));
    }
}
