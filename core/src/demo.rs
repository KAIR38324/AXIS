//! One local, explicit import. The project, tasks and baseline share a transaction.
use crate::{Fault, Store};
use serde_json::{Value, json};

pub(super) fn project(s: &Store) -> Result<Value, Fault> {
    let id: String =
        s.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let mut rows = vec![
        json!({"id":id,"kind":"project","name":"样机交付演练","icon":"launch","priority":"high"}),
    ];
    let mut snapshots = vec![json!({"id":"","project":id,"original":true,"name":"原始基线"})];
    let date = |day: u8| format!("2026-12-{day:02}");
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
    Ok(
        json!({"before":[],"after":rows,"base":format!("{id}-original"),"snapshots":snapshots,"result":{"id":id}}),
    )
}
