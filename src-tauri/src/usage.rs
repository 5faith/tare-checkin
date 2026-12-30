use crate::model::{ModelUsage, UsageBucket, UsageSummary};
use crate::trae_api::{PrimaryUsageItem, UsageDetailItem};
use chrono::{Local, NaiveDate, TimeZone, Timelike};
use std::collections::HashMap;

const TOP_MODELS: usize = 5;

/// 把范围换算成起止日期（含首尾）。`end` 是锚点日期，默认是今天；
/// 选了历史日期时，今日/7 天/30 天都以该日期为终点。
pub fn resolve_range(range: &str, end: NaiveDate) -> Result<(NaiveDate, NaiveDate), String> {
    let start = match range {
        "today" => end,
        "7d" => end - chrono::Duration::days(6),
        "30d" => end - chrono::Duration::days(29),
        _ => return Err("range 必须是 today、7d 或 30d".into()),
    };
    Ok((start, end))
}

/// 7 天/30 天：逐日汇总接口给每日消耗，首层聚合给项目数与模型分布。
/// `project_count` 用首层聚合接口返回的 total，避免翻页缺失时少算。
/// 柱子按日期降序排列，最左侧是当天。
pub fn summarize_daily(
    range: &str,
    daily: &[(NaiveDate, f64)],
    primaries: &[PrimaryUsageItem],
    project_count: u32,
) -> UsageSummary {
    let buckets: Vec<UsageBucket> = daily
        .iter()
        .rev()
        .map(|(date, credits)| UsageBucket {
            label: date.format("%m-%d").to_string(),
            credits: *credits,
            projects: 0,
        })
        .collect();
    let total_credits: f64 = daily.iter().map(|(_, credits)| credits).sum();
    let days = daily.len().max(1);
    UsageSummary {
        range: range.into(),
        total_credits,
        project_count,
        avg_daily_credits: (days > 1).then(|| total_credits / days as f64),
        buckets,
        models: models_from_primary(primaries),
        detail_available: true,
        notice: None,
        quota: None,
        quota_packages: Vec::new(),
    }
}

/// 今日：总消耗来自汇总接口，小时分布来自明细的最近发生时间。
pub fn summarize_today(
    now_hour: u32,
    total_credits: f64,
    project_count: u32,
    primaries: &[PrimaryUsageItem],
    details: &[UsageDetailItem],
) -> UsageSummary {
    let labels: Vec<String> = (0..=now_hour.min(23)).map(|h| format!("{h:02}")).collect();
    let mut credits = vec![0.0; labels.len()];
    let mut projects = vec![0u32; labels.len()];

    // 明细缺失时退回用首层聚合的最近发生时间，至少能看出消耗集中在哪个小时
    let points: Vec<(i64, f64)> = if details.is_empty() {
        primaries.iter().map(|p| (p.last_occurred_at, p.usage_amount)).collect()
    } else {
        details.iter().map(|d| (d.last_occurred_at, d.usage_amount)).collect()
    };
    for (occurred_at, amount) in points {
        let Some(dt) = Local.timestamp_opt(occurred_at / 1000, 0).single() else {
            continue;
        };
        let hour = dt.hour() as usize;
        if hour < credits.len() {
            credits[hour] += amount;
            projects[hour] += 1;
        }
    }

    let buckets = labels
        .into_iter()
        .enumerate()
        .map(|(i, label)| UsageBucket {
            label,
            credits: credits[i],
            projects: projects[i],
        })
        .collect();

    UsageSummary {
        range: "today".into(),
        total_credits,
        project_count,
        avg_daily_credits: None,
        buckets,
        models: models_from_primary(primaries),
        detail_available: true,
        notice: None,
        quota: None,
        quota_packages: Vec::new(),
    }
}

