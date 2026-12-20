//! One local, explicit import. All three schedules and the sample baseline share a transaction.
use crate::{Fault, Store, allocation, calendar::Calendar};
use serde_json::{Value, json};
use time::{Date, Duration};

fn plan_today(row: &mut Value, cal: &Calendar, today: Date, minutes: i64) -> Result<(), Fault> {
    row["minutes"] = json!(minutes);
    // A rest day can have an explicit commitment without changing the user's calendar.
    if !cal.day(today).work {
        row["locks"] = json!({(today.to_string()):minutes});
    }
    allocation::recompute(row, cal, today)
}

pub(super) fn portfolio(s: &Store, today: Date) -> Result<Value, Fault> {
    let cal = Calendar::load(s)?;
    let id: String =
        s.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let mut rows = vec![
        json!({"id":id,"kind":"project","name":"样机交付演练","icon":"launch","priority":"high"}),
    ];
    let mut snapshots = vec![json!({"id":"","project":id,"original":true,"name":"原始基线"})];
    // The sample's day 21 always falls on the importer's local date.
    let date = |day: i64| (today + Duration::days(day - 21)).to_string();
    let task = |n: usize| format!("{id}-t{n}");
    let data = [
        ("需求确认", 1, 2, 1, 2, 100),
        ("设备选型", 3, 5, 4, 6, 100),
        ("供应商确认", 6, 7, 6, 7, 100),
        ("方案评审", 8, 8, 10, 10, 100),
        ("结构设计", 9, 13, 10, 14, 62),
        ("结构图纸", 9, 10, 10, 11, 100),
        ("装配检查", 11, 13, 12, 14, 25),
        ("材料到货", 11, 11, 11, 11, 100),
        ("样机装配", 14, 16, 15, 17, 90),
        ("通电验证", 17, 18, 18, 19, 65),
        ("样机完成", 19, 19, 19, 19, 0),
        ("性能测试", 20, 22, 20, 21, 35),
        ("资料核对", 20, 21, 21, 23, 20),
        ("外观复查", 21, 22, 21, 22, 0),
        ("返工预留", 22, 23, 0, 0, 0),
        ("出货检查", 23, 24, 23, 24, 0),
        ("包装确认", 24, 24, 24, 24, 0),
        ("交付", 25, 25, 25, 25, 0),
        ("项目复盘", 26, 27, 26, 27, 0),
        ("补充说明", 0, 0, 23, 23, 0),
    ];
    for (i, (name, b0, b1, start, end, progress)) in data.into_iter().enumerate() {
        let k = if i < 4 {
            0
        } else if i < 11 {
            1
        } else {
            2
        };
        let stage = format!("{id}-s{k}");
        if matches!(i, 0 | 4 | 11) {
            let title = ["需求与选型", "设计与装配", "测试与交付"][k];
            rows.push(json!({"id":stage,"name":title,"kind":"stage","project":id,"parent":id}));
        }
        let node = matches!(i, 3 | 10 | 17);
        let kind = if node { "milestone" } else { "task" };
        let parent = if matches!(i, 5 | 6) { task(4) } else { stage };
        let mut row = json!({"id":task(i),"kind":kind,"parent":parent,"project":id,"name":name,"progress":progress});
        if end > 0 && i != 4 {
            if !node {
                row["start"] = json!(date(start));
            }
            row["end"] = json!(date(end));
        }
        if node {
            row["minutes"] = json!(0);
        }
        if i == 9 {
            row["dependencies"] = json!([task(8)]);
        }
        if !node && i != 4 {
            row["owner"] = json!(["林夏", "陈晨", "陆宁", "许言"][i % 4]);
        }
        if i == 11 {
            plan_today(&mut row, &cal, today, 90)?;
        }
        if i == 16 {
            row["dependencies"] = json!([task(15)]);
        }
        if b0 > 0 {
            snapshots.push(
                json!({"id":task(i),"kind":kind,"project":id,"start":date(b0),"end":date(b1)}),
            );
        }
        rows.push(row);
    }
    for (suffix, name, icon, priority, stage, first, work, next, milestone, minutes, finish) in [
        (
            "studio",
            "工作室改造",
            "lamp",
            "medium",
            "空间与照明",
            "测量工位",
            "确认照明布局",
            "灯具安装",
            "工位验收",
            60,
            26,
        ),
        (
            "site",
            "作品集上线",
            "planet",
            "low",
            "内容与发布",
            "整理素材",
            "校对项目文案",
            "移动端适配",
            "正式上线",
            45,
            24,
        ),
    ] {
        let project = format!("{id}-{suffix}");
        let group = format!("{project}-stage");
        rows.push(
            json!({"id":project,"kind":"project","name":name,"icon":icon,"priority":priority}),
        );
        rows.push(
            json!({"id":group,"kind":"stage","project":project,"parent":project,"name":stage}),
        );
        for (i, (name, start, end, percent)) in [
            (first, 16, 18, 100),
            (work, 19, 21, 50),
            (next, 22, finish - 1, 0),
        ]
        .into_iter()
        .enumerate()
        {
            let mut row = json!({"id":format!("{project}-{i}"),"kind":"task","name":name,"parent":group,"project":project,
                "start":date(start),"end":date(end),"progress":percent,"owner":"林夏"});
            if i == 1 {
                plan_today(&mut row, &cal, today, minutes)?;
            }
            if i == 2 {
                row["dependencies"] = json!([format!("{project}-1")]);
            }
            rows.push(row);
        }
        rows.push(json!({"id":format!("{project}-node"),"kind":"milestone","name":milestone,"end":date(finish),
            "parent":group,"project":project,"minutes":0,"progress":0}));
    }
    Ok(
        json!({"before":[],"after":rows,"base":format!("{id}-original"),"snapshots":snapshots,"result":{"id":id}}),
    )
}
