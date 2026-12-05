//! C14 —— 给发布 exe 注入 VERSION_INFO(右键属性看得见版本号)。
//!
//! **选型实测结论(2026-12-05,本机,三条候选路各自验过)**
//! 1. `winresource` / `embed-manifest` 这类 build-depend:它们并不自带编译器,内部仍是
//!    "拼一份 .rc → 找 Windows SDK 的 rc.exe 编成 .res"。也就是**外部依赖一条没省**,
//!    只多换两个仓外 crate 与一次 Cargo.toml 改动(D18 体积/预算申请面)。否决。
//! 2. 仓内已有路子:`ui/ui_lib/build.rs` 只做 `slint_build::compile`,`xtask` 是纯闸门工具,
//!    都没有可复用的 PE 资源机制。否决(无可复用)。
//! 3. **本路**:build.rs 自己写 .rc,调用本机 `rc.exe` 编成 .res,再以
//!    `cargo:rustc-link-arg-bin` 喂链接器。零新增 crate,零发布物体积(资源在 exe 的
//!    `.rsrc` 段里,几字节到几百字节量级)。
//!
//! **实测证据链**(本机跑的,不是推断):
//! - `rc.exe` 只有一份:`C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe`
//!   (不在 PATH 上,所以要按 SDK 约定位置去找);
//! - 最小样例 `rustc -O -C strip=symbols -C panic=abort -Clink-arg=<t.res>` 之后
//!   `(Get-Item probe.exe).VersionInfo` 读出 `FileVersion 1.2.3.4 / ProductVersion 1.2.3.4 /
//!   ProductName Baigong / Language 中文(简体，中国)` —— 即 release profile 的
//!   `strip = true` 不会抹掉 `.rsrc`(这条是本方案的成立前提,profile 改了要复测)。
//!
//! **单源纪律**:版本号只在 `Cargo.toml [workspace.package] version`(`CARGO_PKG_VERSION`),
//! 品牌串只在 `bg_kernel::PRODUCT`(`../bg-kernel/src/lib.rs`)。本脚本不抄字面量,而是
//! **去读那份源文件抠出字段**:抠不到就 panic(构建期响亮失败),绝不用兜底字符串把
//! "资源里写着 Baigong 而产品已改名"这种谎带进发布物。三处一致性由
//! `crates/bg-app/tests/self_version.rs` 离线钉住。
//!
//! **找不到 rc.exe 时**(非 SDK 机器 / 只有 VS 无 SDK):只发 `cargo:warning` 并跳过注入,
//! 不阻断构建 —— 界面版本面与自检链(`src/selfupdate.rs`)不依赖 .res 存在。
//! 跳过这一事实经 `BAIGONG_WINRES` 传给回归闸:闸在 embedded 档解 .res 复核,
//! 在 skipped 档打印原因,绝不静默。

use std::path::{Path, PathBuf};
use std::process::Command;

/// 产品身份源文件(bg_kernel::PRODUCT 所在处,单源)。
const KERNEL_LIB: &str = "../bg-kernel/src/lib.rs";