/// 首层聚合里的模型分布。一个项目可能涉及多个模型，
/// 该项目的消耗在这些模型间均摊，保证模型合计与总消耗一致。
fn models_from_primary(primaries: &[PrimaryUsageItem]) -> Vec<ModelUsage> {
    let mut map: HashMap<String, (f64, u32)> = HashMap::new();
    for item in primaries {
        let mut names: Vec<String> = Vec::new();
        for model in &item.models {
            let name = model.display();
            if !name.is_empty() && !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        }
        if names.is_empty() {
            let entry = map.entry("未知模型".to_string()).or_insert((0.0, 0));
            entry.0 += item.usage_amount;
            entry.1 += 1;
            continue;
        }
        let share = item.usage_amount / names.len() as f64;
        for name in names {
            let entry = map.entry(name).or_insert((0.0, 0));
            entry.0 += share;
            entry.1 += 1;
        }
    }

    let mut list: Vec<(String, f64, u32)> = map
        .into_iter()
        .map(|(name, (credits, projects))| (name, credits, projects))
        .collect();
    list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut models: Vec<ModelUsage> = list
        .iter()
        .take(TOP_MODELS)
        .map(|(name, credits, projects)| ModelUsage {
            name: name.clone(),
            credits: *credits,
            projects: *projects,
        })
        .collect();
    if list.len() > TOP_MODELS {
        let (credits, projects) = list[TOP_MODELS..]
            .iter()
            .fold((0.0, 0), |(c, p), (_, credits, projects)| (c + credits, p + projects));
        models.push(ModelUsage { name: "其他".into(), credits, projects });
    }
    models
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trae_api::UsageModel;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn ms(y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
        Local.with_ymd_and_hms(y, m, d, h, min, 0).unwrap().timestamp_millis()
    }

    fn primary(amount: f64, occurred_at: i64, models: &[&str]) -> PrimaryUsageItem {
        PrimaryUsageItem {
            primary_aggregation_id: "hash".into(),
            primary_aggregation_type: 3,
            primary_display_name: "项目".into(),
            source_product: 1,
            usage_amount: amount,
            last_occurred_at: occurred_at,
            models: models
                .iter()
                .map(|m| UsageModel { model: m.to_string(), model_display_name: String::new() })
                .collect(),
        }
    }

    fn detail(amount: f64, occurred_at: i64) -> UsageDetailItem {
        UsageDetailItem {
            usage_amount: amount,
            first_occurred_at: occurred_at,
            last_occurred_at: occurred_at,
        }
    }

    #[test]
    fn daily_buckets_follow_window_totals() {
        let daily = vec![(date(2026, 12, 1), 4.0), (date(2026, 12, 2), 6.0)];
        let primaries = vec![primary(10.0, ms(2026, 12, 2, 9, 0), &["A"])];
        let summary = summarize_daily("7d", &daily, &primaries, 1);
        assert_eq!(summary.buckets.len(), 2);
        // 日期降序：最左侧是当天
        assert_eq!(summary.buckets[0].label, "12-02");
        assert_eq!(summary.buckets[1].label, "12-01");
        assert!((summary.total_credits - 10.0).abs() < 0.001);
        assert!((summary.avg_daily_credits.unwrap() - 5.0).abs() < 0.001);
        assert_eq!(summary.project_count, 1);
    }

    #[test]
    fn resolve_range_uses_anchor_as_end() {
        let anchor = date(2026, 12, 10);
        assert_eq!(resolve_range("today", anchor).unwrap(), (anchor, anchor));
        assert_eq!(resolve_range("7d", anchor).unwrap(), (date(2026, 12, 4), anchor));
        assert_eq!(resolve_range("30d", anchor).unwrap(), (date(2026, 11, 11), anchor));
        assert!(resolve_range("90d", anchor).is_err());
    }

    #[test]
    fn today_buckets_by_detail_hour() {
        let details = vec![
            detail(10.0, ms(2026, 12, 2, 9, 15)),
            detail(5.0, ms(2026, 12, 2, 9, 45)),
            detail(2.5, ms(2026, 12, 2, 10, 5)),
        ];
        let primaries = vec![primary(17.5, ms(2026, 12, 2, 10, 5), &["A"])];
        let summary = summarize_today(10, 17.5, 1, &primaries, &details);
        assert_eq!(summary.buckets.len(), 11);
        assert!((summary.buckets[9].credits - 15.0).abs() < 0.001);
        assert_eq!(summary.buckets[9].projects, 2);
        assert!((summary.buckets[10].credits - 2.5).abs() < 0.001);
        assert!((summary.total_credits - 17.5).abs() < 0.001);
        assert!(summary.avg_daily_credits.is_none());
    }

    #[test]
    fn today_falls_back_to_primary_when_detail_missing() {
        let primaries = vec![primary(3.0, ms(2026, 12, 2, 8, 30), &["A"])];
        let summary = summarize_today(12, 3.0, 1, &primaries, &[]);
        assert!((summary.buckets[8].credits - 3.0).abs() < 0.001);
    }

    #[test]
    fn models_split_project_usage_and_keep_top_five() {
        let mut primaries: Vec<_> = (1..=6)
            .map(|i| primary(i as f64, ms(2026, 12, 2, 9, 0), &[&format!("M{i}")]))
            .collect();
        primaries.push(primary(10.0, ms(2026, 12, 2, 9, 0), &["X", "Y"]));
        let summary = summarize_daily("7d", &[(date(2026, 12, 2), 31.0)], &primaries, 7);
        // X/Y 均摊 10 积分后各 5 分，M6=6 分排第一
        assert_eq!(summary.models[0].name, "M6");
        let x = summary.models.iter().find(|m| m.name == "X").unwrap();
        assert!((x.credits - 5.0).abs() < 0.001);
        assert_eq!(summary.models.len(), 6);
        assert_eq!(summary.models[5].name, "其他");
        // Top5 合计 25 分，剩余 M1+M2+M3 共 6 分归入其他
        assert!((summary.models[5].credits - 6.0).abs() < 0.001);
    }
}
