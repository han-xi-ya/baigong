//! 解包器族:Zip(ZipSlip 闸)· Rar5(S3)· Msi/msixexec · Nsis。
//! 一切解包必经本模块,tree.rs 只拿结果(纪律 2)。

use std::path::Path;

use crate::Result;

/// zip → dest_dir,逐条校验路径(绝对路径/`..` 越界即拒)。
pub fn unpack_zip(_zip: &Path, _dest: &Path) -> Result<Vec<String>> {
    todo!("波0:zip crate + ZipSlip 闸;fixture 平移")
}

pub fn unpack_rar5(_rar: &Path, _dest: &Path) -> Result<Vec<String>> {
    todo!("S3 通过后接线(unrar crate)")
}

/// msiexec /a 管理解包 或 /i 静默安装(keyviz/piclite 形态)
pub fn install_msi(_msi: &Path, _args: &[String]) -> Result<u32> {
    todo!("波0:bg-win32::process 提权参数")
}

pub fn silent_nsis(_exe: &Path, _args: &[String]) -> Result<u32> {
    todo!("波0")
}

/// 7z(tar.gz 内嵌等;nanazip 关联工具)
pub fn unpack_7z(_archive: &Path, _dest: &Path) -> Result<Vec<String>> {
    todo!("D5 批")
}