fn main() {
    // 版本或身份一改就得重生成资源:workspace 根 Cargo.toml 才是版本的家,
    // bg-app 自己的 Cargo.toml 只有 version.workspace = true,两条都要盯。
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=../../Cargo.toml");
    println!("cargo:rerun-if-changed={KERNEL_LIB}");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR");
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let target = std::env::var("TARGET").unwrap_or_default();
    // PE 资源只对 windows-msvc 有意义(windows-gnu 要的是 windres,不在本项范围)。
    if !(target.contains("windows") && target.contains("msvc")) {
        emit("skipped:target {target} 非 windows-msvc");
        return;
    }

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    if version.is_empty() {
        panic!("CARGO_PKG_VERSION 为空,无从生成 VERSION_INFO");
    }
    let kernel_src = {
        let mut p = PathBuf::from(&manifest);
        p.push(KERNEL_LIB);
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("读产品身份单源失败 {p:?}: {e}"))
    };
    let name_en = field(&kernel_src, "name_en");
    let name_cn = field(&kernel_src, "name_cn");
    let exe = field(&kernel_src, "exe");

    let rc_path = Path::new(&out_dir).join("baigong_version.rc");
    std::fs::write(&rc_path, version_rc(&version, &name_en, &name_cn, &exe)).expect("写 .rc 失败");
    // .rc 路径回传给回归闸(它比对 PRODUCT/版本,不重跑 rc.exe)
    emit_env("BAIGONG_RC", &rc_path);

    let Some(rc_exe) = find_rc_exe() else {
        emit("skipped:本机未找到 Windows SDK 的 rc.exe(试了 PATH / WindowsSdkDir / Windows Kits\\10\\bin\\*\\x64)");
        println!("cargo:warning=C14:未注入 VERSION_INFO,发布 exe 右键属性将无版本号");
        return;
    };
    let res_path = Path::new(&out_dir).join("baigong_version.res");
    let ok = Command::new(&rc_exe)
        .arg("/nologo")
        .arg(format!("/Fo{}", res_path.display()))
        .arg(&rc_path)
        .output()
        .unwrap_or_else(|e| panic!("调 rc.exe {rc_exe:?} 失败: {e}"));
    if !ok.status.success() || !res_path.is_file() {
        panic!(
            "rc.exe 编译 .rc 失败 status={:?}\nstdout={}\nstderr={}",
            ok.status,
            String::from_utf8_lossy(&ok.stdout),
            String::from_utf8_lossy(&ok.stderr)
        );
    }
    // 只给产品 bin 上资源:名字从 `PRODUCT.exe` 剥掉 `.exe` 派生(单源),不再抄第二份字面量。
    // 风险面:Cargo.toml 的 [[bin]] name 若与 PRODUCT.exe 漂移,这条 link 参数会**静默失效**
    // (exe 又变成无版本号),所以 `tests/self_version.rs` 有一条闸把两者钉在一起。
    // 判据件 `spike` 不是产品,不该被盖章,所以这里不用 rustc-link-arg-bins。
    let bin = exe.strip_suffix(".exe").unwrap_or(exe.as_str());
    println!("cargo:rustc-link-arg-bin={bin}={}", res_path.display());
    emit_env("BAIGONG_RES", &res_path);
    emit("embedded");
}

// ---------------------------------------------------------------- 资源文本

/// VERSION_INFO 资源正文。字段只放标准五件(FileVersion / ProductVersion / ProductName /
/// FileDescription / OriginalFilename):**不放** CompanyName / LegalCopyright /
/// LegalTrademarks —— 机主没声明过公司与版权口径,塞进去就是伪造(与"不许伪造签名"同理)。
/// 资源串一律 ASCII:`rc.exe` 读非 UTF-16 源码时的代码页判定不可靠,中文口径留在界面层
/// (§1:屏上事实来自后端下发,而 `name_cn` 后端本来就有)。
/// 语言块取 `0x0804 / 1200`(zh-CN + Unicode),Explorer 的"语言"显示中文,与产品口径一致。
fn version_rc(version: &str, name_en: &str, name_cn: &str, exe: &str) -> String {
    let [a, b, c, d] = quad(version);
    // 带 `-pre`/`+build` 的号打 VS_FF_PRERELEASE(0x2),别让预发布冒充正式版
    let flags = if version.contains(['-', '+']) {
        "0x2L"
    } else {
        "0x0L"
    };
    format!(
        "// 本文件由 crates/bg-app/build.rs 生成,勿手改:版本取自 CARGO_PKG_VERSION,\n\
         // 品牌串取自 bg_kernel::PRODUCT(单源)。说明见 build.rs 头注(C14)。\n\
         // 资源串 ASCII:name_cn = {name_cn} 仅在界面显示,不进 VERSION_INFO。\n\
         1 VERSIONINFO\n\
         \x20FILEVERSION {a},{b},{c},{d}\n\
         \x20PRODUCTVERSION {a},{b},{c},{d}\n\
         \x20FILEFLAGSMASK 0x3fL\n\
         \x20FILEFLAGS {flags}\n\
         \x20FILEOS 0x40004L\n\
         \x20FILETYPE 0x1L\n\
         \x20FILESUBTYPE 0x0L\n\
         BEGIN\n\
         \x20BLOCK \"StringFileInfo\"\n\
         \x20BEGIN\n\
         \x20\x20BLOCK \"080404b0\"\n\
         \x20\x20BEGIN\n\
         \x20\x20\x20VALUE \"FileDescription\", \"{esc_en}\"\n\
         \x20\x20\x20VALUE \"FileVersion\", \"{esc_ver}\"\n\
         \x20\x20\x20VALUE \"OriginalFilename\", \"{esc_exe}\"\n\
         \x20\x20\x20VALUE \"ProductName\", \"{esc_en}\"\n\
         \x20\x20\x20VALUE \"ProductVersion\", \"{esc_ver}\"\n\
         \x20\x20END\n\
         \x20END\n\
         \x20BLOCK \"VarFileInfo\"\n\
         \x20BEGIN\n\
         \x20\x20VALUE \"Translation\", 0x804, 1200\n\
         \x20END\n\
         END\n",
        esc_en = quote(name_en),
        esc_ver = quote(version),
        esc_exe = quote(exe),
    )
}

