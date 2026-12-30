use crate::model::{Account, QuotaOverview, UsageSummary};
use crate::state::AppState;
use crate::trae_api::CreditPack;
use crate::workbuddy_api::{
    self, EnterpriseUsage, PackageKind, ResourceSummary, WbError, WbPackage,
};
use crate::workbuddy_auth::with_fresh_auth;

const PLAN_CODES: [&str; 11] = [
    "TCACA_code_002_AkiJS3ZHF5",
    "TCACA_code_005_maRGyrHhw1",
    "TCACA_code_003_FAnt7lcmRT",
    "TCACA_code_023_4xbGhMrE6q",
    "TCACA_code_026_BaESVICNoi",
    "TCACA_code_027_0FCGVA6vSa",
    "TCACA_code_043_6oIkxT7Z0S",
    "TCACA_code_035_ArVxJcGDsm",
    "TCACA_code_039_KRcQj7wUat",
    "TCACA_code_040_mi9rCYg46x",
    "TCACA_code_008_cfWoLwvjU4",
];

struct Kinds {
    plan_total: f64,
    plan_used: f64,
    extra_total: f64,
    extra_used: f64,
    prepaid_left: f64,
    bags: u32,
}

fn is_plan_code(summary: &ResourceSummary, code: &str) -> bool {
    summary.subscription_package_code.as_deref() == Some(code) || PLAN_CODES.contains(&code)
}

fn kinds_of(summary: &ResourceSummary) -> Kinds {
    let mut k = Kinds {
        plan_total: 0.0,
        plan_used: 0.0,
        extra_total: 0.0,
        extra_used: 0.0,
        prepaid_left: 0.0,
        bags: 0,
    };
    let groups: Vec<_> = summary
        .credit_groups
        .iter()
        .filter(|g| g.cycle_total_capacity.is_some())
        .collect();
    for g in &groups {
        let total = g.cycle_total_capacity.unwrap_or(0.0);
        let used = g.cycle_used_capacity.unwrap_or(0.0);
        if g.kind.as_deref() == Some("plan_base") {
            k.plan_total += total;
            k.plan_used += used;
        } else {
            k.extra_total += total;
            k.extra_used += used;
        }
    }
    for p in &summary.packages {
        if p.cycle_total_capacity.is_some() {
            if groups.is_empty() {
                let total = p.cycle_total_capacity.unwrap_or(0.0);
                let used = p.cycle_used_capacity.unwrap_or(0.0);
                let code = p.package_code.as_deref().unwrap_or("");
                if is_plan_code(summary, code) {
                    k.plan_total += total;
                    k.plan_used += used;
                } else {
                    k.extra_total += total;
                    k.extra_used += used;
                }
            }
        } else if let Some(remain) = p.cycle_remain_capacity {
            k.prepaid_left += remain;
            k.bags += 1;
        }
    }
    k
}

/// 由资源摘要生成额度概览；个人账号无任何套餐时返回 None。
fn quota_from_summary(summary: &ResourceSummary) -> Option<QuotaOverview> {
    let k = kinds_of(summary);
    let total = k.plan_total + k.extra_total;
    let used = k.plan_used + k.extra_used;
    if total <= 0.0 && k.bags == 0 {
        return None;
    }
    let remaining = ((total - used).max(0.0) + k.prepaid_left).max(0.0);
    Some(QuotaOverview {
        plan: Some(if summary.is_paid_user { "Pro".into() } else { "Free plan".into() }),
        used,
        total,
        remaining,
    })
}

fn enterprise_remaining(ent: &EnterpriseUsage) -> Option<f64> {
    if ent.limit_num > 0.0 {
        Some((ent.limit_num - ent.credit).max(0.0))
    } else {
        None
    }
}

fn package_expire_secs(p: &WbPackage) -> i64 {
    if let Some(ms) = p.deduction_end_time.filter(|v| *v > 0) {
        return if ms >= 100_000_000_000 { ms / 1000 } else { ms };
    }
    for text in [p.expired_time.as_deref(), p.cycle_end_time.as_deref()].into_iter().flatten() {
        if let Some(ts) = workbuddy_api::parse_beijing_time_secs(text) {
            return ts;
        }
    }
    0
}

