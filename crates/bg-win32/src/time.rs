//! 本地时区偏置(`GetDynamicTimeZoneInformation`)—— 宿主日志按日期轮转的档名必须与
//! **机主眼里的今天**同一天。实测事故:2026-12-05 凌晨写出的档名是 `app-2026-12-04.log`,
//! 机主读成"昨天的日志丢了"(bg-kernel 侧 `logging::set_local_offset_min` 的默认 0 = UTC 档)。
//!
//! # 为什么需要本层
//! Rust 标准库没有本地时区(只有 `SystemTime`,按 UTC 走),要拿"本机 UTC 偏移"只能问 Win32。
//! 本 crate 是 unsafe 唯一居所,所以这个查询放在这里,bg-kernel 只接一个 `i32`。
//!
//! # Win32 的符号约定(翻一次,别翻两次)
//! `TIME_ZONE_INFORMATION.Bias` 的定义是 **"UTC = 本地时间 − Bias"**,即**东经为负**:
//! 北京 `Bias = -480`、美东 `Bias = 300`。上层要的是**东为正**(北京 +480),
//! 所以这里统一取负号一次。写两遍负号 = 差一天,正对着上面那起事故。
//!
//! # 生效档怎么选(`Active`)
//! `GetDynamicTimeZoneInformation` 返回的是"此刻按哪一档生效":
//! - `TIME_ZONE_ID_STANDARD`(1) → 有效偏置 = `Bias + StandardBias`;
//! - `TIME_ZONE_ID_DAYLIGHT`(2) → 有效偏置 = `Bias + DaylightBias`(夏令时通常是**负**的
//!   `DaylightBias = -60`,叠加后本地更快一小时);
//! - `TIME_ZONE_ID_UNKNOWN`(0) → 该时区没有夏令时切换 → 按 `StandardBias` 算
//!   (现代 Windows 对无 DST 的时区给的就是 0,北京属于这一档);
//! - `TIME_ZONE_ID_INVALID`(`0xFFFFFFFF`) → **查询失败**:函数设了 last error。
//!   这条**不折成 0 交出去**:0 是"合法的 UTC 档",把失败冒充成它会静默重现上面的事故,
//!   所以走 [`Error::Win32`] 上抛,由 [`local_offset_min`] 在调用点显式回落(并记日志)。

use crate::Error;

/// 此刻系统按哪一档时区生效(纯类型:`TIME_ZONE_ID_*` 的数字不外泄给上层)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Active {
    /// 该时区没有夏令时切换(按标准档算)。
    Unknown,
    /// 标准时(冬令时)。
    Standard,
    /// 夏令时。
    Daylight,
}

/// `GetDynamicTimeZoneInformation` 的返回值档。
///
/// 数字取自本机 SDK:`winnt.h:14755-14757` 实测 `TIME_ZONE_ID_UNKNOWN 0` /
/// `TIME_ZONE_ID_STANDARD 1` / `TIME_ZONE_ID_DAYLIGHT 2`;`TIME_ZONE_ID_INVALID`
/// 用 windows-0.62 给的同名常量(`Win32::System::Time`,值 `0xFFFFFFFF`)。
/// 之所以自己写这三个数:windows 把常量放在 `Win32_System_SystemServices` 特性里,
/// 多开一格会让整个 `windows` 大包重编(并行子任务的构建排队),而这三行字面量
/// 由 [`active_of`] 的离线表 + 本机对照测试钉住,不会烂掉。
pub(crate) const ID_UNKNOWN: u32 = 0;
pub(crate) const ID_STANDARD: u32 = 1;
pub(crate) const ID_DAYLIGHT: u32 = 2;

/// 返回值 → 生效档(纯函数)。SDK 还会给出 `3`(历史档 `TIME_ZONE_ID_OBSOLETE_1`,
/// 现在的系统不会再返回)以及任何脏数据:那些一律按 [`Active::Unknown`] 读 ——
/// 没有可依据的夏令时切换时,标准档是唯一说得通的读法(报错归 `TIME_ZONE_ID_INVALID`,
/// 那条在 [`local_offset`] 里就拦下了)。
pub const fn active_of(id: u32) -> Active {
    match id {
        ID_DAYLIGHT => Active::Daylight,
        ID_STANDARD => Active::Standard,
        ID_UNKNOWN => Active::Unknown,
        _ => Active::Unknown,
    }
}

