//! B8 尾账(断点续传)集成回归闸:**离线**跑真 HTTP —— 本地 `TcpListener` 起最小
//! HTTP/1.1 服务器,造四档远端:①支持 Range 返 206、②不支持 Range 返 200 全量、
//! ③416 越界、④下到一半掐断连接。判据钉在四条上:
//! - 续传后字节数与整体摘要逐字正确(摘要走既有校验口径,不另立算法);
//! - 不支持分段的家**不许假装续传**(整件重下,连分段请求都不该发出去);
//! - 「重启」(第二次 download 调用)凭 `<半件>.resume.json` 指纹账认领续传,
//!   账实不符(长度 / 校验器)即整件重下;
//! - 取消在**续传段**里生效时,半件与指纹账一起清干净(D33 零残留,判据④)。
//!
//! 纪律:全程只连 127.0.0.1(`LocalOnly` 把 `asset_urls` 拼出的镜像候选判成致命档,
//! 一次用完不外发),不碰任何真上游,不碰在册软件。

#![allow(clippy::needless_range_loop)]

use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha2::{Digest, Sha256};

use bg_artifact::fetch::{
    self, download_with, DiskBudget, DownloadOpts, Fail, HttpTransport, Opened, Resume,
    ResumeProbe, Transport,
};
use bg_artifact::{Cancel, Error};

// ============================ 服务器档(本地 TcpListener) ============================

/// 一条请求的回话档。脚本按请求顺序逐个消费,用尽后停在最后一档(轮次不精确的
/// 场景不把测试写脆;关键档用请求日志逐条断言)。
#[derive(Clone)]
enum Step {
    /// 支持 Range:无 Range → 200 全量;`bytes=S-` / `bytes=S-E` → 206 对段;S 越界 → 416
    RangeOk,
    /// 不支持 Range:任何请求(含 `bytes=0-0` 探针)→ 200 全量,Range 头直接无视
    Plain,
    /// 掐断:200 + 声明 `declared` 的 Content-Length,只吐 `body` 的前 `send` 个字节
    /// 就断线(`body` 独立于"真货",造"旧大货掐在半路、随后换成小货"这类档位)
    Cut {
        declared: u64,
        send: usize,
        body: Vec<u8>,
    },
    /// 416 档:探针(`bytes=0-0`)→ 206 声称整件 `big`;任何 from>0 的分段请求 → 416;
    /// 无 Range 的整件请求 → 200 真货(比 `big` 短 —— 中途换货的形态)
    TooFar { big: u64 },
}

struct Srv {
    data: Vec<u8>,
    etag: String,
    script: Vec<Step>,
    next: usize,
    /// 每请求一行 `"GET /a.zip HTTP/1.1 range=Some((100000, None))"`,判据用它钉
    log: Vec<String>,
    /// 累计响应体字节:「前缀没被重下」的证据就从这里算
    served: u64,
}

#[derive(Clone)]
struct SrvHandle(Arc<Mutex<Srv>>);

impl SrvHandle {
    fn log(&self) -> Vec<String> {
        self.0.lock().unwrap().log.clone()
    }
    fn served(&self) -> u64 {
        self.0.lock().unwrap().served
    }
}

fn spawn_server(data: Vec<u8>, etag: &str, script: Vec<Step>) -> (String, SrvHandle) {
    let ln = TcpListener::bind("127.0.0.1:0").expect("本地监听起不来");
    let port = ln.local_addr().unwrap().port();
    let st = Arc::new(Mutex::new(Srv {
        data,
        etag: etag.to_string(),
        script,
        next: 0,
        log: Vec::new(),
        served: 0,
    }));
    let worker = SrvHandle(st.clone());
    std::thread::spawn(move || {
        for conn in ln.incoming().flatten() {
            handle(conn, &worker);
        }
    });
    (format!("http://127.0.0.1:{port}/a.zip"), SrvHandle(st))
}

