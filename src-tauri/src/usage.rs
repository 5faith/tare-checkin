use crate::model::{ModelUsage, TokenUsage, UsageBucket, UsageSummary};
use crate::trae_api::UsageRecord;
use chrono::{Local, NaiveDate, TimeZone, Timelike};
use std::collections::HashMap;

const TOP_MODELS: usize = 5;

/// 将用量记录按范围聚合成看板数据。
/// - today：按小时分桶，只统计本地当天
/// - 7d/30d：按自然日分桶，含今天
pub fn aggregate(
    range: &str,
    start_date: NaiveDate,
    today: NaiveDate,
    now_hour: u32,
    records: &[UsageRecord],
) -> UsageSummary {
    let days = (today - start_date).num_days() + 1;
    let (labels, mut bucket_credits, mut bucket_sessions, day_index) = if range == "today" {
        let labels: Vec<String> = (0..=now_hour.min(23)).map(|h| format!("{h:02}")).collect();
        let credits = vec![0.0; labels.len()];
        let sessions = vec![0; labels.len()];
        (labels, credits, sessions, HashMap::new())
    } else {
        let labels: Vec<String> = (0..days)
            .map(|i| (start_date + chrono::Duration::days(i)).format("%m-%d").to_string())
            .collect();
        let credits = vec![0.0; labels.len()];
        let sessions = vec![0; labels.len()];
        let index = labels
            .iter()
            .enumerate()
            .map(|(i, label)| (label.clone(), i))
            .collect();
        (labels, credits, sessions, index)
    };

    let mut total_credits = 0.0;
    let mut session_count = 0u32;
    let mut tokens = TokenUsage::default();
    let mut models: HashMap<String, (f64, u32)> = HashMap::new();

    for record in records {
        let Some(dt) = Local.timestamp_opt(record.usage_time, 0).single() else {
            continue;
        };
        let date = dt.date_naive();
        if date < start_date || date > today {
            continue;
        }
        total_credits += record.credits_float;
        session_count += 1;
        tokens.input += record.extra_info.input_token;
        tokens.output += record.extra_info.output_token;
        tokens.cache_read += record.extra_info.cache_read_token;
        tokens.cache_write += record.extra_info.cache_write_token;

        let name = if record.model_name.trim().is_empty() {
            "未知模型".to_string()
        } else {
            record.model_name.clone()
        };
        let entry = models.entry(name).or_insert((0.0, 0));
        entry.0 += record.credits_float;
        entry.1 += 1;

        let bucket = if range == "today" {
            if date != today {
                None
            } else {
                let hour = dt.hour() as usize;
                (hour < bucket_credits.len()).then_some(hour)
            }
        } else {
            day_index.get(&dt.format("%m-%d").to_string()).copied()
        };
        if let Some(i) = bucket {
            bucket_credits[i] += record.credits_float;
            bucket_sessions[i] += 1;
        }
    }

    let buckets = labels
        .into_iter()
        .enumerate()
        .map(|(i, label)| UsageBucket {
            label,
            credits: bucket_credits[i],
            sessions: bucket_sessions[i],
        })
        .collect();

    let mut model_list: Vec<(String, f64, u32)> = models
        .into_iter()
        .map(|(name, (credits, sessions))| (name, credits, sessions))
        .collect();
    model_list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut model_usage: Vec<ModelUsage> = model_list
        .iter()
        .take(TOP_MODELS)
        .map(|(name, credits, sessions)| ModelUsage {
            name: name.clone(),
            credits: *credits,
            sessions: *sessions,
        })
        .collect();
    if model_list.len() > TOP_MODELS {
        let (credits, sessions) = model_list[TOP_MODELS..]
            .iter()
            .fold((0.0, 0), |(c, s), (_, credits, sessions)| (c + credits, s + sessions));
        model_usage.push(ModelUsage {
            name: "其他".into(),
            credits,
            sessions,
        });
    }

    UsageSummary {
        range: range.into(),
        total_credits,
        session_count,
        avg_daily_credits: (days > 1).then(|| total_credits / days as f64),
        tokens,
        buckets,
        models: model_usage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
        Local.with_ymd_and_hms(y, m, d, h, min, 0).unwrap().timestamp()
    }

    fn record(credits: f64, usage_time: i64, model: &str, input: i64, cache_read: i64) -> UsageRecord {
        UsageRecord {
            credits_float: credits,
            usage_time,
            model_name: model.into(),
            extra_info: crate::trae_api::UsageExtra {
                input_token: input,
                output_token: 0,
                cache_read_token: cache_read,
                cache_write_token: 0,
            },
        }
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn today_buckets_by_hour_and_sums_tokens() {
        let records = vec![
            record(10.0, ts(2026, 12, 2, 9, 15), "A", 100, 0),
            record(5.0, ts(2026, 12, 2, 9, 45), "A", 50, 0),
            record(2.5, ts(2026, 12, 2, 10, 5), "B", 0, 30),
            record(99.0, ts(2026, 12, 1, 23, 0), "A", 0, 0),
        ];
        let summary = aggregate("today", date(2026, 12, 2), date(2026, 12, 2), 10, &records);
        assert_eq!(summary.session_count, 3);
        assert!((summary.total_credits - 17.5).abs() < 0.001);
        assert!(summary.avg_daily_credits.is_none());
        assert_eq!(summary.buckets.len(), 11);
        assert!((summary.buckets[9].credits - 15.0).abs() < 0.001);
        assert_eq!(summary.buckets[9].sessions, 2);
        assert!((summary.buckets[10].credits - 2.5).abs() < 0.001);
        assert_eq!(summary.models[0].name, "A");
        assert_eq!(summary.models[0].sessions, 2);
        assert_eq!(summary.tokens.input, 150);
        assert_eq!(summary.tokens.cache_read, 30);
    }

    #[test]
    fn seven_days_fills_natural_day_buckets() {
        let records = vec![
            record(4.0, ts(2026, 12, 1, 10, 0), "A", 0, 0),
            record(6.0, ts(2026, 12, 2, 11, 0), "A", 0, 0),
            record(100.0, ts(2026, 11, 30, 10, 0), "A", 0, 0),
        ];
        let summary = aggregate("7d", date(2026, 12, 1), date(2026, 12, 2), 12, &records);
        assert_eq!(summary.session_count, 2);
        assert_eq!(summary.buckets.len(), 2);
        assert_eq!(summary.buckets[0].label, "12-01");
        assert_eq!(summary.buckets[1].label, "12-02");
        assert!((summary.avg_daily_credits.unwrap() - 5.0).abs() < 0.001);
    }

    #[test]
    fn model_list_keeps_top_five_and_other() {
        let records: Vec<_> = (1..=6)
            .map(|i| record(i as f64, ts(2026, 12, 2, 9, 0), &format!("M{i}"), 0, 0))
            .collect();
        let summary = aggregate("today", date(2026, 12, 2), date(2026, 12, 2), 9, &records);
        assert_eq!(summary.models.len(), 6);
        assert_eq!(summary.models[5].name, "其他");
        assert!((summary.models[5].credits - 1.0).abs() < 0.001);
    }
}