/// 三档 bias → **东为正**的分钟偏置(纯函数,全平台可测)。
///
/// 只做两件事:按生效档挑加哪一项,再把 Win32 的"西为正"翻成"东为正"(**翻一次**)。
/// `i32` 装得下真实范围(±14h = ±840 分钟),但仍用 saturating 加法:注册表被人改坏出一个
/// 离谱的 bias 时,宁可贴边,也不要 debug 下 panic / release 下绕回成一个反号的小数
/// (那又是"差一天"那一族)。
pub const fn offset_min_of(
    active: Active,
    bias: i32,
    standard_bias: i32,
    daylight_bias: i32,
) -> i32 {
    // DaylightBias / StandardBias 与 Bias 同一套符号约定(西为正),先叠加再翻号。
    let extra = match active {
        Active::Daylight => daylight_bias,
        // UNKNOWN = 该时区无夏令时切换:按标准档算(实测北京给 StandardBias = 0)
        Active::Unknown | Active::Standard => standard_bias,
    };
    // 先加(饱和)再翻号,翻号放在 i64 上做:`-(i32::MIN)` 本身会溢出,
    // 而"贴边"才是我们要的语义(debug 下不该 panic,release 下不该绕回成正数)。
    let sum = bias.saturating_add(extra) as i64;
    let neg = -sum;
    if neg > i32::MAX as i64 {
        i32::MAX
    } else if neg < i32::MIN as i64 {
        i32::MIN
    } else {
        neg as i32
    }
}

/// 查询本机当前生效的时区偏置(分钟,东为正)。
///
/// 失败(含非 Windows)一律上抛,**不返回 0**:`0` 在日志侧是一条完全合法的 UTC 档名,
/// 把它当失败值交出去,失败就再也看不见了(档案 #17:收下摘要不校验)。
#[cfg(windows)]
pub fn local_offset() -> crate::Result<i32> {
    use windows::Win32::System::Time::{
        GetDynamicTimeZoneInformation, DYNAMIC_TIME_ZONE_INFORMATION, TIME_ZONE_ID_INVALID,
    };

    let mut info = DYNAMIC_TIME_ZONE_INFORMATION::default();
    let id = unsafe { GetDynamicTimeZoneInformation(&mut info) };
    if id == TIME_ZONE_ID_INVALID {
        // 函数设了 last error(常见原因:时区数据损坏)。这条**不折成 0** 交出去,
        // 见模块头"0 是合法的 UTC 档"。
        return Err(Error::Win32 {
            api: "GetDynamicTimeZoneInformation",
            code: crate::last_error(),
        });
    }
    Ok(offset_min_of(
        active_of(id),
        info.Bias,
        info.StandardBias,
        info.DaylightBias,
    ))
}

/// 非 Windows:没有 Win32 时区面。返回 [`Error::NotWired`],让调用方**自己决定**回落值;
/// 装配根若直接用 [`local_offset_min`],拿到的 0 意味着档名按 UTC(会慢一天,见模块头)。
#[cfg(not(windows))]
pub fn local_offset() -> crate::Result<i32> {
    Err(Error::NotWired {
        api: "GetDynamicTimeZoneInformation",
    })
}