fn map_package(p: &WbPackage) -> Option<CreditPack> {
    let total = p
        .cycle_capacity_size_precise
        .or(p.cycle_capacity_size)
        .unwrap_or(0.0);
    if total <= 0.0 {
        return None;
    }
    let remain = p
        .cycle_capacity_remain_precise
        .or(p.cycle_capacity_remain)
        .unwrap_or(total)
        .clamp(0.0, total);
    let used = (total - remain).clamp(0.0, total);
    let title = p
        .package_name
        .clone()
        .or_else(|| p.package_code.clone())
        .unwrap_or_else(|| "积分".into());
    Some(CreditPack {
        title,
        expire_time: package_expire_secs(p),
        total,
        used,
    })
}

fn map_packages(list: &[WbPackage]) -> Vec<CreditPack> {
    let mut packs: Vec<CreditPack> = list.iter().filter_map(map_package).collect();
    packs.sort_by(|a, b| b.expire_time.cmp(&a.expire_time));
    packs
}

async fn fetch_packages(state: &AppState, account: &Account) -> Result<Vec<WbPackage>, WbError> {
    let api = state.wb_api.clone();
    with_fresh_auth(state, account, move |ctx| {
        let api = api.clone();
        async move {
            let mut all = api.resource_packages(&ctx, PackageKind::Paid).await?;
            all.extend(api.resource_packages(&ctx, PackageKind::Free).await?);
            Ok(all)
        }
    })
    .await
}

/// WorkBuddy 剩余积分：优先资源摘要，无套餐时回退企业用量接口。
pub async fn balance(state: &AppState, account: &Account) -> Result<f64, String> {
    let api = state.wb_api.clone();
    let summary = with_fresh_auth(state, account, move |ctx| {
        let api = api.clone();
        async move { api.resource_summary(&ctx).await }
    })
    .await
    .map_err(|e| e.message)?;
    if let Some(q) = quota_from_summary(&summary) {
        log::info!("WorkBuddy 余额查询完成: remark={} 余额={}", account.remark, q.remaining);
        return Ok(q.remaining);
    }
    let api = state.wb_api.clone();
    let ent = with_fresh_auth(state, account, move |ctx| {
        let api = api.clone();
        async move { api.enterprise_usage(&ctx).await }
    })
    .await
    .map_err(|e| e.message)?;
    let remaining = enterprise_remaining(&ent).ok_or_else(|| "WorkBuddy 未返回积分数据".to_string())?;
    log::info!("WorkBuddy 企业余额查询完成: remark={} 余额={}", account.remark, remaining);
    Ok(remaining)
}

/// WorkBuddy 积分明细：合并付费与免费套餐列表并映射为现有 CreditPack。
pub async fn credits_history(state: &AppState, account: &Account) -> Result<Vec<CreditPack>, String> {
    let packages = fetch_packages(state, account).await.map_err(|e| e.message)?;
    let packs = map_packages(&packages);
    log::info!("WorkBuddy 积分明细条数: remark={} count={}", account.remark, packs.len());
    Ok(packs)
}