fn handle(mut sock: TcpStream, st: &SrvHandle) {
    let _ = sock.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = sock.set_write_timeout(Some(Duration::from_secs(15)));
    let head = read_head(&mut sock);
    let range = parse_range(&head);
    let first_line = head.lines().next().unwrap_or("").to_string();
    let (step, data, etag) = {
        let mut g = st.0.lock().unwrap();
        g.log.push(format!("{first_line} range={range:?}"));
        let i = g.next.min(g.script.len() - 1);
        g.next += 1;
        (g.script[i].clone(), g.data.clone(), g.etag.clone())
    };
    let len = data.len() as u64;
    let mut sent: u64 = 0;
    match step {
        Step::RangeOk => match range {
            Some((s, e)) if s < len => {
                let end = e.unwrap_or(len - 1).min(len - 1);
                let body = &data[s as usize..=end as usize];
                write_206(&mut sock, s, end, len, body, &etag);
                sent = body.len() as u64;
            }
            Some((_, _)) => write_416(&mut sock, len, &etag),
            None => {
                write_200(&mut sock, &data, &etag);
                sent = len;
            }
        },
        Step::Plain => {
            // 连探针都回 200 全量 = "不支持分段"的诚实形态(Range 头被无视)
            write_200(&mut sock, &data, &etag);
            sent = len;
        }
        Step::Cut {
            declared,
            send: n,
            body: cut_body,
        } => {
            let body = &cut_body[..n.min(cut_body.len())];
            // 声明整件长度、只吐一截就断线:上游看到短读 EOF 或 io 断,都是瞬时档
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {declared}\r\nETag: {etag}\r\nConnection: close\r\n\r\n"
            );
            let _ = sock.write_all(hdr.as_bytes());
            let _ = sock.write_all(body);
            let _ = sock.flush();
            sent = body.len() as u64;
        }
        Step::TooFar { big } => match range {
            Some((0, Some(0))) => {
                // 探针:206 声称整件 big(与半件账一致 → 认领会通过)
                let probe_body = &data[..1.min(data.len())];
                write_206(&mut sock, 0, 0, big, probe_body, &etag);
                sent = probe_body.len() as u64;
            }
            Some((s, _)) if s > 0 => write_416(&mut sock, big, &etag),
            _ => {
                // 整件请求:回真货(比声称的 big 短)
                write_200(&mut sock, &data, &etag);
                sent = len;
            }
        },
    }
    st.0.lock().unwrap().served += sent;
}

fn write_200(sock: &mut TcpStream, body: &[u8], etag: &str) {
    let hdr = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: {etag}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = sock.write_all(hdr.as_bytes());
    let _ = sock.write_all(body);
    let _ = sock.flush();
}