/// .rc 串字面量的转义(反斜杠与引号)。
fn quote(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// 版本串 → VERSIONINFO 的四段数字。取 `-`/`+` 之前的核心段,缺的补 0,
/// 非数字段记 0(`versioncmp::Version` 对空段同样摊平成 0,口径一致)。
fn quad(version: &str) -> [u32; 4] {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut out = [0u32; 4];
    for (i, seg) in core.split('.').take(4).enumerate() {
        out[i] = seg.parse::<u32>().unwrap_or(0);
    }
    out
}

// ---------------------------------------------------------------- 工具面

/// 从 `PRODUCT` 源文本里抠一个字段值(`name_en: "Baigong"` → `Baigong`)。
/// 抠不到即 panic —— 单源换了写法要在这里改,不能让资源静默用假值。
fn field(src: &str, key: &str) -> String {
    let pat = format!("{key}:");
    let line = src
        .lines()
        .find(|l| l.trim_start().starts_with(pat.as_str()))
        .unwrap_or_else(|| panic!("bg_kernel::PRODUCT 里找不到字段 {key}(单源写法变了?)"));
    let rest = &line[line.find(&pat).unwrap() + pat.len()..];
    let open = rest
        .find('"')
        .unwrap_or_else(|| panic!("{key} 的值不是字符串字面量"));
    let after = &rest[open + 1..];
    let close = after
        .find('"')
        .unwrap_or_else(|| panic!("{key} 的字面量没闭合"));
    after[..close].to_string()
}

/// 找 rc.exe:显式变量 → PATH → WindowsSdkDir → Windows Kits 的各版本 x64/x86。
fn find_rc_exe() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("BAIGONG_RC_EXE") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if which_rc() {
        return Some(PathBuf::from("rc.exe"));
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["WindowsSdkDir", "ProgramFiles(x86)", "ProgramFiles"] {
        let Some(v) = std::env::var_os(var) else {
            continue;
        };
        let p = PathBuf::from(v);
        roots.push(p.join("bin")); // WindowsSdkDir 直接就是 ...\10\
        roots.push(p.join("Windows Kits").join("10").join("bin"));
    }
    // 版本目录降序(取最高 SDK),每档先 x64 再 x86,再试 bin 根
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            for sub in ["x64", "x86", ""] {
                let cand = if sub.is_empty() {
                    e.path().join("rc.exe")
                } else {
                    e.path().join(sub).join("rc.exe")
                };
                if cand.is_file() {
                    found.push((name.clone(), cand));
                }
            }
        }
        if root.join("rc.exe").is_file() {
            found.push((String::new(), root.join("rc.exe")));
        }
    }
    // 新版 SDK 目录优先(逐个 root 里版本号降序;空版本串排最后)
    found.sort_by_key(|item| std::cmp::Reverse(version_key(&item.0)));
    found.into_iter().map(|(_, p)| p).next()
}

/// `PATH` 上有没有能跑的 rc.exe(`/??` 退出码 0 即认为可用)。
fn which_rc() -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|d| {
        let cand = d.join("rc.exe");
        cand.is_file() && Command::new(&cand).arg("/?").output().is_ok()
    })
}

/// 版本目录名 → 可比较的数字序列(非 `10.0.26100.0` 形态的排最前无关紧要)。
fn version_key(s: &str) -> Vec<u64> {
    s.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn emit_env(key: &str, value: &Path) {
    println!("cargo:rustc-env={key}={}", value.display());
}

fn emit(status: &str) {
    println!("cargo:rustc-env=BAIGONG_WINRES={status}");
}
