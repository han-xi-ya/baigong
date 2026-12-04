//! 包渠道形态(MSIX)的装配根面 —— D39 的「只读半步」。
//!
//! **分工**:三态判定与全部话术单源在 `bg_modules::nanazip`;系统包查询/激活的执行面在
//! `bg_win32::apppackage`;本文件只做**装配** —— 把两轴事实取回来、拼成总览、把这一半步
//! 不该有的动作明确拒掉。这里不写第二份判据(档案 #2)。
//!
//! **本文件的侵入边界(红线)**:只调 `query`(只读)与 `activate`(用户主动点开软件)。
//! 安装 / 卸载 / 删缓存**一律不执行** —— 命令回来只拿"未接线"的拒语,UI 侧也不下发那几颗钮
//! (与既有纪律「明知未接线还标成 Wired 就是谎报」同一条,见 `spec::ActionSupport` 头注)。
//!
//! **为什么查询面要可注入**(`PackageProbe`):真查询起 PowerShell 子进程,几百毫秒且没法
//! 造故障;而这条链上最要紧的判据恰恰是**「查询失败 ≠ 未安装」**——把"不知道"说成"没装"
//! 就是谎报(档案 #32 同族)。只有注入假探针能把这条钉成闸。生产档 = [`SystemProbe`]。

use std::path::PathBuf;
use std::sync::Arc;

use bg_artifact::spec::{InstalledProof, Spec};
use bg_modules::nanazip::{self, PackageStatus, Registration};
use bg_rpc::Reply;

/// 包渠道的实例档 = **不托管进程**。
///
/// 为什么不用 `absent`:`absent` 在状态词表里是「还没安装」(navrail 的 tip、
/// hosted-console 的 status_text 都这么译),拿它给一个**已注册**的系统包 = 当面说谎。
/// 也不用 `unconfirmed`:那档的意思是「探活没探出来」,而这里是**根本没有可探的对象**
/// (零 JobObject、零句柄、`nanazip::KILL_CHANNEL = None`)。
/// 新增这一档的代价如实写下:状态词表五处(navrail 的 badge/tip、hosted-console 的
/// status_text、pump 的 status_tone、`COMMAND_STATES`、`instance_present`)都要认它,
/// 漏一处就是"界面某处说没装"。
pub const STATUS_UNMANAGED: &str = "unmanaged";

/// 包注册查询与激活的执行面(见模块头注的注入理由)。
pub trait PackageProbe: Send + Sync {
    /// `Ok(None)` = 系统里确实没注册;`Err` = 查询本身失败,**不许当"没装"**。
    fn query(&self, id: &bg_win32::apppackage::Identity) -> Result<Option<Registration>, String>;
    /// 激活(AUMID 等价点开始菜单磁贴)。调用方必须**先 query 确认在册**。
    fn activate(&self, id: &bg_win32::apppackage::Identity) -> Result<(), String>;
}

/// 生产档:`bg_win32::apppackage::AppPackageChannel`。
pub struct SystemProbe;

/// 装配根取生产探针的唯一入口(每次调用现造:通道本身无内部状态,
/// 槽位互斥与请求序列都是进程级全局,见 `apppackage::AppPackageChannel` 头注)。
pub fn system_probe() -> Arc<dyn PackageProbe> {
    Arc::new(SystemProbe)
}

impl PackageProbe for SystemProbe {
    fn query(&self, id: &bg_win32::apppackage::Identity) -> Result<Option<Registration>, String> {
        bg_win32::apppackage::AppPackageChannel::new()
            .query(id)
            .map(|pkg| {
                pkg.map(|p| Registration {
                    name: p.name,
                    family: p.family,
                    publisher: p.publisher,
                    version: p.version,
                    package_full_name: p.package_full_name,
                })
            })
            .map_err(|e| e.to_string())
    }

    fn activate(&self, id: &bg_win32::apppackage::Identity) -> Result<(), String> {
        bg_win32::apppackage::AppPackageChannel::new()
            .activate(id)
            .map_err(|e| e.to_string())
    }
}

/// 本形态的判据:**已装真相来自包注册查询**。
///
/// 取 `install_channel.proof()` 而不是 id 名单 —— 与 `dispatch_hosted` 的接管判据同一条,
/// 写 id 名单迟早与 spec 漂成两个事实(档案 #2)。
pub fn is_package_channel(spec: &Spec) -> bool {
    matches!(
        spec.install_channel.proof(),
        InstalledProof::PackageRegistration
    )
}