fn write_206(sock: &mut TcpStream, s: u64, e: u64, total: u64, body: &[u8], etag: &str) {
    let hdr = format!(
        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {s}-{e}/{total}\r\nETag: {etag}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = sock.write_all(hdr.as_bytes());
    let _ = sock.write_all(body);
    let _ = sock.flush();
}

fn write_416(sock: &mut TcpStream, total: u64, etag: &str) {
    let hdr = format!(
        "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\nETag: {etag}\r\nConnection: close\r\n\r\n"
    );
    let _ = sock.write_all(hdr.as_bytes());
    let _ = sock.flush();
}

/// 逐字节读到 `\r\n\r\n`(请求头很小,不值得上 BufReader 的生命周期管理)。
fn read_head(sock: &mut TcpStream) -> String {
    let mut buf: Vec<u8> = Vec::new();
    let mut b = [0u8; 1];
    while buf.len() < 8192 {
        match sock.read(&mut b) {
            Ok(0) => break,
            Ok(_) => {
                buf.push(b[0]);
                if buf.ends_with(b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// `Range: bytes=S-` / `bytes=S-E` → Some((S, Option<E>));缺头 → None(大小写不敏感)。
fn parse_range(head: &str) -> Option<(u64, Option<u64>)> {
    for line in head.lines() {
        let l = line.to_ascii_lowercase();
        let Some(v) = l.strip_prefix("range:") else {
            continue;
        };
        let spec = v.trim().strip_prefix("bytes=")?;
        let (a, b) = spec.split_once('-')?;
        let start = a.trim().parse::<u64>().ok()?;
        let end = if b.trim().is_empty() {
            None
        } else {
            b.trim().parse::<u64>().ok()
        };
        return Some((start, end));
    }
    None
}

// ============================ 测试接缝 ============================

/// 只放行本地直链:`asset_urls` 给任何 URL 拼的镜像候选(`https://ghfast.top/http://127...`)
/// 真发出去就是外网依赖,违反"回归闸离线可跑"。判致命档 = 每家用一次、瞬时换完,
/// 判据本身仍然全走真 [`HttpTransport`] + 真 socket。
struct LocalOnly(HttpTransport);

impl LocalOnly {
    fn local(url: &str) -> bool {
        url.starts_with("http://127.0.0.1:")
    }
    fn blocked(url: &str) -> Fail {
        Fail::Fatal(Error::Fetch {
            url: url.to_string(),
            reason: "集成测试禁外发(镜像候选在测试侧直接判死)".into(),
        })
    }
}

impl Transport for LocalOnly {
    fn open(&mut self, url: &str) -> std::result::Result<(Box<dyn Read + Send>, u64), Fail> {
        if Self::local(url) {
            self.0.open(url)
        } else {
            Err(Self::blocked(url))
        }
    }
    fn open_at(&mut self, url: &str, from: u64) -> std::result::Result<Opened, Fail> {
        if Self::local(url) {
            self.0.open_at(url, from)
        } else {
            Err(Self::blocked(url))
        }
    }
    fn probe_resume(&mut self, url: &str) -> Option<ResumeProbe> {
        Self::local(url).then(|| self.0.probe_resume(url)).flatten()
    }
}

fn resume_opts() -> DownloadOpts {
    DownloadOpts {
        attempts: 3,
        backoff: Duration::from_millis(1),
        disk: DiskBudget::default(),
        resume: true,
    }
}

fn sandbox(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("bgrs_{}_{}_{}", std::process::id(), tag, nanos));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn payload(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i as u64 % 251) as u8).collect()
}

fn sha256_of(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn leftovers(dir: &std::path::Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// 进度口径判据:整段回调序列字节数单调不降、不超过 total、末帧收齐。
fn assert_progress_sound(prog: &[(u64, u64)], total: u64) {
    assert!(!prog.is_empty(), "一条进度都没报 = 口径断了");
    assert!(
        prog.windows(2).all(|w| w[0].0 <= w[1].0),
        "进度字节数回跳了(续传不许谎报/倒带): {prog:?}"
    );
    assert!(
        prog.iter().all(|&(_, t)| t == total),
        "total 口径漂移: {prog:?}"
    );
    assert_eq!(prog.last().unwrap().0, total, "末帧没收齐: {prog:?}");
}

// ============================ 三档服务器的传输层直测 ============================

/// HttpTransport 对三档远端的回话必须逐字正确:206 档(探针 Some + 段可信)、
/// 200 档(探针 None + 开链如实报"整件")、416 档(too_far 位)。
#[test]
fn three_server_tiers_probe_and_open_over_real_http() {
    let data = payload(4096);
    // ① 支持 Range
    let (url, _srv) = spawn_server(data.clone(), "\"E1\"", vec![Step::RangeOk]);
    let mut t = HttpTransport;
    let p = t
        .probe_resume(&url)
        .expect("支持 Range 的家,bytes=0-0 实测 206 必须探出 Some");
    assert_eq!(
        p.total,
        data.len() as u64,
        "整件长度从 Content-Range 的 /N 复原"
    );
    assert_eq!(p.validator.as_deref(), Some("\"E1\""), "ETag 入指纹账");
    let mut o = t.open_at(&url, 1000).unwrap();
    assert!(
        o.partial && o.start == 1000 && !o.too_far,
        "206 回执三件套不对"
    );
    assert_eq!(o.total, data.len() as u64);
    let mut seg = Vec::new();
    o.body.read_to_end(&mut seg).unwrap();
    assert_eq!(seg, data[1000..], "段体必须逐字等于 [1000..]");
    let far = t.open_at(&url, 999_999).unwrap();
    assert!(far.too_far && !far.partial, "越界分段该折成 too_far 档");

    // ② 不支持 Range:探针与开链都不许被当成"能续"
    let (purl, _p) = spawn_server(data.clone(), "\"E2\"", vec![Step::Plain]);
    let mut t2 = HttpTransport;
    assert!(
        t2.probe_resume(&purl).is_none(),
        "bytes=0-0 回 200 = 无视 Range = 不支持,不许假认"
    );
    let mut o2 = t2.open_at(&purl, 1000).unwrap();
    assert!(!o2.partial && !o2.too_far, "200 回分段请求必须按整件归档");
    let mut all = Vec::new();
    o2.body.read_to_end(&mut all).unwrap();
    assert_eq!(all, data);
}

// ============================ 续传主场景 ============================

/// 下到一半掐断 → 同一次调用内续传:字节数、整体摘要逐字正确;前缀一个字节没重下;
/// 进度单调不谎报;成功后半件与账零残留。
#[test]
fn cutoff_mid_download_resumes_to_exact_bytes_and_digest() {
    let data = payload(300_000);
    let digest = format!("sha256:{}", sha256_of(&data));
    let (url, srv) = spawn_server(
        data.clone(),
        "\"E-cut\"",
        vec![
            Step::Cut {
                declared: data.len() as u64,
                send: 100_000,
                body: data.clone(),
            },
            Step::RangeOk,
        ],
    );
    let dir = sandbox("cut");
    let dest = dir.join("pkg.zip");
    let mut prog: Vec<(u64, u64)> = Vec::new();
    let mut cb = |d: u64, t: u64| prog.push((d, t));
    let r = download_with(
        &url,
        Some(&digest),
        &dest,
        &Cancel::new(),
        &resume_opts(),
        &mut cb,
        &mut LocalOnly(HttpTransport),
    );
    assert!(r.is_ok(), "掐断后同址续传该成: {r:?}");
    assert_eq!(
        fs::read(&dest).unwrap(),
        data,
        "续传拼接后的字节必须逐字正确"
    );
    assert_eq!(
        leftovers(&dir),
        vec!["pkg.zip".to_string()],
        "成功后半件与指纹账都必须收净"
    );
    // 真续了:探针 1 字节 + 剩余段,前缀没重下(整件重下来会是 300000+200000 这个量级)
    assert_eq!(
        srv.served(),
        data.len() as u64 + 1,
        "响应体总量 = 掐断前 100000 + 探针 1 + 续段 200000;虚增 = 前缀被重下"
    );
    let log = srv.log();
    assert!(
        log.iter().any(|l| l.contains("range=Some((0, Some(0)))")),
        "续传前先问了一句 bytes=0-0: {log:?}"
    );
    assert!(
        log.iter().any(|l| l.contains("range=Some((100000, None))")),
        "分段请求从掐断字节起: {log:?}"
    );
    assert_progress_sound(&prog, data.len() as u64);
    assert!(
        prog.iter().any(|&(d, _)| d == 100_000),
        "续传轮第一帧如实报已在盘的 100000(不回零、不双计): {prog:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// 不支持 Range 的家:探针问出"不支持"→ 整件重下,**连分段请求都不许发出去**
/// (不许假装续传);账件不留。
#[test]
fn no_range_server_redownloads_full_and_never_pretends() {
    let data = payload(300_000);
    let digest = format!("sha256:{}", sha256_of(&data));
    let (url, srv) = spawn_server(
        data.clone(),
        "\"E-norange\"",
        vec![
            Step::Cut {
                declared: data.len() as u64,
                send: 100_000,
                body: data.clone(),
            },
            Step::Plain,
        ],
    );
    let dir = sandbox("norange");
    let dest = dir.join("pkg.zip");
    let mut prog: Vec<(u64, u64)> = Vec::new();
    let mut cb = |d: u64, t: u64| prog.push((d, t));
    let r = download_with(
        &url,
        Some(&digest),
        &dest,
        &Cancel::new(),
        &resume_opts(),
        &mut cb,
        &mut LocalOnly(HttpTransport),
    );
    assert!(r.is_ok(), "不支持续传也该正常下完(整件重下): {r:?}");
    assert_eq!(fs::read(&dest).unwrap(), data);
    assert_eq!(leftovers(&dir), vec!["pkg.zip".to_string()]);
    let log = srv.log();
    assert!(
        log.iter().any(|l| l.contains("range=Some((0, Some(0)))")),
        "问过才知道不支持(判据①的问句): {log:?}"
    );
    assert!(
        !log.iter().any(|l| l.contains("range=Some((100000")),
        "问出不支持之后还发分段请求 = 假装续传: {log:?}"
    );
    // 整件重下是诚实档:回跳允许,但末帧必须收齐、无帧越界
    assert_eq!(prog.last(), Some(&(data.len() as u64, data.len() as u64)));
    assert!(prog.iter().all(|&(d, t)| d <= t && t == data.len() as u64));
    let _ = fs::remove_dir_all(&dir);
}

/// 416 越界:账上长度探活通过、真开分段却被 416 打脸(探测与开链之间换货)——
/// 半件当场作废、整件重开,本轮就该下完,不烧重试次数也不留假账。
#[test]
fn range_416_out_of_bounds_voids_half_and_finishes_full() {
    let data = payload(900); // 真货(比掐断时声称的短)
    let declared = 200_000u64;
    let digest = format!("sha256:{}", sha256_of(&data));
    let (url, srv) = spawn_server(
        data.clone(),
        "\"E-416\"",
        vec![
            Step::Cut {
                declared,
                send: 5_000,
                body: payload(declared as usize), // "旧大货":掐断时远端还是这一份
            },
            Step::TooFar { big: declared },
        ],
    );
    let dir = sandbox("too_far");
    let dest = dir.join("pkg.zip");
    let mut prog: Vec<(u64, u64)> = Vec::new();
    let mut cb = |d: u64, t: u64| prog.push((d, t));
    let r = download_with(
        &url,
        Some(&digest),
        &dest,
        &Cancel::new(),
        &resume_opts(),
        &mut cb,
        &mut LocalOnly(HttpTransport),
    );
    assert!(r.is_ok(), "416 应本轮作废半件整件重下并成功: {r:?}");
    assert_eq!(fs::read(&dest).unwrap(), data, "落位的是换货后的真整件");
    assert_eq!(leftovers(&dir), vec!["pkg.zip".to_string()]);
    let log = srv.log();
    assert!(
        log.iter().any(|l| l.contains("range=Some((5000, None))")),
        "确曾按账上 5000 起分段(随后被 416 打脸): {log:?}"
    );
    // 远端换货后的整件重下:total 随真货改口,末帧必须按新整件收齐
    assert_eq!(prog.last(), Some(&(data.len() as u64, data.len() as u64)));
    let _ = fs::remove_dir_all(&dir);
}

/// 「重启续传」:第一次调用掐断收场(attempts=1),半件 + `.resume.json` 留盘等下次;
/// 第二次调用凭账认领,从断点字节接着下 —— 前缀不重下,进度跨调用不回跳。
#[test]
fn restart_between_downloads_resumes_from_ledger_and_progress_keeps_rising() {
    let data = payload(300_000);
    let digest = format!("sha256:{}", sha256_of(&data));
    let (url, srv) = spawn_server(
        data.clone(),
        "\"E-restart\"",
        vec![
            Step::Cut {
                declared: data.len() as u64,
                send: 100_000,
                body: data.clone(),
            },
            Step::RangeOk,
        ],
    );
    let dir = sandbox("restart");
    let dest = dir.join("pkg.zip");
    let (part, ledger) = fetch::half_paths(&dest);

    // 第一趟:掐断 + attempts 用尽 = 如实报失败,但半件与账留盘(续传的定义)
    let mut prog1: Vec<u64> = Vec::new();
    let o1 = DownloadOpts {
        attempts: 1,
        ..resume_opts()
    };
    let r1 = download_with(
        &url,
        Some(&digest),
        &dest,
        &Cancel::new(),
        &o1,
        &mut |d, _t| prog1.push(d),
        &mut LocalOnly(HttpTransport),
    );
    assert!(
        matches!(r1, Err(Error::Fetch { .. })),
        "掐断后用尽次数的失败要如实报: {r1:?}"
    );
    assert!(!dest.exists(), "dest 要么不存在要么是完整包");
    assert_eq!(
        fs::read(&part).unwrap().len(),
        100_000,
        "半件留在盘上等下次(镜像轮换不许销它的账)"
    );
    let rec: Resume = serde_json::from_slice(&fs::read(&ledger).unwrap()).unwrap();
    assert_eq!(rec.bytes, 100_000, "指纹账记着已下字节数");
    assert_eq!(rec.total, Some(data.len() as u64), "整件长度入账(可空档)");
    assert_eq!(
        rec.validator.as_deref(),
        Some("\"E-restart\""),
        "强校验器入账"
    );
    let last1 = *prog1.last().unwrap();
    assert_eq!(last1, 100_000);

    // 第二趟(= "重启"后的新任务):认领 → 分段 → 收齐
    let mut prog2: Vec<u64> = Vec::new();
    let r2 = download_with(
        &url,
        Some(&digest),
        &dest,
        &Cancel::new(),
        &resume_opts(),
        &mut |d, _t| prog2.push(d),
        &mut LocalOnly(HttpTransport),
    );
    assert!(r2.is_ok(), "第二趟该凭账续成: {r2:?}");
    assert_eq!(fs::read(&dest).unwrap(), data);
    assert_eq!(
        leftovers(&dir),
        vec!["pkg.zip".to_string()],
        "续成后账件双清"
    );
    assert_eq!(
        prog2[0], last1,
        "重启后的第一帧从上次报到的字节继续(进度不因续传回跳或谎报)"
    );
    assert!(
        prog2.windows(2).all(|w| w[0] <= w[1]),
        "趟内也不回跳: {prog2:?}"
    );
    assert_eq!(
        srv.served(),
        data.len() as u64 + 2,
        "两趟各探针 1 字节 + 掐断 100000 + 续段 200000:前缀一字节没重下"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ============================ 账不符 → 整件重下 / 摘要兜底 ============================

/// 账上字节数与盘上半件实际长度不符(崩溃时账落后/件被外部动过)→ 拒认领,整件重下。
#[test]
fn ledger_length_mismatch_restarts_full() {
    let data = payload(50_000);
    let digest = format!("sha256:{}", sha256_of(&data));
    let (url, _srv) = spawn_server(data.clone(), "\"E-len\"", vec![Step::RangeOk]);
    let dir = sandbox("len");
    let dest = dir.join("pkg.zip");
    let (part, ledger) = fetch::half_paths(&dest);
    // 半件是真前缀,但账写少了 1 字节:件账不符 = 不许按账起跳
    fs::write(&part, &data[..40_000]).unwrap();
    let rec = Resume {
        url: url.clone(),
        bytes: 39_999,
        total: Some(data.len() as u64),
        validator: Some("\"E-len\"".into()),
    };
    fs::write(&ledger, serde_json::to_vec(&rec).unwrap()).unwrap();

    let r = download_with(
        &url,
        Some(&digest),
        &dest,
        &Cancel::new(),
        &resume_opts(),
        &mut |_, _| {},
        &mut LocalOnly(HttpTransport),
    );
    assert!(r.is_ok(), "账实不符该安静地整件重下: {r:?}");
    assert_eq!(
        fs::read(&dest).unwrap(),
        data,
        "落位的是完整整件,不是 39999 起的拼接"
    );
    assert_eq!(leftovers(&dir), vec!["pkg.zip".to_string()]);
    let _ = fs::remove_dir_all(&dir);
}

/// 账、长、ETag 全对但半件内容是**错的**(账被伪造 / 远端换货没换 ETag):
/// 续传拼完的整体摘要必须把它抓住 —— 判失败、件账俱灭,不留给下次一个假货。
#[test]
fn forged_prefix_caught_by_digest_and_leaves_nothing() {
    let data = payload(50_000);
    let digest = format!("sha256:{}", sha256_of(&data));
    let (url, srv) = spawn_server(data.clone(), "\"E-forged\"", vec![Step::RangeOk]);
    let dir = sandbox("forged");
    let dest = dir.join("pkg.zip");
    let (part, ledger) = fetch::half_paths(&dest);
    // 伪造的"前缀":长度与账一致、账里的 ETag 与服务器一致 → 认领会放行,
    // 能钉住它的只有整体摘要(判据③)
    let wrong: Vec<u8> = (0..40_000)
        .map(|i| ((i as u64 % 251) ^ 0x5A) as u8)
        .collect();
    fs::write(&part, &wrong).unwrap();
    let rec = Resume {
        url: url.clone(),
        bytes: 40_000,
        total: Some(data.len() as u64),
        validator: Some("\"E-forged\"".into()),
    };
    fs::write(&ledger, serde_json::to_vec(&rec).unwrap()).unwrap();

    let mut prog: Vec<(u64, u64)> = Vec::new();
    let mut cb = |d: u64, t: u64| prog.push((d, t));
    let r = download_with(
        &url,
        Some(&digest),
        &dest,
        &Cancel::new(),
        &resume_opts(),
        &mut cb,
        &mut LocalOnly(HttpTransport),
    );
    assert!(
        matches!(r, Err(Error::DigestMismatch { .. })),
        "拼接货的整体摘要不符必须判失败: {r:?}"
    );
    assert_eq!(
        leftovers(&dir),
        Vec::<String>::new(),
        "摘要不符 = 半件与指纹账都不许留(不许留给下次续一个假货)"
    );
    let log = srv.log();
    assert!(
        log.iter().any(|l| l.contains("range=Some((40000, None))")),
        "确实按伪造账续过(被抓的是摘要,不是认领): {log:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ============================ 取消在段中 = 零残留(判据④) ============================

/// 纯内存脚本链路(沿用 b8_gates 的机关风格:**取消落在续传段第几读是测试指定的事实**,
/// 不靠线程抢时序)。整件轮掐断 → 留账;续传轮段中按位 → 半件与 `.resume.json` 一起清。
#[test]
fn cancel_inside_resume_segment_wipes_half_and_ledger() {
    let data = payload(300 * 1024);
    let digest = format!("sha256:{}", sha256_of(&data));
    let dir = sandbox("cancel_seg");
    let dest = dir.join("pkg.zip");
    let (part, ledger) = fetch::half_paths(&dest);
    let cancel = Cancel::new();
    let mut tr = ScriptedResume {
        data: data.clone(),
        etag: "\"S1\"".to_string(),
        cut_at: 100 * 1024,
        cancel_at_read: 2,
        opens: 0,
        cancel: cancel.clone(),
    };
    let mut prog: Vec<(u64, u64)> = Vec::new();
    let mut cb = |d: u64, t: u64| prog.push((d, t));
    let r = download_with(
        "https://gh.example/a.zip",
        Some(&digest),
        &dest,
        &cancel,
        &resume_opts(),
        &mut cb,
        &mut tr,
    );
    assert!(
        matches!(r, Err(Error::Cancelled)),
        "取消档不折进失败: {r:?}"
    );
    assert_eq!(tr.opens, 2, "一轮整件掐断 + 一轮续传段,取消正落在第二段里");
    assert!(!dest.exists());
    assert!(!part.exists(), "段中取消:半件必须删");
    assert!(
        !ledger.exists(),
        "段中取消:指纹账(.resume.json)必须跟半件一起删,零残留"
    );
    assert_eq!(
        leftovers(&dir),
        Vec::<String>::new(),
        "取消后目录零残留(jsonstore 中间形 .json.tmp 也不许在)"
    );
    assert_progress_sound_upto(&prog);
    let _ = fs::remove_dir_all(&dir);
}

/// 回调序列只查单调不降(本件数据不追求末帧收齐 —— 半途取消了)。
fn assert_progress_sound_upto(prog: &[(u64, u64)]) {
    assert!(
        prog.windows(2).all(|w| w[0].0 <= w[1].0),
        "取消前的进度也不许回跳: {prog:?}"
    );
}

struct ScriptedResume {
    data: Vec<u8>,
    etag: String,
    /// 首轮整件:吐这么多字节就断流(瞬时档)
    cut_at: usize,
    /// 续传轮:第 N 次 read 时按下取消位(该块字节照常交付,让"块顶查位"必然撞上)
    cancel_at_read: usize,
    opens: usize,
    cancel: Cancel,
}

impl Transport for ScriptedResume {
    fn open(&mut self, url: &str) -> std::result::Result<(Box<dyn Read + Send>, u64), Fail> {
        self.open_at(url, 0).map(|o| (o.body, o.total))
    }
    fn probe_resume(&mut self, _url: &str) -> Option<ResumeProbe> {
        Some(ResumeProbe {
            validator: Some(self.etag.clone()),
            total: self.data.len() as u64,
        })
    }
    fn open_at(&mut self, _url: &str, from: u64) -> std::result::Result<Opened, Fail> {
        self.opens += 1;
        let total = self.data.len() as u64;
        if from == 0 {
            Ok(Opened {
                body: Box::new(CutReader {
                    data: self.data.clone(),
                    off: 0,
                    stop: self.cut_at,
                }),
                total,
                partial: false,
                start: 0,
                too_far: false,
                validator: Some(self.etag.clone()),
            })
        } else if from < total {
            Ok(Opened {
                body: Box::new(CancelTripReader {
                    data: self.data.clone(),
                    from: from as usize,
                    off: 0,
                    calls: 0,
                    at: self.cancel_at_read,
                    cancel: self.cancel.clone(),
                }),
                total,
                partial: true,
                start: from,
                too_far: false,
                validator: Some(self.etag.clone()),
            })
        } else {
            Ok(Opened {
                body: Box::new(Cursor::new(Vec::new())),
                total: 0,
                partial: false,
                start: 0,
                too_far: true,
                validator: None,
            })
        }
    }
}

/// 吐到 `stop` 字节后抛瞬时 io 断(模拟掐线)。
struct CutReader {
    data: Vec<u8>,
    off: usize,
    stop: usize,
}

impl Read for CutReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.off >= self.stop {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "脚本注入的掐断",
            ));
        }
        let n = buf.len().min(self.stop - self.off);
        buf[..n].copy_from_slice(&self.data[self.off..self.off + n]);
        self.off += n;
        Ok(n)
    }
}

/// 续传段:从 `from` 起交付真字节;第 `at` 次 read 按下取消位(这一块照常交付)。
struct CancelTripReader {
    data: Vec<u8>,
    from: usize,
    off: usize,
    calls: usize,
    at: usize,
    cancel: Cancel,
}

impl Read for CancelTripReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.calls += 1;
        if self.calls == self.at {
            self.cancel.cancel();
        }
        if self.from + self.off >= self.data.len() {
            return Ok(0);
        }
        let n = buf
            .len()
            .min(8192)
            .min(self.data.len() - self.from - self.off);
        buf[..n].copy_from_slice(&self.data[self.from + self.off..self.from + self.off + n]);
        self.off += n;
        Ok(n)
    }
}

// ============================ 开关档 ============================

/// `resume = false`:回到 D33 原口径 —— 不发任何 Range 头(连探针都不敲),
/// 失败不留半件不留账,下载本身照常成功。
#[test]
fn resume_disabled_by_opts_keeps_d33_old_semantics() {
    let data = payload(300_000);
    let digest = format!("sha256:{}", sha256_of(&data));
    let (url, srv) = spawn_server(
        data.clone(),
        "\"E-off\"",
        vec![
            Step::Cut {
                declared: data.len() as u64,
                send: 100_000,
                body: data.clone(),
            },
            Step::RangeOk,
        ],
    );
    let dir = sandbox("off");
    let dest = dir.join("pkg.zip");
    let o = DownloadOpts {
        resume: false,
        ..resume_opts()
    };
    let r = download_with(
        &url,
        Some(&digest),
        &dest,
        &Cancel::new(),
        &o,
        &mut |_, _| {},
        &mut LocalOnly(HttpTransport),
    );
    assert!(r.is_ok(), "关续传不影响下完(同址重敲整件): {r:?}");
    assert_eq!(fs::read(&dest).unwrap(), data);
    assert_eq!(leftovers(&dir), vec!["pkg.zip".to_string()]);
    let log = srv.log();
    assert!(
        !log.iter().any(|l| l.contains("range=Some(")),
        "关了续传就一个 Range 头都不发(含 bytes=0-0 探针): {log:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}