/// WorkBuddy 用量看板：额度概览 + 套餐分布；官方无按日/模型明细时给出占位提示。
pub async fn usage_summary(state: &AppState, account: &Account, range: &str) -> Result<UsageSummary, String> {
    let api = state.wb_api.clone();
    let summary = with_fresh_auth(state, account, move |ctx| {
        let api = api.clone();
        async move { api.resource_summary(&ctx).await }
    })
    .await
    .map_err(|e| e.message)?;
    let mut quota = quota_from_summary(&summary);
    let packages = match fetch_packages(state, account).await {
        Ok(list) => list,
        Err(e) => {
            log::warn!("WorkBuddy 用量看板套餐列表读取失败: remark={} err={}", account.remark, e.message);
            Vec::new()
        }
    };
    if quota.is_none() {
        let api = state.wb_api.clone();
        if let Ok(ent) = with_fresh_auth(state, account, move |ctx| {
            let api = api.clone();
            async move { api.enterprise_usage(&ctx).await }
        })
        .await
        {
            if let Some(remaining) = enterprise_remaining(&ent) {
                quota = Some(QuotaOverview {
                    plan: Some("Enterprise".into()),
                    used: ent.credit,
                    total: ent.limit_num,
                    remaining,
                });
            }
        }
    }
    let quota_packages = map_packages(&packages);
    log::info!(
        "WorkBuddy 用量看板查询完成: remark={} range={} 套餐数={} 有额度概览={}",
        account.remark,
        range,
        quota_packages.len(),
        quota.is_some()
    );
    Ok(UsageSummary {
        range: range.into(),
        total_credits: 0.0,
        project_count: 0,
        avg_daily_credits: None,
        buckets: Vec::new(),
        models: Vec::new(),
        detail_available: false,
        notice: Some("暂无用量明细".into()),
        quota,
        quota_packages,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbuddy_api::{CreditGroup, WbPackage};

    fn pkg(total: Option<f64>, used: Option<f64>, remain: Option<f64>, code: &str) -> WbPackage {
        WbPackage {
            package_code: Some(code.into()),
            cycle_total_capacity: total,
            cycle_used_capacity: used,
            cycle_remain_capacity: remain,
            ..Default::default()
        }
    }

    #[test]
    fn quota_uses_credit_groups_and_prepaid_balance() {
        let summary = ResourceSummary {
            is_paid_user: true,
            credit_groups: vec![
                CreditGroup {
                    kind: Some("plan_base".into()),
                    cycle_total_capacity: Some(500.0),
                    cycle_used_capacity: Some(120.0),
                },
                CreditGroup {
                    kind: Some("addon".into()),
                    cycle_total_capacity: Some(50.0),
                    cycle_used_capacity: Some(10.0),
                },
            ],
            packages: vec![pkg(None, None, Some(20.0), "x")],
            ..Default::default()
        };
        let q = quota_from_summary(&summary).unwrap();
        assert_eq!(q.total, 550.0);
        assert_eq!(q.used, 130.0);
        assert_eq!(q.remaining, 440.0);
        assert_eq!(q.plan.as_deref(), Some("Pro"));
    }

    #[test]
    fn quota_falls_back_to_package_codes_without_groups() {
        let summary = ResourceSummary {
            packages: vec![
                pkg(Some(500.0), Some(120.0), None, "TCACA_code_002_AkiJS3ZHF5"),
                pkg(Some(50.0), Some(10.0), None, "TCACA_code_009_0XmEQc2xOf"),
            ],
            ..Default::default()
        };
        let q = quota_from_summary(&summary).unwrap();
        assert_eq!(q.remaining, 420.0);
    }

    #[test]
    fn quota_none_when_no_packages_or_groups() {
        assert!(quota_from_summary(&ResourceSummary::default()).is_none());
    }

    #[test]
    fn enterprise_remaining_subtracts_used_credit() {
        let ent = EnterpriseUsage {
            limit_num: 1000.0,
            credit: 200.0,
            ..Default::default()
        };
        assert_eq!(enterprise_remaining(&ent), Some(800.0));
        assert_eq!(enterprise_remaining(&EnterpriseUsage::default()), None);
    }

    #[test]
    fn maps_packages_to_credit_packs_sorted() {
        let a = WbPackage {
            package_code: Some("c1".into()),
            package_name: Some("签到奖励".into()),
            cycle_capacity_size_precise: Some(100.0),
            cycle_capacity_remain_precise: Some(30.0),
            deduction_end_time: Some(1_798_646_400_000),
            ..Default::default()
        };
        let b = WbPackage {
            package_code: Some("c2".into()),
            cycle_capacity_size: Some(50.0),
            cycle_capacity_remain: Some(60.0),
            cycle_end_time: Some("2026-12-30 00:00:00".into()),
            ..Default::default()
        };
        let zero = WbPackage {
            package_code: Some("c3".into()),
            cycle_capacity_size: Some(0.0),
            ..Default::default()
        };
        let packs = map_packages(&[a, b, zero]);
        assert_eq!(packs.len(), 2);
        assert_eq!(packs[0].title, "签到奖励");
        assert_eq!(packs[0].total, 100.0);
        assert_eq!(packs[0].used, 70.0);
        assert_eq!(packs[0].expire_time, 1_798_646_400);
        // remain 超过 total 时截断，used 为 0
        assert_eq!(packs[1].total, 50.0);
        assert_eq!(packs[1].used, 0.0);
    }
}