/// spec 里的 Msix 包身份 = **两轴共用的唯一源**。
///
/// 注册轴(问 Windows)与缓存轴(读自家缓存目录)必须回答同一个身份,否则
/// "缓存说装了、注册说没装"可能只是两边查了不同的包(档案 #2 的第二份账形状)。
fn msix_identity(spec: &Spec) -> Option<&bg_artifact::spec::PackageIdentity> {
    match &spec.install_channel {
        bg_artifact::spec::InstallChannel::Msix(c) => Some(&c.identity),
        _ => None,
    }
}

/// Spec 里的包身份 → bg-win32 的执行身份。
///
/// 为什么在装配根做映射:依赖方向是 bg-artifact → bg-win32(gate 边表),反向禁止;
/// 而低层那个 `apppackage::Identity::nanazip()` 是**把同一组常量抄第二遍**,
/// 换签名即换身份这种事只能有一个出处。
pub fn exec_identity(id: &bg_artifact::spec::PackageIdentity) -> bg_win32::apppackage::Identity {
    bg_win32::apppackage::Identity {
        name: id.package_name.clone(),
        family: id.package_family.clone(),
        publisher: id.publisher.clone(),
        app_id: id.main_app_id.clone(),
    }
}

/// 便捷档:直接从 spec 取执行身份(缺 Msix 身份 → None)。
pub fn identity_of(spec: &Spec) -> Option<bg_win32::apppackage::Identity> {
    msix_identity(spec).map(exec_identity)
}

/// 一次总览要用的包渠道本地事实(两轴 + 话术)。
pub struct Facts {
    /// 已注册版本(0 或 1 条)—— **只有查询成功才可能是空**
    pub installed: Vec<String>,
    /// 查询失败的原话(下发 `installed_error`,与远端通道互不拖累)
    pub installed_error: Option<String>,
    /// 「当前使用版本」:包渠道没有 active 指针,在册版本就是当前版本
    pub current: Option<String>,
    pub status: &'static str,
    /// 三态话术(或查询失败话术)—— 单源在方言,这里只搬运
    pub phrase: String,
    /// 缓存轴版本号清单(引擎复验通过的才在里面)
    pub cached: Vec<String>,
    /// 缓存轴读失败的原话(与注册轴各自失败各自报,不互相顶掉)
    pub cached_error: Option<String>,
}

/// 取两轴事实:注册轴 = 探针(阻塞,起子进程);缓存轴 = 引擎 `list_cached`(阻塞 IO)。
///
/// 两次阻塞都进 `spawn_blocking`:总览是**每次动作后自动重拉**的(见 `sizes` 头注),
/// 把它们压在 async worker 上就是把 tokio 工作线程按住几百毫秒到几秒。
/// 两轴**各自失败各自报**:缓存读不出不影响"已注册"这句话,反之亦然。
pub async fn local_facts(
    spec: &'static Spec,
    versions_root: PathBuf,
    probe: Arc<dyn PackageProbe>,
) -> Facts {
    // proof 说是包渠道却没有 Msix 身份 = spec 写坏了。两轴共用**这一份**身份:
    // 缺就一起缺,不许一轴猜"没装"、另一轴照常报清单(档案 #32:回落 = 假成功)。
    let Some(msix_id) = msix_identity(spec).cloned() else {
        return Facts {
            installed: Vec::new(),
            installed_error: Some("包渠道 spec 缺 Msix 身份,无从查询".to_string()),
            current: None,
            status: STATUS_UNMANAGED,
            phrase: "包身份缺失,无法确认安装状态".to_string(),
            cached: Vec::new(),
            cached_error: None,
        };
    };
    let id = exec_identity(&msix_id);
    let cache_job = tokio::task::spawn_blocking(move || {
        nanazip::cache(&versions_root)
            .and_then(|c| c.list_cached(&msix_id))
            .map(|list| list.into_iter().map(|c| c.version).collect::<Vec<_>>())
            .map_err(|e| e.to_string())
    });
    // 注册轴:同一时刻并发跑(两条 IO 互不依赖,串行就是白等一个子进程)
    let query_job = tokio::task::spawn_blocking(move || probe.query(&id));

    let (registered, cached) = tokio::join!(query_job, cache_job);
    let registered = match registered {
        Ok(r) => r,
        Err(e) => Err(format!("包注册查询任务崩溃:{e}")),
    };
    let (cached, cached_error) = match cached {
        Ok(Ok(v)) => (v, None),
        Ok(Err(e)) => (Vec::new(), Some(format!("安装包缓存读取失败:{e}"))),
        Err(e) => (Vec::new(), Some(format!("安装包缓存任务崩溃:{e}"))),
    };

    match registered {
        Ok(reg) => {
            let st = PackageStatus {
                registered: reg,
                cached: cached.clone(),
            };
            Facts {
                installed: st
                    .registered
                    .as_ref()
                    .map(|r| vec![r.version.clone()])
                    .unwrap_or_default(),
                installed_error: None,
                current: st.registered.as_ref().map(|r| r.version.clone()),
                status: STATUS_UNMANAGED,
                phrase: st.phrase(),
                cached,
                cached_error,
            }
        }
        // **查询失败这一档**:installed 保持空,但 installed_error 与 phrase 都说清是
        // "查不出来",绝不让 UI 把它读成"没装"。前缀"包注册查询失败"是**语义位**:
        // 裸的底层错误串(超时/找不到 powershell)到了界面上就分不清是哪种失败。
        Err(e) => Facts {
            installed: Vec::new(),
            installed_error: Some(format!("包注册查询失败:{e}")),
            current: None,
            status: STATUS_UNMANAGED,
            phrase: format!("无法确认安装状态(包注册查询失败):{e}"),
            cached,
            cached_error,
        },
    }
}

