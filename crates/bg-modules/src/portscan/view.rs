//! JSON 投影层:把 `scan`/`ports`/`facts` 的既有事实**原样**投成下发 JSON。
//!
//! 为什么单开一个文件:`mod.rs` 归 xtask dialect 闸管(≤300 行,`xtask/src/gate.rs:50` 附近),
//! 而这一族是纯投影、零判据 —— 放这里既不把装配文件撑爆,也不立第二份真值
//! (每个键的值都直接读 `facts`/`spec`/`ScanReport`,不重新措辞)。

use serde_json::{json, Value};

use super::facts;
use super::ports;
use super::proxy;
use super::scan::{ProxyOutcome, ScanReport};

/// 扫描结果 → 下发 JSON(进度/四态计数/端口表全取同一次 [`ScanReport`],不另立真值)。
pub fn report(target: &str, r: &ScanReport) -> Value {
    let rows: Vec<Value> = r
        .rows
        .iter()
        .map(|row| {
            json!({
                "port": row.port,
                "status": row.status,
                "service": row.service,
                "serviceBasis": row.service_basis,
                "banner": row.banner,
                "fingerprint": row.fingerprint,
                "latencyMs": row.latency_ms,
                "says": row.says,
            })
        })
        .collect();
    let percent = if r.total == 0 {
        0
    } else {
        (r.scanned as u64 * 100) / r.total as u64
    };
    json!({
        "ok": true,
        "target": target,
        "status": r.status,
        "incomplete": r.status != "complete",
        "progress": { "scanned": r.scanned, "total": r.total, "open": r.open },
        "counts": {
            "open": r.open,
            "closed": r.closed,
            "noAnswer": r.no_answer,
            "indeterminate": r.indeterminate,
        },
        "percent": percent,
        "workers": r.workers,
        "durationMs": r.duration_ms,
        "ports": rows,
        "stateSays": {
            "open": facts::SAY_OPEN,
            "closed": facts::SAY_CLOSED,
            "no_answer": facts::SAY_NO_ANSWER,
            "indeterminate": facts::SAY_INDETERMINATE,
        },
        "says": r.says(target),
    })
}

/// 一次代理体检 → 下发 JSON(`note` 是出口端点的协议/解析偏差声明,单源在 `proxy`)。
pub fn proxy_view(o: &ProxyOutcome, note: &str) -> Value {
    let rows: Vec<Value> = o
        .rows
        .iter()
        .map(|r| {
            json!({
                "source": r.source,
                "ip": r.ip,
                "error": r.error,
                "latencyMs": r.latency_ms,
            })
        })
        .collect();
    json!({
        "ok": true,
        "stage": "proxy",
        "addr": o.addr,
        "proxyOk": o.ok,
        "egressIp": o.egress_ip,
        "egressSource": o.egress_source,
        "agree": o.agree,
        "answered": o.answered,
        "probes": rows,
        "latencyMs": o.latency_ms,
        "error": o.error,
        "note": note,
        "says": o.says(),
    })
}

/// 计划屏(字段表 + 三个数 + 四态 + 红线 + 偏离清单;全是 facts/spec 的对外投影)。
pub fn plan() -> Value {
    let endpoints: Vec<Value> = facts::EGRESS_ENDPOINTS
        .iter()
        .map(|(host, _, port, path)| json!({ "host": host, "port": port, "path": path }))
        .collect();
    json!({
        "fields": facts::PORT_FIELDS,
        "status": facts::STATUS_KEYS,
        "states": {
            "open": facts::SAY_OPEN,
            "closed": facts::SAY_CLOSED,
            "noAnswer": facts::SAY_NO_ANSWER,
            "indeterminate": facts::SAY_INDETERMINATE,
            "origin": facts::FOUR_STATES_ORIGIN,
        },
        "progressKeys": facts::PROGRESS_KEYS,
        "verdictNote": facts::HONEST_EMPTY,
        "maxConcurrency": facts::MAX_CONCURRENCY,
        "defaultConcurrency": facts::DEFAULT_CONCURRENCY,
        "probeTimeoutMs": facts::DEFAULT_PROBE_TIMEOUT_MS,
        "maxTimeoutMs": facts::MAX_PROBE_TIMEOUT_MS,
        "maxPorts": facts::MAX_TARGET_PORTS,
        "portBounds": [facts::MIN_PORT, facts::MAX_PORT],
        "rateLimit": {
            "recommendedMs": facts::RATE_LIMIT_RECOMMENDED_MS,
            "origin": "hanxi models.go:19 / scanner.go:341-343"
        },
        "proxyBudget": {
            "defaultMs": facts::PROXY_CHECK_DEFAULT_TIMEOUT_MS,
            "minMs": facts::PROXY_CHECK_MIN_TIMEOUT_MS,
            "maxMs": facts::PROXY_CHECK_MAX_TIMEOUT_MS,
            "kinds": proxy::KINDS,
            "pickMode": proxy::PICK_MODE_NOTE
        },
        "egress": {
            "endpoints": endpoints,
            "origin": "hanxi netx/proxydial.go:299-305(协议降为明文,见 facts::DEVIATIONS)"
        },
        "protocol": {
            "undetermined": facts::PROTOCOL_UNDETERMINED_SAYS,
            "tlsGap": facts::TLS_GAP_SAYS,
            "patterns": facts::FINGERPRINT_ORIGINS
        },
        "range": { "note": facts::RANGE_ALLOWED_NOTE, "origin": facts::RANGE_REDLINE_ORIGIN },
        "presets": ports::PRESETS.len(),
        "deviations": facts::DEVIATIONS,
        "capKey": super::spec::CAP_SWITCH_KEY,
        "verbs": super::spec::ALL_VERBS,
        "engine": facts::ENGINE_READY,
        "iconTrack": facts::NAV_ICON,
        "probeReplaced": super::has_probe(),
    })
}

/// 敏感面声明(本家轴:主动出网 + 一次性代理凭据)。
pub fn sensitivity() -> Value {
    json!({
        "outbound": facts::OUTBOUND_DECLARATION,
        "redline": facts::RANGE_REDLINE_REFUSAL,
        "egressException": facts::EGRESS_EXCEPTION_NOTE,
        "credential": facts::CREDENTIAL_NOTE,
        "log": facts::LOG_PROJECTION,
        "gate": facts::GATE_MANDATE,
    })
}

/// 预设端口表(纯静态数据,不过闸;`presets.go:4-43` 逐字)。
pub fn presets_view() -> Value {
    let groups: Vec<Value> = ports::PRESETS
        .iter()
        .map(|g| {
            json!({
                "key": g.key,
                "name": g.name,
                "description": g.description,
                "ports": g.ports,
            })
        })
        .collect();
    json!({ "ok": true, "presets": groups, "origin": "hanxi presets.go:4-43" })
}