/// 给 bg-kernel 接线用的**一档次品**:失败回落 0(= UTC 档名)。
///
/// 回落必须**看得见**:调用点应当把返回值与 [`local_offset`] 的结果一起记日志
/// (装配根里 `logging::set_local_offset_min(bg_win32::time::local_offset_min())` 之前
/// 先 `let _ = bg_win32::time::local_offset()` 打一条 warn)。要"失败就报错"的语义,
/// 请直接用 [`local_offset`]。
pub fn local_offset_min() -> i32 {
    local_offset().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 映射表:钉住**翻号只做一次**、生效档选对、以及南半球样本。
    /// 数值全部按 Win32 文档口径手推(西为正的 Bias → 东为正的分钟),与本机时区无关。
    #[test]
    fn offset_table_across_zones_and_active_days() {
        // 北京(UTC+8,无夏令时):Win32 Bias = -480,两档 bias 都是 0
        assert_eq!(offset_min_of(Active::Unknown, -480, 0, 0), 480);
        assert_eq!(offset_min_of(Active::Standard, -480, 0, 0), 480);
        // 系统即便把北京报成 STANDARD 也一样(没有夏令时可加)
        assert_eq!(offset_min_of(Active::Daylight, -480, 0, 0), 480);

        // 美东(标准 UTC-5 / 夏令 UTC-4):Bias = 300,DaylightBias = -60
        assert_eq!(offset_min_of(Active::Standard, 300, 0, -60), -300);
        assert_eq!(offset_min_of(Active::Daylight, 300, 0, -60), -240);
        assert_eq!(offset_min_of(Active::Unknown, 300, 0, -60), -300);

        // 悉尼(南半球,标准 UTC+10 / 夏令 UTC+11):Bias = -600,DaylightBias = -60
        assert_eq!(offset_min_of(Active::Standard, -600, 0, -60), 600);
        assert_eq!(offset_min_of(Active::Daylight, -600, 0, -60), 660);

        // 圣地亚哥(历史上 StandardBias 非 0 的形态):Bias = 240,StandardBias = 0,Daylight = -60
        assert_eq!(offset_min_of(Active::Daylight, 240, 0, -60), -180);

        // 半小时/四十五分钟时区:印度 UTC+5:30 → Bias = -330
        assert_eq!(offset_min_of(Active::Unknown, -330, 0, 0), 330);
        // 尼泊尔 UTC+5:45 → -345
        assert_eq!(offset_min_of(Active::Unknown, -345, 0, 0), 345);

        // UTC 本身:0(与"查询失败"同一个数,所以失败必须走 Err,见 local_offset)
        assert_eq!(offset_min_of(Active::Unknown, 0, 0, 0), 0);

        // 坏数据(注册表被改出一个离谱的 bias)不许绕回成反号的小值:贴边饱和
        assert_eq!(offset_min_of(Active::Unknown, i32::MIN, -1, 0), i32::MAX);
    }

    /// 生效档映射:三个 `TIME_ZONE_ID_*` 各归各的档,未知值不退化成"猜一个"。
    #[test]
    fn active_of_maps_sdk_ids() {
        assert_eq!(active_of(ID_UNKNOWN), Active::Unknown);
        assert_eq!(active_of(ID_STANDARD), Active::Standard);
        assert_eq!(active_of(ID_DAYLIGHT), Active::Daylight);
        // INVALID 不会走到这里(local_offset 先拦成 Err),但未知值必须有确定的读法
        assert_eq!(active_of(0xFFFF_FFFF), Active::Unknown);
        assert_eq!(active_of(7), Active::Unknown);
    }

    /// 生效档与 Win32 返回值的对应关系(纯函数档,不依赖本机时区)。
    #[test]
    fn daylight_is_the_only_arm_that_adds_daylight_bias() {
        let (bias, std_b, dl_b) = (300, 11, 22);
        assert_eq!(
            offset_min_of(Active::Standard, bias, std_b, dl_b),
            -(bias + std_b)
        );
        assert_eq!(
            offset_min_of(Active::Daylight, bias, std_b, dl_b),
            -(bias + dl_b)
        );
        assert_eq!(
            offset_min_of(Active::Unknown, bias, std_b, dl_b),
            -(bias + std_b)
        );
    }

    /// 本机现场:查询必须成功(不是 NotWired 也不是 INVALID),且落在真实时区偏移范围内。
    /// 具体值随机主时区变,所以只钉"查得到 + 合理域",不钉 480。
    #[cfg(windows)]
    #[test]
    fn machine_offset_is_queryable_and_in_range() {
        let v = local_offset().expect("本机必须查得到时区偏置(查不到 = 档名会退回 UTC)");
        assert!(
            (-840..=840).contains(&v),
            "偏置 {v} 分钟不在 ±14h 之内,翻号或叠加算错了"
        );
        assert_eq!(local_offset_min(), v, "一档次品与真值必须同源");
    }
}