/// 只取"在册版本号"(雷达与唤窗前置用的轻量档)。
///
/// 与 [`local_facts`] 的区别:**不碰缓存轴**。雷达每轮都要问一次"装的是哪版",
/// 顺带做一趟缓存复验(读盘 + 双层核验)就是白烧 IO —— 成本判据与档案 #35 同一条:
/// 常驻/高频路径只读"这一拍真正需要的事实"。
pub async fn registered_version(
    spec: &'static Spec,
    probe: Arc<dyn PackageProbe>,
) -> Result<Option<String>, String> {
    let Some(id) = identity_of(spec) else {
        return Err("包渠道 spec 缺 Msix 身份,无从查询".to_string());
    };
    tokio::task::spawn_blocking(move || probe.query(&id))
        .await
        .map_err(|e| format!("包注册查询任务崩溃:{e}"))?
        .map(|reg| reg.map(|r| r.version))
}

/// 激活:先 query 确认在册,再执行(与 hanxi `nanazip/service.go:188` 同序)。
/// 未在册 → 拒并说明为什么(不"顺手"拉一个 explorer 撞运气)。
pub async fn activate(spec: &'static Spec, probe: Arc<dyn PackageProbe>) -> Reply {
    let Some(id) = identity_of(spec) else {
        return Reply::err("包渠道 spec 缺 Msix 身份,无从激活");
    };
    let precheck_id = id.clone();
    let precheck_probe = probe.clone();
    let precheck = tokio::task::spawn_blocking(move || precheck_probe.query(&precheck_id)).await;
    let registered = match precheck {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => return Reply::err(format!("激活前确认失败:{e}")),
        Err(e) => return Reply::err(format!("激活前确认任务崩溃:{e}")),
    };
    if registered.is_none() {
        return Reply::err(format!(
            "{} 尚未注册进系统,没有可激活的入口(先安装,或在系统里装好后回来刷新)",
            spec.name_cn
        ));
    }
    // AUMID 形状与注入面校验留在方言(单源),装配根只认它给的结果。
    // 校验的身份 = 上面查询用的那一份(`msix_identity`),不另取方言常量(档案 #2)。
    let Some(msix_id) = msix_identity(spec) else {
        return Reply::err("包渠道 spec 缺 Msix 身份,无从激活");
    };
    if let Err(e) = nanazip::activation(msix_id) {
        return Reply::err(format!("激活命令形状不合法:{e}"));
    }
    let activate_id = id.clone();
    let res = tokio::task::spawn_blocking(move || probe.activate(&activate_id)).await;
    match res {
        Ok(Ok(())) => Reply::ok(&serde_json::json!({
            "ok": true,
            "note": format!("已按 AUMID 请求打开 {}(百工不托管该进程,后续状态不追)", spec.name_cn),
        })),
        Ok(Err(e)) => Reply::err(format!("激活失败:{e}")),
        Err(e) => Reply::err(format!("激活任务崩溃:{e}")),
    }
}

/// 这一半步里**不该有**的动作:一律给可分辨的拒语,不返回成功。
/// 文案里点名"哪一半没接",机主才知道不是坏了而是还没做。
pub fn refuse(spec: &Spec, method: &str) -> Reply {
    Reply::err(format!(
        "{} 是包渠道形态(MSIX):{} 的接线还没做(只读半步已通,装卸链见 TASKS-NANAZIP.md §8)",
        spec.name_cn, method
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 判据本身:Msix+PackageRegistration 为真,解包形态为假。
    #[test]
    fn channel_test_reads_spec_not_id_list() {
        assert!(is_package_channel(nanazip::spec()));
        assert!(!is_package_channel(bg_modules::airsnip::spec()));
        assert!(identity_of(nanazip::spec()).is_some());
        assert!(identity_of(bg_modules::airsnip::spec()).is_none());
    }
}
