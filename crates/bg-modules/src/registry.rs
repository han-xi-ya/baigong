//! Registry:catalog.go 对应物 —— doc_facts 单源(ARCHITECTURE §2)。
//! `REGISTRY_PLANNED` 是 xtask facts 闸门的代码侧(docs/FACTS.md 对表)。

use std::collections::BTreeMap;

use serde::Serialize;

use crate::trait_::Module;

/// 规划模块总数锚点(55 = 35 托管 + 20 自建;MODULES.md 实测)。
pub const REGISTRY_PLANNED: u64 = 55;

/// 目录条目(首页列表 + 搜索 + 导航元数据的单源)。
/// 只序列化(UI 数据源);反序列化不存在——注册在编译期。
#[derive(Debug, Clone, Serialize)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name_cn: &'static str,
    pub kind: KindTag,
    /// MODULES.md 波次(M1/M2 过线计数)
    pub wave: u8,
    /// 搜索别名(拼音/英文/缩写)
    pub aliases: &'static [&'static str],
    /// 默认隐藏但搜索可达(D6 heukms)
    pub hidden: bool,
    /// 模块中心分类(efficiency/desktop/network/developer/system/media)
    pub category: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum KindTag {
    /// 托管三件套引擎
    Hosted,
    /// 自建模块
    Native,
    /// 服务型骨架(piik/douzy)
    Service,
}

/// inventory 注册单元:由各模块 `register_module!` 编译期投送。
pub struct Registration {
    pub entry: CatalogEntry,
    pub ctor: fn() -> Box<dyn Module>,
}

inventory::collect!(Registration);

/// 编译期收集的模块注册表(55 份手写注册表塌缩成一次迭代)。
#[derive(Default)]
pub struct Registry {
    by_id: BTreeMap<&'static str, &'static Registration>,
}

impl Registry {
    pub fn from_inventory() -> Self {
        let mut by_id = BTreeMap::new();
        for reg in inventory::iter::<Registration> {
            by_id.insert(reg.entry.id, reg);
        }
        Self { by_id }
    }

    pub fn get(&self, id: &str) -> Option<Box<dyn Module>> {
        self.by_id.get(id).map(|r| (r.ctor)())
    }

    /// 全目录(UI Catalog 命令数据源;hidden 过滤在 UI 层做,搜索可穿透)。
    pub fn catalog(&self) -> Vec<&'static CatalogEntry> {
        self.by_id.values().map(|r| &r.entry).collect()
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }
}

/// 模块侧宏:登记 spec + 构造器(模块目录唯一需要的"注册"仪式)。
#[macro_export]
macro_rules! register_module {
    ($entry:expr, $ty:ty) => {
        inventory::submit! {
            $crate::registry::Registration {
                entry: $entry,
                ctor: || Box::new(<$ty>::default()),
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_collects_skeleton_modules() {
        let reg = Registry::from_inventory();
        // 五个已注册样例必须都在(nanazip = 包渠道形态首家,2026-12-04 只读半步进编译)
        for id in ["openidea", "frpc", "airsnip", "flclash", "nanazip"] {
            assert!(reg.get(id).is_some(), "module {id} 未注册");
        }
        assert_eq!(reg.len(), 5);
    }
}
